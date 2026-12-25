//! This computer's own key and the keys of paired devices. They are kept apart from the
//! profiles, so an exported file or a shared data file can never contain one.

use crate::error::{Result, error};
use crate::storage::write_whole;
use serde::{Deserialize, Serialize};
use std::fs;
use std::io::ErrorKind;
use std::net::SocketAddr;
use std::path::{Path, PathBuf};
use workstation_link::identity::Identity;

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Paired {
    pub device_id: String,
    /// The device's public key.
    pub key: String,
    pub name: String,
    /// Where it was last, for networks where searching is blocked.
    #[serde(default)]
    pub last: Option<SocketAddr>,
}

pub struct Keys {
    dir: PathBuf,
}

impl Keys {
    pub fn new(dir: &Path) -> Self {
        Self { dir: dir.into() }
    }
    pub fn identity(&self) -> Result<Identity> {
        let path = self.dir.join("identity.key");
        let broken = |e: &dyn ToString| error("key-unreadable", e.to_string());
        match fs::read(&path) {
            Ok(bytes) => protect::open(&bytes).and_then(|bytes| Identity::from_bytes(&bytes)).map_err(|e| broken(&e)),
            Err(e) if e.kind() == ErrorKind::NotFound => {
                let identity = Identity::new().map_err(|e| broken(&e))?;
                let bytes = protect::close(&identity.to_bytes()).map_err(|e| broken(&e))?;
                write_key(&path, &bytes).map_err(|e| broken(&e))?;
                Ok(identity)
            }
            // Never replaced silently: that would break every pairing.
            Err(e) => Err(broken(&e)),
        }
    }
    pub fn paired(&self) -> Result<Vec<Paired>> {
        match fs::read(self.dir.join("paired.json")) {
            Ok(bytes) => serde_json::from_slice(&bytes).map_err(|e| error("key-unreadable", e)),
            Err(e) if e.kind() == ErrorKind::NotFound => Ok(Vec::new()),
            Err(e) => Err(error("key-unreadable", e)),
        }
    }
    pub fn save(&self, paired: &[Paired]) -> Result<()> {
        let text = serde_json::to_string_pretty(paired).map_err(|e| error("save-failed", e))?;
        write_whole(&self.dir.join("paired.json"), &text)
    }
}

fn write_key(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    use std::io::Write;
    let mut options = fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    let mut file = options.open(path)?;
    file.write_all(bytes)?;
    file.sync_all()
}

/// Windows encrypts the key for this Windows account. A copy of the file is useless elsewhere.
#[cfg(windows)]
mod protect {
    use std::io;
    use windows_sys::Win32::Foundation::LocalFree;
    use windows_sys::Win32::Security::Cryptography::{CRYPT_INTEGER_BLOB, CRYPTPROTECT_UI_FORBIDDEN, CryptProtectData, CryptUnprotectData};

    fn run(bytes: &[u8], close: bool) -> io::Result<Vec<u8>> {
        let input = CRYPT_INTEGER_BLOB { cbData: bytes.len() as u32, pbData: bytes.as_ptr().cast_mut() };
        let mut output = CRYPT_INTEGER_BLOB { cbData: 0, pbData: std::ptr::null_mut() };
        let none = std::ptr::null_mut();
        // Safety: the input outlives the call, and Windows allocates the output, which is freed below.
        unsafe {
            let done = if close {
                CryptProtectData(&input, std::ptr::null(), std::ptr::null(), none, std::ptr::null(), CRYPTPROTECT_UI_FORBIDDEN, &mut output)
            } else {
                CryptUnprotectData(&input, std::ptr::null_mut(), std::ptr::null(), none, std::ptr::null(), CRYPTPROTECT_UI_FORBIDDEN, &mut output)
            };
            if done == 0 {
                return Err(io::Error::last_os_error());
            }
            let result = std::slice::from_raw_parts(output.pbData, output.cbData as usize).to_vec();
            LocalFree(output.pbData.cast());
            Ok(result)
        }
    }
    pub fn close(bytes: &[u8]) -> io::Result<Vec<u8>> {
        run(bytes, true)
    }
    pub fn open(bytes: &[u8]) -> io::Result<Vec<u8>> {
        run(bytes, false)
    }
}
/// Elsewhere, only this user may read the file.
#[cfg(not(windows))]
mod protect {
    pub fn close(bytes: &[u8]) -> std::io::Result<Vec<u8>> {
        Ok(bytes.to_vec())
    }
    pub use close as open;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_one_key_and_never_replaces_a_damaged_one() {
        let dir = tempfile::tempdir().unwrap();
        let keys = Keys::new(dir.path());
        let identity = keys.identity().unwrap();
        assert_eq!(keys.identity().unwrap().id(), identity.id());
        let file = dir.path().join("identity.key");
        if cfg!(windows) {
            let stored = fs::read(&file).unwrap();
            assert!(!stored.windows(32).any(|part| part == &identity.to_bytes()[..32]), "the key must be encrypted");
        }
        fs::write(&file, "damaged").unwrap();
        assert_eq!(keys.identity().err().unwrap().code, "key-unreadable");
        assert_eq!(fs::read(&file).unwrap(), b"damaged");
    }

    #[test]
    fn remembers_paired_devices() {
        let dir = tempfile::tempdir().unwrap();
        let keys = Keys::new(dir.path());
        assert!(keys.paired().unwrap().is_empty());
        let one = Paired { device_id: "d".into(), key: "ab".into(), name: "Parrot".into(), last: Some("[fe80::1%5]:47800".parse().unwrap()) };
        keys.save(std::slice::from_ref(&one)).unwrap();
        assert_eq!(keys.paired().unwrap(), [one]);
    }
}
