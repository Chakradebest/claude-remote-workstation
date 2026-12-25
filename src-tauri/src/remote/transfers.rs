//! Files on their way. A broken connection only pauses them.

use super::{Remote, lock};
use crate::error::{Result, error};
use serde::Serialize;
use std::io;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use workstation_link::client;
use workstation_link::message::Reply;

const GIVE_UP: Duration = Duration::from_secs(10 * 60);

#[derive(Serialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "kebab-case")]
pub enum State {
    Running,
    /// Until the device is back.
    Waiting,
    Done,
    Stopped,
    /// The device has a file with this name. The user decides.
    Exists,
    Failed,
}
#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Transfer {
    pub id: u64,
    pub device_id: String,
    pub name: String,
    pub upload: bool,
    pub at: u64,
    pub size: u64,
    pub state: State,
    pub code: String,
    /// Where a download was saved.
    pub saved: String,
}
#[derive(Clone)]
pub enum Job {
    Upload { from: PathBuf, to: String },
    Download { from: String, size: u64, modified: u64, folder: PathBuf },
}
struct Item {
    transfer: Transfer,
    job: Job,
    stop: Arc<AtomicBool>,
}
#[derive(Default)]
pub struct Transfers {
    next: AtomicU64,
    items: Mutex<Vec<Item>>,
    /// One at a time: old disks and one cable don't get faster by sharing.
    turn: Mutex<()>,
}
impl Transfers {
    pub fn list(&self) -> Vec<Transfer> {
        lock(&self.items).iter().map(|item| item.transfer.clone()).collect()
    }
}

impl Remote {
    pub fn transfer(self: &Arc<Self>, device_id: &str, name: String, job: Job, replace: bool) {
        let id = self.transfers.next.fetch_add(1, Ordering::SeqCst);
        let size = match &job {
            Job::Upload { from, .. } => std::fs::metadata(from).map_or(0, |data| data.len()),
            Job::Download { size, .. } => *size,
        };
        let stop = Arc::new(AtomicBool::new(false));
        let transfer = Transfer { id, device_id: device_id.into(), name, upload: matches!(job, Job::Upload { .. }), at: 0, size, state: State::Waiting, code: String::new(), saved: String::new() };
        lock(&self.transfers.items).push(Item { transfer, job: job.clone(), stop: stop.clone() });
        self.changed();
        let remote = self.clone();
        let device_id = device_id.to_string();
        std::thread::spawn(move || {
            let _turn = lock(&remote.transfers.turn);
            remote.run(id, &device_id, &job, replace, &stop);
        });
    }

    fn set(&self, id: u64, change: impl FnOnce(&mut Transfer)) {
        if let Some(item) = lock(&self.transfers.items).iter_mut().find(|item| item.transfer.id == id) {
            change(&mut item.transfer);
        }
        self.changed();
    }

    fn run(&self, id: u64, device_id: &str, job: &Job, replace: bool, stop: &AtomicBool) {
        let mut tried = Instant::now();
        loop {
            if stop.load(Ordering::SeqCst) {
                return self.set(id, |transfer| transfer.state = State::Stopped);
            }
            let result = match self.open(device_id) {
                Ok(mut link) => {
                    self.set(id, |transfer| transfer.state = State::Running);
                    let mut shown = Instant::now();
                    let mut progress = |at: u64, size: u64| {
                        tried = Instant::now();
                        if shown.elapsed() > Duration::from_millis(250) || at == size {
                            shown = Instant::now();
                            self.set(id, |transfer| transfer.at = at);
                        }
                        !stop.load(Ordering::SeqCst)
                    };
                    match job {
                        Job::Upload { from, to } => client::upload(&mut link, from, to, replace, &mut progress).map(|reply| match reply {
                            Reply::Done => Ok(String::new()),
                            other => Err(other),
                        }),
                        Job::Download { from, size, modified, folder } => {
                            let name = from.rsplit('/').next().unwrap_or("file");
                            client::download(&mut link, from, name, *size, *modified, folder, &mut progress).map(|result| result.map(|path| path.display().to_string()))
                        }
                    }
                }
                Err(e) if e.code == "not-paired" => return self.fail(id, "not-paired"),
                Err(e) => Err(io::Error::new(io::ErrorKind::NotConnected, e.detail)),
            };
            match result {
                Ok(Ok(saved)) => {
                    return self.set(id, |transfer| (transfer.state, transfer.at, transfer.saved) = (State::Done, transfer.size, saved));
                }
                Ok(Err(Reply::Problem { code, .. })) if code == "exists" => {
                    return self.set(id, |transfer| transfer.state = State::Exists);
                }
                // The device still holds on to the connection that broke.
                Ok(Err(Reply::Problem { code, .. })) if code == "busy" => {}
                Ok(Err(Reply::Problem { code, .. })) => return self.fail(id, &code),
                Ok(Err(_)) => return self.fail(id, "failed"),
                Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
                // A problem on this computer's side doesn't go away by waiting.
                Err(e) if matches!(e.kind(), io::ErrorKind::NotFound | io::ErrorKind::PermissionDenied) => return self.fail(id, "local-file"),
                Err(e) if e.kind() == io::ErrorKind::StorageFull => return self.fail(id, "local-space"),
                Err(_) => {}
            }
            if tried.elapsed() > GIVE_UP {
                return self.fail(id, "connection-lost");
            }
            self.set(id, |transfer| transfer.state = State::Waiting);
            super::pause(stop, Duration::from_secs(1));
        }
    }
    fn fail(&self, id: u64, code: &str) {
        self.set(id, |transfer| (transfer.state, transfer.code) = (State::Failed, code.into()));
    }

    pub fn stop_transfer(&self, id: u64) {
        if let Some(item) = lock(&self.transfers.items).iter().find(|item| item.transfer.id == id) {
            item.stop.store(true, Ordering::SeqCst);
        }
    }
    /// Starts one again: to replace the existing file, or after a failure.
    pub fn repeat_transfer(self: &Arc<Self>, id: u64, replace: bool) -> Result<()> {
        let item = {
            let mut items = lock(&self.transfers.items);
            let at = items.iter().position(|item| item.transfer.id == id && !matches!(item.transfer.state, State::Running | State::Waiting | State::Done));
            items.remove(at.ok_or_else(|| error("failed", "This transfer can't be repeated."))?)
        };
        self.transfer(&item.transfer.device_id, item.transfer.name, item.job, replace);
        Ok(())
    }
    pub fn clear_transfers(&self) {
        lock(&self.transfers.items).retain(|item| matches!(item.transfer.state, State::Running | State::Waiting));
        self.changed();
    }
}
