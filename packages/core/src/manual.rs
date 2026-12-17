//! Browser-only files matched in Downloads by size + sha1.
use crate::fs_util::{self, Stamp};
use crate::hash;
use crate::manifest::Pack;
use crate::paths::Paths;
use crate::sync::{Op, Plan};
use anyhow::Result;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::io::{BufWriter, Write};
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Missing { pub path: String, pub name: String, pub page: String, pub filename: Option<String>, pub sha1: String, pub size: u64 }

#[derive(Debug)]
pub struct NeedsDownloads(pub Vec<Missing>);
impl std::fmt::Display for NeedsDownloads {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result { write!(f, "{} file(s) have to be fetched in your browser first", self.0.len()) }
}
impl std::error::Error for NeedsDownloads {}

fn have(paths: &Paths, sha1: &str, size: u64) -> bool {
    let low = sha1.to_ascii_lowercase();
    let (Ok(path), Ok(meta)) = (paths.object(&low), paths.object(&low).and_then(|p| Ok(p.metadata()?))) else { return false };
    meta.is_file() && meta.len() == size && hash::verified_hash(&path, &meta).ok().flatten().as_deref() == Some(low.as_str())
}

pub fn missing(paths: &Paths, pack: &Pack, plan: &Plan) -> Vec<Missing> {
    let by_path: HashMap<_, _> = pack.files.iter().filter(|e| e.manual.is_some() && e.urls.is_empty()).map(|e| (&e.path, e)).collect();
    if by_path.is_empty() { return vec![]; }
    let (mut seen, mut out) = (HashSet::new(), Vec::new());
    for op in &plan.ops {
        let (Op::Install { path } | Op::Update { path, .. }) = op else { continue };
        let Some(e) = by_path.get(path) else { continue };
        let (Some(m), Some(sha), Some(size)) = (&e.manual, &e.sha1, e.size) else { continue };
        let sha = sha.to_ascii_lowercase();
        if seen.insert(sha.clone()) && !have(paths, &sha, size) {
            out.push(Missing {
                path: e.path.clone(), name: e.name.clone().unwrap_or_else(|| e.path.rsplit('/').next().unwrap_or(&e.path).into()),
                page: m.page.clone(), filename: m.filename.clone(), sha1: sha, size,
            });
        }
    }
    out
}

pub fn download_dirs() -> Vec<PathBuf> {
    std::env::var_os("EASYLAUNCHER_DOWNLOADS").map(|d| vec![PathBuf::from(d)]).unwrap_or_else(|| dirs::download_dir().into_iter().collect())
}

pub fn scan(paths: &Paths, dirs: &[PathBuf], wanted: &[Missing]) -> Result<Vec<String>> { Scanner::default().scan(paths, dirs, wanted) }

#[derive(Default)]
pub struct Scanner { rejected: HashMap<PathBuf, (Stamp, String)> }

impl Scanner {
    pub fn scan(&mut self, paths: &Paths, dirs: &[PathBuf], wanted: &[Missing]) -> Result<Vec<String>> {
        let (mut found, mut sizes, mut hashes) = (Vec::new(), HashSet::new(), HashMap::new());
        for w in wanted {
            hash::prefix(&w.sha1)?;
            let low = w.sha1.to_ascii_lowercase();
            if have(paths, &low, w.size) { found.push(w.sha1.clone()); }
            else { hashes.insert(low, (w.size, w.sha1.clone())); sizes.insert(w.size); }
        }
        for dir in dirs {
            if hashes.is_empty() { break; }
            let Ok(rd) = std::fs::read_dir(dir) else { continue };
            for file in rd.flatten().map(|e| e.path()) {
                let Ok(meta) = file.symlink_metadata() else { continue };
                if !meta.is_file() || !sizes.contains(&meta.len()) { continue; }
                let stamp = Stamp::new(&meta).filter(|s| cfg!(unix) && s.stable());
                if stamp.is_some() && self.rejected.get(&file).is_some_and(|(s, h)| Some(*s) == stamp && hashes.get(h).is_none_or(|(sz, _)| *sz != meta.len())) { continue; }
                let Ok(Some((sha, matched))) = take(paths, &file, meta.len(), &hashes) else { continue };
                if let Some(orig) = matched {
                    hashes.remove(&sha);
                    found.push(orig);
                    if hashes.is_empty() { break; }
                } else if let Some(s) = stamp.filter(|_| self.rejected.len() < 4096) {
                    self.rejected.insert(file, (s, sha));
                }
            }
        }
        Ok(found)
    }
}

pub fn import(paths: &Paths, file: &Path, wanted: &[Missing]) -> Result<Option<String>> {
    let meta = file.metadata()?;
    let hashes: HashMap<_, _> = wanted.iter().filter(|w| w.size == meta.len()).map(|w| (w.sha1.to_ascii_lowercase(), (w.size, w.sha1.clone()))).collect();
    if hashes.is_empty() || !meta.is_file() { return Ok(None); }
    Ok(take(paths, file, meta.len(), &hashes)?.and_then(|(_, matched)| matched))
}

fn take(paths: &Paths, file: &Path, size: u64, hashes: &HashMap<String, (u64, String)>) -> Result<Option<(String, Option<String>)>> {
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
    let matched = hashes.get(&sha).filter(|(sz, _)| *sz == size).map(|(_, orig)| orig.clone());
    if matched.is_some() {
        out.flush()?;
        drop(out);
        let dest = paths.object(&sha)?;
        fs_util::parent(&dest)?;
        tmp.persist(dest)?;
    }
    Ok(Some((sha, matched)))
}
