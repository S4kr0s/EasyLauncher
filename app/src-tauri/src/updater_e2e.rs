//! Test-only (cargo feature `updater-e2e`): checks for an update at start,
//! installs it without any clicks, writes the outcome to the file named by
//! `EASYLAUNCHER_E2E_LOG`, then restarts through `request_restart` (what the
//! Settings button's relaunch calls) or exits when there is nothing to install.
//! CI's updater end-to-end job uses it; release builds never enable the feature.
//!
//! The settings come as `--e2e-env NAME=value` arguments, not only the environment:
//! macOS relaunches through LaunchServices, which keeps the arguments but not the environment.

use std::io::Write;
use tauri::AppHandle;
use tauri_plugin_updater::UpdaterExt;

fn log(line: &str) {
    if let Some(path) = std::env::var_os("EASYLAUNCHER_E2E_LOG") {
        if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(path) {
            let _ = writeln!(f, "{line}");
        }
    }
}

/// Applies `--e2e-env NAME=value` arguments (EASYLAUNCHER_HOME, EASYLAUNCHER_E2E_LOG) before anything reads them.
pub fn env_from_args() {
    let args: Vec<String> = std::env::args().collect();
    // black_box keeps the flag as bytes in the binary: scripts/e2e-hook.sh greps for it to tell an
    // e2e build from a release build. A plain 9-byte comparison is folded into immediate compares.
    let flag: &str = std::hint::black_box("--e2e-env");
    for (_, value) in args.iter().zip(args.iter().skip(1)).filter(|(k, _)| k.as_str() == flag) {
        if let Some((k, v)) = value.split_once('=') {
            if k == "EASYLAUNCHER_HOME" || k == "EASYLAUNCHER_E2E_LOG" {
                std::env::set_var(k, v);
            }
        }
    }
}

pub fn run(app: AppHandle) {
    tauri::async_runtime::spawn(async move {
        log(&format!("running {}", app.package_info().version));
        let outcome: Result<(String, bool), String> = async {
            let updater = app.updater().map_err(|e| format!("updater: {e}"))?;
            match updater.check().await.map_err(|e| format!("check: {e}"))? {
                None => Ok(("no update".to_string(), false)),
                Some(update) => {
                    let version = update.version.clone();
                    update.download_and_install(|_, _| {}, || log("downloaded")).await.map_err(|e| format!("install: {e}"))?;
                    Ok((format!("installed {version}"), true))
                }
            }
        }
        .await;
        match outcome {
            Ok((m, restart)) => {
                log(&m);
                if restart {
                    log("restarting");
                    app.request_restart();
                    return;
                }
            }
            Err(e) => log(&format!("error {e}")),
        }
        app.exit(0);
    });
}
