//! Mojang version JSON: types, rule evaluation, `inheritsFrom` merging.
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{HashMap, HashSet};

pub const VERSION_MANIFEST: &str = "https://piston-meta.mojang.com/mc/game/version_manifest_v2.json";

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct VersionManifest { pub latest: Latest, pub versions: Vec<ManifestVersion> }
#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct Latest { pub release: String, pub snapshot: String }
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ManifestVersion { pub id: String, #[serde(rename = "type")] pub kind: String, pub url: String, #[serde(default)] pub sha1: Option<String> }

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", default)]
pub struct VersionJson {
    pub id: String,
    #[serde(skip_serializing_if = "Option::is_none")] pub inherits_from: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")] pub main_class: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")] pub arguments: Option<Arguments>,
    #[serde(skip_serializing_if = "Option::is_none")] pub minecraft_arguments: Option<String>,
    pub libraries: Vec<Library>,
    #[serde(skip_serializing_if = "Option::is_none")] pub asset_index: Option<AssetIndexRef>,
    #[serde(skip_serializing_if = "Option::is_none")] pub assets: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")] pub downloads: Option<HashMap<String, Artifact>>,
    #[serde(skip_serializing_if = "Option::is_none")] pub java_version: Option<JavaVersion>,
    #[serde(skip_serializing_if = "Option::is_none")] pub logging: Option<HashMap<String, Logging>>,
    #[serde(rename = "type", skip_serializing_if = "Option::is_none")] pub kind: Option<String>,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(default)]
pub struct Arguments { pub game: Vec<Value>, pub jvm: Vec<Value> }
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AssetIndexRef { pub id: String, pub url: String, pub sha1: Option<String>, pub size: Option<u64> }
#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(default)]
pub struct Artifact { pub path: Option<String>, pub url: String, pub sha1: Option<String>, pub size: Option<u64> }
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct JavaVersion { #[serde(default)] pub component: Option<String>, pub major_version: u32 }
#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct Logging { pub argument: String, pub file: LogFile }
#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct LogFile { pub id: String, pub url: String, pub sha1: Option<String>, pub size: Option<u64> }

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(default)]
pub struct Library {
    pub name: String,
    #[serde(skip_serializing_if = "Option::is_none")] pub downloads: Option<LibDownloads>,
    #[serde(skip_serializing_if = "Option::is_none")] pub url: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")] pub sha1: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")] pub size: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")] pub natives: Option<HashMap<String, String>>,
    #[serde(skip_serializing_if = "Option::is_none")] pub rules: Option<Vec<Rule>>,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(default)]
pub struct LibDownloads { pub artifact: Option<Artifact>, pub classifiers: Option<HashMap<String, Artifact>> }
#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct Rule { pub action: String, #[serde(default)] pub os: Option<OsRule>, #[serde(default)] pub features: Option<HashMap<String, bool>> }
#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(default)]
pub struct OsRule { pub name: Option<String>, pub arch: Option<String>, pub version: Option<String> }

#[derive(Clone, Debug)]
pub struct Env { pub os: &'static str, pub arch: &'static str, pub features: HashSet<String> }
impl Env {
    pub fn current() -> Self {
        let os = match std::env::consts::OS { "macos" => "osx", "windows" => "windows", _ => "linux" };
        Self { os, arch: std::env::consts::ARCH, features: HashSet::new() }
    }
}

pub fn rules_allow(rules: Option<&Vec<Rule>>, env: &Env) -> bool {
    let Some(rules) = rules.filter(|r| !r.is_empty()) else { return true };
    let mut allowed = false;
    for r in rules {
        let os_ok = r.os.as_ref().is_none_or(|os| {
            os.version.is_none()
                && os.name.as_deref().is_none_or(|n| n == env.os)
                && os.arch.as_deref().is_none_or(|a| match a { "x86" => env.arch == "x86", "arm64" | "aarch64" => env.arch == "aarch64", o => o == env.arch })
        });
        if os_ok && r.features.as_ref().is_none_or(|f| f.iter().all(|(k, w)| env.features.contains(k) == *w)) {
            allowed = r.action == "allow";
        }
    }
    allowed
}

pub fn maven_path(name: &str) -> Option<String> {
    let (coords, ext) = name.split_once('@').unwrap_or((name, "jar"));
    let mut p = coords.split(':');
    let (g, a, v) = (p.next()?, p.next()?, p.next()?);
    let file = p.next().map_or_else(|| format!("{a}-{v}.{ext}"), |c| format!("{a}-{v}-{c}.{ext}"));
    Some(format!("{}/{a}/{v}/{file}", g.replace('.', "/")))
}

fn lib_key(name: &str) -> String {
    let coords = name.split('@').next().unwrap_or(name);
    let p: Vec<_> = coords.split(':').collect();
    match p.as_slice() { [g, a, _] => format!("{g}:{a}"), [g, a, _, c @ ..] => format!("{g}:{a}:{}", c.join(":")), _ => coords.into() }
}

pub fn merge(c: VersionJson, p: VersionJson) -> VersionJson {
    let mut seen = HashSet::new();
    let libraries = c.libraries.into_iter().chain(p.libraries).filter(|l| seen.insert(lib_key(&l.name))).collect();
    let arguments = match (p.arguments, c.arguments) {
        (Some(mut pa), Some(ca)) => { pa.game.extend(ca.game); pa.jvm.extend(ca.jvm); Some(pa) }
        (pa, ca) => ca.or(pa),
    };
    VersionJson {
        id: c.id, inherits_from: p.inherits_from, main_class: c.main_class.or(p.main_class), arguments,
        minecraft_arguments: c.minecraft_arguments.or(p.minecraft_arguments), libraries, asset_index: c.asset_index.or(p.asset_index),
        assets: c.assets.or(p.assets), downloads: c.downloads.or(p.downloads), java_version: c.java_version.or(p.java_version),
        logging: c.logging.or(p.logging), kind: c.kind.or(p.kind),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn maven() {
        assert_eq!(maven_path("net.fabricmc:fabric-loader:0.16.0").unwrap(), "net/fabricmc/fabric-loader/0.16.0/fabric-loader-0.16.0.jar");
        assert_eq!(maven_path("org.lwjgl:lwjgl:3.3.1:natives-macos").unwrap(), "org/lwjgl/lwjgl/3.3.1/lwjgl-3.3.1-natives-macos.jar");
        assert_eq!(maven_path("de.oceanlabs.mcp:mcp_config:1.20.1@zip").unwrap(), "de/oceanlabs/mcp/mcp_config/1.20.1/mcp_config-1.20.1.zip");
        assert_eq!(lib_key("org.ow2.asm:asm:9.6"), "org.ow2.asm:asm");
        assert_eq!(lib_key("org.lwjgl:lwjgl:3.3.1:natives-macos"), "org.lwjgl:lwjgl:natives-macos");
    }
    #[test]
    fn rules() {
        let env = Env { os: "osx", arch: "aarch64", features: HashSet::new() };
        let r: Vec<Rule> = serde_json::from_str(r#"[{"action":"allow"},{"action":"disallow","os":{"name":"osx"}}]"#).unwrap();
        assert!(!rules_allow(Some(&r), &env));
        let r: Vec<Rule> = serde_json::from_str(r#"[{"action":"allow","os":{"name":"osx"}}]"#).unwrap();
        assert!(rules_allow(Some(&r), &env));
        let r: Vec<Rule> = serde_json::from_str(r#"[{"action":"allow","features":{"is_demo_user":true}}]"#).unwrap();
        assert!(!rules_allow(Some(&r), &env));
    }
}
