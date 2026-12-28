//! Pictures of the user's own that replace the built-in ones: put for example start.png or
//! store.svg in ~/.local/share/multitool/own. Nothing is missing without them.

use std::path::PathBuf;

pub fn read(name: &str) -> Option<(&'static str, Vec<u8>)> {
    if name.is_empty() || !name.bytes().all(|b| b.is_ascii_lowercase()) {
        return None;
    }
    let folder = PathBuf::from(std::env::var_os("HOME")?).join(".local/share/multitool/own");
    [("svg", "image/svg+xml"), ("png", "image/png")].iter().find_map(|(end, kind)| std::fs::read(folder.join(format!("{name}.{end}"))).ok().filter(|bytes| bytes.len() < 2 * 1024 * 1024).map(|bytes| (*kind, bytes)))
}

/// Which of them stands for which application.
pub fn for_app(id: &str) -> Option<(&'static str, Vec<u8>)> {
    read(match id { "pcmanfm-qt" => "files", "qterminal" => "terminal", "featherpad" => "notes", _ => return None })
}
