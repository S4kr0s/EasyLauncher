//! Published formats: `hub.json` and `pack.json`. See docs/MANIFEST.md.
use anyhow::{bail, ensure, Result};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashSet};
use std::path::Path;

pub const SCHEMA: u32 = 1;
fn is_false(b: &bool) -> bool { !*b }
fn default_managed_dirs() -> Vec<String> { vec!["mods".into()] }

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Hub { pub schema: u32, pub name: String, #[serde(default)] pub projects: Vec<HubProject> }

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct HubProject {
    pub id: String, pub name: String, pub manifest: String,
    #[serde(default, skip_serializing_if = "Option::is_none")] pub description: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")] pub icon: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")] pub version: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Pack {
    pub schema: u32, pub id: String, pub name: String, pub version: String,
    #[serde(default, skip_serializing_if = "Option::is_none")] pub description: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")] pub icon: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")] pub changelog: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")] pub minecraft: Option<MinecraftSpec>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")] pub servers: Vec<Server>,
    #[serde(default)] pub sync: SyncRules,
    #[serde(default)] pub files: Vec<FileEntry>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct MinecraftSpec {
    pub version: String,
    #[serde(default)] pub loader: Loader,
    #[serde(default, skip_serializing_if = "Option::is_none")] pub java: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")] pub memory_mb: Option<u32>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")] pub jvm_args: Vec<String>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Loader {
    #[serde(rename = "type")] pub kind: LoaderKind,
    #[serde(default, skip_serializing_if = "Option::is_none")] pub version: Option<String>,
}

#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum LoaderKind { #[default] Vanilla, Fabric, Quilt, Forge, Neoforge }

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Server { pub name: String, pub address: String }

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct SyncRules {
    #[serde(default = "default_managed_dirs")] pub managed_dirs: Vec<String>,
    #[serde(default)] pub extra_files: ExtraFiles,
}
impl Default for SyncRules { fn default() -> Self { Self { managed_dirs: default_managed_dirs(), extra_files: ExtraFiles::default() } } }

#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum ExtraFiles { #[default] Keep, Disable, Delete }

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Policy { Managed, Config, Seed, Keys }

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct FileEntry {
    pub path: String, pub policy: Policy,
    #[serde(default, skip_serializing_if = "Option::is_none")] pub sha1: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")] pub size: Option<u64>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")] pub urls: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")] pub manual: Option<ManualSource>,
    #[serde(default, skip_serializing_if = "is_false")] pub optional: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")] pub name: Option<String>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")] pub defaults: BTreeMap<String, String>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")] pub force: BTreeMap<String, String>,
    #[serde(default, skip_serializing_if = "Option::is_none")] pub separator: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ManualSource { pub page: String, #[serde(default, skip_serializing_if = "Option::is_none")] pub filename: Option<String> }

pub fn check_id(id: &str) -> Result<()> {
    crate::paths::component(id)?;
    ensure!(id.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.')), "invalid pack id {id:?}");
    Ok(())
}

impl Hub {
    pub fn validate(&self) -> Result<()> {
        ensure!(self.schema == SCHEMA, "unsupported hub schema {}", self.schema);
        self.projects.iter().try_for_each(|p| check_id(&p.id))
    }
}

impl Pack {
    pub fn validate(&self) -> Result<()> {
        ensure!(self.schema == SCHEMA, "pack {} needs a newer EasyLauncher (schema {}, this launcher supports {})", self.id, self.schema, SCHEMA);
        check_id(&self.id)?;
        if let Some(mc) = &self.minecraft {
            crate::paths::component(&mc.version)?;
            if let Some(v) = &mc.loader.version { crate::paths::component(v)?; }
        }
        let mut seen = HashSet::new();
        for f in &self.files {
            crate::paths::safe_join(Path::new("/"), &f.path)?;
            ensure!(!f.path.ends_with('/'), "missing file name in {}", f.path);
            ensure!(seen.insert(f.path.to_lowercase()), "duplicate file {}", f.path);
            if f.policy != Policy::Keys {
                ensure!(crate::hash::prefix(f.sha1.as_deref().unwrap_or("")).is_ok(), "file {} needs a sha1", f.path);
                match (&f.manual, f.urls.is_empty()) {
                    (_, false) => {}
                    (Some(m), true) if m.page.starts_with("https://") => ensure!(f.size.is_some(), "file {} needs a size to be found in Downloads", f.path),
                    (Some(_), true) => bail!("file {}: download page must be https", f.path),
                    (None, true) => bail!("file {} has no download url", f.path),
                }
            }
        }
        self.sync.managed_dirs.iter().try_for_each(|d| crate::paths::safe_join(Path::new("/"), d).map(|_| ()))
    }
}
