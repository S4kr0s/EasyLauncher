//! Resolves a pack's Minecraft spec into a merged version JSON and downloads
//! everything needed to launch it: client jar, libraries, assets, Java.

use super::loaders;
use super::version::*;
use crate::download::{run_jobs, Http, Job};
use crate::manifest::MinecraftSpec;
use crate::paths::{checked_join, component, Paths};
use crate::progress::{log, stage, Reporter};
use crate::{fs_util, hash};
use anyhow::{anyhow, bail, Context, Result};
use serde::Deserialize;
use std::collections::HashMap;
use std::io::{BufReader, Read};
use std::path::{Path, PathBuf};
use tokio::task::spawn_blocking;

const LIBRARIES: &str = "https://libraries.minecraft.net/";
const RESOURCES: &str = "https://resources.download.minecraft.net/";

/// Everything `launch` needs, produced by `prepare`.
#[derive(Clone, Debug)]
pub struct Prepared {
    pub version: VersionJson,
    pub vanilla_id: String,
    pub java: PathBuf,
    pub java_major: u32,
    pub env: Env,
    pub classpath: Vec<PathBuf>,
    pub natives_dir: PathBuf,
    pub client_jar: PathBuf,
    pub assets_virtual: Option<PathBuf>,
    pub map_to_resources: bool,
}

pub async fn version_manifest(http: &Http, paths: &Paths) -> Result<VersionManifest> {
    let cache = paths.meta().join("version_manifest_v2.json");
    match http.json::<VersionManifest>(VERSION_MANIFEST).await {
        Ok(m) => {
            let _ = fs_util::write_json(&cache, &m);
            Ok(m)
        }
        Err(e) => fs_util::read_json(&cache).map_err(|_| e),
    }
}

/// `latest-release` / `latest-snapshot` → concrete id.
pub async fn resolve_version_id(http: &Http, paths: &Paths, want: &str) -> Result<String> {
    match want {
        "latest-release" | "latest-snapshot" => {
            let m = version_manifest(http, paths).await?;
            Ok(if want == "latest-release" { m.latest.release } else { m.latest.snapshot })
        }
        id => Ok(id.to_string()),
    }
}

pub fn version_json_path(paths: &Paths, id: &str) -> Result<PathBuf> {
    component(id)?;
    checked_join(&paths.versions(), &format!("{id}/{id}.json"))
}

pub fn read_version(paths: &Paths, id: &str) -> Result<VersionJson> {
    let p = version_json_path(paths, id)?;
    fs_util::read_json(&p).with_context(|| format!("reading version {id}"))
}

async fn ensure_vanilla_json(http: &Http, paths: &Paths, id: &str) -> Result<VersionJson> {
    let p = version_json_path(paths, id)?;
    if let Ok(v) = fs_util::read_json(&p) {
        return Ok(v);
    }
    let m = version_manifest(http, paths).await?;
    let e = m.versions.iter().find(|v| v.id == id).ok_or_else(|| anyhow!("Minecraft {id} does not exist"))?;
    http.to_file(&e.url, &p, e.sha1.as_deref(), None).await?;
    read_version(paths, id)
}

/// Loads `id` and merges its whole `inheritsFrom` chain.
pub fn load_merged(paths: &Paths, id: &str) -> Result<VersionJson> {
    let mut v = read_version(paths, id)?;
    let mut depth = 0;
    while let Some(parent) = v.inherits_from.clone() {
        depth += 1;
        if depth > 8 {
            bail!("inheritsFrom chain too deep at {id}");
        }
        let p = read_version(paths, &parent)?;
        v = merge(v, p);
    }
    Ok(v)
}

fn has_arm_natives(v: &VersionJson) -> bool {
    v.libraries.iter().any(|l| l.name.contains("natives-macos-arm64"))
}

pub async fn prepare(http: &Http, paths: &Paths, spec: &MinecraftSpec, java_override: Option<PathBuf>, r: &Reporter) -> Result<Prepared> {
    stage(r, "Preparing Minecraft");
    let mc = resolve_version_id(http, paths, &spec.version).await?;
    log(r, format!("Minecraft {mc}, loader {:?} {}", spec.loader.kind, spec.loader.version.clone().unwrap_or_default()));
    let vanilla = ensure_vanilla_json(http, paths, &mc).await?;

    let mut env = Env::current();
    let x86_on_arm = env.os == "osx" && env.arch == "aarch64" && !has_arm_natives(&vanilla);
    if x86_on_arm {
        env.arch = "x86_64";
        log(r, "This Minecraft version has no Apple Silicon natives; using Intel Java via Rosetta");
    }

    let major = spec.java.or(vanilla.java_version.as_ref().map(|j| j.major_version)).unwrap_or(8);
    let runtime = if spec.java.is_some() { None } else { vanilla.java_version.as_ref().and_then(|j| j.component.clone()) };
    let java = match java_override {
        Some(j) => j,
        None => super::java::ensure(http, paths, runtime.as_deref(), major, x86_on_arm, r).await?,
    };

    // Vanilla files first: Forge/NeoForge installers expect them in place.
    let (vanilla, mut libs) = libraries(paths, vanilla, &env).await?;
    let layout = download_version_files(http, paths, &vanilla, &mc, std::mem::take(&mut libs.jobs), r).await?;

    let id = loaders::install(http, paths, &mc, &spec.loader, &java, r).await?;
    component(&id)?;
    let version = if id == mc && vanilla.inherits_from.is_none() {
        vanilla
    } else {
        stage(r, "Downloading loader libraries");
        let version = load_merged(paths, &id)?;
        let (version, mut merged) = libraries(paths, version, &env).await?;
        run_jobs(http, std::mem::take(&mut merged.jobs), r).await?;
        libs = merged;
        version
    };

    // The final version's jar must be named after it (Forge's ignoreList
    // looks for `${version_name}.jar`).
    let paths = paths.clone();
    spawn_blocking(move || {
        let vanilla_jar = paths.versions().join(&mc).join(format!("{mc}.jar"));
        let client_jar = paths.versions().join(&id).join(format!("{id}.jar"));
        if client_jar != vanilla_jar {
            let stale = match (std::fs::metadata(&client_jar), std::fs::metadata(&vanilla_jar)) {
                (Ok(a), Ok(b)) => a.len() != b.len(),
                _ => true,
            };
            if stale {
                fs_util::copy(&vanilla_jar, &client_jar)?;
            }
        }

        let Libraries { classpath, natives, .. } = libs;
        let natives_dir = paths.meta().join("natives").join(&id);
        extract_natives(&natives, &natives_dir)?;
        let (assets_virtual, map_to_resources) = match (layout, version.asset_index.as_ref()) {
            (Some((id, index)), Some(ai)) if ai.id == id => asset_layout(&paths, &id, &index)?,
            (_, Some(ai)) => {
                let id = component(&ai.id)?;
                let index = fs_util::read_json(&paths.assets().join("indexes").join(format!("{id}.json")))?;
                asset_layout(&paths, id, &index)?
            }
            _ => (None, false),
        };

        Ok(Prepared { version, vanilla_id: mc, java, java_major: major, env, classpath, natives_dir, client_jar, assets_virtual, map_to_resources })
    })
    .await?
}

async fn download_version_files(
    http: &Http,
    paths: &Paths,
    v: &VersionJson,
    id: &str,
    mut jobs: Vec<Job>,
    r: &Reporter,
) -> Result<Option<(String, AssetIndex)>> {
    stage(r, "Downloading Minecraft");
    if let Some(c) = v.downloads.as_ref().and_then(|d| d.get("client")) {
        jobs.push(Job { urls: vec![c.url.clone()], dest: paths.versions().join(id).join(format!("{id}.jar")), sha1: c.sha1.clone(), size: c.size });
    }
    if let Some(l) = v.logging.as_ref().and_then(|l| l.get("client")) {
        jobs.push(Job {
            urls: vec![l.file.url.clone()],
            dest: checked_join(&paths.assets().join("log_configs"), &l.file.id)?,
            sha1: l.file.sha1.clone(),
            size: l.file.size,
        });
    }
    run_jobs(http, jobs, r).await?;

    let Some(ai) = &v.asset_index else { return Ok(None) };
    stage(r, "Downloading assets");
    let id = component(&ai.id)?;
    let idx = paths.assets().join("indexes").join(format!("{id}.json"));
    run_jobs(http, vec![job(ai.url.clone(), idx.clone(), ai.sha1.clone(), ai.size)], r).await?;
    let objects = paths.assets().join("objects");
    let (index, jobs) = spawn_blocking(move || {
        let index: AssetIndex = fs_util::read_json(&idx)?;
        let jobs = index.missing(&objects)?;
        Ok::<_, anyhow::Error>((index, jobs))
    })
    .await??;
    run_jobs(http, jobs, r).await?;
    Ok(Some((id.to_owned(), index)))
}

impl AssetIndex {
    fn missing(&self, objects: &Path) -> Result<Vec<Job>> {
        let mut seen = std::collections::HashSet::new();
        let mut jobs = Vec::new();
        for o in self.objects.values().filter(|o| seen.insert(&o.hash)) {
            let pre = hash::prefix(&o.hash)?;
            let dest = objects.join(pre).join(&o.hash);
            // Mojang's object tree is immutable and content-addressed. Only
            // allocate URLs and jobs for missing or incomplete objects.
            if dest.metadata().is_ok_and(|m| m.is_file() && m.len() == o.size) {
                continue;
            }
            jobs.push(job(format!("{RESOURCES}{pre}/{}", o.hash), dest, Some(o.hash.clone()), Some(o.size)));
        }
        Ok(jobs)
    }
}

#[derive(Deserialize)]
struct AssetIndex {
    objects: HashMap<String, AssetObject>,
    #[serde(default, rename = "virtual")]
    is_virtual: bool,
    #[serde(default)]
    map_to_resources: bool,
}
#[derive(Deserialize)]
struct AssetObject {
    hash: String,
    size: u64,
}

#[derive(Default)]
struct Libraries {
    jobs: Vec<Job>,
    classpath: Vec<PathBuf>,
    natives: Vec<PathBuf>,
}

async fn libraries(paths: &Paths, v: VersionJson, env: &Env) -> Result<(VersionJson, Libraries)> {
    let (libdir, env) = (paths.libraries(), env.clone());
    spawn_blocking(move || {
        let libs = resolve_libs(&libdir, &v, &env)?;
        Ok((v, libs))
    })
    .await?
}

/// Resolve each artifact once, preserving classpath order.
fn resolve_libs(libdir: &Path, v: &VersionJson, env: &Env) -> Result<Libraries> {
    let mut out = Libraries::default();
    let mut seen = std::collections::HashSet::new();
    for l in &v.libraries {
        if !rules_allow(l.rules.as_ref(), env) {
            continue;
        }
        let mut add = |name: &str, art: Option<&Artifact>, native: bool| -> Result<()> {
            let rel = art.and_then(|a| a.path.clone()).or_else(|| maven_path(name)).with_context(|| format!("bad library name {name}"))?;
            if !seen.insert(rel.clone()) {
                return Ok(());
            }
            let dest = checked_join(libdir, &rel)?;
            let (url, sha, size) = match art {
                Some(a) => (a.url.clone(), a.sha1.clone(), a.size),
                None => {
                    let base = l.url.as_deref().unwrap_or(LIBRARIES).trim_end_matches('/');
                    let (sha, size) = if native { (None, None) } else { (l.sha1.clone(), l.size) };
                    (format!("{base}/{rel}"), sha, size)
                }
            };
            let paths = if native { &mut out.natives } else { &mut out.classpath };
            paths.push(dest.clone());
            out.jobs.push(job(url, dest, sha, size));
            Ok(())
        };
        let art = l.downloads.as_ref().and_then(|d| d.artifact.as_ref());
        if let Some(natives) = &l.natives {
            let Some(cls) = natives.get(env.os) else { continue };
            let cls = cls.replace("${arch}", if env.arch == "x86" { "32" } else { "64" });
            let file = l.downloads.as_ref().and_then(|d| d.classifiers.as_ref()).and_then(|c| c.get(&cls));
            add(&format!("{}:{cls}", l.name), file, true)?;
            if art.is_none() {
                continue;
            }
        }
        add(&l.name, art, false)?;
    }
    Ok(out)
}

fn job(url: String, dest: PathBuf, sha1: Option<String>, size: Option<u64>) -> Job {
    Job { urls: if url.is_empty() { vec![] } else { vec![url] }, dest, sha1, size }
}

fn extract_natives(jars: &[PathBuf], dir: &Path) -> Result<()> {
    if jars.is_empty() {
        return Ok(());
    }
    std::fs::create_dir_all(dir)?;
    let mut remaining = 512u64 << 20;
    for jar in jars {
        let f = std::fs::File::open(jar).with_context(|| format!("opening {}", jar.display()))?;
        let mut z = zip::ZipArchive::new(BufReader::new(f))?;
        anyhow::ensure!(z.len() <= 65536, "too many native entries");
        for i in 0..z.len() {
            let mut e = z.by_index(i)?;
            let Some(name) = e.enclosed_name() else { continue };
            if e.is_dir() || name.starts_with("META-INF") {
                continue;
            }
            let rel = name.to_str().context("invalid native name")?.replace('\\', "/");
            let dest = checked_join(dir, &rel)?;
            let size = e.size();
            anyhow::ensure!(size <= 128 << 20 && size <= remaining, "native extraction too large");
            remaining -= size;
            if dest.metadata().is_ok_and(|m| m.is_file() && m.len() == size) {
                continue;
            }
            fs_util::atomic(&dest, |out| {
                let n = std::io::copy(&mut e.by_ref().take(size + 1), out)?;
                anyhow::ensure!(n == size, "native size mismatch");
                Ok(())
            })?;
        }
    }
    Ok(())
}

/// Pre-1.7 asset layouts: a "virtual" tree under assets/virtual/<id>, or
/// copies inside the game folder (`map_to_resources`, done at launch).
fn asset_layout(paths: &Paths, id: &str, index: &AssetIndex) -> Result<(Option<PathBuf>, bool)> {
    if !index.is_virtual && !index.map_to_resources {
        return Ok((None, false));
    }
    let vdir = paths.assets().join("virtual").join(component(id)?);
    let objects = paths.assets().join("objects");
    for (name, o) in &index.objects {
        let dest = checked_join(&vdir, name)?;
        if !dest.try_exists()? {
            fs_util::copy(&objects.join(hash::prefix(&o.hash)?).join(&o.hash), &dest)?;
        }
    }
    Ok((Some(vdir), index.map_to_resources))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    #[test]
    fn extract_natives_unpacks_deflated_entries_and_skips_meta_inf_and_escapes() {
        let tmp = tempfile::tempdir().unwrap();
        let jar = tmp.path().join("natives.jar");
        let mut w = zip::ZipWriter::new(std::fs::File::create(&jar).unwrap());
        let opts = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
        for (name, body) in [("META-INF/MANIFEST.MF", "m"), ("liblwjgl.dylib", "native"), ("sub/liba.so", "a"), ("../escape.so", "x")] {
            w.start_file(name, opts).unwrap();
            w.write_all(body.as_bytes()).unwrap();
        }
        w.add_directory("emptydir/", opts).unwrap();
        w.finish().unwrap();

        let out = tmp.path().join("natives");
        extract_natives(&[jar], &out).unwrap();
        assert_eq!(std::fs::read_to_string(out.join("liblwjgl.dylib")).unwrap(), "native");
        assert_eq!(std::fs::read_to_string(out.join("sub/liba.so")).unwrap(), "a");
        assert!(!out.join("META-INF").exists());
        assert!(!out.join("emptydir").exists());
        assert!(!tmp.path().join("escape.so").exists());
    }

    #[test]
    fn corrupt_asset_index_and_truncated_native_are_errors() -> Result<()> {
        let tmp = tempfile::tempdir()?;
        for hash in ["", "a", "💥", "../escape", "é0"] {
            let index: AssetIndex = serde_json::from_value(serde_json::json!({
                "objects": { "sound": {"hash": hash, "size": 0} }
            }))?;
            assert!(index.missing(tmp.path()).is_err());
        }
        let paths = Paths::new(tmp.path());
        let index: AssetIndex = serde_json::from_value(serde_json::json!({
            "virtual": true, "objects": {"../escape": {"hash": "a".repeat(40), "size": 0}}
        }))?;
        assert!(asset_layout(&paths, "old", &index).is_err());
        assert!(version_json_path(&paths, "../bad").is_err());
        let jar = tmp.path().join("broken.jar");
        std::fs::write(&jar, b"PK\x03\x04")?;
        assert!(extract_natives(&[jar], &tmp.path().join("natives")).is_err());
        Ok(())
    }
}
