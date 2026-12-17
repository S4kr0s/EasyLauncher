//! Files the launcher may not download itself.
//!
//! The pack lists a page (a CurseForge download page, a playtest portal, …).
//! The player opens it in their own browser and goes through whatever the site
//! asks for; the launcher only watches the Downloads folder and takes a file
//! whose size and sha1 match exactly. Nothing is guessed from file names.

use crate::manifest::{FileEntry, Pack};
use crate::paths::Paths;
use crate::sync::{Op, Plan};
use crate::{
    fs_util::{self, Stamp},
    hash,
};
use anyhow::Result;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::io::{BufWriter, Write};
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Missing {
    pub path: String,
    pub name: String,
    pub page: String,
    pub filename: Option<String>,
    pub sha1: String,
    pub size: u64,
}

/// Returned by sync when some files have to come through the browser first.
#[derive(Debug)]
pub struct NeedsDownloads(pub Vec<Missing>);

impl std::fmt::Display for NeedsDownloads {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{} file(s) have to be fetched in your browser first", self.0.len())
    }
}

impl std::error::Error for NeedsDownloads {}

fn have(paths: &Paths, sha1: &str, size: u64) -> bool {
    let Ok(path) = paths.object(sha1) else { return false };
    let Ok(meta) = path.metadata() else { return false };
    meta.is_file() && meta.len() == size && hash::verified_hash(&path, &meta).ok().flatten().as_deref() == Some(sha1)
}

/// Browser-only files that the plan needs and the object cache doesn't have.
pub fn missing(paths: &Paths, pack: &Pack, plan: &Plan) -> Vec<Missing> {
    let by_path: HashMap<_, _> = pack.files.iter().filter(|e| e.manual.is_some()).map(|e| (&e.path, e)).collect();
    if by_path.is_empty() {
        return vec![];
    }
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    for op in &plan.ops {
        let (Op::Install { path } | Op::Update { path, .. }) = op else { continue };
        let Some(e) = by_path.get(path) else { continue };
        if let Some(m) = manual_of(e) {
            if seen.insert(m.sha1.clone()) && !have(paths, &m.sha1, m.size) {
                out.push(m);
            }
        }
    }
    out
}

fn manual_of(e: &FileEntry) -> Option<Missing> {
    let m = e.manual.as_ref()?;
    if !e.urls.is_empty() {
        return None;
    }
    Some(Missing {
        path: e.path.clone(),
        name: e.name.clone().unwrap_or_else(|| e.path.rsplit('/').next().unwrap_or(&e.path).to_string()),
        page: m.page.clone(),
        filename: m.filename.clone(),
        sha1: e.sha1.clone()?.to_lowercase(),
        size: e.size?,
    })
}

/// Folders to look in: the user's Downloads folder (or `EASYLAUNCHER_DOWNLOADS`).
pub fn download_dirs() -> Vec<PathBuf> {
    if let Some(d) = std::env::var_os("EASYLAUNCHER_DOWNLOADS") {
        return vec![PathBuf::from(d)];
    }
    dirs::download_dir().into_iter().collect()
}

/// Looks for the wanted files in `dirs` (not recursive) and copies every exact
/// match into the object cache. Returns the sha1s that are now available.
/// Only files whose size matches are hashed, so this is cheap to call often.
pub fn scan(paths: &Paths, dirs: &[PathBuf], wanted: &[Missing]) -> Result<Vec<String>> {
    Scanner::default().scan(paths, dirs, wanted)
}

/// Reuse directory listings during a wait, but re-stat existing names: a
/// browser can finish writing a file without changing the directory mtime.
#[derive(Default)]
pub struct Scanner {
    listings: HashMap<PathBuf, (Stamp, Vec<PathBuf>)>,
    rejected: HashMap<PathBuf, (Stamp, String)>,
}

impl Scanner {
    pub fn scan(&mut self, paths: &Paths, dirs: &[PathBuf], wanted: &[Missing]) -> Result<Vec<String>> {
        let mut found = Vec::new();
        let mut sizes = HashSet::new();
        let mut hashes = HashMap::new();
        for w in wanted {
            hash::prefix(&w.sha1)?;
            if have(paths, &w.sha1, w.size) {
                found.push(w.sha1.clone());
            } else {
                hashes.insert(w.sha1.as_str(), w.size);
                sizes.insert(w.size);
            }
        }
        for dir in dirs {
            if hashes.is_empty() {
                break;
            }
            let Ok(meta) = dir.metadata() else { continue };
            let stamp = Stamp::new(&meta);
            let fresh;
            let files = if let Some((_, names)) = self.listings.get(dir).filter(|(s, _)| Some(*s) == stamp) {
                names
            } else {
                let Ok(rd) = std::fs::read_dir(dir) else { continue };
                fresh = rd.flatten().map(|e| e.path()).collect::<Vec<_>>();
                self.rejected.clear();
                if let Some(s) = stamp.filter(|_| fresh.len() <= 32768) {
                    &self.listings.entry(dir.clone()).insert_entry((s, fresh)).into_mut().1
                } else {
                    &fresh
                }
            };
            for file in files {
                let Ok(meta) = file.symlink_metadata() else { continue };
                if !meta.is_file() || !sizes.contains(&meta.len()) {
                    continue;
                }
                let stamp = Stamp::new(&meta).filter(|_| cfg!(unix));
                if self.rejected.get(file).is_some_and(|(s, h)| Some(*s) == stamp && hashes.get(h.as_str()) != Some(&meta.len())) {
                    continue;
                }
                let Some((sha, accepted)) = take(paths, file, meta.len(), &hashes)? else { continue };
                if accepted {
                    hashes.remove(sha.as_str());
                    found.push(sha);
                    if hashes.is_empty() {
                        break;
                    }
                } else if let Some(s) = stamp.filter(|_| self.rejected.len() < 4096) {
                    self.rejected.insert(file.clone(), (s, sha));
                }
            }
        }
        Ok(found)
    }
}

/// Checks one file the player picked by hand.
pub fn import(paths: &Paths, file: &Path, wanted: &[Missing]) -> Result<Option<String>> {
    let meta = file.metadata()?;
    let hashes = wanted.iter().filter(|w| w.size == meta.len()).map(|w| (w.sha1.as_str(), w.size)).collect::<HashMap<_, _>>();
    if hashes.is_empty() || !meta.is_file() {
        return Ok(None);
    }
    Ok(take(paths, file, meta.len(), &hashes)?.and_then(|(sha, ok)| ok.then_some(sha)))
}

fn take(paths: &Paths, file: &Path, size: u64, hashes: &HashMap<&str, u64>) -> Result<Option<(String, bool)>> {
    let input = match std::fs::File::open(file) {
        Ok(f) => f,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(e.into()),
    };
    let root = paths.cache_objects();
    std::fs::create_dir_all(&root)?;
    let tmp = tempfile::NamedTempFile::new_in(root)?;
    let mut out = BufWriter::with_capacity(64 << 10, tmp.as_file());
    let sha = hash::transfer(input, &mut out, Some(size))?;
    let accepted = hashes.get(sha.as_str()) == Some(&size);
    if accepted {
        out.flush()?;
        drop(out);
        let dest = paths.object(&sha)?;
        fs_util::parent(&dest)?;
        tmp.persist(dest)?;
    }
    Ok(Some((sha, accepted)))
}
