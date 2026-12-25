fn main() {
    let commands = &[
        "platform", "load_state", "save_state", "keep_copy", "programs_found", "launch_shortcut",
        "open_project", "check_device", "export_profiles", "import_profiles", "pick_folder", "pick_program",
        "remote_state", "remote_search", "remote_pair", "remote_unpair", "remote_ask", "remote_diagnose", "remote_upload", "remote_download", "transfer_stop", "transfer_repeat", "transfers_clear", "terminal_open", "terminal_write", "terminal_resize", "terminal_close",
    ];
    tauri_build::try_build(
        tauri_build::Attributes::new().app_manifest(tauri_build::AppManifest::new().commands(commands)),
    )
    .expect("the Tauri build step failed");
}
