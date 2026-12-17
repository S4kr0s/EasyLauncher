//! Builds the Java command line from a prepared version and starts the game.
use super::install::Prepared;
use super::version::{rules_allow, Env, Rule};
use crate::paths::Paths;
use crate::progress::{Event, Reporter};
use anyhow::{Context, Result};
use serde_json::Value;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use tokio::io::{AsyncBufReadExt, AsyncRead, AsyncReadExt, BufReader};
use tokio::sync::mpsc;
use tokio::time::{Duration, Instant};

#[derive(Clone, Debug)]
pub struct LaunchAccount { pub name: String, pub uuid: String, pub token: String, pub user_type: String, pub xuid: Option<String> }

#[derive(Clone, Debug)]
pub struct LaunchOptions {
    pub game_dir: PathBuf, pub memory_mb: u32, pub jvm_args: Vec<String>,
    pub width: Option<u32>, pub height: Option<u32>, pub join: Option<String>, pub account: LaunchAccount,
}

fn sep() -> &'static str { if cfg!(windows) { ";" } else { ":" } }

fn substitute(mut rest: &str, vars: &HashMap<&str, String>) -> String {
    let mut out = String::with_capacity(rest.len());
    while let Some((before, token)) = rest.split_once("${") {
        let Some((key, tail)) = token.split_once('}') else { break };
        out.push_str(before);
        match vars.get(key) { Some(v) => out.push_str(v), None => { out.push_str("${"); out.push_str(key); out.push('}'); } }
        rest = tail;
    }
    out.push_str(rest);
    out
}

fn collect(args: &[Value], env: &Env, vars: &HashMap<&str, String>, out: &mut Vec<String>) {
    for a in args {
        match a {
            Value::String(s) => out.push(substitute(s, vars)),
            Value::Object(o) if rules_allow(o.get("rules").and_then(|r| serde_json::from_value::<Vec<Rule>>(r.clone()).ok()).as_ref(), env) => match o.get("value") {
                Some(Value::String(s)) => out.push(substitute(s, vars)),
                Some(Value::Array(vs)) => out.extend(vs.iter().filter_map(Value::as_str).map(|v| substitute(v, vars))),
                _ => {}
            },
            _ => {}
        }
    }
}

pub fn command(paths: &Paths, p: &Prepared, o: &LaunchOptions) -> Result<(PathBuf, Vec<String>)> {
    let (v, mut env, modern) = (&p.version, p.env.clone(), p.version.arguments.is_some());
    let quick_play = v.arguments.as_ref().is_some_and(|a| a.game.iter().filter_map(|x| x.get("rules")?.as_array()).flatten().any(|r| r.get("features").and_then(|f| f.get("is_quick_play_multiplayer")).is_some()));
    if o.width.is_some() && o.height.is_some() { env.features.insert("has_custom_resolution".into()); }
    if o.join.is_some() && quick_play { env.features.insert("is_quick_play_multiplayer".into()); }

    let cp = p.classpath.iter().chain(std::iter::once(&p.client_jar)).map(|p| p.display().to_string()).collect::<Vec<_>>().join(sep());
    let assets_root = paths.assets();
    let vars = HashMap::from([
        ("auth_player_name", o.account.name.clone()), ("version_name", v.id.clone()),
        ("game_directory", o.game_dir.display().to_string()), ("assets_root", assets_root.display().to_string()),
        ("game_assets", p.assets_virtual.as_ref().unwrap_or(&assets_root).display().to_string()),
        ("assets_index_name", v.asset_index.as_ref().map(|a| a.id.clone()).or_else(|| v.assets.clone()).unwrap_or_default()),
        ("auth_uuid", o.account.uuid.clone()), ("auth_access_token", o.account.token.clone()),
        ("auth_session", format!("token:{}:{}", o.account.token, o.account.uuid)), ("auth_xuid", o.account.xuid.clone().unwrap_or_default()),
        ("clientid", String::new()), ("user_type", o.account.user_type.clone()), ("user_properties", "{}".into()),
        ("version_type", v.kind.clone().unwrap_or_else(|| "release".into())), ("natives_directory", p.natives_dir.display().to_string()),
        ("launcher_name", "EasyLauncher".into()), ("launcher_version", env!("CARGO_PKG_VERSION").into()),
        ("classpath", cp.clone()), ("classpath_separator", sep().into()), ("library_directory", paths.libraries().display().to_string()),
        ("resolution_width", o.width.unwrap_or(854).to_string()), ("resolution_height", o.height.unwrap_or(480).to_string()),
        ("quickPlayMultiplayer", o.join.clone().unwrap_or_default()),
    ]);

    let mut args = vec![format!("-Xmx{}m", o.memory_mb), format!("-Xms{}m", (o.memory_mb / 2).max(512).min(o.memory_mb))];
    args.extend(o.jvm_args.iter().cloned());
    if let Some(a) = &v.arguments {
        collect(&a.jvm, &env, &vars, &mut args);
    } else {
        if env.os == "osx" { args.push("-XstartOnFirstThread".into()); }
        if env.os == "windows" { args.push("-XX:HeapDumpPath=MojangTricksIntelDriversForPerformance_javaw.exe_minecraft.exe.heapdump".into()); }
        args.extend([format!("-Djava.library.path={}", p.natives_dir.display()), "-cp".into(), cp]);
    }
    if let Some(l) = v.logging.as_ref().and_then(|l| l.get("client")) {
        let path = crate::paths::checked_join(&paths.assets().join("log_configs"), &l.file.id)?;
        args.push(substitute(&l.argument, &HashMap::from([("path", path.display().to_string())])));
    }
    args.push(v.main_class.clone().context("version has no main class")?);
    if let Some(a) = &v.arguments { collect(&a.game, &env, &vars, &mut args); }
    else if let Some(s) = &v.minecraft_arguments { args.extend(s.split_whitespace().map(|t| substitute(t, &vars))); }
    if let (Some(w), Some(h), false) = (o.width, o.height, modern) { args.extend(["--width".into(), w.to_string(), "--height".into(), h.to_string()]); }
    if let (Some(j), false) = (&o.join, quick_play) {
        let (host, port) = j.rsplit_once(':').filter(|(_, p)| p.parse::<u16>().is_ok()).unwrap_or((j.as_str(), "25565"));
        args.extend(["--server".into(), host.into(), "--port".into(), port.into()]);
    }
    Ok((p.java.clone(), args))
}

pub async fn run(paths: &Paths, p: &Prepared, o: &LaunchOptions, r: &Reporter) -> Result<i32> {
    tokio::fs::create_dir_all(&o.game_dir).await?;
    if p.map_to_resources {
        if let Some(v) = &p.assets_virtual {
            let (src, dst) = (v.clone(), o.game_dir.join("resources"));
            tokio::task::spawn_blocking(move || copy_tree(&src, &dst)).await??;
        }
    }
    let (java, args) = command(paths, p, o)?;
    r(Event::Log { text: format!("Starting {} ({} args, main class {})", java.display(), args.len(), p.version.main_class.clone().unwrap_or_default()) });
    let mut cmd = tokio::process::Command::new(&java);
    cmd.args(&args).current_dir(&o.game_dir).stdout(Stdio::piped()).stderr(Stdio::piped()).stdin(Stdio::null());
    #[cfg(windows)]
    cmd.creation_flags(0x08000000);
    let mut child = cmd.spawn().with_context(|| format!("starting {}", java.display()))?;
    let (out, err) = (child.stdout.take().context("missing game stdout")?, child.stderr.take().context("missing game stderr")?);
    let (tx, rx) = mpsc::channel(64);
    let (status, stdout, stderr, ()) = tokio::join!(child.wait(), pipe(out, tx.clone(), true), pipe(err, tx, false), batches(rx, r));
    stdout?;
    stderr?;
    Ok(status?.code().unwrap_or(-1))
}

async fn pipe(input: impl AsyncRead + Unpin, tx: mpsc::Sender<String>, xml: bool) -> Result<()> {
    let (mut reader, mut cleaner, mut bytes) = (BufReader::new(input), Log4jText::default(), Vec::new());
    loop {
        bytes.clear();
        if (&mut reader).take(64 << 10).read_until(b'\n', &mut bytes).await? == 0 { break; }
        let line = String::from_utf8_lossy(&bytes).trim_end_matches(['\r', '\n']).to_owned();
        if let Some(line) = if xml { cleaner.feed(line) } else { Some(line) } { if tx.send(line).await.is_err() { break; } }
    }
    Ok(())
}

async fn batches(mut rx: mpsc::Receiver<String>, r: &Reporter) {
    while let Some(mut line) = rx.recv().await {
        let timer = tokio::time::sleep_until(Instant::now() + Duration::from_millis(60));
        tokio::pin!(timer);
        while line.len() < 128 << 10 {
            let next = tokio::select! { biased; _ = &mut timer => break, v = rx.recv() => match v { Some(l) => l, None => break } };
            line.push('\n');
            line.push_str(&next);
        }
        r(Event::Game { line });
    }
}

#[derive(Default)]
struct Log4jText { in_cdata: bool, level: String }
impl Log4jText {
    fn feed(&mut self, line: String) -> Option<String> {
        if self.in_cdata {
            match line.split_once("]]>") {
                Some((t, _)) => { self.in_cdata = false; (!t.is_empty()).then(|| t.to_string()) }
                None => Some(line),
            }
        } else if let Some((_, rest)) = line.split_once("<![CDATA[") {
            let text = rest.split_once("]]>").map_or_else(|| { self.in_cdata = true; rest }, |(t, _)| t);
            Some(format!("[{}] {text}", self.level))
        } else if line.trim_start().starts_with("<log4j:Event") {
            self.level = line.split("level=\"").nth(1).and_then(|s| s.split('"').next()).unwrap_or("INFO").into();
            None
        } else if line.trim_start().starts_with("<log4j:") || line.trim_start().starts_with("</log4j:") { None }
        else { Some(line) }
    }
}

fn copy_tree(from: &Path, to: &Path) -> Result<()> {
    crate::paths::reject_link(to)?;
    for e in walkdir::WalkDir::new(from) {
        let e = e?;
        if e.file_type().is_file() {
            let dest = crate::paths::checked_join(to, &crate::paths::rel_path(from, e.path())?)?;
            if !dest.exists() { crate::fs_util::copy(e.path(), &dest)?; }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn log4j() {
        let mut x = Log4jText::default();
        let lines = [
            r#"<log4j:Event logger="a" timestamp="1" level="WARN" thread="main">"#,
            "  <log4j:Message><![CDATA[hello]]></log4j:Message>",
            "</log4j:Event>",
            r#"<log4j:Event logger="a" timestamp="1" level="ERROR" thread="main">"#,
            "  <log4j:Throwable><![CDATA[java.lang.X: boom",
            "\tat a.b(c)",
            "]]></log4j:Throwable>",
            "plain",
        ];
        let out: Vec<String> = lines.iter().filter_map(|l| x.feed(l.to_string())).collect();
        assert_eq!(out, vec!["[WARN] hello", "[ERROR] java.lang.X: boom", "\tat a.b(c)", "plain"]);
    }
    #[test]
    fn subst() {
        let mut v = HashMap::new();
        v.insert("a", "1".to_string());
        assert_eq!(substitute("x${a}y${b}z", &v), "x1y${b}z");
    }

    #[tokio::test]
    async fn game_bursts_are_batched_and_drained_before_return() -> Result<()> {
        use std::sync::{Arc, Mutex};
        let output = Arc::new(Mutex::new(Vec::new()));
        let captured = output.clone();
        let report: Reporter = Arc::new(move |e| {
            if let Event::Game { line } = e {
                captured.lock().unwrap_or_else(|e| e.into_inner()).push(line);
            }
        });
        let mut bytes = b"line\n".repeat(10_000);
        bytes.extend_from_slice(b"\xff\nlast");
        let (tx, rx) = mpsc::channel(64);
        let (read, ()) = tokio::join!(pipe(bytes.as_slice(), tx, false), batches(rx, &report));
        read?;
        let batches = output.lock().unwrap_or_else(|e| e.into_inner());
        assert_eq!(batches.join("\n"), String::from_utf8_lossy(&bytes));
        assert!(batches.len() < 100);
        println!("10002 lines, game events = {}", batches.len());
        Ok(())
    }
}
