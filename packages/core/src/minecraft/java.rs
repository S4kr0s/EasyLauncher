//! Java runtimes from Mojang's runtime manifests.
use crate::download::{run_jobs, Http, Job};
use crate::fs_util;
use crate::paths::{checked_join, component as path_component, reject_link, safe_join, Paths};
use crate::progress::{stage, Reporter};
use anyhow::{anyhow, bail, ensure, Context, Result};
use serde::Deserialize;
use std::collections::HashMap;
use std::io::Write;
use std::path::{Component, Path, PathBuf};

const ALL: &str = "https://launchermeta.mojang.com/v1/products/java-runtime/2ec0cc96c44e5a76b9c8b7c39df7210883d12871/all.json";

#[derive(Deserialize)] struct Entry { manifest: Ref, version: Ver }
#[derive(Deserialize)] struct Ref { url: String }
#[derive(Deserialize)] struct Ver { name: String }
#[derive(Deserialize)] struct RuntimeManifest { files: HashMap<String, RtFile> }
#[derive(Deserialize)] struct RtFile { #[serde(rename = "type")] kind: String, #[serde(default)] executable: bool, #[serde(default)] downloads: Option<HashMap<String, RtDl>>, #[serde(default)] target: Option<String> }
#[derive(Deserialize)] struct RtDl { url: String, sha1: String, size: u64 }

pub fn platform(x86_on_arm: bool) -> &'static str {
    match (std::env::consts::OS, std::env::consts::ARCH) {
        ("macos", "aarch64") if !x86_on_arm => "mac-os-arm64",
        ("macos", _) => "mac-os",
        ("windows", "aarch64") => "windows-arm64",
        ("windows", "x86") => "windows-x86",
        ("windows", _) => "windows-x64",
        (_, "x86") => "linux-i386",
        _ => "linux",
    }
}

fn java_bin(home: &Path) -> PathBuf {
    home.join(if cfg!(target_os = "macos") { "jre.bundle/Contents/Home/bin/java" } else if cfg!(windows) { "bin/javaw.exe" } else { "bin/java" })
}

fn major_of(name: &str) -> Option<u32> { name.strip_prefix("1.").unwrap_or(name).split(|c: char| !c.is_ascii_digit()).next()?.parse().ok() }

pub async fn ensure(http: &Http, paths: &Paths, component: Option<&str>, major: u32, x86_on_arm: bool, r: &Reporter) -> Result<PathBuf> {
    let plat = platform(x86_on_arm);
    let name = component.map(str::to_string).unwrap_or_else(|| format!("java-{major}"));
    let home = checked_join(&paths.runtimes(), &format!("{}/{plat}", path_component(&name)?))?;
    if home.join(".installed").exists() && java_bin(&home).exists() { return Ok(java_bin(&home)); }

    stage(r, format!("Installing Java {major}"));
    let all: HashMap<String, HashMap<String, Vec<Entry>>> = http.json(ALL).await?;
    let comps = all.get(plat).ok_or_else(|| anyhow!("no Java builds for platform {plat}"))?;
    let entry = component.and_then(|c| comps.get(c).and_then(|v| v.first()))
        .or_else(|| comps.values().filter_map(|v| v.first()).find(|e| major_of(&e.version.name) == Some(major)));
    let Some(entry) = entry else {
        if plat == "mac-os-arm64" { return Box::pin(ensure(http, paths, component, major, true, r)).await; }
        bail!("Mojang has no Java {major} for {plat}; set a custom Java path in the instance settings");
    };
    let manifest: RuntimeManifest = http.json(&entry.manifest.url).await?;

    let root = home.clone();
    let (jobs, execs, links) = tokio::task::spawn_blocking(move || {
        let (mut jobs, mut execs, mut links) = (Vec::new(), Vec::new(), Vec::new());
        for (p, f) in &manifest.files {
            let dest = if f.kind == "link" {
                let path = safe_join(&root, p)?;
                for dir in path.ancestors().skip(1).take_while(|d| *d != root) { reject_link(dir)?; }
                path
            } else { checked_join(&root, p)? };
            match f.kind.as_str() {
                "directory" => std::fs::create_dir_all(&dest)?,
                "file" => {
                    let raw = f.downloads.as_ref().and_then(|d| d.get("raw")).ok_or_else(|| anyhow!("runtime file {p} has no download"))?;
                    jobs.push(Job { urls: vec![raw.url.clone()], dest: dest.clone(), sha1: Some(raw.sha1.clone()), size: Some(raw.size) });
                    if f.executable { execs.push(dest); }
                }
                "link" => {
                    let t = f.target.as_ref().context("runtime link missing target")?;
                    let mut depth = Path::new(p).components().count().saturating_sub(1);
                    for part in Path::new(t).components() {
                        match part { Component::Normal(_) => depth += 1, Component::CurDir => {} Component::ParentDir if depth > 0 => depth -= 1, _ => bail!("runtime link escapes its home") }
                    }
                    links.push((dest, t.clone()));
                }
                _ => bail!("invalid runtime entry {p}"),
            }
        }
        Ok::<_, anyhow::Error>((jobs, execs, links))
    }).await??;

    run_jobs(http, jobs, r).await.context("downloading Java")?;
    let version = entry.version.name.clone();
    tokio::task::spawn_blocking(move || {
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            for e in execs { std::fs::set_permissions(&e, std::fs::Permissions::from_mode(0o755))?; }
            for (dest, target) in links { let _ = std::fs::remove_file(&dest); fs_util::parent(&dest)?; std::os::unix::fs::symlink(target, &dest)?; }
        }
        #[cfg(not(unix))]
        let _ = (execs, links);
        let bin = java_bin(&home);
        ensure!(bin.is_file(), "Java installed but {} is missing", bin.display());
        fs_util::atomic(&home.join(".installed"), |out| Ok(out.write_all(version.as_bytes())?))?;
        Ok(bin)
    }).await?
}
