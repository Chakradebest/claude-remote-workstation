fn main() {
    let commands = &[
        "platform", "load_state", "save_state", "keep_copy", "programs_found", "launch_shortcut",
        "open_project", "check_device", "export_profiles", "import_profiles", "pick_folder", "pick_program",
    ];
    tauri_build::try_build(
        tauri_build::Attributes::new().app_manifest(tauri_build::AppManifest::new().commands(commands)),
    )
    .expect("the Tauri build step failed");
}
