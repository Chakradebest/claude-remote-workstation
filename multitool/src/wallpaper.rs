//! Pictures for the home screen, from the folder Wallpapers in the user's Pictures.

use std::fs;
use std::path::PathBuf;

fn folder() -> PathBuf {
    PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join("Pictures/Wallpapers")
}
fn kind(name: &str) -> Option<&'static str> {
    match name.rsplit('.').next()?.to_ascii_lowercase().as_str() { "jpg" | "jpeg" => Some("image/jpeg"), "png" => Some("image/png"), "webp" => Some("image/webp"), _ => None }
}
pub fn list() -> Vec<String> {
    let mut all: Vec<String> = fs::read_dir(folder()).into_iter().flatten().flatten().filter(|entry| entry.path().is_file()).filter_map(|entry| entry.file_name().into_string().ok()).filter(|name| !name.starts_with('.') && kind(name).is_some()).collect();
    // win2 before win10.
    all.sort_by_key(|name| (name.trim_end_matches(|c: char| c != '.').len(), name.to_lowercase()));
    all
}
/// Only what the list shows, so a name can't lead out of the folder.
pub fn read(name: &str) -> Option<(&'static str, Vec<u8>)> {
    let name = list().into_iter().find(|item| item == name)?;
    let path = folder().join(&name);
    (fs::metadata(&path).ok()?.len() < 12 * 1024 * 1024).then(|| Some((kind(&name)?, fs::read(path).ok()?)))?
}
