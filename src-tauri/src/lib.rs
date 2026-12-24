mod error;
mod launch;
mod log;
mod network;
mod storage;

use error::{AppError, Result, error};
use network::Reach;
use serde::Serialize;
use std::sync::{Mutex, MutexGuard};
use std::time::Duration;
use storage::Storage;
use tauri::{AppHandle, Manager, State};
use tauri_plugin_dialog::DialogExt;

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
            app.manage(App(Mutex::new(Storage { dir })));
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            platform, load_state, save_state, keep_copy, programs_found, launch_shortcut, open_project,
            check_device, export_profiles, import_profiles, pick_folder, pick_program
        ])
        .run(tauri::generate_context!())
        .expect("the window couldn't be opened");
}
