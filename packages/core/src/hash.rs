use crate::fs_util::Stamp;
use anyhow::{ensure, Result};
use sha1::{Digest, Sha1};
use std::collections::HashMap;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::{LazyLock, Mutex};

pub fn sha1_bytes(data: &[u8]) -> String {
    hex::encode(Sha1::digest(data))
}

pub fn prefix(hash: &str) -> Result<&str> {
    ensure!(hash.len() == 40 && hash.bytes().all(|b| b.is_ascii_hexdigit()), "invalid SHA-1");
    hash.get(..2).ok_or_else(|| anyhow::anyhow!("missing SHA-1 prefix"))
}

/// Hash exactly the bytes written, rejecting oversized responses before committing them.
pub(crate) fn transfer(mut input: impl Read, mut out: impl Write, size: Option<u64>) -> Result<String> {
    let (mut h, mut buf, mut count) = (Sha1::new(), [0; 64 << 10], 0u64);
    loop {
        let n = input.read(&mut buf)?;
        if n == 0 {
            break;
        }
        count += n as u64;
        ensure!(size.is_none_or(|s| count <= s), "download exceeds expected size");
        let chunk = buf.get(..n).ok_or_else(|| anyhow::anyhow!("invalid read length"))?;
        h.update(chunk);
        out.write_all(chunk)?;
    }
    if let Some(s) = size {
        ensure!(count == s, "expected {s} bytes, got {count}");
    }
    Ok(hex::encode(h.finalize()))
}

#[cfg(all(test, unix))]
thread_local! { static HASH_READS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) }; }

fn hash_file(path: &Path) -> Result<(Option<String>, Option<Stamp>)> {
    #[cfg(all(test, unix))]
    HASH_READS.set(HASH_READS.get() + 1);
    let f = match std::fs::File::open(path) {
        Ok(f) => f,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok((None, None)),
        Err(e) => return Err(e.into()),
    };
    let meta = f.metadata()?;
    if !meta.is_file() {
        return Ok((None, None));
    }
    let before = Stamp::new(&meta);
    let sha = transfer(&f, std::io::sink(), None)?;
    let stable = before.filter(|s| Some(*s) == f.metadata().ok().and_then(|m| Stamp::new(&m)));
    Ok((Some(sha), stable))
}

pub fn sha1_file(path: &Path) -> Result<Option<String>> {
    Ok(hash_file(path)?.0)
}

/// Reuse verified hashes only for stable Unix file stamps (dev, ino, size, mtime, ctime).
pub(crate) fn verified_hash(path: &Path, meta: &std::fs::Metadata) -> Result<Option<String>> {
    static HASHES: LazyLock<Mutex<HashMap<PathBuf, (Stamp, String)>>> = LazyLock::new(Default::default);
    if let Some(s) = Stamp::new(meta).filter(|s| cfg!(unix) && s.stable()) {
        if let Some((_, sha)) = crate::fs_util::lock(&HASHES).get(path).filter(|(old, _)| *old == s) { return Ok(Some(sha.clone())); }
    }
    let (sha, after) = hash_file(path)?;
    if let (Some(hash), Some(s)) = (&sha, after.filter(|s| cfg!(unix) && s.stable())) {
        let mut entries = crate::fs_util::lock(&HASHES);
        if entries.len() >= 16384 { entries.clear(); }
        entries.insert(path.to_owned(), (s, hash.clone()));
    }
    Ok(sha)
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;

    #[test]
    fn unchanged_files_avoid_content_reads_but_edits_rehash() -> Result<()> {
        let tmp = tempfile::tempdir()?;
        let data = [42; 4096];
        let sha = sha1_bytes(&data);
        let files = (0..256).map(|i| tmp.path().join(i.to_string())).collect::<Vec<_>>();
        for path in &files {
            std::fs::write(path, data)?;
        }
        while !files.iter().all(|p| p.metadata().ok().and_then(|m| Stamp::new(&m)).is_none_or(Stamp::stable)) {
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        HASH_READS.set(0);
        for _ in 0..20 {
            for path in &files {
                assert_eq!(verified_hash(path, &path.metadata()?)?.as_ref(), Some(&sha));
            }
        }
        println!("5120 file checks, {} SHA-1 file reads", HASH_READS.get());
        assert_eq!(HASH_READS.get(), files.len());
        let path = tmp.path().join("1");
        std::fs::write(&path, b"changed")?;
        assert_ne!(verified_hash(&path, &path.metadata()?)?.as_ref(), Some(&sha));
        assert_eq!(HASH_READS.get(), files.len() + 1);
        Ok(())
    }
}
