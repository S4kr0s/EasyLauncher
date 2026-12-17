//! Buffered, bounded reads, atomic replacement (0600 on Unix), and metadata-checked JSON caches.
use anyhow::{ensure, Context, Result};
use serde::{de::DeserializeOwned, Serialize};
use std::collections::HashMap;
use std::fs::{File, Metadata};
use std::io::{BufReader, BufWriter, ErrorKind, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::{LazyLock, Mutex, MutexGuard};
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use tempfile::NamedTempFile;

pub const MAX_JSON: u64 = 32 << 20;

pub(crate) fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> { m.lock().unwrap_or_else(|e| e.into_inner()) }

pub fn parent(path: &Path) -> Result<&Path> {
    let dir = path.parent().context("missing parent directory")?;
    std::fs::create_dir_all(dir)?;
    Ok(dir)
}

pub fn atomic<T>(path: &Path, write: impl FnOnce(&mut BufWriter<&File>) -> Result<T>) -> Result<T> {
    let tmp = NamedTempFile::new_in(parent(path)?)?;
    let mut out = BufWriter::with_capacity(64 << 10, tmp.as_file());
    let res = write(&mut out)?;
    out.flush()?;
    drop(out);
    tmp.persist(path).with_context(|| format!("replacing {}", path.display()))?;
    Ok(res)
}

pub fn copy(src: &Path, dst: &Path) -> Result<()> {
    let tmp = NamedTempFile::new_in(parent(dst)?)?;
    std::fs::copy(src, tmp.path()).with_context(|| format!("copying {}", src.display()))?;
    tmp.persist(dst)?;
    Ok(())
}

pub fn text(path: &Path) -> Result<String> {
    let mut s = String::new();
    File::open(path)?.take(MAX_JSON + 1).read_to_string(&mut s)?;
    ensure!(s.len() as u64 <= MAX_JSON, "{} is too large", path.display());
    Ok(s)
}

pub fn optional_text(path: &Path) -> Result<String> {
    match text(path) {
        Err(e) if e.downcast_ref::<std::io::Error>().is_some_and(|e| e.kind() == ErrorKind::NotFound) => Ok(String::new()),
        res => res.with_context(|| format!("reading {}", path.display())),
    }
}

pub fn parse_json<T: DeserializeOwned>(input: impl Read) -> Result<T> {
    let mut limited = input.take(MAX_JSON + 1);
    let value = serde_json::from_reader(BufReader::new(&mut limited))?;
    ensure!(limited.limit() > 0, "JSON exceeds {MAX_JSON} bytes");
    Ok(value)
}

pub fn read_json<T: DeserializeOwned>(path: &Path) -> Result<T> {
    parse_json(File::open(path)?).with_context(|| format!("reading {}", path.display()))
}

pub fn write_json(path: &Path, value: &impl Serialize) -> Result<()> {
    atomic(path, |out| Ok(serde_json::to_writer_pretty(out, value)?))
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) struct Stamp {
    len: u64,
    modified: SystemTime,
    #[cfg(unix)]
    identity: (u64, u64, i64, i64),
    #[cfg(windows)]
    created: SystemTime,
}

impl Stamp {
    pub fn new(m: &Metadata) -> Option<Self> {
        #[cfg(unix)]
        use std::os::unix::fs::MetadataExt;
        Some(Self {
            len: m.len(),
            modified: m.modified().ok()?,
            #[cfg(unix)]
            identity: (m.dev(), m.ino(), m.ctime(), m.ctime_nsec()),
            #[cfg(windows)]
            created: m.created().ok()?,
        })
    }

    pub fn stable(self) -> bool {
        let subsec = self.modified.duration_since(UNIX_EPOCH).ok().is_some_and(|d| d.subsec_nanos() != 0);
        #[cfg(unix)]
        let subsec = subsec && self.identity.3 != 0;
        if subsec && cfg!(target_os = "macos") { return true; }
        let grace = Duration::from_millis(if subsec { 20 } else { 2_000 });
        let old = |t| SystemTime::now().duration_since(t).is_ok_and(|age| age >= grace);
        #[cfg(unix)]
        return old(self.modified) && old(UNIX_EPOCH + Duration::new(self.identity.2.max(0) as u64, self.identity.3.max(0) as u32));
        #[cfg(not(unix))]
        old(self.modified)
    }
}

pub(crate) struct Cache<T>(LazyLock<Mutex<HashMap<PathBuf, (Stamp, T)>>>);

impl<T: Clone + PartialEq + DeserializeOwned + Serialize> Cache<T> {
    pub const fn new() -> Self { Self(LazyLock::new(Default::default)) }

    fn remember(map: &mut HashMap<PathBuf, (Stamp, T)>, path: &Path, stamp: Stamp, value: &T) {
        const BUDGET: u64 = 4 << 20;
        if stamp.len > BUDGET { return; }
        if map.len() >= 32 || map.values().map(|(s, _)| s.len).sum::<u64>() + stamp.len > BUDGET { map.clear(); }
        map.insert(path.to_owned(), (stamp, value.clone()));
    }

    pub fn read(&self, path: &Path, default: impl FnOnce() -> T) -> Result<T> {
        let meta = match path.metadata() {
            Ok(m) => m,
            Err(e) if e.kind() == ErrorKind::NotFound => return Ok(default()),
            Err(e) => return Err(e.into()),
        };
        if let Some(stamp) = Stamp::new(&meta).filter(|s| s.stable()) {
            if let Some((_, v)) = lock(&self.0).get(path).filter(|(s, _)| *s == stamp) { return Ok(v.clone()); }
        }
        let file = File::open(path).with_context(|| format!("reading {}", path.display()))?;
        let before = Stamp::new(&file.metadata()?);
        let value: T = parse_json(&file).with_context(|| format!("reading {}", path.display()))?;
        if let Some(stamp) = before.filter(|s| Some(*s) == file.metadata().ok().and_then(|m| Stamp::new(&m)) && s.stable()) {
            Self::remember(&mut lock(&self.0), path, stamp, &value);
        }
        Ok(value)
    }

    pub fn save(&self, path: &Path, value: &T) -> Result<()> { self.save_checked(path, value, false) }

    pub fn save_checked(&self, path: &Path, value: &T, force: bool) -> Result<()> {
        let mut map = lock(&self.0);
        if !force && map.get(path).is_some_and(|(s, old)| old == value && path.metadata().ok().and_then(|m| Stamp::new(&m)) == Some(*s)) {
            return Ok(());
        }
        let file = atomic(path, |out| { serde_json::to_writer_pretty(&mut *out, value)?; Ok(out.get_ref().try_clone()?) })?;
        map.remove(path);
        if let Some(stamp) = file.metadata().ok().and_then(|m| Stamp::new(&m)) { Self::remember(&mut map, path, stamp, value); }
        Ok(())
    }
}
