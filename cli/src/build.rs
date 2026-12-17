//! Builds a pack folder from an instance folder and `pack.toml`, and builds `hub.json`.
use anyhow::{bail, ensure, Context, Result};
use easylauncher_core::manifest::*;
use easylauncher_core::{download::{response_json, Http}, fs_util, hash::sha1_file, paths};
use globset::{Glob, GlobSet, GlobSetBuilder};
use serde::Deserialize;
use serde_json::{json, Value};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::Path;

#[derive(Deserialize)] #[serde(deny_unknown_fields)]
struct Config {
    id: String, name: String, version: String, description: Option<String>, icon: Option<String>, changelog: Option<String>,
    minecraft: Option<McConfig>, #[serde(default)] servers: Vec<Server>, #[serde(default)] sync: Option<SyncRules>,
    #[serde(default)] files: Vec<Rule>, #[serde(default)] exclude: Vec<String>, #[serde(default)] keys: BTreeMap<String, KeysConfig>,
}
#[derive(Deserialize)] #[serde(deny_unknown_fields)]
struct McConfig { version: String, #[serde(default)] loader: Option<LoaderKind>, loader_version: Option<String>, java: Option<u32>, memory_mb: Option<u32>, #[serde(default)] jvm_args: Vec<String> }
#[derive(Deserialize)] #[serde(deny_unknown_fields)]
struct Rule { glob: String, policy: Option<Policy>, #[serde(default = "yes")] include: bool, #[serde(default)] optional: bool, page: Option<String>, #[serde(default)] self_host: bool }
fn yes() -> bool { true }
#[derive(Deserialize)] #[serde(deny_unknown_fields)]
struct KeysConfig { #[serde(default)] defaults: BTreeMap<String, String>, #[serde(default)] force: BTreeMap<String, String>, separator: Option<String>, #[serde(default)] defaults_from_instance: Vec<String> }

fn entry(path: String, policy: Policy) -> FileEntry {
    FileEntry { path, policy, sha1: None, size: None, urls: vec![], manual: None, optional: false, name: None, defaults: BTreeMap::new(), force: BTreeMap::new(), separator: None }
}

pub async fn build(instance: &Path, config: &Path, out: &Path, modrinth: bool, version: Option<String>) -> Result<()> {
    let cfg: Config = toml::from_str(&fs_util::text(config).with_context(|| format!("reading {}", config.display()))?).with_context(|| format!("parsing {}", config.display()))?;
    ensure!(instance.is_dir(), "{} is not a folder", instance.display());
    let exclude = globs(cfg.exclude.iter().map(String::as_str))?;
    let rules: Vec<_> = cfg.files.iter().map(|r| Ok((globs([r.glob.as_str()])?, r))).collect::<Result<_>>()?;
    let (prism, mut entries, mut entry_rules, mut sources) = (prism_index(instance), Vec::new(), Vec::new(), HashMap::new());

    for e in walkdir::WalkDir::new(instance).sort_by_file_name() {
        let e = e?;
        if !e.file_type().is_file() { continue; }
        let rel = paths::rel_path(instance, e.path())?;
        if rel.starts_with(".easylauncher/") || rel.contains("/.index/") || exclude.is_match(&rel) || cfg.keys.contains_key(&rel) { continue; }
        let Some((_, rule)) = rules.iter().find(|(g, _)| g.is_match(&rel)) else { continue };
        if !rule.include { continue; }
        let policy = rule.policy.unwrap_or(Policy::Managed);
        ensure!(policy != Policy::Keys, "{rel}: use a [keys.\"{rel}\"] table for keys files");
        let sha = sha1_file(e.path())?.with_context(|| format!("{rel} disappeared while building"))?;
        sources.insert(sha.clone(), e.path().to_path_buf());
        entry_rules.push(rule);
        entries.push(FileEntry { sha1: Some(sha), size: Some(e.metadata()?.len()), optional: rule.optional, name: rule.optional.then(|| e.file_name().to_string_lossy().into()), ..entry(rel, policy) });
    }
    for (path, k) in &cfg.keys {
        let mut defaults = k.defaults.clone();
        if !k.defaults_from_instance.is_empty() {
            let (sep, pats) = (k.separator.as_deref().unwrap_or(":"), globs(k.defaults_from_instance.iter().map(String::as_str))?);
            for line in fs_util::optional_text(&paths::checked_join(instance, path)?)?.lines() {
                if let Some((key, v)) = line.split_once(sep).filter(|(key, _)| pats.is_match(key)) { defaults.entry(key.into()).or_insert_with(|| v.into()); }
            }
        }
        entries.push(FileEntry { defaults, force: k.force.clone(), separator: k.separator.clone(), ..entry(path.clone(), Policy::Keys) });
    }

    let remote = if modrinth {
        let hashes: Vec<_> = entries.iter().filter(|e| e.path.ends_with(".jar") || e.path.ends_with(".zip")).filter_map(|e| e.sha1.clone()).collect();
        modrinth_lookup(&hashes).await.context("looking up mods on Modrinth (try again, or --no-modrinth for a local test)")?
    } else { HashMap::new() };

    std::fs::create_dir_all(out.join("files"))?;
    let (mut hosted, mut hosted_bytes, mut from_modrinth, mut browser, mut unknown) = (0, 0u64, 0, 0, Vec::new());
    for (i, e) in entries.iter_mut().enumerate() {
        let Some(sha) = e.sha1.clone() else { continue };
        let rule = entry_rules.get(i).copied();
        let self_host = rule.is_some_and(|r| r.self_host);
        if let Some(u) = remote.get(&sha) { e.urls.push(u.clone()); from_modrinth += 1; }
        else if let Some(page) = rule.and_then(|r| r.page.clone()) {
            ensure!(page.starts_with("https://"), "{}: page must be an https link", e.path);
            e.manual = Some(ManualSource { page, filename: e.path.rsplit('/').next().map(String::from) });
            browser += 1;
        } else if let Some(cf) = prism.get(&sha).filter(|_| !self_host) {
            e.manual = Some(ManualSource { page: cf.page(), filename: Some(cf.filename.clone()) });
            e.name.get_or_insert(cf.name.clone());
            browser += 1;
        } else if (e.path.ends_with(".jar") || e.path.ends_with(".zip")) && modrinth && !self_host { unknown.push(e.path.clone()); }
        else {
            let dest = out.join("files").join(&sha);
            if !dest.exists() { fs_util::copy(sources.get(&sha).context("missing source file")?, &dest)?; }
            hosted += 1;
            hosted_bytes = hosted_bytes.saturating_add(e.size.unwrap_or(0));
            e.urls.push(format!("files/{sha}"));
        }
    }
    if !unknown.is_empty() {
        bail!("{} file(s) are not on Modrinth and have no CurseForge record:\n  {}\nFor each, add a [[files]] rule above the general one with either\n  page = \"https://…\"  (players download it in their browser), or\n  self_host = true      (only for files you may share, like your own mods)", unknown.len(), unknown.join("\n  "));
    }

    let icon = match &cfg.icon {
        Some(i) => {
            let src = [instance.join(i), config.parent().unwrap_or(Path::new(".")).join(i)].into_iter().find(|p| p.exists()).with_context(|| format!("icon {i} not found"))?;
            let name = format!("icon.{}", src.extension().and_then(|e| e.to_str()).unwrap_or("png"));
            std::fs::copy(src, out.join(&name))?;
            Some(name)
        }
        None => None,
    };

    let pack = Pack {
        schema: SCHEMA, id: cfg.id, name: cfg.name, version: version.unwrap_or(cfg.version), description: cfg.description, icon, changelog: cfg.changelog,
        minecraft: cfg.minecraft.map(|m| MinecraftSpec { version: m.version, loader: Loader { kind: m.loader.unwrap_or_default(), version: m.loader_version }, java: m.java, memory_mb: m.memory_mb, jvm_args: m.jvm_args }),
        servers: cfg.servers, sync: cfg.sync.unwrap_or_default(), files: entries,
    };
    pack.validate()?;
    fs_util::write_json(&out.join("pack.json"), &pack)?;
    let keep: HashSet<&str> = pack.files.iter().filter_map(|f| f.sha1.as_deref()).collect();
    for e in std::fs::read_dir(out.join("files"))? {
        let e = e?;
        if !keep.contains(e.file_name().to_string_lossy().as_ref()) { std::fs::remove_file(e.path())?; }
    }
    let total: u64 = pack.files.iter().filter_map(|f| f.size).fold(0, u64::saturating_add);
    eprintln!("{} {}: {} files ({} MB), {} from Modrinth, {} via browser, {} self-hosted ({} MB) → {}",
        pack.id, pack.version, pack.files.len(), total / 1_000_000, from_modrinth, browser, hosted, hosted_bytes / 1_000_000, out.join("pack.json").display());
    Ok(())
}

fn globs<'a>(pats: impl IntoIterator<Item = &'a str>) -> Result<GlobSet> {
    let mut b = GlobSetBuilder::new();
    for p in pats { b.add(Glob::new(p).with_context(|| format!("bad glob {p}"))?); }
    Ok(b.build()?)
}

async fn modrinth_lookup(hashes: &[String]) -> Result<HashMap<String, String>> {
    let (client, mut out) = (Http::new().client()?, HashMap::new());
    for chunk in hashes.chunks(500) {
        let v: HashMap<String, Value> = response_json(client.post("https://api.modrinth.com/v2/version_files").json(&json!({"hashes": chunk, "algorithm": "sha1"})).send().await?.error_for_status()?).await?;
        for (sha, ver) in v {
            if let Some(u) = ver.get("files").and_then(Value::as_array).into_iter().flatten().find(|f| f.pointer("/hashes/sha1").and_then(Value::as_str) == Some(sha.as_str())).and_then(|f| f.get("url")?.as_str()) {
                out.insert(sha, u.into());
            }
        }
    }
    Ok(out)
}

pub fn hub(site: &Path, name: &str) -> Result<()> {
    let mut projects = Vec::new();
    for e in std::fs::read_dir(site)? {
        let e = e?;
        let pj = e.path().join("pack.json");
        if !pj.exists() { continue; }
        let p: Pack = fs_util::read_json(&pj)?;
        p.validate()?;
        let dir = e.file_name().to_string_lossy().into_owned();
        projects.push(HubProject { id: p.id, name: p.name, manifest: format!("{dir}/pack.json"), description: p.description, icon: p.icon.map(|i| format!("{dir}/{i}")), version: Some(p.version) });
    }
    projects.sort_by(|a, b| a.name.cmp(&b.name));
    let hub = Hub { schema: SCHEMA, name: name.into(), projects };
    fs_util::write_json(&site.join("hub.json"), &hub)?;
    eprintln!("hub.json: {} projects", hub.projects.len());
    Ok(())
}

struct CurseForgeFile { category: &'static str, slug: String, file_id: u64, name: String, filename: String }
impl CurseForgeFile { fn page(&self) -> String { format!("https://www.curseforge.com/minecraft/{}/{}/download/{}", self.category, self.slug, self.file_id) } }

fn prism_index(instance: &Path) -> HashMap<String, CurseForgeFile> {
    let mut out = HashMap::new();
    for (dir, category) in [("mods", "mc-mods"), ("resourcepacks", "texture-packs"), ("shaderpacks", "shaders")] {
        let Ok(rd) = std::fs::read_dir(instance.join(dir).join(".index")) else { continue };
        for p in rd.flatten().map(|f| f.path()) {
            let Some(slug) = p.file_name().and_then(|n| n.to_str()).and_then(|n| n.strip_suffix(".pw.toml")) else { continue };
            let Ok(v) = fs_util::text(&p).and_then(|t| Ok(t.parse::<toml::Table>()?)) else { continue };
            let dl = v.get("download");
            let (Some(sha), Some("sha1"), Some(fid)) = (
                dl.and_then(|d| d.get("hash")).and_then(toml::Value::as_str),
                dl.and_then(|d| d.get("hash-format")).and_then(toml::Value::as_str),
                v.get("update").and_then(|u| u.get("curseforge")).and_then(|c| c.get("file-id")).and_then(toml::Value::as_integer),
            ) else { continue };
            out.insert(sha.to_lowercase(), CurseForgeFile {
                category, slug: slug.into(), file_id: fid as u64,
                name: v.get("name").and_then(toml::Value::as_str).unwrap_or(slug).into(),
                filename: v.get("filename").and_then(toml::Value::as_str).unwrap_or_default().into(),
            });
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn example_pack_toml_parses() {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../docs/example-pack.toml");
        let cfg: Config = toml::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
        assert_eq!(cfg.id, "atm10");
        assert!(cfg.description.is_some());
    }

    #[test]
    fn prism_index_reads_packwiz_curseforge_entries() {
        let tmp = tempfile::tempdir().unwrap();
        let idx = tmp.path().join("mods/.index");
        std::fs::create_dir_all(&idx).unwrap();
        std::fs::write(
            idx.join("jei.pw.toml"),
            "name = \"Just Enough Items\"\nfilename = \"jei.jar\"\n\n[download]\nhash-format = \"sha1\"\nhash = \"ABCDEF\"\n\n[update.curseforge]\nfile-id = 4242\nproject-id = 1\n",
        )
        .unwrap();
        std::fs::write(idx.join("broken.pw.toml"), "not = [toml").unwrap();
        let out = prism_index(tmp.path());
        assert_eq!(out.len(), 1);
        let f = &out["abcdef"];
        assert_eq!((f.category, f.slug.as_str(), f.file_id, f.name.as_str(), f.filename.as_str()), ("mc-mods", "jei", 4242, "Just Enough Items", "jei.jar"));
    }
}
