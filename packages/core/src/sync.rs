//! Game-agnostic file sync: brings an instance folder in line with a pack
//! manifest without destroying the player's own changes.
//!
//! `plan` is a pure read of manifest + state + disk; `apply` downloads into
//! the shared object cache and then performs file operations. The policy table
//! lives in docs/DESIGN.md.

use crate::download::{resolve, run_jobs, Http, Job};
use crate::manifest::{ExtraFiles, FileEntry, Pack, Policy};
use crate::paths::{checked_join, reject_link, rel_path, safe_join, Paths};
use crate::progress::{log, stage, Reporter};
use crate::{fs_util, hash};
use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::io::{ErrorKind, Write};
use std::path::{Path, PathBuf};

pub const STATE_DIR: &str = ".easylauncher";

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct State {
    #[serde(default)]
    pub pack_id: String,
    #[serde(default)]
    pub version: Option<String>,
    /// What the launcher last installed, by path.
    #[serde(default)]
    pub files: BTreeMap<String, Installed>,
    /// Optional files the player switched off.
    #[serde(default)]
    pub disabled_optional: BTreeSet<String>,
    /// Player files the launcher renamed to `*.disabled`.
    #[serde(default)]
    pub disabled_extras: BTreeSet<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Installed {
    pub sha1: Option<String>,
    pub policy: Policy,
}

pub fn state_path(inst: &Path) -> PathBuf {
    inst.join(STATE_DIR).join("state.json")
}

static STATES: fs_util::Cache<State> = fs_util::Cache::new();

pub fn load_state(inst: &Path) -> Result<State> {
    reject_link(inst)?;
    reject_link(&inst.join(STATE_DIR))?;
    STATES.read(&state_path(inst), State::default)
}

pub fn save_state(inst: &Path, s: &State) -> Result<()> {
    reject_link(inst)?;
    reject_link(&inst.join(STATE_DIR))?;
    STATES.save(&state_path(inst), s)
}

#[derive(Clone, Debug, Serialize, PartialEq)]
#[serde(tag = "op", rename_all = "camelCase")]
pub enum Op {
    /// File is missing: write it.
    Install { path: String },
    /// File differs and may be replaced. `backup` when the player changed it.
    Update { path: String, backup: bool },
    /// File differs, but it is the player's now (edited config, seed file).
    KeepPlayer { path: String },
    /// No longer in the pack: delete. `backup` when the player changed it.
    Remove { path: String, backup: bool },
    /// No longer in the pack, but left in place (player-edited or seed).
    Forget { path: String },
    /// Merge keys into a `keys` file.
    MergeKeys { path: String },
    /// Player file in a managed folder: rename to `*.disabled`.
    DisableExtra { path: String },
    /// Player file in a managed folder: move to backup.
    RemoveExtra { path: String },
    /// Previously disabled player file: rename back.
    RestoreExtra { path: String },
}

impl Op {
    pub fn path(&self) -> &str {
        match self {
            Op::Install { path }
            | Op::Update { path, .. }
            | Op::KeepPlayer { path }
            | Op::Remove { path, .. }
            | Op::Forget { path }
            | Op::MergeKeys { path }
            | Op::DisableExtra { path }
            | Op::RemoveExtra { path }
            | Op::RestoreExtra { path } => path,
        }
    }
    /// Whether this op changes anything on disk.
    pub fn changes_disk(&self) -> bool {
        !matches!(self, Op::KeepPlayer { .. } | Op::Forget { .. })
    }
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Plan {
    pub ops: Vec<Op>,
    /// Bytes to download (not yet in the cache).
    pub download_bytes: u64,
    pub from_version: Option<String>,
    pub to_version: String,
}

impl Plan {
    pub fn is_noop(&self) -> bool {
        self.ops.iter().all(|o| !o.changes_disk()) && self.from_version.as_deref() == Some(self.to_version.as_str())
    }
}

fn active_entries<'a>(pack: &'a Pack, disabled: &'a BTreeSet<String>) -> impl Iterator<Item = &'a FileEntry> {
    pack.files.iter().filter(|f| !(f.optional && disabled.contains(&f.path)))
}

/// Computes what a sync would do. Reads (hashes) local files; writes nothing.
pub fn plan(paths: &Paths, pack: &Pack, inst: &Path, state: &State) -> Result<Plan> {
    pack.validate()?;
    let mut ops = Vec::new();
    let mut download_bytes = 0u64;
    reject_link(inst)?;
    let mut active_paths = HashSet::with_capacity(pack.files.len());
    let mut parents = HashSet::new();
    for e in active_entries(pack, &state.disabled_optional) {
        active_paths.insert(e.path.as_str());
        let target = safe_join(inst, &e.path)?;
        for dir in target.ancestors().skip(1).take_while(|d| *d != inst) {
            if parents.contains(dir) {
                break;
            }
            reject_link(dir)?;
            parents.insert(dir.to_owned());
        }
        if e.policy == Policy::Keys {
            reject_link(&target)?;
            let old = fs_util::optional_text(&target)?;
            let new = crate::keys::merge(&old, e.separator.as_deref().unwrap_or(":"), &e.defaults, &e.force);
            if new != old || !state.files.contains_key(&e.path) {
                ops.push(Op::MergeKeys { path: e.path.clone() });
            }
            continue;
        }
        let want = e.sha1.as_deref().context("missing file hash")?;
        let prev = state.files.get(&e.path).and_then(|i| i.sha1.as_deref());
        let local = match target.symlink_metadata() {
            Err(e) if e.kind() == ErrorKind::NotFound => None,
            Err(e) => return Err(e.into()),
            Ok(m) if !m.is_file() => anyhow::bail!("{} is not a file", target.display()),
            // A size mismatch proves a difference from the new version only.
            // Still hash when the old version could match (config/backup policy).
            Ok(m) if e.size.is_some_and(|n| n != m.len()) && prev.is_none_or(|p| p.eq_ignore_ascii_case(want)) => Some(String::new()),
            Ok(_) if prev.is_some_and(|p| !p.eq_ignore_ascii_case(want)) => hash::sha1_file(&target)?,
            Ok(m) => hash::verified_hash(&target, &m)?,
        };
        let op = match &local {
            Some(l) if l.eq_ignore_ascii_case(want) => None,
            None => Some(Op::Install { path: e.path.clone() }),
            Some(l) => {
                let untouched = prev.is_some_and(|p| p.eq_ignore_ascii_case(l));
                Some(match e.policy {
                    Policy::Managed => Op::Update { path: e.path.clone(), backup: !untouched },
                    Policy::Config if untouched => Op::Update { path: e.path.clone(), backup: false },
                    Policy::Config | Policy::Seed => Op::KeepPlayer { path: e.path.clone() },
                    Policy::Keys => anyhow::bail!("invalid key operation"),
                })
            }
        };
        if let Some(op) = op {
            if matches!(op, Op::Install { .. } | Op::Update { .. }) && !paths.object(want)?.try_exists()? {
                download_bytes = download_bytes.checked_add(e.size.unwrap_or(0)).context("download size overflow")?;
            }
            ops.push(op);
        }
    }

    for (path, prev) in &state.files {
        if active_paths.contains(path.as_str()) {
            continue;
        }
        let target = checked_join(inst, path)?;
        let local = match prev.policy {
            Policy::Managed | Policy::Config => hash::sha1_file(&target)?,
            _ => None,
        };
        let untouched = match (&local, &prev.sha1) {
            (Some(l), Some(p)) => l.eq_ignore_ascii_case(p),
            _ => false,
        };
        ops.push(match (local.is_some(), prev.policy) {
            (false, _) => Op::Forget { path: path.clone() },
            (true, Policy::Managed) => Op::Remove { path: path.clone(), backup: !untouched },
            (true, Policy::Config) if untouched => Op::Remove { path: path.clone(), backup: false },
            _ => Op::Forget { path: path.clone() },
        });
    }

    let known = |p: &str| active_paths.contains(p) || state.files.contains_key(p);
    for dir in &pack.sync.managed_dirs {
        if pack.sync.extra_files == ExtraFiles::Keep && state.disabled_extras.is_empty() {
            break;
        }
        let root = checked_join(inst, dir)?;
        if !root.is_dir() {
            continue;
        }
        for ent in walkdir::WalkDir::new(&root) {
            let ent = ent?;
            if !ent.file_type().is_file() {
                continue;
            }
            let rel = rel_path(inst, ent.path())?;
            if known(&rel) {
                continue;
            }
            if let Some(base) = rel.strip_suffix(".disabled") {
                if state.disabled_extras.contains(base) && pack.sync.extra_files == ExtraFiles::Keep && !known(base) && !checked_join(inst, base)?.exists()
                {
                    ops.push(Op::RestoreExtra { path: base.to_string() });
                }
                continue;
            }
            match pack.sync.extra_files {
                ExtraFiles::Keep => {}
                ExtraFiles::Disable => ops.push(Op::DisableExtra { path: rel }),
                ExtraFiles::Delete => ops.push(Op::RemoveExtra { path: rel }),
            }
        }
    }

    Ok(Plan { ops, download_bytes, from_version: state.version.clone(), to_version: pack.version.clone() })
}

type Entries = HashMap<String, usize>;

fn entry<'a>(pack: &'a Pack, entries: &Entries, path: &str) -> Result<&'a FileEntry> {
    entries.get(path).and_then(|i| pack.files.get(*i)).with_context(|| format!("unknown plan entry {path}"))
}

/// Executes a plan: downloads missing objects, applies file operations, and
/// records the new state.
pub async fn apply(http: &Http, paths: &Paths, pack: &Pack, manifest_url: &str, inst: &Path, plan: &Plan, r: &Reporter) -> Result<State> {
    pack.validate()?;
    let by_path: Entries = pack.files.iter().enumerate().map(|(i, f)| (f.path.clone(), i)).collect();
    let mut seen = HashSet::new();
    let mut jobs = Vec::new();
    for op in &plan.ops {
        if matches!(op, Op::MergeKeys { .. }) {
            anyhow::ensure!(entry(pack, &by_path, op.path())?.policy == Policy::Keys, "invalid keys operation");
        }
        if let Op::Install { path } | Op::Update { path, .. } = op {
            let e = entry(pack, &by_path, path)?;
            let sha = e.sha1.as_deref().context("missing file hash")?.to_ascii_lowercase();
            if !seen.insert(sha.clone()) {
                continue;
            }
            let urls = e.urls.iter().map(|u| resolve(manifest_url, u)).collect::<Result<Vec<_>>>()?;
            jobs.push(Job { urls, dest: paths.object(&sha)?, sha1: Some(sha), size: e.size });
        }
    }
    if !jobs.is_empty() {
        stage(r, format!("Downloading {} files", jobs.len()));
        run_jobs(http, jobs, r).await?;
    }

    stage(r, "Updating files");
    let paths = paths.clone();
    let pack = pack.clone();
    let inst = inst.to_path_buf();
    let plan = plan.clone();
    let r2 = r.clone();
    tokio::task::spawn_blocking(move || apply_ops(&paths, &pack, &inst, &plan, &r2, by_path)).await?
}

fn apply_ops(paths: &Paths, pack: &Pack, inst: &Path, plan: &Plan, r: &Reporter, by_path: Entries) -> Result<State> {
    let mut state = load_state(inst)?;
    let stamp = chrono::Local::now().format("%Y-%m-%d_%H-%M-%S-%f").to_string();
    let backup_root = inst.join(STATE_DIR).join("backup").join(stamp);
    let backup = |rel: &str| -> Result<()> {
        let src = checked_join(inst, rel)?;
        reject_link(&inst.join(STATE_DIR).join("backup"))?;
        let dst = checked_join(&backup_root, rel)?;
        fs_util::parent(&dst)?;
        std::fs::rename(&src, &dst).or_else(|_| std::fs::copy(&src, &dst).and_then(|_| std::fs::remove_file(&src)))?;
        Ok(())
    };

    for op in &plan.ops {
        let target = checked_join(inst, op.path())?;
        // Downloads can take minutes. Never overwrite an edit made after planning.
        if matches!(op, Op::Update { backup: false, .. } | Op::Remove { backup: false, .. }) {
            let hash = hash::sha1_file(&target)?;
            let previous = state.files.get(op.path()).and_then(|f| f.sha1.as_deref());
            anyhow::ensure!(hash.as_deref().zip(previous).is_some_and(|(a, b)| a.eq_ignore_ascii_case(b)), "{} changed during update, retry", op.path());
        } else if matches!(op, Op::Install { .. } | Op::RestoreExtra { .. }) {
            anyhow::ensure!(!target.try_exists()?, "{} appeared during update, retry", op.path());
        }
        match op {
            Op::Install { path } | Op::Update { path, .. } => {
                if let Op::Update { backup: true, .. } = op {
                    backup(path)?;
                    log(r, format!("Backed up your changes to {path}"));
                }
                let e = entry(pack, &by_path, path)?;
                let sha = e.sha1.as_deref().context("missing file hash")?.to_ascii_lowercase();
                fs_util::copy(&paths.object(&sha)?, &target)?;
                state.files.insert(path.clone(), Installed { sha1: Some(sha), policy: e.policy });
                state.disabled_extras.remove(path);
            }
            Op::KeepPlayer { path } => log(r, format!("Kept your version of {path}")),
            Op::Remove { path, backup: b } => {
                if *b {
                    backup(path)?;
                } else {
                    std::fs::remove_file(&target)?;
                }
                state.files.remove(path);
            }
            Op::Forget { path } => {
                state.files.remove(path);
            }
            Op::MergeKeys { path } => {
                let e = entry(pack, &by_path, path)?;
                let old = fs_util::optional_text(&target)?;
                let new = crate::keys::merge(&old, e.separator.as_deref().unwrap_or(":"), &e.defaults, &e.force);
                if new != old {
                    fs_util::atomic(&target, |out| Ok(out.write_all(new.as_bytes())?))?;
                }
                state.files.insert(path.clone(), Installed { sha1: None, policy: Policy::Keys });
            }
            Op::DisableExtra { path } => {
                let mut d = target.clone().into_os_string();
                d.push(".disabled");
                anyhow::ensure!(!Path::new(&d).try_exists()?, "disabled file already exists for {path}");
                std::fs::rename(&target, PathBuf::from(d))?;
                state.disabled_extras.insert(path.clone());
                log(r, format!("Disabled {path} (not part of the pack)"));
            }
            Op::RemoveExtra { path } => {
                backup(path)?;
                log(r, format!("Moved {path} to backup (not part of the pack)"));
            }
            Op::RestoreExtra { path } => {
                let mut d = target.clone().into_os_string();
                d.push(".disabled");
                std::fs::rename(PathBuf::from(d), &target)?;
                state.disabled_extras.remove(path);
            }
        }
    }

    // Files that were already correct still need a state record.
    let touched: HashSet<_> = plan.ops.iter().map(Op::path).collect();
    for e in active_entries(pack, &state.disabled_optional) {
        if e.policy != Policy::Keys && !touched.contains(e.path.as_str()) {
            state.files.insert(e.path.clone(), Installed { sha1: e.sha1.as_ref().map(|s| s.to_lowercase()), policy: e.policy });
        }
    }
    state.pack_id = pack.id.clone();
    state.version = Some(pack.version.clone());
    save_state(inst, &state)?;
    Ok(state)
}

/// Plan + apply in one call.
pub async fn sync(http: &Http, paths: &Paths, pack: &Pack, manifest_url: &str, inst: &Path, r: &Reporter) -> Result<(Plan, State)> {
    stage(r, "Checking files");
    let (p2, pk, i2) = (paths.clone(), pack.clone(), inst.to_path_buf());
    let (plan, need, st) = tokio::task::spawn_blocking(move || {
        let st = load_state(&i2)?;
        let plan = plan(&p2, &pk, &i2, &st)?;
        let need = crate::manual::missing(&p2, &pk, &plan);
        Ok::<_, anyhow::Error>((plan, need, st))
    })
    .await??;
    if !need.is_empty() {
        return Err(crate::manual::NeedsDownloads(need).into());
    }
    if plan.ops.is_empty()
        && plan.is_noop()
        && st.pack_id == pack.id
        && active_entries(pack, &st.disabled_optional).all(|e| st.files.get(&e.path).is_some_and(|f| f.policy == e.policy && f.sha1 == e.sha1))
    {
        return Ok((plan, st));
    }
    drop(st);
    let state = apply(http, paths, pack, manifest_url, inst, &plan, r).await?;
    Ok((plan, state))
}
