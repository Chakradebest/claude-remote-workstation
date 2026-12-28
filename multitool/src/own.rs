//! The pictures of HackOS, and the user's own that replace them: put for example start.png or
//! flag.svg in ~/.local/share/multitool/own.

use std::path::PathBuf;

pub fn read(name: &str) -> Option<(&'static str, Vec<u8>)> {
    if name.is_empty() || !name.bytes().all(|b| b.is_ascii_lowercase()) {
        return None;
    }
    let folders = [PathBuf::from(std::env::var_os("HOME")?).join(".local/share/multitool/own"), "/usr/share/multitool-os/icons".into()];
    folders.iter().flat_map(|folder| [(folder, "svg", "image/svg+xml"), (folder, "png", "image/png")]).find_map(|(folder, end, kind)| std::fs::read(folder.join(format!("{name}.{end}"))).ok().filter(|bytes| bytes.len() < 2 * 1024 * 1024).map(|bytes| (kind, bytes)))
}

fn look_file() -> Option<PathBuf> {
    Some(PathBuf::from(std::env::var_os("HOME")?).join(".local/share/multitool/look.json"))
}
/// Theme and wallpaper. Kept in a file as well as in the window, so they can go to another computer.
pub fn look() -> serde_json::Value {
    look_file().and_then(|path| std::fs::read(path).ok()).and_then(|bytes| serde_json::from_slice(&bytes).ok()).filter(serde_json::Value::is_object).unwrap_or_default()
}
pub fn set_look(look: &serde_json::Value) -> Result<(), String> {
    let text = look.to_string();
    if !look.is_object() || text.len() > 4096 {
        return Err("This isn't a look.".into());
    }
    let path = look_file().ok_or("There is no home folder.")?;
    std::fs::create_dir_all(path.parent().expect("a folder")).and_then(|()| std::fs::write(path, text)).map_err(|e| e.to_string())
}

/// Which of them stands for which application.
pub fn for_app(id: &str) -> Option<(&'static str, Vec<u8>)> {
    read(match id { "pcmanfm-qt" => "files", "qterminal" => "terminal", "featherpad" => "notes", _ => return None })
}
