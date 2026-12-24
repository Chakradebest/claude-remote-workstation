//! A short log: what happened and whether it worked. Names, addresses, folders and
//! options are never written, so the file is safe to share.

use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::Path;
use time::{OffsetDateTime, format_description::well_known::Rfc3339};

const MAX_SIZE: u64 = 256 * 1024;

pub fn write(dir: &Path, event: &str, outcome: &str) {
    let path = dir.join("workstation.log");
    if fs::metadata(&path).is_ok_and(|m| m.len() > MAX_SIZE) {
        let _ = fs::rename(&path, dir.join("workstation.old.log"));
    }
    let now = OffsetDateTime::now_utc().replace_nanosecond(0).ok().and_then(|t| t.format(&Rfc3339).ok()).unwrap_or_default();
    // A log that can't be written must not stop the app.
    if let Ok(mut file) = OpenOptions::new().create(true).append(true).open(path) {
        let _ = writeln!(file, "{now} {event} {outcome}");
    }
}
