mod error;
mod launch;
mod log;
mod network;
mod remote;
mod storage;

use error::{AppError, Result, error};
use network::Reach;
use remote::Remote;
use serde::Serialize;
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;
use storage::Storage;
use tauri::ipc::{Channel, InvokeResponseBody};
use tauri::{AppHandle, Manager, State};
use tauri_plugin_dialog::DialogExt;
use workstation_link::message::{Reply, Request, TerminalSize};

/// One lock for the data file, because commands run at the same time.
struct App(Mutex<Storage>);

impl App {
    fn storage(&self) -> MutexGuard<'_, Storage> {
        self.0.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
    }
    fn logged<T>(&self, event: &str, result: Result<T>) -> Result<T> {
        let outcome = result.as_ref().map_or_else(|e: &AppError| e.code, |_| "ok");
        log::write(&self.storage().dir, event, outcome);
        result
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Platform {
    os: &'static str,
    data_dir: String,
    version: String,
}

#[tauri::command]
fn platform(app: AppHandle, state: State<App>) -> Platform {
    Platform {
        os: std::env::consts::OS,
        data_dir: state.storage().dir.display().to_string(),
        version: app.package_info().version.to_string(),
    }
}

#[tauri::command(async)]
fn load_state(state: State<App>, backup: bool) -> Result<Option<String>> {
    let result = state.storage().load(backup);
    state.logged(if backup { "load-backup" } else { "load" }, result)
}

#[tauri::command(async)]
fn save_state(state: State<App>, text: String) -> Result<()> {
    let result = state.storage().save(&text);
    if result.is_err() { state.logged("save", result) } else { result }
}

#[tauri::command(async)]
fn keep_copy(state: State<App>) -> Result<String> {
    let result = state.storage().keep_copy();
    state.logged("keep-copy", result)
}

#[tauri::command(async)]
fn programs_found(programs: Vec<String>) -> Vec<bool> {
    programs.iter().map(|program| launch::find(program).is_some()).collect()
}

#[tauri::command(async)]
fn launch_shortcut(state: State<App>, id: String) -> Result<()> {
    let saved = state.storage().saved();
    state.logged("launch", saved.and_then(|saved| launch::shortcut(&saved, &id)))
}

#[tauri::command(async)]
fn open_project(state: State<App>, id: String, in_editor: bool) -> Result<()> {
    let saved = state.storage().saved();
    let event = if in_editor { "open-in-editor" } else { "show-folder" };
    state.logged(event, saved.and_then(|saved| launch::project(&saved, &id, in_editor)))
}

#[tauri::command(async)]
fn check_device(state: State<App>, id: String) -> Result<Reach> {
    // The lock is released before the network is asked.
    let saved = state.storage().saved()?;
    let device = saved.devices.iter().find(|d| d.id == id).ok_or_else(|| error("not-saved", ""))?;
    if !launch::is_address(&device.address) {
        return Err(error("no-address", ""));
    }
    Ok(network::check(&device.address, device.port, Duration::from_millis(2500)))
}

/// Returns the file's name, or nothing if the user cancelled.
#[tauri::command(async)]
fn export_profiles(app: AppHandle, state: State<App>, text: String) -> Result<Option<String>> {
    let chosen = app.dialog().file().add_filter("Profiles", &["json"]).set_file_name("workstation-profiles.json").blocking_save_file();
    let Some(path) = chosen.and_then(|file| file.into_path().ok()) else { return Ok(None) };
    let name = path.file_name().map(|name| name.to_string_lossy().into_owned());
    state.logged("export", storage::write_whole(&path, &text).map(|()| name))
}

#[tauri::command(async)]
fn import_profiles(app: AppHandle, state: State<App>) -> Result<Option<String>> {
    let chosen = app.dialog().file().add_filter("Profiles", &["json"]).blocking_pick_file();
    let Some(path) = chosen.and_then(|file| file.into_path().ok()) else { return Ok(None) };
    state.logged("import", storage::read_import(&path).map(Some))
}

#[tauri::command(async)]
fn pick_folder(app: AppHandle) -> Option<String> {
    let folder = app.dialog().file().blocking_pick_folder()?.into_path().ok()?;
    Some(folder.display().to_string())
}

#[tauri::command(async)]
fn pick_program(app: AppHandle) -> Option<String> {
    let mut dialog = app.dialog().file();
    if cfg!(windows) {
        dialog = dialog.add_filter("Programs", &["exe", "cmd", "bat"]);
    }
    Some(dialog.blocking_pick_file()?.into_path().ok()?.display().to_string())
}

#[tauri::command]
fn remote_state(remote: State<Arc<Remote>>) -> remote::Snapshot {
    remote.snapshot()
}

#[tauri::command]
fn remote_search(remote: State<Arc<Remote>>, ethernet: bool, wifi: bool) {
    remote.set_search(ethernet, wifi);
}

#[tauri::command(async)]
fn remote_pair(state: State<App>, remote: State<Arc<Remote>>, key: String, code: String, device_id: String) -> Result<Reply> {
    state.logged("pair", remote.pair(&key, &code, &device_id))
}

#[tauri::command(async)]
fn remote_unpair(state: State<App>, remote: State<Arc<Remote>>, device_id: String) -> Result<bool> {
    state.logged("unpair", remote.unpair(&device_id))
}

#[tauri::command(async)]
fn remote_ask(state: State<App>, remote: State<Arc<Remote>>, device_id: String, request: Request) -> Result<Reply> {
    let event = match request {
        Request::Reboot => "restart-device",
        Request::RestartAgent => "restart-agent",
        _ => return remote.ask(&device_id, &request),
    };
    state.logged(event, remote.ask(&device_id, &request))
}

#[tauri::command(async)]
fn remote_diagnose(remote: State<Arc<Remote>>, device_id: String) -> Vec<remote::Step> {
    remote.diagnose(&device_id)
}

/// Automated tests can't use the system's file window. Builds for users don't have this.
fn test_choice() -> Option<std::path::PathBuf> {
    if cfg!(debug_assertions) { std::env::var_os("WORKSTATION_TEST_FILE").map(Into::into) } else { None }
}

/// The files are chosen here and not by the interface, which can't name one itself.
#[tauri::command(async)]
fn remote_upload(app: AppHandle, remote: State<Arc<Remote>>, device_id: String, folder: String) -> usize {
    let files = test_choice().map(|file| vec![file]).unwrap_or_else(|| {
        let files = app.dialog().file().blocking_pick_files().unwrap_or_default();
        files.into_iter().filter_map(|file| file.into_path().ok()).collect()
    });
    for from in &files {
        let name = from.file_name().unwrap_or_default().to_string_lossy().into_owned();
        let to = format!("{}/{name}", folder.trim_end_matches('/'));
        remote.transfer(&device_id, name, remote::Job::Upload { from: from.clone(), to }, false);
    }
    files.len()
}

#[tauri::command(async)]
fn remote_download(app: AppHandle, remote: State<Arc<Remote>>, device_id: String, path: String, size: u64, modified: u64) -> bool {
    let mut dialog = app.dialog().file();
    if let Ok(downloads) = app.path().download_dir() {
        dialog = dialog.set_directory(downloads);
    }
    let chosen = test_choice().and_then(|file| Some(file.parent()?.to_path_buf()));
    let Some(folder) = chosen.or_else(|| dialog.blocking_pick_folder()?.into_path().ok()) else { return false };
    let name = path.rsplit('/').next().unwrap_or_default().to_string();
    remote.transfer(&device_id, name, remote::Job::Download { from: path, size, modified, folder }, false);
    true
}

#[tauri::command]
fn transfer_stop(remote: State<Arc<Remote>>, id: u64) {
    remote.stop_transfer(id);
}
#[tauri::command]
fn transfer_repeat(remote: State<Arc<Remote>>, id: u64, replace: bool) -> Result<()> {
    remote.repeat_transfer(id, replace)
}
#[tauri::command]
fn transfers_clear(remote: State<Arc<Remote>>) {
    remote.clear_transfers();
}

#[tauri::command(async)]
fn terminal_open(state: State<App>, remote: State<Arc<Remote>>, device_id: String, size: TerminalSize, window: Channel<InvokeResponseBody>) -> Result<u64> {
    state.logged("terminal", remote.open_terminal(&device_id, size, window))
}
#[tauri::command(async)]
fn terminal_write(remote: State<Arc<Remote>>, id: u64, text: String) -> Result<()> {
    remote.terminals.write(id, text.as_bytes())
}
#[tauri::command(async)]
fn terminal_resize(remote: State<Arc<Remote>>, id: u64, size: TerminalSize) -> Result<()> {
    remote.terminals.resize(id, size)
}
#[tauri::command(async)]
fn terminal_close(remote: State<Arc<Remote>>, id: u64) {
    remote.close_terminal(id);
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let mut builder = tauri::Builder::default();
    // Two windows would overwrite each other's changes. Tests use their own folder.
    let test_dir = std::env::var_os("WORKSTATION_DATA_DIR");
    if test_dir.is_none() {
        builder = builder.plugin(tauri_plugin_single_instance::init(|app, _, _| {
            if let Some(window) = app.get_webview_window("main") {
                let _ = window.unminimize();
                let _ = window.set_focus();
            }
        }));
    }
    builder
        .plugin(tauri_plugin_dialog::init())
        .setup(move |app| {
            let dir = match test_dir {
                Some(dir) => dir.into(),
                None => app.path().app_data_dir()?,
            };
            std::fs::create_dir_all(&dir)?;
            log::write(&dir, "start", env!("CARGO_PKG_VERSION"));
            app.manage(Remote::start(app.handle().clone(), &dir));
            app.manage(App(Mutex::new(Storage { dir })));
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            platform, load_state, save_state, keep_copy, programs_found, launch_shortcut, open_project,
            check_device, export_profiles, import_profiles, pick_folder, pick_program,
            remote_state, remote_search, remote_pair, remote_unpair, remote_ask, remote_diagnose, remote_upload,
            remote_download, transfer_stop, transfer_repeat, transfers_clear,
            terminal_open, terminal_write, terminal_resize, terminal_close
        ])
        .run(tauri::generate_context!())
        .expect("the window couldn't be opened");
}
