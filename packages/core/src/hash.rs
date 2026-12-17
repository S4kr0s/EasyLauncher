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
    let mut h = Sha1::new();
    let mut buf = [0; 64 << 10];
    let mut count = 0u64;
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

pub fn sha1_file(path: &Path) -> Result<Option<String>> {
    #[cfg(all(test, unix))]
    HASH_READS.set(HASH_READS.get() + 1);
    match std::fs::File::open(path) {
        Ok(f) if f.metadata()?.is_file() => Ok(Some(transfer(f, std::io::sink(), None)?)),
        Ok(_) => Ok(None),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e.into()),
    }
}

/// Only reuse verified contents with a stable identity and change time. A player
/// can restore mtime, so on platforms without ctime we always hash again.
pub(crate) fn verified_hash(path: &Path, meta: &std::fs::Metadata) -> Result<Option<String>> {
    static HASHES: LazyLock<Mutex<HashMap<PathBuf, (Stamp, String)>>> = LazyLock::new(Default::default);
    let Some(stamp) = Stamp::new(meta).filter(|_| cfg!(unix)) else { return sha1_file(path) };
    let lock = || HASHES.lock().unwrap_or_else(|e| e.into_inner());
    if let Some((_, sha)) = lock().get(path).filter(|(s, _)| *s == stamp) {
        return Ok(Some(sha.clone()));
    }
    let sha = sha1_file(path)?;
    if let Some(hash) = &sha {
        let mut entries = lock();
        if entries.len() >= 16384 {
            entries.clear()
        }
        entries.insert(path.to_owned(), (stamp, hash.clone()));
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
