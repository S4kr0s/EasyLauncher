//! Subscribed hubs, installed projects, settings, and the high-level update/play flows.
use crate::download::{network_error, resolve, to_url, Http};
use crate::manifest::{Hub, Pack};
use crate::minecraft::{self, LaunchOptions};
use crate::paths::Paths;
use crate::progress::{log, stage, Reporter};
use crate::sync::{self, Plan, STATE_DIR};
use crate::{accounts, fs_util};
use anyhow::{bail, ensure, Context, Result};
use futures::StreamExt;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::PathBuf;

pub const DEFAULT_HUB: &str = "https://s4kr0s.github.io/EasyLauncher-manifests/hub.json";
fn default_memory() -> u32 { 4096 }
fn yes() -> bool { true }
fn default_hubs() -> Vec<String> {
    let hub = option_env!("EASYLAUNCHER_DEFAULT_HUB").unwrap_or(DEFAULT_HUB);
    if hub.is_empty() { vec![] } else { vec![hub.into()] }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Settings {
    #[serde(default)] pub hubs: Vec<String>,
    #[serde(default = "default_memory")] pub default_memory_mb: u32,
    #[serde(default)] pub ms_client_id: Option<String>,
    #[serde(default)] pub jvm_args: Vec<String>,
    #[serde(default = "yes")] pub auto_update: bool,
}
impl Default for Settings {
    fn default() -> Self { Self { hubs: default_hubs(), default_memory_mb: 4096, ms_client_id: None, jvm_args: vec![], auto_update: true } }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct InstanceSettings {
    pub memory_mb: Option<u32>, pub java_path: Option<String>, pub jvm_args: Vec<String>,
    pub width: Option<u32>, pub height: Option<u32>, #[serde(default = "yes")] pub auto_join: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Installed {
    pub id: String, pub name: String, pub manifest_url: String,
    #[serde(default)] pub version: Option<String>, #[serde(default)] pub icon: Option<String>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct LibraryFile { #[serde(default)] pub installed: BTreeMap<String, Installed> }

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Project {
    pub id: String, pub name: String, pub description: Option<String>, pub icon: Option<String>,
    pub manifest_url: String, pub hub: Option<String>, pub latest_version: Option<String>, pub installed_version: Option<String>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HubStatus { pub url: String, pub name: Option<String>, pub error: Option<String> }

#[derive(Clone)]
pub struct Launcher { pub paths: Paths, pub http: Http }

static SETTINGS: fs_util::Cache<Settings> = fs_util::Cache::new();
static INSTANCE: fs_util::Cache<InstanceSettings> = fs_util::Cache::new();
static LIBRARY_EDIT: std::sync::Mutex<()> = std::sync::Mutex::new(());
static LIBRARY: fs_util::Cache<LibraryFile> = fs_util::Cache::new();

impl Launcher {
    pub fn new(paths: Paths) -> Self { Self { paths, http: Http::new() } }
    pub fn settings(&self) -> Result<Settings> { SETTINGS.read(&self.paths.settings_file(), Settings::default) }
    pub fn save_settings(&self, s: &Settings) -> Result<()> { SETTINGS.save(&self.paths.settings_file(), s) }
    pub fn library(&self) -> Result<LibraryFile> { LIBRARY.read(&self.paths.library_file(), LibraryFile::default) }
    pub fn instance_dir(&self, id: &str) -> Result<PathBuf> {
        crate::manifest::check_id(id)?;
        let dir = self.paths.instance(id);
        crate::paths::reject_link(&dir)?;
        crate::paths::reject_link(&dir.join(STATE_DIR))?;
        Ok(dir)
    }
    pub fn instance_settings(&self, id: &str) -> Result<InstanceSettings> {
        INSTANCE.read(&self.instance_dir(id)?.join(STATE_DIR).join("settings.json"), || InstanceSettings { auto_join: true, ..Default::default() })
    }
    pub fn save_instance_settings(&self, id: &str, s: &InstanceSettings) -> Result<()> {
        INSTANCE.save(&self.instance_dir(id)?.join(STATE_DIR).join("settings.json"), s)
    }
    pub fn client_id(&self) -> Option<String> {
        self.settings().ok().and_then(|s| s.ms_client_id).filter(|s| !s.is_empty()).or(accounts::BUILTIN_CLIENT_ID.map(String::from))
    }

    async fn hub(&self, url: &str) -> Result<Hub> {
        let hub: Hub = self.http.json(url).await?;
        hub.validate()?;
        for p in &hub.projects { resolve(url, &p.manifest)?; }
        Ok(hub)
    }

    pub async fn add_hub(&self, loc: &str) -> Result<Hub> {
        let url = to_url(loc.trim())?;
        let hub = self.hub(&url).await.context("could not load that hub")?;
        let mut s = self.settings()?;
        if !s.hubs.contains(&url) { s.hubs.push(url); self.save_settings(&s)?; }
        Ok(hub)
    }

    pub fn remove_hub(&self, url: &str) -> Result<()> {
        let mut s = self.settings()?;
        s.hubs.retain(|h| h != url);
        self.save_settings(&s)
    }

    pub async fn projects(&self) -> Result<(Vec<Project>, Vec<HubStatus>)> {
        let l = self.clone();
        let (settings, lib) = tokio::task::spawn_blocking(move || Ok::<_, anyhow::Error>((l.settings(), l.library()?))).await??;
        let (mut out, mut statuses) = (BTreeMap::new(), Vec::new());
        let hubs = match settings {
            Ok(s) => s.hubs,
            Err(e) if lib.installed.is_empty() => return Err(e),
            Err(e) => { statuses.push(HubStatus { url: "settings.json".into(), name: None, error: Some(format!("{e:#}")) }); vec![] }
        };
        let mut fetched = futures::stream::iter(hubs.into_iter().map(|url| async move { (url.clone(), self.hub(&url).await) })).buffered(6);
        while let Some((url, res)) = fetched.next().await {
            match res {
                Ok(hub) => {
                    statuses.push(HubStatus { url: url.clone(), name: Some(hub.name), error: None });
                    for p in hub.projects {
                        out.insert(p.id.clone(), Project {
                            id: p.id, name: p.name, description: p.description, icon: p.icon.as_deref().and_then(|i| resolve(&url, i).ok()),
                            manifest_url: resolve(&url, &p.manifest)?, hub: Some(url.clone()), latest_version: p.version, installed_version: None,
                        });
                    }
                }
                Err(e) => statuses.push(HubStatus { url, name: None, error: Some(format!("{e:#}")) }),
            }
        }
        for (id, i) in lib.installed {
            out.entry(id.clone()).or_insert_with(|| Project {
                id, name: i.name, description: None, icon: i.icon, manifest_url: i.manifest_url, hub: None, latest_version: None, installed_version: None,
            }).installed_version = i.version;
        }
        Ok((out.into_values().collect(), statuses))
    }

    pub async fn fetch_pack(&self, url: &str) -> Result<Pack> { let p: Pack = self.http.json(url).await?; p.validate()?; Ok(p) }
    pub async fn check(&self, url: &str) -> Result<(Pack, Plan)> { self.check_with_state(url).await.map(|(p, pl, _)| (p, pl)) }

    pub async fn check_with_state(&self, url: &str) -> Result<(Pack, Plan, sync::State)> {
        let pack = self.fetch_pack(url).await?;
        let (paths, inst) = (self.paths.clone(), self.instance_dir(&pack.id)?);
        tokio::task::spawn_blocking(move || { let st = sync::load_state(&inst)?; let plan = sync::plan(&paths, &pack, &inst, &st)?; Ok((pack, plan, st)) }).await?
    }

    pub async fn update(&self, url: &str, r: &Reporter) -> Result<Pack> { self.update_project(url, None, r).await }
    pub async fn update_project(&self, url: &str, id: Option<&str>, r: &Reporter) -> Result<Pack> { self.update_and_prepare(url, id, r).await.map(|(p, _)| p) }

    async fn update_and_prepare(&self, manifest_url: &str, expected: Option<&str>, r: &Reporter) -> Result<(Pack, Option<minecraft::Prepared>)> {
        stage(r, "Checking for updates");
        let pack = self.fetch_pack(manifest_url).await?;
        let inst = self.instance_dir(&pack.id)?;
        ensure!(expected.is_none_or(|id| id == pack.id), "pack id does not match project");
        tokio::fs::create_dir_all(&inst).await?;
        let (plan, _) = sync::sync(&self.http, &self.paths, &pack, manifest_url, &inst, r).await?;
        log(r, format!("{} → {}: {} file changes", plan.from_version.as_deref().unwrap_or("new"), plan.to_version, plan.ops.iter().filter(|o| o.changes_disk()).count()));
        let prepared = match &pack.minecraft {
            Some(mc) => Some(minecraft::prepare(&self.http, &self.paths, mc, self.instance_settings(&pack.id)?.java_path.map(PathBuf::from), r).await?),
            None => None,
        };
        let (l, url) = (self.clone(), manifest_url.to_owned());
        let pack = tokio::task::spawn_blocking(move || {
            if pack.minecraft.is_some() { minecraft::servers::ensure_servers(&inst, &pack.servers)?; }
            let cache = inst.join(STATE_DIR).join("pack.json");
            if fs_util::read_json::<Pack>(&cache).ok().as_ref() != Some(&pack) { fs_util::write_json(&cache, &pack)?; }
            let _g = fs_util::lock(&LIBRARY_EDIT);
            let mut lib = l.library()?;
            lib.installed.insert(pack.id.clone(), Installed {
                id: pack.id.clone(), name: pack.name.clone(), manifest_url: url.clone(),
                version: Some(pack.version.clone()), icon: pack.icon.as_deref().and_then(|i| resolve(&url, i).ok()),
            });
            LIBRARY.save(&l.paths.library_file(), &lib)?;
            Ok::<_, anyhow::Error>(pack)
        }).await??;
        stage(r, "Up to date");
        Ok((pack, prepared))
    }

    pub async fn play(&self, url: &str, id: &str, r: &Reporter) -> Result<i32> { self.play_url(url, Some(id), r).await }

    pub async fn play_url(&self, manifest_url: &str, id: Option<&str>, r: &Reporter) -> Result<i32> {
        let (pack, prepared) = match self.update_and_prepare(manifest_url, id, r).await {
            Ok(p) => p,
            Err(e) if network_error(&e) => {
                let lib = self.library()?;
                let Some(inst) = lib.installed.values().find(|i| id.map_or(i.manifest_url == manifest_url, |id| id == i.id)) else { return Err(e) };
                log(r, format!("Could not reach the pack server ({e:#}); starting the installed version"));
                let p: Pack = fs_util::read_json(&self.instance_dir(&inst.id)?.join(STATE_DIR).join("pack.json"))?;
                p.validate()?;
                ensure!(p.id == inst.id, "cached pack id mismatch");
                (p, None)
            }
            Err(e) => return Err(e),
        };
        let Some(mc) = &pack.minecraft else { bail!("this project has nothing to launch yet") };
        let is = self.instance_settings(&pack.id)?;
        let settings = self.settings().unwrap_or_else(|e| { log(r, format!("Cannot read settings, using defaults for this launch: {e:#}")); Settings::default() });
        let prepared = match prepared {
            Some(p) => p,
            None => minecraft::prepare(&self.http, &self.paths, mc, is.java_path.map(PathBuf::from), r).await?,
        };
        let cid = settings.ms_client_id.as_deref().filter(|s| !s.is_empty()).or(accounts::BUILTIN_CLIENT_ID);
        let opts = LaunchOptions {
            game_dir: self.instance_dir(&pack.id)?,
            memory_mb: is.memory_mb.or(mc.memory_mb).unwrap_or(settings.default_memory_mb),
            jvm_args: [mc.jvm_args.as_slice(), settings.jvm_args.as_slice(), is.jvm_args.as_slice()].concat(),
            width: is.width, height: is.height,
            join: is.auto_join.then(|| pack.servers.first().map(|s| s.address.clone())).flatten(),
            account: accounts::launch_account(&self.http, &self.paths, cid).await?,
        };
        stage(r, "Running");
        minecraft::launch::run(&self.paths, &prepared, &opts, r).await
    }

    pub fn uninstall(&self, id: &str) -> Result<()> {
        let dir = self.instance_dir(id)?;
        let _g = fs_util::lock(&LIBRARY_EDIT);
        let mut lib = self.library()?;
        ensure!(lib.installed.remove(id).is_some(), "{id} is not installed");
        if dir.try_exists()? { std::fs::remove_dir_all(dir)?; }
        LIBRARY.save(&self.paths.library_file(), &lib)
    }
}

#[cfg(test)]
mod settings_tests {
    use super::Settings;

    #[test]
    fn auto_update_defaults_on_for_old_files() {
        let old = r#"{"hubs":[],"defaultMemoryMb":4096,"jvmArgs":[]}"#;
        let s: Settings = serde_json::from_str(old).unwrap();
        assert!(s.auto_update);
        assert!(Settings::default().auto_update);
    }

    #[test]
    fn auto_update_off_round_trips() {
        let s = Settings { auto_update: false, ..Settings::default() };
        let json = serde_json::to_string(&s).unwrap();
        assert!(json.contains("\"autoUpdate\":false"), "{json}");
        let back: Settings = serde_json::from_str(&json).unwrap();
        assert!(!back.auto_update);
    }
}
