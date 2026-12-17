//! `ezl` — the pack author's tool (`build`, `hub`, `play`, `check`).
mod build;

use anyhow::Result;
use clap::{Parser, Subcommand};
use easylauncher_core::accounts::{self, Accounts};
use easylauncher_core::download::to_url;
use easylauncher_core::library::Launcher;
use easylauncher_core::manual::{download_dirs, Missing, NeedsDownloads, Scanner};
use easylauncher_core::paths::Paths;
use easylauncher_core::progress::{Event, Reporter};
use std::io::{self, Write};
use std::path::PathBuf;
use std::sync::Arc;

#[derive(Parser)]
#[command(name = "ezl", version, about = "EasyLauncher author tool")]
struct Cli { #[arg(long, global = true)] home: Option<PathBuf>, #[command(subcommand)] cmd: Cmd }

#[derive(Subcommand)]
enum Cmd {
    Build { instance: PathBuf, #[arg(short, long, default_value = "pack.toml")] config: PathBuf, #[arg(short, long)] out: PathBuf, #[arg(long)] no_modrinth: bool, #[arg(long)] version: Option<String> },
    Hub { site: PathBuf, #[arg(long)] name: String },
    Play { manifest: String, #[arg(long)] offline: Option<String>, #[arg(long)] no_launch: bool },
    Check { manifest: String },
}

fn reporter() -> Reporter {
    Arc::new(|e| {
        let _ = match e {
            Event::Stage { text } => writeln!(io::stderr(), "==> {text}"),
            Event::Log { text } => writeln!(io::stderr(), "    {text}"),
            Event::Game { line } => writeln!(io::stdout(), "{line}"),
            Event::Progress { .. } => Ok(()),
        };
    })
}

#[tokio::main]
async fn main() -> Result<()> {
    let cli = Cli::parse();
    let paths = Paths::new(cli.home.unwrap_or_else(Paths::default_root));
    match cli.cmd {
        Cmd::Build { instance, config, out, no_modrinth, version } => build::build(&instance, &config, &out, !no_modrinth, version).await,
        Cmd::Hub { site, name } => build::hub(&site, &name),
        Cmd::Check { manifest } => {
            let (pack, plan) = Launcher::new(paths).check(&to_url(&manifest)?).await?;
            let mut out = io::BufWriter::new(io::stdout().lock());
            writeln!(out, "{} {} → {}", pack.name, plan.from_version.as_deref().unwrap_or("(not installed)"), plan.to_version)?;
            for op in &plan.ops { out.write_all(b"  ")?; serde_json::to_writer(&mut out, op)?; writeln!(out)?; }
            writeln!(out, "download: {} MB", plan.download_bytes / 1_000_000)?;
            Ok(out.flush()?)
        }
        Cmd::Play { manifest, offline, no_launch } => {
            let (l, url, r) = (Launcher::new(paths.clone()), to_url(&manifest)?, reporter());
            if let Some(name) = offline { let mut a = Accounts::load(&paths)?; a.upsert(accounts::offline(&name)?); a.save(&paths)?; }
            loop {
                let res = if no_launch { l.update(&url, &r).await.map(|_| None) } else { l.play_url(&url, None, &r).await.map(Some) };
                match res {
                    Ok(None) => return Ok(()),
                    Ok(Some(code)) => { eprintln!("==> game exited with {code}"); return Ok(()); }
                    Err(e) => match e.downcast_ref::<NeedsDownloads>() { Some(need) => wait_for_downloads(&paths, &need.0)?, None => return Err(e) },
                }
            }
        }
    }
}

fn wait_for_downloads(paths: &Paths, need: &[Missing]) -> Result<()> {
    let (mut scanner, dirs) = (Scanner::default(), download_dirs());
    eprintln!("==> {} file(s) must be downloaded in a browser. Open these pages; waiting for the files in {:?}:", need.len(), dirs);
    for m in need { eprintln!("    {}  {}", m.name, m.page); }
    loop {
        if scanner.scan(paths, &dirs, need)?.len() >= need.len() { eprintln!("==> all {} found", need.len()); return Ok(()); }
        std::thread::sleep(std::time::Duration::from_secs(2));
    }
}
