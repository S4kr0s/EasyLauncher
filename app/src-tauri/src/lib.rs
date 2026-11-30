//! Tauri shell: exposes the core library to the UI as commands and streams
//! progress as `task` events.

use easylauncher_core::accounts::{self, AccountInfo, Accounts, DeviceCode};
use easylauncher_core::library::{HubStatus, InstanceSettings, Launcher, Project, Settings};
use easylauncher_core::manifest::Pack;
use easylauncher_core::manual::{self, Missing, NeedsDownloads};
use easylauncher_core::paths::Paths;
use easylauncher_core::progress::{Event, Reporter};
use easylauncher_core::sync::{self, Op};
use serde::Serialize;
use std::sync::Arc;
use tauri::{AppHandle, Emitter, Manager, State};

mod busy;
mod region;
#[cfg(feature = "updater-e2e")]
mod updater_e2e;

use busy::Busy;

struct App {
    launcher: Launcher,
    /// Project ids with a running task (install/update/game), and whether an
    /// app update is being installed.
    busy: Busy,
    /// The build has an updater configuration (release builds do; dev and PR builds don't).
    updater: bool,
}

type Res<T> = Result<T, String>;

fn err(e: anyhow::Error) -> String {
    format!("{e:#}")
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct TaskEvent {
    project: String,
    event: Event,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct TaskDone {
    project: String,
    kind: String,
    error: Option<String>,
    exit_code: Option<i32>,
    /// Files the player has to fetch in the browser before this can continue.
    needs_downloads: Option<Vec<Missing>>,
}

/// Splits a task error into "needs browser downloads" and a plain message.
fn outcome(e: anyhow::Error) -> (Option<String>, Option<Vec<Missing>>) {
    match e.downcast_ref::<NeedsDownloads>() {
        Some(n) => (None, Some(n.0.clone())),
        None => (Some(err(e)), None),
    }
}

fn reporter(app: &AppHandle, project: &str) -> Reporter {
    let app = app.clone();
    let project = project.to_string();
    Arc::new(move |event| {
        let _ = app.emit("task", TaskEvent { project: project.clone(), event });
    })
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Overview {
    projects: Vec<Project>,
    hubs: Vec<HubStatus>,
    running: Vec<String>,
}

#[tauri::command]
async fn overview(s: State<'_, App>) -> Res<Overview> {
    let (projects, hubs) = s.launcher.projects().await.map_err(err)?;
    let running = s.busy.running();
    Ok(Overview { projects, hubs, running })
}

#[tauri::command]
async fn add_hub(s: State<'_, App>, url: String) -> Res<String> {
    s.launcher.add_hub(&url).await.map(|h| h.name).map_err(err)
}

#[tauri::command]
fn remove_hub(s: State<'_, App>, url: String) -> Res<()> {
    s.launcher.remove_hub(&url).map_err(err)
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Details {
    pack: Pack,
    /// Files that would change on update (0 = up to date).
    changes: usize,
    kept: Vec<String>,
    download_bytes: u64,
    installed_version: Option<String>,
    disabled_optional: Vec<String>,
}

#[tauri::command]
async fn details(s: State<'_, App>, manifest_url: String) -> Res<Details> {
    let (pack, plan) = s.launcher.check(&manifest_url).await.map_err(err)?;
    let st = sync::load_state(&s.launcher.instance_dir(&pack.id)).map_err(err)?;
    Ok(Details {
        changes: plan.ops.iter().filter(|o| o.changes_disk()).count(),
        kept: plan.ops.iter().filter_map(|o| if let Op::KeepPlayer { path } = o { Some(path.clone()) } else { None }).collect(),
        download_bytes: plan.download_bytes,
        installed_version: st.version,
        disabled_optional: st.disabled_optional.into_iter().collect(),
        pack,
    })
}

fn start(s: &State<'_, App>, id: &str) -> Res<()> {
    s.busy.start(id)
}

#[tauri::command]
async fn update(app: AppHandle, s: State<'_, App>, manifest_url: String, id: String) -> Res<()> {
    start(&s, &id)?;
    let launcher = s.launcher.clone();
    let r = reporter(&app, &id);
    let res = launcher.update(&manifest_url, &r).await;
    s.busy.finish(&id);
    let (error, needs_downloads) = res.err().map(outcome).unwrap_or_default();
    // The outcome travels in task-done; an Err from this command means it never started (no task-done follows).
    let _ = app.emit("task-done", TaskDone { project: id, kind: "update".into(), error, exit_code: None, needs_downloads });
    Ok(())
}

/// Updates and starts the game in the background; completion arrives as a
/// `task-done` event.
#[tauri::command]
async fn play(app: AppHandle, s: State<'_, App>, manifest_url: String, id: String) -> Res<()> {
    start(&s, &id)?;
    let launcher = s.launcher.clone();
    let r = reporter(&app, &id);
    let app2 = app.clone();
    tauri::async_runtime::spawn(async move {
        let res = launcher.play(&manifest_url, &id, &r).await;
        let state = app2.state::<App>();
        state.busy.finish(&id);
        let (error, exit_code, needs_downloads) = match res {
            Ok(c) => (None, Some(c), None),
            Err(e) => {
                let (error, needs) = outcome(e);
                (error, None, needs)
            }
        };
        let _ = app2.emit("task-done", TaskDone { project: id, kind: "play".into(), error, exit_code, needs_downloads });
    });
    Ok(())
}

/// Looks in the Downloads folder for the files; returns the sha1s now available.
#[tauri::command]
async fn scan_downloads(s: State<'_, App>, items: Vec<Missing>) -> Res<Vec<String>> {
    let paths = s.launcher.paths.clone();
    tauri::async_runtime::spawn_blocking(move || manual::scan(&paths, &manual::download_dirs(), &items))
        .await
        .map_err(|e| e.to_string())?
        .map_err(err)
}

/// Takes a file the player picked by hand; returns its sha1 if it was one of `items`.
#[tauri::command]
async fn import_download(s: State<'_, App>, path: String, items: Vec<Missing>) -> Res<Option<String>> {
    let paths = s.launcher.paths.clone();
    tauri::async_runtime::spawn_blocking(move || manual::import(&paths, std::path::Path::new(&path), &items))
        .await
        .map_err(|e| e.to_string())?
        .map_err(err)
}

#[tauri::command]
fn set_optional(s: State<'_, App>, id: String, path: String, enabled: bool) -> Res<()> {
    let inst = s.launcher.instance_dir(&id);
    let mut st = sync::load_state(&inst).map_err(err)?;
    if enabled {
        st.disabled_optional.remove(&path);
    } else {
        st.disabled_optional.insert(path);
    }
    sync::save_state(&inst, &st).map_err(err)
}

#[tauri::command]
fn get_settings(s: State<'_, App>) -> Res<Settings> {
    s.launcher.settings().map_err(err)
}

#[tauri::command]
fn save_settings(s: State<'_, App>, settings: Settings) -> Res<()> {
    s.launcher.save_settings(&settings).map_err(err)
}

#[tauri::command]
fn get_instance_settings(s: State<'_, App>, id: String) -> Res<InstanceSettings> {
    s.launcher.instance_settings(&id).map_err(err)
}

#[tauri::command]
fn save_instance_settings(s: State<'_, App>, id: String, settings: InstanceSettings) -> Res<()> {
    s.launcher.save_instance_settings(&id, &settings).map_err(err)
}

#[tauri::command]
fn open_folder(s: State<'_, App>, id: String) -> Res<()> {
    let dir = s.launcher.instance_dir(&id);
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    tauri_plugin_opener::open_path(dir, None::<&str>).map_err(|e| e.to_string())
}

#[tauri::command]
fn open_url(url: String) -> Res<()> {
    if !url.starts_with("https://") {
        return Err("only https links".into());
    }
    tauri_plugin_opener::open_url(url, None::<&str>).map_err(|e| e.to_string())
}

#[tauri::command]
fn uninstall(s: State<'_, App>, id: String) -> Res<()> {
    if s.busy.contains(&id) {
        return Err("stop the game first".into());
    }
    s.launcher.uninstall(&id).map_err(err)
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct AccountsView {
    accounts: Vec<AccountInfo>,
    microsoft_available: bool,
}

#[tauri::command]
fn list_accounts(s: State<'_, App>) -> Res<AccountsView> {
    let a = Accounts::load(&s.launcher.paths).map_err(err)?;
    Ok(AccountsView { accounts: a.info(), microsoft_available: s.launcher.client_id().is_some() })
}

#[tauri::command]
fn add_offline(s: State<'_, App>, name: String) -> Res<()> {
    let mut a = Accounts::load(&s.launcher.paths).map_err(err)?;
    a.upsert(accounts::offline(name.trim()).map_err(err)?);
    a.save(&s.launcher.paths).map_err(err)
}

#[tauri::command]
fn select_account(s: State<'_, App>, id: String) -> Res<()> {
    let mut a = Accounts::load(&s.launcher.paths).map_err(err)?;
    if a.accounts.iter().any(|x| x.id == id) {
        a.active = Some(id);
    }
    a.save(&s.launcher.paths).map_err(err)
}

#[tauri::command]
fn remove_account(s: State<'_, App>, id: String) -> Res<()> {
    let mut a = Accounts::load(&s.launcher.paths).map_err(err)?;
    a.remove(&id);
    a.save(&s.launcher.paths).map_err(err)
}

#[tauri::command]
async fn ms_login_start(s: State<'_, App>) -> Res<DeviceCode> {
    let cid = s.launcher.client_id().ok_or("Microsoft login is not configured in this build")?;
    accounts::ms_start(&s.launcher.http, &cid).await.map_err(err)
}

/// `true` once the account was added.
#[tauri::command]
async fn ms_login_poll(s: State<'_, App>, device_code: String) -> Res<bool> {
    let cid = s.launcher.client_id().ok_or("Microsoft login is not configured")?;
    match accounts::ms_poll(&s.launcher.http, &cid, &device_code).await.map_err(err)? {
        None => Ok(false),
        Some(acc) => {
            let mut a = Accounts::load(&s.launcher.paths).map_err(err)?;
            a.upsert(acc);
            a.save(&s.launcher.paths).map_err(err)?;
            Ok(true)
        }
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct UpdaterInfo {
    available: bool,
    /// On Windows the installer takes over and closes the app; on macOS the
    /// app replaces itself and restarts.
    closes_app: bool,
}

#[tauri::command]
fn updater_info(s: State<'_, App>) -> UpdaterInfo {
    UpdaterInfo { available: s.updater, closes_app: cfg!(windows) }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct AppInfo {
    version: &'static str,
    /// BCP 47 tag of the system's first preferred language, e.g. "de-DE".
    locale: String,
    /// The regional format for numbers, which may differ from the language (English with German formats).
    format_locale: Option<String>,
    /// The user's own decimal and grouping symbols, when they override the format locale's.
    number_symbols: Option<region::NumberSymbols>,
}

/// The version comes from the Cargo workspace, the one place it is set.
#[tauri::command]
fn app_info() -> AppInfo {
    AppInfo {
        version: env!("CARGO_PKG_VERSION"),
        locale: sys_locale::get_locale().unwrap_or_else(|| "en".into()),
        format_locale: region::format_locale(),
        number_symbols: region::number_symbols(),
    }
}

/// Reserves the app for installing an update; fails while a game or install runs.
#[tauri::command]
fn begin_app_update(s: State<'_, App>) -> Res<()> {
    if !s.updater {
        return Err("Updates are not available in this build.".into());
    }
    s.busy.begin_update()
}

#[tauri::command]
fn end_app_update(s: State<'_, App>) {
    s.busy.end_update();
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    #[cfg(feature = "updater-e2e")]
    updater_e2e::env_from_args();
    let root = Paths::default_root();
    let busy = Busy::with_lock_file(root.join("busy.lock"));
    let launcher = Launcher::new(Paths::new(root));
    let context = tauri::generate_context!();
    // Release builds get `plugins.updater` (public key, endpoint) from the CI
    // config overlay; builds without it have no updater at all.
    let updater = context.config().plugins.0.contains_key("updater");
    // One EasyLauncher at a time (registered first, as the plugin requires): a second launch only
    // brings the first window forward. The busy lock file still guards updates if two start at once.
    let mut builder = tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            if let Some(w) = app.get_webview_window("main") {
                let _ = w.unminimize();
                let _ = w.show();
                let _ = w.set_focus();
            }
        }))
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_process::init());
    if updater {
        builder = builder.plugin(tauri_plugin_updater::Builder::new().build());
    }
    builder
        .manage(App { launcher, busy, updater })
        .setup(|_app| {
            #[cfg(feature = "updater-e2e")]
            updater_e2e::run(_app.handle().clone());
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            overview,
            add_hub,
            remove_hub,
            details,
            update,
            play,
            set_optional,
            scan_downloads,
            import_download,
            get_settings,
            save_settings,
            get_instance_settings,
            save_instance_settings,
            open_folder,
            open_url,
            uninstall,
            list_accounts,
            add_offline,
            select_account,
            remove_account,
            ms_login_start,
            ms_login_poll,
            app_info,
            updater_info,
            begin_app_update,
            end_app_update
        ])
        .run(context)
        .expect("error while running EasyLauncher");
}
