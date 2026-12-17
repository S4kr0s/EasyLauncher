//! Game-agnostic file sync preserving player changes per policy.
use crate::download::{resolve, run_jobs, Http, Job};
use crate::manifest::{ExtraFiles, FileEntry, Pack, Policy};
use crate::paths::{checked_join, reject_link, rel_path, safe_join, Paths};
use crate::progress::{log, stage, Reporter};
use crate::{fs_util, hash};
use anyhow::{bail, ensure, Context, Result};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::io::{ErrorKind, Write};
use std::path::{Path, PathBuf};

pub const STATE_DIR: &str = ".easylauncher";

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct State {
    pub pack_id: String, pub version: Option<String>, pub files: BTreeMap<String, Installed>,
    pub disabled_optional: BTreeSet<String>, pub disabled_extras: BTreeSet<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Installed { pub sha1: Option<String>, pub policy: Policy }

pub fn state_path(inst: &Path) -> PathBuf { inst.join(STATE_DIR).join("state.json") }
static STATES: fs_util::Cache<State> = fs_util::Cache::new();
fn check_state(inst: &Path) -> Result<()> { reject_link(inst)?; reject_link(&inst.join(STATE_DIR)) }
pub fn load_state(inst: &Path) -> Result<State> { check_state(inst)?; STATES.read(&state_path(inst), State::default) }
pub fn save_state(inst: &Path, s: &State) -> Result<()> { check_state(inst)?; STATES.save(&state_path(inst), s) }

#[derive(Clone, Debug, Serialize, PartialEq)]
#[serde(tag = "op", rename_all = "camelCase")]
pub enum Op {
    Install { path: String }, Update { path: String, backup: bool }, KeepPlayer { path: String },
    Remove { path: String, backup: bool }, Forget { path: String }, MergeKeys { path: String },
    DisableExtra { path: String }, RemoveExtra { path: String }, RestoreExtra { path: String },
}
impl Op {
    pub fn path(&self) -> &str {
        match self {
            Op::Install { path } | Op::Update { path, .. } | Op::KeepPlayer { path } | Op::Remove { path, .. }
            | Op::Forget { path } | Op::MergeKeys { path } | Op::DisableExtra { path } | Op::RemoveExtra { path } | Op::RestoreExtra { path } => path,
        }
    }
    pub fn changes_disk(&self) -> bool { !matches!(self, Op::KeepPlayer { .. } | Op::Forget { .. }) }
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Plan { pub ops: Vec<Op>, pub download_bytes: u64, pub from_version: Option<String>, pub to_version: String }
impl Plan {
    pub fn is_noop(&self) -> bool { self.ops.iter().all(|o| !o.changes_disk()) && self.from_version.as_deref() == Some(self.to_version.as_str()) }
}

fn active<'a>(pack: &'a Pack, disabled: &'a BTreeSet<String>) -> impl Iterator<Item = &'a FileEntry> {
    pack.files.iter().filter(|f| !(f.optional && disabled.contains(&f.path)))
}
fn eq_sha(a: Option<&str>, b: Option<&str>) -> bool { a.zip(b).is_some_and(|(a, b)| a.eq_ignore_ascii_case(b)) }
fn disabled_path(target: &Path) -> PathBuf { let mut os = target.as_os_str().to_os_string(); os.push(".disabled"); PathBuf::from(os) }
fn merge_keys(target: &Path, e: &FileEntry) -> Result<(String, String)> {
    let old = fs_util::optional_text(target)?;
    let new = crate::keys::merge(&old, e.separator.as_deref().unwrap_or(":"), &e.defaults, &e.force);
    Ok((old, new))
}

pub fn plan(paths: &Paths, pack: &Pack, inst: &Path, state: &State) -> Result<Plan> {
    pack.validate()?;
    reject_link(inst)?;
    let (mut ops, mut download_bytes) = (Vec::new(), 0u64);
    let (mut active_paths, mut parents) = (HashSet::with_capacity(pack.files.len()), HashSet::new());

    for e in active(pack, &state.disabled_optional) {
        active_paths.insert(e.path.as_str());
        let target = safe_join(inst, &e.path)?;
        for dir in target.ancestors().skip(1).take_while(|d| *d != inst) {
            if !parents.insert(dir.to_owned()) { break; }
            reject_link(dir)?;
        }
        if e.policy == Policy::Keys {
            reject_link(&target)?;
            let (old, new) = merge_keys(&target, e)?;
            if new != old || !state.files.contains_key(&e.path) { ops.push(Op::MergeKeys { path: e.path.clone() }); }
            continue;
        }
        let want = e.sha1.as_deref().context("missing file hash")?;
        let prev = state.files.get(&e.path).and_then(|i| i.sha1.as_deref());
        let local = match target.symlink_metadata() {
            Err(e) if e.kind() == ErrorKind::NotFound => None,
            Err(e) => return Err(e.into()),
            Ok(m) if !m.is_file() => bail!("{} is not a file", target.display()),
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
                    Policy::Keys => bail!("invalid key operation"),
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
        if active_paths.contains(path.as_str()) { continue; }
        let target = checked_join(inst, path)?;
        let local = if matches!(prev.policy, Policy::Managed | Policy::Config) { hash::sha1_file(&target)? } else { None };
        let untouched = eq_sha(local.as_deref(), prev.sha1.as_deref());
        ops.push(match (local.is_some(), prev.policy) {
            (true, Policy::Managed) => Op::Remove { path: path.clone(), backup: !untouched },
            (true, Policy::Config) if untouched => Op::Remove { path: path.clone(), backup: false },
            _ => Op::Forget { path: path.clone() },
        });
    }

    let known = |p: &str| active_paths.contains(p) || state.files.contains_key(p);
    for dir in &pack.sync.managed_dirs {
        if pack.sync.extra_files == ExtraFiles::Keep && state.disabled_extras.is_empty() { break; }
        let root = checked_join(inst, dir)?;
        if !root.is_dir() { continue; }
        for ent in walkdir::WalkDir::new(&root) {
            let ent = ent?;
            if !ent.file_type().is_file() { continue; }
            let rel = rel_path(inst, ent.path())?;
            if known(&rel) { continue; }
            if let Some(base) = rel.strip_suffix(".disabled") {
                if state.disabled_extras.contains(base) && pack.sync.extra_files == ExtraFiles::Keep && !known(base) && !checked_join(inst, base)?.exists() {
                    ops.push(Op::RestoreExtra { path: base.into() });
                }
            } else if pack.sync.extra_files == ExtraFiles::Disable { ops.push(Op::DisableExtra { path: rel }); }
            else if pack.sync.extra_files == ExtraFiles::Delete { ops.push(Op::RemoveExtra { path: rel }); }
        }
    }
    Ok(Plan { ops, download_bytes, from_version: state.version.clone(), to_version: pack.version.clone() })
}

type Entries = HashMap<String, usize>;
fn entry<'a>(pack: &'a Pack, entries: &Entries, path: &str) -> Result<&'a FileEntry> {
    entries.get(path).and_then(|i| pack.files.get(*i)).with_context(|| format!("unknown plan entry {path}"))
}

pub async fn apply(http: &Http, paths: &Paths, pack: &Pack, manifest_url: &str, inst: &Path, plan: &Plan, r: &Reporter) -> Result<State> {
    pack.validate()?;
    let by_path: Entries = pack.files.iter().enumerate().map(|(i, f)| (f.path.clone(), i)).collect();
    let (mut seen, mut jobs) = (HashSet::new(), Vec::new());
    for op in &plan.ops {
        if matches!(op, Op::MergeKeys { .. }) { ensure!(entry(pack, &by_path, op.path())?.policy == Policy::Keys, "invalid keys operation"); }
        if let Op::Install { path } | Op::Update { path, .. } = op {
            let e = entry(pack, &by_path, path)?;
            let sha = e.sha1.as_deref().context("missing file hash")?.to_ascii_lowercase();
            if seen.insert(sha.clone()) {
                let urls = e.urls.iter().map(|u| resolve(manifest_url, u)).collect::<Result<_>>()?;
                jobs.push(Job { urls, dest: paths.object(&sha)?, sha1: Some(sha), size: e.size });
            }
        }
    }
    if !jobs.is_empty() {
        stage(r, format!("Downloading {} files", jobs.len()));
        run_jobs(http, jobs, r).await?;
    }
    stage(r, "Updating files");
    let (paths, pack, inst, plan, r) = (paths.clone(), pack.clone(), inst.to_path_buf(), plan.clone(), r.clone());
    tokio::task::spawn_blocking(move || apply_ops(&paths, &pack, &inst, &plan, &r, by_path)).await?
}

fn apply_ops(paths: &Paths, pack: &Pack, inst: &Path, plan: &Plan, r: &Reporter, by_path: Entries) -> Result<State> {
    let mut state = load_state(inst)?;
    let backup_root = inst.join(STATE_DIR).join("backup").join(chrono::Local::now().format("%Y-%m-%d_%H-%M-%S-%f").to_string());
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
        if matches!(op, Op::Update { backup: false, .. } | Op::Remove { backup: false, .. }) {
            ensure!(eq_sha(hash::sha1_file(&target)?.as_deref(), state.files.get(op.path()).and_then(|f| f.sha1.as_deref())), "{} changed during update, retry", op.path());
        } else if matches!(op, Op::Install { .. } | Op::RestoreExtra { .. }) {
            ensure!(!target.try_exists()?, "{} appeared during update, retry", op.path());
        }
        match op {
            Op::Install { path } | Op::Update { path, .. } => {
                if matches!(op, Op::Update { backup: true, .. }) { backup(path)?; log(r, format!("Backed up your changes to {path}")); }
                let e = entry(pack, &by_path, path)?;
                let sha = e.sha1.as_deref().context("missing file hash")?.to_ascii_lowercase();
                fs_util::copy(&paths.object(&sha)?, &target)?;
                state.files.insert(path.clone(), Installed { sha1: Some(sha), policy: e.policy });
                state.disabled_extras.remove(path);
            }
            Op::KeepPlayer { path } => log(r, format!("Kept your version of {path}")),
            Op::Remove { path, backup: b } => { if *b { backup(path)?; } else { std::fs::remove_file(&target)?; } state.files.remove(path); }
            Op::Forget { path } => { state.files.remove(path); }
            Op::MergeKeys { path } => {
                let (old, new) = merge_keys(&target, entry(pack, &by_path, path)?)?;
                if new != old { fs_util::atomic(&target, |out| Ok(out.write_all(new.as_bytes())?))?; }
                state.files.insert(path.clone(), Installed { sha1: None, policy: Policy::Keys });
            }
            Op::DisableExtra { path } => {
                let d = disabled_path(&target);
                reject_link(&d)?;
                ensure!(!d.try_exists()?, "disabled file already exists for {path}");
                std::fs::rename(&target, d)?;
                state.disabled_extras.insert(path.clone());
                log(r, format!("Disabled {path} (not part of the pack)"));
            }
            Op::RemoveExtra { path } => { backup(path)?; log(r, format!("Moved {path} to backup (not part of the pack)")); }
            Op::RestoreExtra { path } => { let d = disabled_path(&target); reject_link(&d)?; std::fs::rename(d, &target)?; state.disabled_extras.remove(path); }
        }
    }

    let touched: HashSet<_> = plan.ops.iter().map(Op::path).collect();
    for e in active(pack, &state.disabled_optional).filter(|e| e.policy != Policy::Keys && !touched.contains(e.path.as_str())) {
        state.files.insert(e.path.clone(), Installed { sha1: e.sha1.as_ref().map(|s| s.to_ascii_lowercase()), policy: e.policy });
    }
    state.pack_id = pack.id.clone();
    state.version = Some(pack.version.clone());
    save_state(inst, &state)?;
    Ok(state)
}

pub async fn sync(http: &Http, paths: &Paths, pack: &Pack, manifest_url: &str, inst: &Path, r: &Reporter) -> Result<(Plan, State)> {
    stage(r, "Checking files");
    let (p2, pk, i2) = (paths.clone(), pack.clone(), inst.to_path_buf());
    let (plan, need, st) = tokio::task::spawn_blocking(move || {
        let st = load_state(&i2)?;
        let plan = plan(&p2, &pk, &i2, &st)?;
        let need = crate::manual::missing(&p2, &pk, &plan);
        Ok::<_, anyhow::Error>((plan, need, st))
    }).await??;
    if !need.is_empty() { return Err(crate::manual::NeedsDownloads(need).into()); }
    let matches_state = |e: &FileEntry| st.files.get(&e.path).is_some_and(|f| f.policy == e.policy && (f.sha1.is_none() && e.sha1.is_none() || eq_sha(f.sha1.as_deref(), e.sha1.as_deref())));
    if plan.ops.is_empty() && plan.is_noop() && st.pack_id == pack.id && active(pack, &st.disabled_optional).all(matches_state) {
        return Ok((plan, st));
    }
    drop(st);
    Ok((plan.clone(), apply(http, paths, pack, manifest_url, inst, &plan, r).await?))
}
