//! The data file: written whole, with the previous version kept as a backup.

use crate::error::{Result, error};
use serde::Deserialize;
use serde_json::Value;
use std::fs::{self, File};
use std::io::{ErrorKind, Write};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

pub const MAX_IMPORT: u64 = 5 * 1024 * 1024;

pub struct Storage {
    pub dir: PathBuf,
}

/// The parts of the data that launching and checking need.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Saved {
    pub settings: SavedSettings,
    pub devices: Vec<SavedDevice>,
    pub projects: Vec<SavedProject>,
    pub shortcuts: Vec<SavedShortcut>,
}
#[derive(Deserialize)]
pub struct SavedSettings {
    pub editor: String,
}
#[derive(Deserialize)]
pub struct SavedDevice {
    pub id: String,
    pub address: String,
    pub port: u16,
}
#[derive(Deserialize)]
pub struct SavedProject {
    pub id: String,
    pub folder: String,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedShortcut {
    pub id: String,
    pub program: String,
    pub args: Vec<String>,
    pub device_id: Option<String>,
}

fn version_of(text: &str) -> Option<u64> {
    serde_json::from_str::<Value>(text).ok()?.get("schemaVersion")?.as_u64()
}

impl Storage {
    fn main(&self) -> PathBuf {
        self.dir.join("workstation.json")
    }
    fn backup(&self) -> PathBuf {
        self.dir.join("workstation.backup.json")
    }

    /// `None` means nothing was saved yet. Any other failure is an error, so that
    /// a file that can't be read is never mistaken for a new installation.
    pub fn load(&self, backup: bool) -> Result<Option<String>> {
        let path = if backup { self.backup() } else { self.main() };
        match fs::read(path) {
            Ok(bytes) => Ok(Some(String::from_utf8_lossy(&bytes).into_owned())),
            Err(e) if e.kind() == ErrorKind::NotFound => Ok(None),
            Err(e) => Err(error("load-failed", e)),
        }
    }

    pub fn save(&self, text: &str) -> Result<()> {
        let version = version_of(text).ok_or_else(|| error("save-failed", "The data isn't valid."))?;
        if let Some(old) = self.load(false)?
            && let Some(old_version) = version_of(&old)
        {
            if old_version > version {
                return Err(error("newer-data", old_version));
            }
            if old_version < version {
                let kept = self.dir.join(format!("workstation.v{old_version}.json"));
                write_whole(&kept, &old)?;
            }
            // Only a readable file replaces the backup.
            write_whole(&self.backup(), &old)?;
        }
        write_whole(&self.main(), text)
    }

    /// Sets the current file aside before something in it is lost.
    pub fn keep_copy(&self) -> Result<String> {
        let seconds = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs());
        let name = format!("workstation.kept-{seconds}.json");
        fs::copy(self.main(), self.dir.join(&name)).map_err(|e| error("save-failed", e))?;
        Ok(name)
    }

    pub fn saved(&self) -> Result<Saved> {
        let text = self.load(false)?.ok_or_else(|| error("not-saved", ""))?;
        serde_json::from_str(&text).map_err(|e| error("load-failed", e))
    }
}

/// Writes to a second file first, so a power cut leaves the old or the new one, never half of it.
pub fn write_whole(path: &Path, text: &str) -> Result<()> {
    let write = || -> std::io::Result<()> {
        if let Some(dir) = path.parent() {
            fs::create_dir_all(dir)?;
        }
        let mut name = path.file_name().unwrap_or_default().to_owned();
        name.push(".tmp");
        let temporary = path.with_file_name(name);
        let mut file = File::create(&temporary)?;
        file.write_all(text.as_bytes())?;
        file.sync_all()?;
        drop(file);
        fs::rename(&temporary, path)
    };
    write().map_err(|e| error("save-failed", e))
}

pub fn read_import(path: &Path) -> Result<String> {
    let size = fs::metadata(path).map_err(|e| error("import-failed", e))?.len();
    if size > MAX_IMPORT {
        return Err(error("import-too-big", ""));
    }
    let bytes = fs::read(path).map_err(|e| error("import-failed", e))?;
    String::from_utf8(bytes).map_err(|_| error("import-not-text", ""))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn storage() -> (tempfile::TempDir, Storage) {
        let dir = tempfile::tempdir().unwrap();
        let storage = Storage { dir: dir.path().join("new folder") };
        (dir, storage)
    }

    #[test]
    fn starts_empty_then_survives_a_restart() {
        let (_dir, storage) = storage();
        assert_eq!(storage.load(false), Ok(None));
        storage.save(r#"{"schemaVersion":1,"a":"é"}"#).unwrap();
        let again = Storage { dir: storage.dir.clone() };
        assert_eq!(again.load(false).unwrap().unwrap(), r#"{"schemaVersion":1,"a":"é"}"#);
    }

    #[test]
    fn keeps_the_previous_save_but_never_a_damaged_one() {
        let (_dir, storage) = storage();
        storage.save(r#"{"schemaVersion":1,"n":1}"#).unwrap();
        storage.save(r#"{"schemaVersion":1,"n":2}"#).unwrap();
        assert!(storage.load(true).unwrap().unwrap().contains("\"n\":1"));
        fs::write(storage.main(), "{ half a fi").unwrap();
        storage.save(r#"{"schemaVersion":1,"n":3}"#).unwrap();
        assert!(storage.load(true).unwrap().unwrap().contains("\"n\":1"));
    }

    #[test]
    fn upgrades_keep_the_old_file_and_newer_data_is_refused() {
        let (_dir, storage) = storage();
        storage.save(r#"{"schemaVersion":1}"#).unwrap();
        storage.save(r#"{"schemaVersion":2}"#).unwrap();
        assert!(storage.dir.join("workstation.v1.json").exists());
        assert_eq!(storage.save(r#"{"schemaVersion":1}"#).unwrap_err().code, "newer-data");
        assert!(storage.load(false).unwrap().unwrap().contains('2'));
    }

    #[test]
    fn refuses_to_save_or_import_what_it_cannot_read() {
        let (dir, storage) = storage();
        assert_eq!(storage.save("nonsense").unwrap_err().code, "save-failed");
        let file = dir.path().join("picture.json");
        fs::write(&file, [0xff, 0xfe, 0x00]).unwrap();
        assert_eq!(read_import(&file).unwrap_err().code, "import-not-text");
        File::create(&file).unwrap().set_len(MAX_IMPORT + 1).unwrap();
        assert_eq!(read_import(&file).unwrap_err().code, "import-too-big");
    }
}
