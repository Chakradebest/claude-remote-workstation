//! The agent's own files: its key, the paired computers, the pairing code and the history.

use serde::{Deserialize, Serialize};
use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};
use workstation_link::{identity::Identity, pairing};

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
pub struct Peer {
    pub id: String,
    pub name: String,
}
#[derive(Serialize, Deserialize)]
pub struct Code {
    pub code: String,
    /// In seconds since the computer started, because its clock may be wrong or change.
    until: u64,
    tries: u32,
}

pub struct Store {
    state: PathBuf,
    /// In memory, so a restart ends any pairing.
    run: PathBuf,
    lock: Mutex<()>,
}

pub fn uptime() -> u64 {
    fs::read_to_string("/proc/uptime").ok().and_then(|text| text.split('.').next()?.parse().ok()).unwrap_or(0)
}
pub fn clock() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |time| time.as_secs())
}

/// Written beside the old file and swapped in, readable by this user only.
fn write_private(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let new = path.with_extension("new");
    let _ = fs::remove_file(&new);
    let mut file = OpenOptions::new().write(true).create_new(true).mode(0o600).open(&new)?;
    file.write_all(bytes)?;
    file.sync_all()?;
    fs::rename(new, path)
}

impl Store {
    pub fn from_environment() -> Self {
        let folder = |name: &str, usual: &str| std::env::var_os(name).map_or_else(|| usual.into(), PathBuf::from);
        Self::new(folder("STATE_DIRECTORY", "/var/lib/workstation-agent"), folder("RUNTIME_DIRECTORY", "/run/workstation-agent"))
    }
    pub fn new(state: PathBuf, run: PathBuf) -> Self {
        Self { state, run, lock: Mutex::new(()) }
    }
    pub fn prepare(&self) -> io::Result<()> {
        for folder in [&self.state, &self.run] {
            fs::DirBuilder::new().recursive(true).mode(0o700).create(folder)?;
        }
        let _ = fs::remove_file(self.run.join("code"));
        Ok(())
    }
    pub fn is_ready(&self) -> bool {
        fs::read_dir(&self.run).is_ok() && self.state.join("key").exists()
    }

    pub fn identity(&self) -> io::Result<Identity> {
        let path = self.state.join("key");
        match fs::read(&path) {
            Ok(bytes) => Identity::from_bytes(&bytes),
            Err(e) if e.kind() == io::ErrorKind::NotFound => {
                let identity = Identity::new()?;
                write_private(&path, &identity.to_bytes())?;
                Ok(identity)
            }
            // A key that can't be read isn't replaced: that would break every pairing.
            Err(e) => Err(e),
        }
    }

    pub fn peers(&self) -> Vec<Peer> {
        fs::read(self.state.join("paired.json")).ok().and_then(|bytes| serde_json::from_slice(&bytes).ok()).unwrap_or_default()
    }
    pub fn peer(&self, id: &str) -> Option<Peer> {
        self.peers().into_iter().find(|peer| peer.id == id)
    }
    fn save_peers(&self, peers: &[Peer]) -> io::Result<()> {
        write_private(&self.state.join("paired.json"), &serde_json::to_vec_pretty(peers)?)
    }
    pub fn add_peer(&self, peer: Peer) -> io::Result<()> {
        let _guard = self.lock.lock();
        let mut peers = self.peers();
        peers.retain(|other| other.id != peer.id);
        let name = peer.name.clone();
        peers.push(peer);
        self.save_peers(&peers)?;
        let _ = fs::remove_file(self.run.join("code"));
        write_private(&self.run.join("result"), name.as_bytes())
    }
    pub fn remove_peer(&self, id: &str) -> io::Result<()> {
        let _guard = self.lock.lock();
        let mut peers = self.peers();
        peers.retain(|other| other.id != id);
        self.save_peers(&peers)
    }
    pub fn remove_all(&self) -> io::Result<()> {
        self.save_peers(&[])
    }

    /// Shows up in the agent only while someone at this computer asked for a code.
    pub fn offer_code(&self) -> io::Result<String> {
        let code = pairing::new_code()?;
        let _ = fs::remove_file(self.run.join("result"));
        let offer = Code { code: code.clone(), until: uptime() + pairing::SECONDS, tries: pairing::TRIES };
        write_private(&self.run.join("code"), &serde_json::to_vec(&offer)?)?;
        Ok(code)
    }
    pub fn stop_offering(&self) {
        let _ = fs::remove_file(self.run.join("code"));
    }
    pub fn is_offering(&self) -> bool {
        self.offer().is_some()
    }
    fn offer(&self) -> Option<Code> {
        let offer: Code = serde_json::from_slice(&fs::read(self.run.join("code")).ok()?).ok()?;
        (offer.tries > 0 && uptime() < offer.until).then_some(offer)
    }
    /// Uses up one try before anything is compared, so breaking off a try doesn't save it.
    pub fn use_try(&self) -> io::Result<Option<String>> {
        let _guard = self.lock.lock();
        let Some(mut offer) = self.offer() else { return Ok(None) };
        offer.tries -= 1;
        write_private(&self.run.join("code"), &serde_json::to_vec(&offer)?)?;
        Ok(Some(offer.code))
    }
    /// The name of the computer that just paired.
    pub fn result(&self) -> Option<String> {
        fs::read_to_string(self.run.join("result")).ok()
    }

    /// What paired computers did here. Stays on this device, and the app can show it.
    pub fn note(&self, peer: &str, text: &str) {
        let _guard = self.lock.lock();
        let path = self.state.join("history.log");
        if fs::metadata(&path).is_ok_and(|data| data.len() > 256 * 1024) {
            let _ = fs::rename(&path, self.state.join("history.old.log"));
        }
        let clean = |text: &str| text.chars().map(|c| if c.is_control() { ' ' } else { c }).collect::<String>();
        if let Ok(mut file) = OpenOptions::new().create(true).append(true).mode(0o600).open(path) {
            let _ = writeln!(file, "{} {}: {}", clock(), clean(peer), clean(text));
        }
    }
    pub fn history(&self) -> Vec<String> {
        let text = fs::read_to_string(self.state.join("history.log")).unwrap_or_default();
        let lines: Vec<_> = text.lines().map(String::from).collect();
        lines[lines.len().saturating_sub(200)..].to_vec()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt;

    #[test]
    fn keeps_its_key_private_and_the_same() {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::new(dir.path().join("state"), dir.path().join("run"));
        store.prepare().unwrap();
        let id = store.identity().unwrap().id();
        assert_eq!(store.identity().unwrap().id(), id);
        assert_eq!(fs::metadata(dir.path().join("state/key")).unwrap().permissions().mode() & 0o777, 0o600);
        assert_eq!(fs::metadata(dir.path().join("state")).unwrap().permissions().mode() & 0o777, 0o700);
        fs::write(dir.path().join("state/key"), "short").unwrap();
        assert!(store.identity().is_err(), "a damaged key must not be replaced silently");
    }

    #[test]
    fn a_code_ends_after_three_tries_or_one_success() {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::new(dir.path().join("state"), dir.path().join("run"));
        store.prepare().unwrap();
        assert_eq!(store.use_try().unwrap(), None);
        let code = store.offer_code().unwrap();
        for _ in 0..pairing::TRIES {
            assert_eq!(store.use_try().unwrap().as_deref(), Some(code.as_str()));
        }
        assert_eq!(store.use_try().unwrap(), None);
        store.offer_code().unwrap();
        store.add_peer(Peer { id: "a".into(), name: "ROG".into() }).unwrap();
        assert_eq!((store.use_try().unwrap(), store.result().as_deref()), (None, Some("ROG")));
        store.remove_peer("a").unwrap();
        assert!(store.peers().is_empty());
    }
}
