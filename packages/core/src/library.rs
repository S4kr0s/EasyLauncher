//! The player's side: subscribed hubs, installed projects, settings, and the
//! high-level "update" and "play" flows the app calls.

use crate::download::{network_error, resolve, to_url, Http};
use crate::manifest::{Hub, Pack};
use crate::minecraft::{self, LaunchOptions};
use crate::paths::Paths;
use crate::progress::{log, stage, Reporter};
use crate::sync::{self, Plan, STATE_DIR};
use crate::{accounts, fs_util};
use anyhow::{bail, Context, Result};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::PathBuf;

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Settings {
    #[serde(default)]
    pub hubs: Vec<String>,
    #[serde(default = "default_memory")]
    pub default_memory_mb: u32,
    #[serde(default)]
    pub ms_client_id: Option<String>,
    #[serde(default)]
    pub jvm_args: Vec<String>,
    /// Look for a new EasyLauncher version at start. Settings files written
    /// before 1.0.0 have no such field and get `true`.
    #[serde(default = "yes")]
    pub auto_update: bool,
}

fn default_memory() -> u32 {
    4096
}

impl Default for Settings {
    fn default() -> Self {
        Self { hubs: default_hubs(), default_memory_mb: default_memory(), ms_client_id: None, jvm_args: vec![], auto_update: true }
    }
}

/// The hub a fresh install starts with, so friends see the projects without
/// pasting anything. Builds can point elsewhere with `EASYLAUNCHER_DEFAULT_HUB`
/// (empty for none). Players can remove it or add their own hubs.
pub const DEFAULT_HUB: &str = "https://s4kr0s.github.io/EasyLauncher-manifests/hub.json";

fn default_hubs() -> Vec<String> {
    let hub = option_env!("EASYLAUNCHER_DEFAULT_HUB").unwrap_or(DEFAULT_HUB);
    if hub.is_empty() {
        vec![]
    } else {
        vec![hub.to_string()]
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct InstanceSettings {
    #[serde(default)]
    pub memory_mb: Option<u32>,
    #[serde(default)]
    pub java_path: Option<String>,
    #[serde(default)]
    pub jvm_args: Vec<String>,
    #[serde(default)]
    pub width: Option<u32>,
    #[serde(default)]
    pub height: Option<u32>,
    /// Join the pack's first server on launch.
    #[serde(default = "yes")]
    pub auto_join: bool,
}

fn yes() -> bool {
    true
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Installed {
    pub id: String,
    pub name: String,
    pub manifest_url: String,
    #[serde(default)]
    pub version: Option<String>,
    #[serde(default)]
    pub icon: Option<String>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct LibraryFile {
    #[serde(default)]
    pub installed: BTreeMap<String, Installed>,
}

/// A project as the UI shows it: from a hub, installed, or both.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Project {
    pub id: String,
    pub name: String,
    pub description: Option<String>,
    pub icon: Option<String>,
    pub manifest_url: String,
    pub hub: Option<String>,
    pub latest_version: Option<String>,
    pub installed_version: Option<String>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HubStatus {
    pub url: String,
    pub name: Option<String>,
    pub error: Option<String>,
}

#[derive(Clone)]
pub struct Launcher {
    pub paths: Paths,
    pub http: Http,
}

static SETTINGS: fs_util::Cache<Settings> = fs_util::Cache::new();
static INSTANCE: fs_util::Cache<InstanceSettings> = fs_util::Cache::new();
static PACKS: fs_util::Cache<Pack> = fs_util::Cache::new();
static LIBRARY_EDIT: std::sync::Mutex<()> = std::sync::Mutex::new(());
static LIBRARY: fs_util::Cache<LibraryFile> = fs_util::Cache::new();

impl Launcher {
    pub fn new(paths: Paths) -> Self {
        Self { paths, http: Http::new() }
    }

    pub fn settings(&self) -> Result<Settings> {
        SETTINGS.read(&self.paths.settings_file(), Settings::default)
    }
    pub fn save_settings(&self, s: &Settings) -> Result<()> {
        SETTINGS.save(&self.paths.settings_file(), s)
    }
    pub fn library(&self) -> Result<LibraryFile> {
        LIBRARY.read(&self.paths.library_file(), LibraryFile::default)
    }
    fn save_library(&self, l: &LibraryFile) -> Result<()> {
        LIBRARY.save(&self.paths.library_file(), l)
    }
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
        for p in &hub.projects {
            resolve(url, &p.manifest)?;
        }
        Ok(hub)
    }

    pub async fn add_hub(&self, loc: &str) -> Result<Hub> {
        let url = to_url(loc.trim())?;
        let hub = self.hub(&url).await.context("could not load that hub")?;
        let mut s = self.settings()?;
        if !s.hubs.contains(&url) {
            s.hubs.push(url);
            self.save_settings(&s)?;
        }
        Ok(hub)
    }

    pub fn remove_hub(&self, url: &str) -> Result<()> {
        let mut s = self.settings()?;
        s.hubs.retain(|h| h != url);
        self.save_settings(&s)
    }

    /// All projects from all hubs plus installed ones. Network failures for a
    /// hub are reported, not fatal.
    pub async fn projects(&self) -> Result<(Vec<Project>, Vec<HubStatus>)> {
        let launcher = self.clone();
        let (settings, lib) = tokio::task::spawn_blocking(move || Ok::<_, anyhow::Error>((launcher.settings(), launcher.library()?))).await??;
        let mut out: BTreeMap<String, Project> = BTreeMap::new();
        let mut statuses = Vec::new();
        let hubs = match settings {
            Ok(s) => s.hubs,
            Err(e) if lib.installed.is_empty() => return Err(e),
            Err(e) => {
                statuses.push(HubStatus { url: "settings.json".into(), name: None, error: Some(format!("{e:#}")) });
                vec![]
            }
        };
        use futures::StreamExt;
        let mut fetched = futures::stream::iter(hubs.into_iter().map(|url| async move {
            let result = self.hub(&url).await;
            (url, result)
        }))
        .buffered(6);
        while let Some((url, res)) = fetched.next().await {
            match res {
                Ok(hub) => {
                    statuses.push(HubStatus { url: url.clone(), name: Some(hub.name.clone()), error: None });
                    for p in hub.projects {
                        let manifest_url = resolve(&url, &p.manifest)?;
                        let icon = p.icon.as_deref().and_then(|i| resolve(&url, i).ok());
                        out.insert(
                            p.id.clone(),
                            Project {
                                id: p.id,
                                name: p.name,
                                description: p.description,
                                icon,
                                manifest_url,
                                hub: Some(url.clone()),
                                latest_version: p.version,
                                installed_version: None,
                            },
                        );
                    }
                }
                Err(e) => statuses.push(HubStatus { url, name: None, error: Some(format!("{e:#}")) }),
            }
        }
        for (id, i) in lib.installed {
            let e = out.entry(id.clone()).or_insert_with(|| Project {
                id: id.clone(),
                name: i.name.clone(),
                description: None,
                icon: i.icon.clone(),
                manifest_url: i.manifest_url.clone(),
                hub: None,
                latest_version: None,
                installed_version: None,
            });
            e.installed_version = i.version;
        }
        Ok((out.into_values().collect(), statuses))
    }

    pub async fn fetch_pack(&self, manifest_url: &str) -> Result<Pack> {
        let p: Pack = self.http.json(manifest_url).await?;
        p.validate()?;
        Ok(p)
    }

    fn cached_pack(&self, id: &str) -> Result<Pack> {
        let pack: Pack = fs_util::read_json(&self.instance_dir(id)?.join(STATE_DIR).join("pack.json"))?;
        pack.validate()?;
        anyhow::ensure!(pack.id == id, "cached pack id mismatch");
        Ok(pack)
    }

    /// What an update would change, for the UI ("3 mods updated, your
    /// keybinds stay").
    pub async fn check(&self, manifest_url: &str) -> Result<(Pack, Plan)> {
        self.check_with_state(manifest_url).await.map(|(pack, plan, _)| (pack, plan))
    }

    pub async fn check_with_state(&self, manifest_url: &str) -> Result<(Pack, Plan, sync::State)> {
        let pack = self.fetch_pack(manifest_url).await?;
        let paths = self.paths.clone();
        let inst = self.instance_dir(&pack.id)?;
        tokio::task::spawn_blocking(move || {
            let st = sync::load_state(&inst)?;
            let plan = sync::plan(&paths, &pack, &inst, &st)?;
            Ok((pack, plan, st))
        })
        .await?
    }

    /// Installs or updates a project to the manifest's current version.
    pub async fn update(&self, manifest_url: &str, r: &Reporter) -> Result<Pack> {
        self.update_project(manifest_url, None, r).await
    }

    pub async fn update_project(&self, manifest_url: &str, id: Option<&str>, r: &Reporter) -> Result<Pack> {
        self.update_and_prepare(manifest_url, id, r).await.map(|(pack, _)| pack)
    }

    async fn update_and_prepare(&self, manifest_url: &str, expected: Option<&str>, r: &Reporter) -> Result<(Pack, Option<minecraft::Prepared>)> {
        stage(r, "Checking for updates");
        let pack = self.fetch_pack(manifest_url).await?;
        let inst = self.instance_dir(&pack.id)?;
        anyhow::ensure!(expected.is_none_or(|id| id == pack.id), "pack id does not match project");
        tokio::fs::create_dir_all(&inst).await?;
        let (plan, _) = sync::sync(&self.http, &self.paths, &pack, manifest_url, &inst, r).await?;
        let changed = plan.ops.iter().filter(|o| o.changes_disk()).count();
        log(r, format!("{} → {}: {changed} file changes", plan.from_version.as_deref().unwrap_or("new"), plan.to_version));
        let prepared = if let Some(mc) = &pack.minecraft {
            let is = self.instance_settings(&pack.id)?;
            let java = is.java_path.as_ref().map(PathBuf::from);
            Some(minecraft::prepare(&self.http, &self.paths, mc, java, r).await?)
        } else {
            None
        };
        let launcher = self.clone();
        let url = manifest_url.to_owned();
        let pack = tokio::task::spawn_blocking(move || {
            if pack.minecraft.is_some() {
                minecraft::servers::ensure_servers(&inst, &pack.servers)?;
            }
            let cache = inst.join(STATE_DIR).join("pack.json");
            PACKS.save(&cache, &pack)?;
            launcher.register(&pack, &url)?;
            Ok::<_, anyhow::Error>(pack)
        })
        .await??;
        stage(r, "Up to date");
        Ok((pack, prepared))
    }

    fn register(&self, pack: &Pack, manifest_url: &str) -> Result<()> {
        let _guard = LIBRARY_EDIT.lock().unwrap_or_else(|e| e.into_inner());
        let mut lib = self.library()?;
        lib.installed.insert(
            pack.id.clone(),
            Installed {
                id: pack.id.clone(),
                name: pack.name.clone(),
                manifest_url: manifest_url.to_string(),
                version: Some(pack.version.clone()),
                icon: pack.icon.as_deref().and_then(|i| resolve(manifest_url, i).ok()),
            },
        );
        self.save_library(&lib)
    }

    /// Updates (when the pack is reachable) and starts the game. Returns the
    /// game's exit code. Offline, the last installed version is launched.
    pub async fn play(&self, manifest_url: &str, id: &str, r: &Reporter) -> Result<i32> {
        self.play_url(manifest_url, Some(id), r).await
    }

    pub async fn play_url(&self, manifest_url: &str, id: Option<&str>, r: &Reporter) -> Result<i32> {
        let (pack, prepared) = match self.update_and_prepare(manifest_url, id, r).await {
            Ok(p) => p,
            Err(e) if network_error(&e) => {
                let lib = self.library()?;
                let Some(installed) = lib.installed.values().find(|i| id.map_or(i.manifest_url == manifest_url, |id| id == i.id)) else {
                    return Err(e);
                };
                log(r, format!("Could not reach the pack server ({e:#}); starting the installed version"));
                (self.cached_pack(&installed.id)?, None)
            }
            Err(e) => return Err(e),
        };
        let Some(mc) = &pack.minecraft else { bail!("this project has nothing to launch yet") };
        let is = self.instance_settings(&pack.id)?;
        let settings = self.settings().unwrap_or_else(|e| {
            log(r, format!("Cannot read settings, using defaults for this launch: {e:#}"));
            Settings::default()
        });
        let java = is.java_path.as_ref().map(PathBuf::from);
        let prepared = match prepared {
            Some(p) => p,
            None => minecraft::prepare(&self.http, &self.paths, mc, java, r).await?,
        };
        let client_id = settings.ms_client_id.as_deref().filter(|s| !s.is_empty()).or(accounts::BUILTIN_CLIENT_ID);
        let account = accounts::launch_account(&self.http, &self.paths, client_id).await?;
        let mut jvm_args = mc.jvm_args.clone();
        jvm_args.extend(settings.jvm_args);
        jvm_args.extend(is.jvm_args);
        let opts = LaunchOptions {
            game_dir: self.instance_dir(&pack.id)?,
            memory_mb: is.memory_mb.or(mc.memory_mb).unwrap_or(settings.default_memory_mb),
            jvm_args,
            width: is.width,
            height: is.height,
            join: if is.auto_join { pack.servers.first().map(|s| s.address.clone()) } else { None },
            account,
        };
        stage(r, "Running");
        minecraft::launch::run(&self.paths, &prepared, &opts, r).await
    }

    /// Removes a project's instance (saves included) after moving it to the
    /// system trash is not available: the caller must confirm first.
    pub fn uninstall(&self, id: &str) -> Result<()> {
        let dir = self.instance_dir(id)?;
        let _guard = LIBRARY_EDIT.lock().unwrap_or_else(|e| e.into_inner());
        let mut lib = self.library()?;
        anyhow::ensure!(lib.installed.remove(id).is_some(), "{id} is not installed");
        if dir.try_exists()? {
            std::fs::remove_dir_all(dir)?;
        }
        self.save_library(&lib)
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
