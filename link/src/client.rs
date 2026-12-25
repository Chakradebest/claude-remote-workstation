//! The app's side of a connection.

use crate::channel::{CHUNK, Frame, Secure};
use crate::identity::Identity;
use crate::message::{Hello, Reply, Request, Welcome};
use crate::{hex, pairing};
use sha2::{Digest, Sha256};
use std::fs::{self, File, OpenOptions};
use std::io::{self, Read, Seek, SeekFrom, Write};
use std::net::{SocketAddr, TcpStream};
use std::path::{Path, PathBuf};
use std::time::Duration;

/// How the app introduces itself.
pub struct Own<'a> {
    pub identity: &'a Identity,
    pub name: &'a str,
    pub version: &'a str,
}

/// Connects, and refuses a device that doesn't hold the expected key.
pub fn open(address: &SocketAddr, own: &Own, expected: &[u8; 32], wait: Duration) -> io::Result<(Secure, Welcome)> {
    let stream = TcpStream::connect_timeout(address, wait)?;
    let mut link = Secure::connect(stream, own.identity)?;
    if link.remote != *expected {
        return Err(io::Error::new(io::ErrorKind::PermissionDenied, "Another device answered at this address"));
    }
    link.send(&Hello { name: own.name.into(), version: own.version.into() })?;
    let welcome = link.receive()?;
    link.receiver.set_timeout(Some(Duration::from_secs(10)))?;
    Ok((link, welcome))
}

pub fn request(link: &mut Secure, request: &Request) -> io::Result<Reply> {
    link.send(request)?;
    link.receive()
}

pub fn pair(link: &mut Secure, own: &Own, code: &str) -> io::Result<Reply> {
    match request(link, &Request::Pair)? {
        Reply::Done => match pairing::ask(link, code, &own.identity.public) {
            Ok(()) => Ok(Reply::Done),
            Err(e) if e.kind() == io::ErrorKind::PermissionDenied => Ok(Reply::Problem { code: "wrong-code".into(), detail: String::new() }),
            Err(e) => Err(e),
        },
        other => Ok(other),
    }
}

/// Told how far a transfer is. Returns false to stop it.
pub type Progress<'a> = &'a mut dyn FnMut(u64, u64) -> bool;

fn stopped() -> io::Error {
    io::Error::new(io::ErrorKind::Interrupted, "Stopped")
}

fn hash_of(file: &mut File, length: u64, hash: &mut Sha256) -> io::Result<()> {
    let mut buffer = vec![0; 1024 * 1024];
    let mut part = file.take(length);
    loop {
        match part.read(&mut buffer)? {
            0 => return Ok(()),
            length => hash.update(&buffer[..length]),
        }
    }
}

/// Sends a file. Sending it again after a lost connection continues where it stopped.
pub fn upload(link: &mut Secure, from: &Path, to: &str, replace: bool, progress: Progress) -> io::Result<Reply> {
    let mut file = File::open(from)?;
    let size = file.metadata()?.len();
    let mut hash = Sha256::new();
    hash_of(&mut file, size, &mut hash)?;
    let ask = Request::Put { path: to.into(), size, sha256: hex(&hash.finalize()), replace };
    let offset = match request(link, &ask)? {
        Reply::Resume { offset } if offset <= size => offset,
        other => return Ok(other),
    };
    file.seek(SeekFrom::Start(offset))?;
    let mut at = offset;
    let mut buffer = vec![0; CHUNK];
    let mut file = file.take(size - offset);
    while at < size {
        if !progress(at, size) {
            return Err(stopped());
        }
        let length = file.read(&mut buffer)?;
        if length == 0 {
            return Err(io::Error::other("The file changed while it was sent"));
        }
        link.sender.data(&buffer[..length])?;
        at += length as u64;
    }
    progress(size, size);
    // The device still has to write everything to its disk.
    link.receiver.set_timeout(Some(Duration::from_secs(60)))?;
    link.receive()
}

/// Fetches a file into `folder`. `size` and `modified` come from the list, so a continued
/// download is never joined to a file that has changed since.
pub fn download(link: &mut Secure, from: &str, name: &str, size: u64, modified: u64, folder: &Path, progress: Progress) -> io::Result<Result<PathBuf, Reply>> {
    let name = safe_name(name);
    let part = folder.join(format!("{name}.{size}-{modified}.part"));
    let mut file = OpenOptions::new().create(true).truncate(false).read(true).write(true).open(&part)?;
    let mut at = file.metadata()?.len();
    if at > size {
        file.set_len(0)?;
        at = 0;
    }
    let mut hash = Sha256::new();
    hash_of(&mut file, at, &mut hash)?;
    let give_up = |reply| {
        let _ = fs::remove_file(&part);
        Ok(Err(reply))
    };
    match request(link, &Request::Get { path: from.into(), offset: at })? {
        Reply::File { size: now, modified: changed } if now == size && changed == modified => {}
        Reply::File { .. } => return give_up(Reply::Problem { code: "changed".into(), detail: String::new() }),
        other => return give_up(other),
    }
    // The device reads what it skips, which takes a while in a large file.
    link.receiver.set_timeout(Some(Duration::from_secs(60)))?;
    let sha256 = loop {
        match link.receiver.frame()? {
            Frame::Data(bytes) => {
                hash.update(&bytes);
                file.write_all(&bytes)?;
                at += bytes.len() as u64;
                if !progress(at.min(size), size) {
                    return Err(stopped());
                }
            }
            Frame::Json(bytes) => match serde_json::from_slice(&bytes)? {
                Reply::Hash { sha256 } => break sha256,
                other => return give_up(other),
            },
        }
    };
    if at != size || hex(&hash.finalize()) != sha256 {
        drop(file);
        return give_up(Reply::Problem { code: "damaged".into(), detail: String::new() });
    }
    file.sync_all()?;
    drop(file);
    let target = free_name(folder, &name);
    fs::rename(&part, &target)?;
    Ok(Ok(target))
}

/// A name from another computer must not lead to another folder, or mean something to Windows.
fn safe_name(name: &str) -> String {
    let clean: String = name.chars().map(|c| if c.is_control() || "<>:\"/\\|?*".contains(c) { '_' } else { c }).collect();
    let clean = clean.trim_end_matches(['.', ' ']);
    let stem = clean.split('.').next().unwrap_or_default().trim_end().to_ascii_uppercase();
    let device = ["CON", "PRN", "AUX", "NUL"].contains(&stem.as_str())
        || (stem.len() == 4 && (stem.starts_with("COM") || stem.starts_with("LPT")) && stem.ends_with(|c: char| c.is_ascii_digit()));
    if clean.is_empty() || device { format!("_{clean}") } else { clean.into() }
}

fn free_name(folder: &Path, name: &str) -> PathBuf {
    let path = Path::new(name);
    let stem = path.file_stem().unwrap_or_default().to_string_lossy();
    let ending = path.extension().map(|e| format!(".{}", e.to_string_lossy())).unwrap_or_default();
    std::iter::once(folder.join(name))
        .chain((2..).map(|n| folder.join(format!("{stem} ({n}){ending}"))))
        .find(|target| target.symlink_metadata().is_err())
        .expect("one of endless names is free")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_stay_in_their_folder() {
        for (given, safe) in [("a.txt", "a.txt"), ("../../x", ".._.._x"), ("C:\\x", "C__x"), ("..", "_"), ("con.txt", "_con.txt"), ("COM1", "_COM1"), ("a\u{7}b", "a_b"), ("name. ", "name")] {
            assert_eq!(safe_name(given), safe, "{given}");
        }
    }
}
