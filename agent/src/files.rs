//! Files in the user's home folder. The limit prevents accidents: someone who may open a
//! terminal can reach everything the user can.

use crate::server::problem;
use nix::fcntl::{Flock, FlockArg};
use sha2::{Digest, Sha256};
use std::fs::{self, File, OpenOptions};
use std::io::{self, Read, Seek, SeekFrom, Write};
use std::os::unix::fs::MetadataExt;
use std::path::{Component, Path, PathBuf};
use std::time::Duration;
use workstation_link::channel::{CHUNK, Frame, Secure};
use workstation_link::hex;
use workstation_link::message::{Entry, Reply};

const MAX_ENTRIES: usize = 5000;
const KEEP_FREE: u64 = 200 * 1024 * 1024;

pub fn home() -> PathBuf {
    let home = std::env::var_os("HOME").map_or_else(|| "/nonexistent".into(), PathBuf::from);
    home.canonicalize().unwrap_or(home)
}

fn explain(e: &io::Error) -> Reply {
    problem(match e.kind() {
        io::ErrorKind::NotFound => "not-found",
        io::ErrorKind::PermissionDenied => "not-allowed",
        io::ErrorKind::StorageFull => "no-space",
        _ => "failed",
    }, e)
}

/// An existing file or folder, with links followed, inside the home folder.
fn existing(path: &str) -> Result<PathBuf, Reply> {
    let home = home();
    let full = home.join(path).canonicalize().map_err(|e| explain(&e))?;
    if full.starts_with(&home) { Ok(full) } else { Err(problem("outside-home", "")) }
}
/// Something that may not exist yet, in an existing folder.
fn planned(path: &str) -> Result<PathBuf, Reply> {
    let path = Path::new(path);
    let (Some(folder), Some(Component::Normal(name))) = (path.parent(), path.components().next_back()) else {
        return Err(problem("bad-name", ""));
    };
    Ok(existing(folder.to_str().unwrap_or("."))?.join(name))
}

pub fn list(path: &str) -> Reply {
    let folder = match existing(path) {
        Ok(folder) => folder,
        Err(reply) => return reply,
    };
    let found = match fs::read_dir(&folder) {
        Ok(found) => found,
        Err(e) => return explain(&e),
    };
    let mut entries: Vec<Entry> = found
        .flatten()
        .filter_map(|item| {
            let name = item.file_name().into_string().ok()?;
            // Follows links, so a link to a folder opens like one.
            let data = fs::metadata(item.path()).or_else(|_| item.metadata()).ok()?;
            Some(Entry { name, folder: data.is_dir(), size: data.len(), modified: data.mtime().max(0) as u64 })
        })
        .take(MAX_ENTRIES + 1)
        .collect();
    let cut = entries.len() > MAX_ENTRIES;
    entries.truncate(MAX_ENTRIES);
    entries.sort_by_key(|entry| (!entry.folder, entry.name.to_lowercase()));
    let parent = folder.parent().filter(|_| folder != home()).map(|parent| parent.display().to_string());
    Reply::List { path: folder.display().to_string(), parent, entries, cut }
}

pub fn make_folder(path: &str) -> Reply {
    match planned(path).map(fs::create_dir) {
        Ok(Ok(())) => Reply::Done,
        Ok(Err(e)) if e.kind() == io::ErrorKind::AlreadyExists => problem("exists", ""),
        Ok(Err(e)) => explain(&e),
        Err(reply) => reply,
    }
}

/// Reads the whole file for its checksum, and sends what the app doesn't have yet.
pub fn send(link: &mut Secure, path: &str, offset: u64) -> io::Result<()> {
    let open = || -> Result<(File, fs::Metadata), Reply> {
        let path = existing(path)?;
        // Not a pipe or device, which could wait forever.
        if !path.is_file() {
            return Err(problem("not-a-file", ""));
        }
        let file = File::open(path).map_err(|e| explain(&e))?;
        let data = file.metadata().map_err(|e| explain(&e))?;
        Ok((file, data))
    };
    let (file, data) = match open() {
        Ok(opened) => opened,
        Err(reply) => return link.send(&reply),
    };
    link.send(&Reply::File { size: data.len(), modified: data.mtime().max(0) as u64 })?;
    let mut file = file.take(data.len());
    let mut hash = Sha256::new();
    let mut buffer = vec![0; CHUNK];
    let mut at = 0;
    loop {
        let length = file.read(&mut buffer)?;
        if length == 0 {
            break;
        }
        hash.update(&buffer[..length]);
        let skip = offset.saturating_sub(at).min(length as u64) as usize;
        if skip < length {
            link.sender.data(&buffer[skip..length])?;
        }
        at += length as u64;
    }
    link.send(&Reply::Hash { sha256: hex(&hash.finalize()) })
}

/// Collects a file under a temporary name made from its checksum, so a broken transfer
/// continues where it stopped and a half file never carries the real name.
pub fn receive(link: &mut Secure, path: &str, size: u64, sha256: &str, replace: bool) -> io::Result<Reply> {
    let prepare = || -> Result<(PathBuf, PathBuf, Flock<File>, u64), Reply> {
        let target = planned(path)?;
        if sha256.len() != 64 || !sha256.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Err(problem("failed", "The checksum isn't valid."));
        }
        if target.is_dir() || (!replace && target.symlink_metadata().is_ok()) {
            return Err(problem("exists", ""));
        }
        let part = target.with_file_name(format!(".workstation-{}.part", &sha256[..32].to_lowercase()));
        let file = OpenOptions::new().create(true).truncate(false).read(true).write(true).open(&part).map_err(|e| explain(&e))?;
        // After a lost connection, the old one may still hold on for a few seconds.
        let file = Flock::lock(file, FlockArg::LockExclusiveNonblock).map_err(|_| problem("busy", ""))?;
        let have = file.metadata().map_err(|e| explain(&e))?.len();
        let have = if have > size { 0 } else { have };
        let free = nix::sys::statvfs::statvfs(&part).map_err(|e| problem("failed", e))?;
        let free = free.blocks_available() as u64 * free.fragment_size() as u64;
        if free < size - have + KEEP_FREE {
            if have == 0 {
                let _ = fs::remove_file(&part);
            }
            return Err(problem("no-space", ""));
        }
        Ok((target, part, file, have))
    };
    let (target, part, mut file, have) = match prepare() {
        Ok(ready) => ready,
        Err(reply) => return Ok(reply),
    };
    file.set_len(have)?;
    let mut hash = Sha256::new();
    io::copy(&mut (&*file).take(have), &mut HashWriter(&mut hash))?;
    file.seek(SeekFrom::Start(have))?;
    link.send(&Reply::Resume { offset: have })?;
    link.receiver.set_timeout(Some(Duration::from_secs(15)))?;
    let mut at = have;
    let mut failed = None;
    while at < size {
        // Leaves the part in place when the connection breaks.
        let Frame::Data(bytes) = link.receiver.frame()? else { return Err(io::Error::other("Expected file data")) };
        at += bytes.len() as u64;
        if at > size {
            return Err(io::Error::other("More data than announced"));
        }
        // After a failed write, takes in the rest so that the answer still arrives in order.
        if failed.is_none() {
            hash.update(&bytes);
            failed = file.write_all(&bytes).err();
        }
    }
    if let Some(e) = failed {
        let _ = fs::remove_file(&part);
        return Ok(explain(&e));
    }
    if !hex(&hash.finalize()).eq_ignore_ascii_case(sha256) {
        let _ = fs::remove_file(&part);
        return Ok(problem("damaged", ""));
    }
    file.sync_all()?;
    if !replace && target.symlink_metadata().is_ok() {
        return Ok(problem("exists", ""));
    }
    Ok(fs::rename(&part, &target).map_or_else(|e| explain(&e), |()| Reply::Done))
}

struct HashWriter<'a>(&'a mut Sha256);
impl Write for HashWriter<'_> {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        self.0.update(bytes);
        Ok(bytes.len())
    }
    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}
