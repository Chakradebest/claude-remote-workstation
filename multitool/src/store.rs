//! Assessments, results and the log, as files of this user. Each result carries a checksum,
//! so a report can show that it wasn't changed afterwards.

use crate::assess::Assessment;
use crate::jobs::Kind;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

pub fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |time| time.as_secs())
}
pub fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}
pub fn random<const N: usize>() -> [u8; N] {
    let mut bytes = [0; N];
    getrandom::fill(&mut bytes).expect("Linux always has random numbers");
    bytes
}
pub fn new_id() -> String {
    hex(&random::<8>())
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Record {
    pub id: String,
    pub kind: Kind,
    pub target: String,
    pub assessment: Option<String>,
    pub at: u64,
    pub host: String,
    pub data: Value,
    /// Of `data`, as it is written.
    pub sha256: String,
}
impl Record {
    pub fn is_intact(&self) -> bool {
        serde_json::to_string(&self.data).is_ok_and(|text| hex(&Sha256::digest(text)) == self.sha256)
    }
}

pub struct Store {
    pub dir: PathBuf,
    lock: Mutex<()>,
}

fn write(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let new = path.with_extension("new");
    let _ = fs::remove_file(&new);
    let mut file = OpenOptions::new().write(true).create_new(true).mode(0o600).open(&new)?;
    file.write_all(bytes)?;
    file.sync_all()?;
    fs::rename(new, path)
}

impl Store {
    pub fn open(dir: PathBuf) -> io::Result<Self> {
        for folder in [dir.clone(), dir.join("records"), dir.join("assessments")] {
            fs::DirBuilder::new().recursive(true).mode(0o700).create(folder)?;
        }
        Ok(Self { dir, lock: Mutex::new(()) })
    }
    pub fn usual() -> io::Result<Self> {
        let home = PathBuf::from(std::env::var_os("HOME").ok_or_else(|| io::Error::other("HOME isn't set"))?);
        let data = std::env::var_os("MULTITOOL_DATA").map(PathBuf::from).unwrap_or_else(|| home.join(".local/share/multitool"));
        Self::open(data)
    }
    fn all<T: for<'a> Deserialize<'a>>(&self, folder: &str) -> Vec<T> {
        crate::hardware::folders(self.dir.join(folder)).iter().filter(|path| path.extension().is_some_and(|e| e == "json")).filter_map(|path| serde_json::from_slice(&fs::read(path).ok()?).ok()).collect()
    }
    /// IDs become file names, so they may only be what `new_id` makes.
    fn place(&self, folder: &str, id: &str) -> Option<PathBuf> {
        (id.len() == 16 && id.bytes().all(|b| b.is_ascii_hexdigit())).then(|| self.dir.join(folder).join(format!("{id}.json")))
    }

    pub fn assessments(&self) -> Vec<Assessment> {
        let mut all: Vec<Assessment> = self.all("assessments");
        all.sort_by_key(|a| std::cmp::Reverse(a.created));
        all
    }
    pub fn assessment(&self, id: &str) -> Option<Assessment> {
        serde_json::from_slice(&fs::read(self.place("assessments", id)?).ok()?).ok()
    }
    pub fn save_assessment(&self, assessment: &Assessment) -> Result<(), String> {
        let path = self.place("assessments", &assessment.id).ok_or("The ID isn't valid.")?;
        write(&path, &serde_json::to_vec_pretty(assessment).map_err(|e| e.to_string())?).map_err(|e| e.to_string())
    }

    pub fn keep(&self, kind: Kind, target: &str, assessment: Option<String>, data: &Value) -> Result<String, String> {
        let text = serde_json::to_string(data).map_err(|e| e.to_string())?;
        let record = Record { id: new_id(), kind, target: target.into(), assessment, at: now(), host: crate::hardware::read("/proc/sys/kernel/hostname"), sha256: hex(&Sha256::digest(&text)), data: data.clone() };
        let path = self.place("records", &record.id).expect("a new ID is valid");
        write(&path, &serde_json::to_vec(&record).map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
        Ok(record.id)
    }
    pub fn records(&self) -> Vec<Record> {
        let mut all: Vec<Record> = self.all("records");
        all.sort_by_key(|record| std::cmp::Reverse(record.at));
        all
    }
    pub fn record(&self, id: &str) -> Option<Record> {
        serde_json::from_slice(&fs::read(self.place("records", id)?).ok()?).ok()
    }
    pub fn delete_record(&self, id: &str) -> Result<(), String> {
        fs::remove_file(self.place("records", id).ok_or("The ID isn't valid.")?).map_err(|e| e.to_string())?;
        self.log("deleted a result");
        Ok(())
    }

    pub fn log(&self, text: &str) {
        let _guard = self.lock.lock();
        let path = self.dir.join("log.txt");
        if fs::metadata(&path).is_ok_and(|data| data.len() > 512 * 1024) {
            let _ = fs::rename(&path, self.dir.join("log.old.txt"));
        }
        let clean: String = text.chars().map(|c| if c.is_control() { ' ' } else { c }).collect();
        if let Ok(mut file) = OpenOptions::new().create(true).append(true).mode(0o600).open(path) {
            let _ = writeln!(file, "{} {clean}", now());
        }
    }
    pub fn history(&self) -> Vec<String> {
        let text = fs::read_to_string(self.dir.join("log.txt")).unwrap_or_default();
        text.lines().rev().take(200).map(String::from).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn keeps_results_and_notices_changes() {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::open(dir.path().join("data")).unwrap();
        let id = store.keep(Kind::Wifi, "", None, &json!({ "b": 1.5, "a": [1, "ü"] })).unwrap();
        assert!(store.record(&id).unwrap().is_intact());
        let path = store.place("records", &id).unwrap();
        fs::write(&path, fs::read_to_string(&path).unwrap().replace("1.5", "2.5")).unwrap();
        assert!(!store.record(&id).unwrap().is_intact());
        store.delete_record(&id).unwrap();
        assert!(store.records().is_empty());
    }
    #[test]
    fn ids_cannot_leave_the_folder() {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::open(dir.path().into()).unwrap();
        for bad in ["../../etc/passwd", "", "0123456789abcde/", "0123456789abcdefg"] {
            assert!(store.place("records", bad).is_none(), "{bad}");
        }
    }
}
