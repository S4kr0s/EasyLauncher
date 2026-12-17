//! Tauri shell: exposes the core library as commands and streams progress as `task` events.
use easylauncher_core::accounts::{self, AccountInfo, Accounts, DeviceCode};
use easylauncher_core::library::{HubStatus, InstanceSettings, Launcher, Project, Settings};
use easylauncher_core::manifest::Pack;
use easylauncher_core::manual::{self, Missing, NeedsDownloads};
use easylauncher_core::paths::Paths;
use easylauncher_core::progress::{Event, Reporter};
use easylauncher_core::sync::{self, Op};
use serde::Serialize;
use std::sync::{Arc, Mutex, OnceLock};
use tauri::{AppHandle, Emitter, Manager, State};

mod busy;
mod region;
#[cfg(feature = "updater-e2e")]
mod updater_e2e;

use busy::{Busy, BusyGuard};

struct App { launcher: Launcher, scanner: Arc<Mutex<manual::Scanner>>, busy: Arc<Busy>, updater: bool }
type Res<T> = Result<T, String>;
fn err(e: anyhow::Error) -> String { format!("{e:#}") }
async fn spawn_disk<T: Send + 'static>(f: impl FnOnce() -> anyhow::Result<T> + Send + 'static) -> Res<T> {
    tauri::async_runtime::spawn_blocking(f).await.map_err(|e| e.to_string())?.map_err(err)
}
async fn disk<T: Send + 'static>(s: &App, f: impl FnOnce(Launcher) -> anyhow::Result<T> + Send + 'static) -> Res<T> {
    let l = s.launcher.clone();
    spawn_disk(move || f(l)).await
}

#[derive(Clone, Serialize)] #[serde(rename_all = "camelCase")]
struct TaskEvent { project: String, event: Event }
#[derive(Clone, Serialize)] #[serde(rename_all = "camelCase")]
struct TaskDone { project: String, kind: String, error: Option<String>, exit_code: Option<i32>, needs_downloads: Option<Vec<Missing>> }
#[derive(Serialize)] #[serde(rename_all = "camelCase")]
struct Overview { projects: Vec<Project>, hubs: Vec<HubStatus>, running: Vec<String> }
#[derive(Serialize)] #[serde(rename_all = "camelCase")]
struct Details { pack: Pack, changes: usize, kept: Vec<String>, download_bytes: u64, installed_version: Option<String>, disabled_optional: Vec<String> }
#[derive(Serialize)] #[serde(rename_all = "camelCase")]
struct AccountsView { accounts: Vec<AccountInfo>, microsoft_available: bool }
#[derive(Serialize)] #[serde(rename_all = "camelCase")]
struct UpdaterInfo { available: bool, closes_app: bool }
#[derive(Clone, Serialize)] #[serde(rename_all = "camelCase")]
struct AppInfo { version: &'static str, locale: String, format_locale: Option<String>, number_symbols: Option<region::NumberSymbols> }

async fn run_task(app: AppHandle, id: String, url: String, play: bool, guard: BusyGuard) {
    let s = app.state::<App>();
    let (app2, id2) = (app.clone(), id.clone());
    let r: Reporter = Arc::new(move |event| { let _ = app2.emit("task", TaskEvent { project: id2.clone(), event }); });
    let result = if play { s.launcher.play(&url, &id, &r).await.map(Some) } else { s.launcher.update_project(&url, Some(&id), &r).await.map(|_| None) };
    drop(guard);
    let (exit_code, error, needs_downloads) = match result {
        Ok(code) => (code, None, None),
        Err(e) => match e.downcast_ref::<NeedsDownloads>() { Some(n) => (None, None, Some(n.0.clone())), None => (None, Some(err(e)), None) },
    };
    let _ = app.emit("task-done", TaskDone { project: id, kind: if play { "play" } else { "update" }.into(), error, exit_code, needs_downloads });
}

async fn edit_accounts(s: &App, edit: impl FnOnce(&mut Accounts) + Send + 'static) -> Res<()> {
    disk(s, move |l| {
        static EDIT: Mutex<()> = Mutex::new(());
        let _g = EDIT.lock().unwrap_or_else(|e| e.into_inner());
        let mut a = Accounts::load(&l.paths)?;
        edit(&mut a);
        a.save(&l.paths)
    }).await
}

#[tauri::command] async fn overview(s: State<'_, App>) -> Res<Overview> { let (projects, hubs) = s.launcher.projects().await.map_err(err)?; Ok(Overview { projects, hubs, running: s.busy.running() }) }
#[tauri::command] async fn add_hub(s: State<'_, App>, url: String) -> Res<String> { s.launcher.add_hub(&url).await.map(|h| h.name).map_err(err) }
#[tauri::command] async fn remove_hub(s: State<'_, App>, url: String) -> Res<()> { disk(&s, move |l| l.remove_hub(&url)).await }
#[tauri::command] async fn details(s: State<'_, App>, manifest_url: String) -> Res<Details> {
    let (pack, plan, st) = s.launcher.check_with_state(&manifest_url).await.map_err(err)?;
    Ok(Details {
        changes: plan.ops.iter().filter(|o| o.changes_disk()).count(),
        kept: plan.ops.iter().filter_map(|o| match o { Op::KeepPlayer { path } => Some(path.clone()), _ => None }).collect(),
        download_bytes: plan.download_bytes, installed_version: st.version, disabled_optional: st.disabled_optional.into_iter().collect(), pack,
    })
}
#[tauri::command] async fn update(app: AppHandle, s: State<'_, App>, manifest_url: String, id: String) -> Res<()> { let g = s.busy.guard(&id, "already running")?; run_task(app, id, manifest_url, false, g).await; Ok(()) }
#[tauri::command] async fn play(app: AppHandle, s: State<'_, App>, manifest_url: String, id: String) -> Res<()> { let g = s.busy.guard(&id, "already running")?; tauri::async_runtime::spawn(run_task(app, id, manifest_url, true, g)); Ok(()) }
#[tauri::command] async fn scan_downloads(s: State<'_, App>, items: Vec<Missing>) -> Res<Vec<String>> {
    let (paths, scanner) = (s.launcher.paths.clone(), s.scanner.clone());
    spawn_disk(move || scanner.lock().unwrap_or_else(|e| e.into_inner()).scan(&paths, &manual::download_dirs(), &items)).await
}
#[tauri::command] async fn import_download(s: State<'_, App>, path: String, items: Vec<Missing>) -> Res<Option<String>> {
    let paths = s.launcher.paths.clone();
    spawn_disk(move || manual::import(&paths, std::path::Path::new(&path), &items)).await
}
#[tauri::command] async fn set_optional(s: State<'_, App>, id: String, path: String, enabled: bool) -> Res<()> {
    disk(&s, move |l| {
        static EDIT: Mutex<()> = Mutex::new(());
        let _g = EDIT.lock().unwrap_or_else(|e| e.into_inner());
        let inst = l.instance_dir(&id)?;
        let mut st = sync::load_state(&inst)?;
        if enabled { st.disabled_optional.remove(&path); } else { st.disabled_optional.insert(path); }
        sync::save_state(&inst, &st)
    }).await
}
#[tauri::command] async fn get_settings(s: State<'_, App>) -> Res<Settings> { disk(&s, |l| l.settings()).await }
#[tauri::command] async fn save_settings(s: State<'_, App>, settings: Settings) -> Res<()> { disk(&s, move |l| l.save_settings(&settings)).await }
#[tauri::command] async fn get_instance_settings(s: State<'_, App>, id: String) -> Res<InstanceSettings> { disk(&s, move |l| l.instance_settings(&id)).await }
#[tauri::command] async fn save_instance_settings(s: State<'_, App>, id: String, settings: InstanceSettings) -> Res<()> { disk(&s, move |l| l.save_instance_settings(&id, &settings)).await }
#[tauri::command] async fn open_folder(s: State<'_, App>, id: String) -> Res<()> {
    let dir = s.launcher.instance_dir(&id).map_err(err)?;
    tokio::fs::create_dir_all(&dir).await.map_err(|e| e.to_string())?;
    tauri_plugin_opener::open_path(dir, None::<&str>).map_err(|e| e.to_string())
}
#[tauri::command] fn open_url(url: String) -> Res<()> {
    if !url.starts_with("https://") { return Err("only https links".into()); }
    tauri_plugin_opener::open_url(url, None::<&str>).map_err(|e| e.to_string())
}
#[tauri::command] async fn uninstall(s: State<'_, App>, id: String) -> Res<()> { let _g = s.busy.guard(&id, "stop the game first")?; disk(&s, move |l| l.uninstall(&id)).await }
#[tauri::command] async fn list_accounts(s: State<'_, App>) -> Res<AccountsView> { disk(&s, |l| Ok(AccountsView { accounts: Accounts::load(&l.paths)?.info(), microsoft_available: l.client_id().is_some() })).await }
#[tauri::command] async fn add_offline(s: State<'_, App>, name: String) -> Res<()> { let acc = accounts::offline(name.trim()).map_err(err)?; edit_accounts(&s, move |a| a.upsert(acc)).await }
#[tauri::command] async fn select_account(s: State<'_, App>, id: String) -> Res<()> { edit_accounts(&s, move |a| if a.accounts.iter().any(|x| x.id == id) { a.active = Some(id); }).await }
#[tauri::command] async fn remove_account(s: State<'_, App>, id: String) -> Res<()> { edit_accounts(&s, move |a| a.remove(&id)).await }
#[tauri::command] async fn ms_login_start(s: State<'_, App>) -> Res<DeviceCode> {
    let cid = s.launcher.client_id().ok_or("Microsoft login is not configured in this build")?;
    accounts::ms_start(&s.launcher.http, &cid).await.map_err(err)
}
#[tauri::command] async fn ms_login_poll(s: State<'_, App>, device_code: String) -> Res<bool> {
    let cid = s.launcher.client_id().ok_or("Microsoft login is not configured")?;
    match accounts::ms_poll(&s.launcher.http, &cid, &device_code).await.map_err(err)? {
        None => Ok(false),
        Some(acc) => { edit_accounts(&s, move |a| a.upsert(acc)).await?; Ok(true) }
    }
}
#[tauri::command] fn updater_info(s: State<'_, App>) -> UpdaterInfo { UpdaterInfo { available: s.updater, closes_app: cfg!(windows) } }
#[tauri::command] async fn app_info() -> Res<AppInfo> {
    static INFO: OnceLock<AppInfo> = OnceLock::new();
    spawn_disk(|| Ok(INFO.get_or_init(|| AppInfo {
        version: env!("CARGO_PKG_VERSION"), locale: sys_locale::get_locale().unwrap_or_else(|| "en".into()),
        format_locale: region::format_locale(), number_symbols: region::number_symbols(),
    }).clone())).await
}
#[tauri::command] fn begin_app_update(s: State<'_, App>) -> Res<()> { if !s.updater { return Err("Updates are not available in this build.".into()); } s.busy.begin_update() }
#[tauri::command] fn end_app_update(s: State<'_, App>) { s.busy.end_update(); }

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    #[cfg(feature = "updater-e2e")]
    updater_e2e::env_from_args();
    let root = Paths::default_root();
    let busy = Arc::new(Busy::with_lock_file(root.join("busy.lock")));
    let launcher = Launcher::new(Paths::new(root));
    let context = tauri::generate_context!();
    let updater = context.config().plugins.0.contains_key("updater");
    let mut builder = tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _, _| {
            if let Some(w) = app.get_webview_window("main") { let _ = (w.unminimize(), w.show(), w.set_focus()); }
        }))
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_process::init());
    if updater { builder = builder.plugin(tauri_plugin_updater::Builder::new().build()); }
    if let Err(e) = builder
        .manage(App { launcher, busy, updater, scanner: Default::default() })
        .setup(|_app| { #[cfg(feature = "updater-e2e")] updater_e2e::run(_app.handle().clone()); Ok(()) })
        .invoke_handler(tauri::generate_handler![
            overview, add_hub, remove_hub, details, update, play, set_optional, scan_downloads, import_download,
            get_settings, save_settings, get_instance_settings, save_instance_settings, open_folder, open_url,
            uninstall, list_accounts, add_offline, select_account, remove_account, ms_login_start, ms_login_poll,
            app_info, updater_info, begin_app_update, end_app_update
        ])
        .run(context)
    {
        eprintln!("error while running EasyLauncher: {e}");
        std::process::exit(1);
    }
}
