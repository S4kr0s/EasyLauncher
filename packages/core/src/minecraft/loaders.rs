//! Mod loaders: Fabric/Quilt JSON profiles, Forge/NeoForge headless installers.
use super::install::version_json_path;
use crate::manifest::{Loader, LoaderKind};
use crate::paths::{component, Paths};
use crate::progress::{log, stage, Reporter};
use crate::{download::Http, fs_util};
use anyhow::{anyhow, bail, ensure, Context, Result};
use serde_json::Value;
use std::io::{BufReader, Read, Seek, SeekFrom};
use std::path::Path;

pub async fn install(http: &Http, paths: &Paths, mc: &str, loader: &Loader, java: &Path, r: &Reporter) -> Result<String> {
    component(mc)?;
    match loader.kind {
        LoaderKind::Vanilla => Ok(mc.into()),
        LoaderKind::Fabric => profile_loader(http, paths, mc, loader.version.as_deref(), "https://meta.fabricmc.net/v2", r).await,
        LoaderKind::Quilt => profile_loader(http, paths, mc, loader.version.as_deref(), "https://meta.quiltmc.org/v3", r).await,
        LoaderKind::Forge | LoaderKind::Neoforge => forge_like(http, paths, mc, loader, java, r).await,
    }
}

async fn profile_loader(http: &Http, paths: &Paths, mc: &str, ver: Option<&str>, meta: &str, r: &Reporter) -> Result<String> {
    let ver = match ver {
        Some(v) => v.to_string(),
        None => {
            let list: Vec<Value> = http.json(&format!("{meta}/versions/loader/{mc}")).await?;
            list.iter().find(|e| e.pointer("/loader/stable").and_then(Value::as_bool).unwrap_or(true)).or(list.first())
                .ok_or_else(|| anyhow!("no loader builds for Minecraft {mc}"))?
                .pointer("/loader/version").and_then(Value::as_str).context("missing loader version")?.into()
        }
    };
    component(&ver)?;
    let cache = paths.meta().join("loader-profiles").join(format!("{}-{mc}-{ver}.json", meta.contains("quilt") as u8));
    let profile = match fs_util::read_json::<Value>(&cache) {
        Ok(v) if v.get("id").and_then(Value::as_str).is_some_and(|id| component(id).is_ok()) => v,
        _ => {
            let v: Value = http.json(&format!("{meta}/versions/loader/{mc}/{ver}/profile/json")).await?;
            component(v.get("id").and_then(Value::as_str).context("loader profile has no id")?)?;
            fs_util::write_json(&cache, &v)?;
            v
        }
    };
    let id = profile.get("id").and_then(Value::as_str).context("loader profile has no id")?.to_owned();
    let dest = version_json_path(paths, &id)?;
    if fs_util::read_json::<Value>(&dest).ok().as_ref() != Some(&profile) { fs_util::write_json(&dest, &profile)?; }
    log(r, format!("Loader profile {id}"));
    Ok(id)
}

async fn latest_loader(http: &Http, mc: &str, kind: LoaderKind) -> Result<String> {
    if kind == LoaderKind::Forge {
        let p: Value = http.json("https://files.minecraftforge.net/net/minecraftforge/forge/promotions_slim.json").await?;
        let promos = p.get("promos").context("missing Forge promotions")?;
        return ["recommended", "latest"].into_iter().find_map(|c| promos.get(format!("{mc}-{c}")).and_then(Value::as_str)).map(String::from)
            .ok_or_else(|| anyhow!("no Forge build for Minecraft {mc}"));
    }
    let list: Value = http.json("https://maven.neoforged.net/api/maven/versions/releases/net/neoforged/neoforge").await?;
    let prefix = match mc.strip_prefix("1.") { Some(r) if r.contains('.') => format!("{r}."), Some(r) => format!("{r}.0."), None => format!("{mc}.") };
    list.get("versions").and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_str)
        .rfind(|v| v.starts_with(&prefix) && !v.contains("beta")).map(String::from)
        .ok_or_else(|| anyhow!("no NeoForge build for Minecraft {mc}"))
}

async fn forge_like(http: &Http, paths: &Paths, mc: &str, loader: &Loader, java: &Path, r: &Reporter) -> Result<String> {
    let kind = loader.kind;
    let ver = match &loader.version { Some(v) => v.clone(), None => latest_loader(http, mc, kind).await? };
    component(&ver)?;
    let url = match kind {
        LoaderKind::Forge => format!("https://maven.minecraftforge.net/net/minecraftforge/forge/{mc}-{ver}/forge-{mc}-{ver}-installer.jar"),
        _ if mc == "1.20.1" => format!("https://maven.neoforged.net/releases/net/neoforged/forge/{mc}-{ver}/forge-{mc}-{ver}-installer.jar"),
        _ => format!("https://maven.neoforged.net/releases/net/neoforged/neoforge/{ver}/neoforge-{ver}-installer.jar"),
    };
    let file = paths.installers().join(url.rsplit('/').next().context("missing installer filename")?);
    if !file.exists() {
        stage(r, format!("Downloading {:?} {ver}", kind));
        http.to_file(&url, &file, None, None).await?;
    }
    let jar = file.clone();
    let profile = tokio::task::spawn_blocking(move || read_zip_json(&jar, "install_profile.json")).await??;
    let id = match profile.get("version").and_then(Value::as_str) {
        Some(id) => id.to_string(),
        None if profile.get("versionInfo").is_some() => bail!("Forge for Minecraft {mc} uses the legacy installer format, which EasyLauncher does not support yet"),
        None => bail!("unrecognised installer {}", file.display()),
    };
    let (version, done) = (version_json_path(paths, &id)?, file.with_extension("installed"));
    if done.exists() && version.is_file() { return Ok(id); }

    stage(r, format!("Installing {:?} {ver} (this takes a minute the first time)", kind));
    let (meta, profiles) = (paths.meta(), paths.meta().join("launcher_profiles.json"));
    if !profiles.exists() { std::fs::create_dir_all(&meta)?; std::fs::write(&profiles, r#"{"profiles":{}}"#)?; }
    let logf = file.with_extension("log");
    let output = std::fs::File::create(&logf)?;
    let flag = if kind == LoaderKind::Forge { "--installClient" } else { "--install-client" };
    let status = tokio::process::Command::new(java).stdout(output.try_clone()?).stderr(output)
        .args(["-Djava.awt.headless=true", "-jar"]).arg(&file).arg(flag).arg(&meta)
        .current_dir(paths.installers()).status().await.with_context(|| format!("running {}", java.display()))?;
    if !status.success() || !version.is_file() {
        let mut f = std::fs::File::open(&logf)?;
        f.seek(SeekFrom::Start(f.metadata()?.len().saturating_sub(65536)))?;
        let mut bytes = vec![];
        f.take(65536).read_to_end(&mut bytes)?;
        let text = String::from_utf8_lossy(&bytes);
        let tail: Vec<_> = text.lines().rev().take(15).collect();
        bail!("the {:?} installer failed (log: {}):\n{}", kind, logf.display(), tail.into_iter().rev().collect::<Vec<_>>().join("\n"));
    }
    std::fs::write(&done, &ver)?;
    Ok(id)
}

fn read_zip_json(jar: &Path, name: &str) -> Result<Value> {
    let mut z = zip::ZipArchive::new(BufReader::new(std::fs::File::open(jar)?)).with_context(|| format!("{} is not a valid installer", jar.display()))?;
    let e = z.by_name(name).with_context(|| format!("{name} missing in {}", jar.display()))?;
    ensure!(e.size() <= fs_util::MAX_JSON, "installer profile too large");
    fs_util::parse_json(e)
}
