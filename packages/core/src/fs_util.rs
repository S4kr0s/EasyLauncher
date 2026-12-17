//! Buffered, bounded reads and atomic replacement. Temp files are private (0600 on Unix)
//! from creation, including while writing account tokens.
use anyhow::{ensure, Context, Result};
use serde::{de::DeserializeOwned, Serialize};
use std::collections::HashMap;
use std::fs::{File, Metadata};
use std::io::{BufReader, BufWriter, ErrorKind, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::{LazyLock, Mutex};
use tempfile::NamedTempFile;

pub const MAX_JSON: u64 = 32 << 20;

pub fn parent(path: &Path) -> Result<&Path> {
    let dir = path.parent().context("missing parent directory")?;
    std::fs::create_dir_all(dir)?;
    Ok(dir)
}

pub fn atomic<T>(path: &Path, write: impl FnOnce(&mut BufWriter<&File>) -> Result<T>) -> Result<T> {
    let tmp = NamedTempFile::new_in(parent(path)?)?;
    let mut writer = BufWriter::with_capacity(64 << 10, tmp.as_file());
    let result = write(&mut writer)?;
    writer.flush()?;
    drop(writer);
    tmp.persist(path).with_context(|| format!("replacing {}", path.display()))?;
    Ok(result)
}

pub fn copy(src: &Path, dst: &Path) -> Result<()> {
    // Separate inodes are essential: modifying an installed mod must never edit the cache.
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
        result => result.with_context(|| format!("reading {}", path.display())),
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
    modified: std::time::SystemTime,
    #[cfg(unix)]
    identity: (u64, u64, i64, i64),
    #[cfg(windows)]
    created: std::time::SystemTime,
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
}

/// Small, typed caches for launcher-owned JSON. A CLI write or external edit
/// invalidates an entry. Never turn a parse or permissions failure into defaults.
pub(crate) struct Cache<T>(LazyLock<Mutex<HashMap<PathBuf, (Stamp, T)>>>);

impl<T: Clone + PartialEq + DeserializeOwned + Serialize> Cache<T> {
    pub const fn new() -> Self {
        Self(LazyLock::new(|| Mutex::new(HashMap::new())))
    }

    fn remember(entries: &mut HashMap<PathBuf, (Stamp, T)>, path: &Path, stamp: Stamp, value: &T) {
        // Bound both the number of projects and their serialized size.
        const BUDGET: u64 = 4 << 20;
        if stamp.len > BUDGET { return }
        if entries.len() >= 32 || entries.values().map(|(s, _)| s.len).sum::<u64>() + stamp.len > BUDGET {
            entries.clear();
        }
        entries.insert(path.to_owned(), (stamp, value.clone()));
    }

    pub fn read(&self, path: &Path, default: impl FnOnce() -> T) -> Result<T> {
        let meta = match path.metadata() {
            Ok(m) => m,
            Err(e) if e.kind() == ErrorKind::NotFound => return Ok(default()),
            Err(e) => return Err(e.into()),
        };
        let Some(stamp) = Stamp::new(&meta) else { return read_json(path) };
        let mut entries = self.0.lock().unwrap_or_else(|e| e.into_inner());
        if let Some((_, v)) = entries.get(path).filter(|(s, _)| *s == stamp) {
            return Ok(v.clone());
        }
        let value: T = read_json(path)?;
        Self::remember(&mut entries, path, stamp, &value);
        Ok(value)
    }

    pub fn save(&self, path: &Path, value: &T) -> Result<()> {
        let mut entries = self.0.lock().unwrap_or_else(|e| e.into_inner());
        if let Some((s, old)) = entries.get(path) {
            if old == value && path.metadata().ok().and_then(|m| Stamp::new(&m)) == Some(*s) {
                return Ok(());
            }
        }
        let file = atomic(path, |out| {
            serde_json::to_writer_pretty(&mut *out, value)?;
            Ok(out.get_ref().try_clone()?)
        })?;
        entries.remove(path);
        if let Some(stamp) = file.metadata().ok().and_then(|m| Stamp::new(&m)) {
            Self::remember(&mut entries, path, stamp, value);
        }
        Ok(())
    }
}
