//! Test-only (`updater-e2e` feature): unattended update check/install + restart hook for CI.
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

pub fn env_from_args() {
    let args: Vec<String> = std::env::args().collect();
    // Keep "--e2e-env" as literal bytes in the binary for scripts/e2e-hook.sh.
    let flag: &str = std::hint::black_box("--e2e-env");
    for (_, val) in args.iter().zip(args.iter().skip(1)).filter(|(k, _)| k.as_str() == flag) {
        if let Some((k, v)) = val.split_once('=') {
            if matches!(k, "EASYLAUNCHER_HOME" | "EASYLAUNCHER_E2E_LOG") { std::env::set_var(k, v); }
        }
    }
}

pub fn run(app: AppHandle) {
    tauri::async_runtime::spawn(async move {
        log(&format!("running {}", app.package_info().version));
        let outcome: Result<(String, bool), String> = async {
            match app.updater().map_err(|e| format!("updater: {e}"))?.check().await.map_err(|e| format!("check: {e}"))? {
                None => Ok(("no update".into(), false)),
                Some(u) => {
                    let v = u.version.clone();
                    u.download_and_install(|_, _| {}, || log("downloaded")).await.map_err(|e| format!("install: {e}"))?;
                    Ok((format!("installed {v}"), true))
                }
            }
        }.await;
        match outcome {
            Ok((m, true)) => { log(&m); log("restarting"); app.request_restart(); return; }
            Ok((m, false)) => log(&m),
            Err(e) => log(&format!("error {e}")),
        }
        app.exit(0);
    });
}
