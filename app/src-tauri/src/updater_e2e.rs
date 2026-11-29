//! Test-only (cargo feature `updater-e2e`): checks for an update at start,
//! installs it without any clicks, writes the outcome to the file named by
//! `EASYLAUNCHER_E2E_LOG` and exits. CI's updater end-to-end job uses it;
//! release builds never enable the feature.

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

pub fn run(app: AppHandle) {
    tauri::async_runtime::spawn(async move {
        log(&format!("running {}", app.package_info().version));
        let outcome: Result<String, String> = async {
            let updater = app.updater().map_err(|e| format!("updater: {e}"))?;
            match updater.check().await.map_err(|e| format!("check: {e}"))? {
                None => Ok("no update".to_string()),
                Some(update) => {
                    let version = update.version.clone();
                    update.download_and_install(|_, _| {}, || log("downloaded")).await.map_err(|e| format!("install: {e}"))?;
                    Ok(format!("installed {version}"))
                }
            }
        }
        .await;
        match outcome {
            Ok(m) => log(&m),
            Err(e) => log(&format!("error {e}")),
        }
        app.exit(0);
    });
}
