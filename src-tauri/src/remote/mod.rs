//! Connections to paired devices. One thread looks for devices, and one per paired device
//! keeps a connection open, prefers a cable over Wi-Fi, and starts again when it breaks.

mod keys;
mod ports;
mod terminal;
mod transfers;

use crate::error::{Result, error};
use keys::{Keys, Paired};
use ports::{Kind, Port};
use serde::Serialize;
use std::collections::HashMap;
use std::io;
use std::net::SocketAddr;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter};
use workstation_link::channel::Secure;
use workstation_link::client::{self, Own};
use workstation_link::identity::Identity;
use workstation_link::message::{Reply, Request, Stats, Welcome};
use workstation_link::{discovery, unhex};

pub use terminal::Terminals;
pub use transfers::{Job, Transfer};

const VERSION: &str = env!("CARGO_PKG_VERSION");
/// Answers older than this don't count. Longer than two rounds of searching.
const FRESH: Duration = Duration::from_secs(12);

#[derive(Serialize, Clone, Copy, Debug, PartialEq)]
#[serde(rename_all = "kebab-case")]
pub enum Phase {
    /// Nothing answers for it anywhere.
    Searching,
    /// It answers, and the encrypted connection is being made.
    Connecting,
    Connected,
    /// It was connected before, in this run of the app.
    Reconnecting,
    /// The device no longer knows this computer.
    Removed,
}
#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct LinkState {
    pub phase: Phase,
    pub name: String,
    pub key: String,
    pub version: String,
    pub via: Option<Port>,
    pub address: Option<SocketAddr>,
    pub stats: Option<Stats>,
}
#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct FoundDevice {
    pub key: String,
    pub name: String,
    pub version: String,
    pub kinds: Vec<Kind>,
    pub paired_to: Option<String>,
}
#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Snapshot {
    /// Why connections can't be used at all.
    problem: Option<String>,
    ports: Vec<Port>,
    found: Vec<FoundDevice>,
    links: HashMap<String, LinkState>,
    transfers: Vec<Transfer>,
}

struct Seen {
    key: String,
    name: String,
    version: String,
    address: SocketAddr,
    interface: u32,
    at: Instant,
}
struct Link {
    state: LinkState,
    paired: Paired,
    stop: Arc<AtomicBool>,
}
#[derive(Clone, Copy)]
struct Search {
    ethernet: bool,
    wifi: bool,
}

pub struct Remote {
    app: AppHandle,
    identity: std::result::Result<Identity, String>,
    name: String,
    keys: Keys,
    search: Mutex<Option<Search>>,
    ports: Mutex<Vec<Port>>,
    seen: Mutex<Vec<Seen>>,
    links: Mutex<HashMap<String, Link>>,
    transfers: transfers::Transfers,
    pub terminals: Terminals,
}

pub fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}
fn key_bytes(key: &str) -> Option<[u8; 32]> {
    unhex(key)?.try_into().ok()
}
fn explain(e: io::Error) -> crate::error::AppError {
    match e.kind() {
        io::ErrorKind::PermissionDenied => error("other-device", ""),
        _ => error("connection-lost", e),
    }
}

impl Remote {
    pub fn start(app: AppHandle, dir: &Path) -> Arc<Self> {
        let keys = Keys::new(dir);
        let identity = keys.identity().map_err(|e| e.detail);
        let paired = keys.paired();
        let problem = identity.as_ref().err().cloned().or_else(|| paired.as_ref().err().map(|e| e.detail.clone()));
        let name = std::env::var("COMPUTERNAME").ok().or_else(|| std::fs::read_to_string("/proc/sys/kernel/hostname").ok()).unwrap_or_default();
        let remote = Arc::new(Self {
            app,
            // Without the list, a new pairing would overwrite it.
            identity: match problem {
                Some(problem) => Err(problem),
                None => identity,
            },
            name: if name.trim().is_empty() { "Main computer".into() } else { name.trim().into() },
            keys,
            search: Mutex::new(None),
            ports: Mutex::default(),
            seen: Mutex::default(),
            links: Mutex::default(),
            transfers: Default::default(),
            terminals: Default::default(),
        });
        for paired in paired.unwrap_or_default() {
            remote.watch(paired);
        }
        let looking = remote.clone();
        std::thread::spawn(move || looking.look());
        remote
    }

    fn own(&self) -> Result<Own<'_>> {
        let identity = self.identity.as_ref().map_err(|e| error("key-unreadable", e))?;
        Ok(Own { identity, name: &self.name, version: VERSION })
    }

    pub fn snapshot(&self) -> Snapshot {
        let ports = lock(&self.ports).clone();
        let links = lock(&self.links);
        let mut found: Vec<FoundDevice> = Vec::new();
        for seen in lock(&self.seen).iter() {
            let kind = ports.iter().find(|port| port.index == seen.interface).map(|port| port.kind);
            let known = found.iter().position(|device| device.key == seen.key).unwrap_or_else(|| {
                let paired_to = links.iter().find(|(_, link)| link.paired.key == seen.key).map(|(id, _)| id.clone());
                found.push(FoundDevice { key: seen.key.clone(), name: seen.name.clone(), version: seen.version.clone(), kinds: vec![], paired_to });
                found.len() - 1
            });
            let kinds = &mut found[known].kinds;
            if let Some(kind) = kind.filter(|kind| !kinds.contains(kind)) {
                kinds.push(kind);
            }
        }
        found.sort_by(|a, b| a.name.cmp(&b.name));
        Snapshot {
            problem: self.identity.as_ref().err().cloned(),
            ports,
            found,
            links: links.iter().map(|(id, link)| (id.clone(), link.state.clone())).collect(),
            transfers: self.transfers.list(),
        }
    }
    pub fn changed(&self) {
        let _ = self.app.emit("remote", self.snapshot());
    }

    /// Nothing is searched before the interface has said where the user allows it.
    pub fn set_search(&self, ethernet: bool, wifi: bool) {
        *lock(&self.search) = Some(Search { ethernet, wifi });
    }
    fn allowed(&self) -> Vec<Port> {
        let Some(search) = *lock(&self.search) else { return Vec::new() };
        lock(&self.ports).iter().filter(|port| port.up && if port.kind == Kind::Ethernet { search.ethernet } else { search.wifi }).cloned().collect()
    }

    fn look(&self) {
        loop {
            *lock(&self.ports) = ports::list();
            let places: Vec<_> = self.allowed().iter().map(Port::place).collect();
            let answers = if self.identity.is_ok() { discovery::ask(&places, Duration::from_millis(1200)) } else { Vec::new() };
            {
                let allowed: Vec<u32> = places.iter().map(|place| place.interface).collect();
                let mut seen = lock(&self.seen);
                for found in answers {
                    // An IPv6 and an IPv4 answer on one port are two ways to the same device.
                    seen.retain(|old| !(old.key == found.answer.id && old.interface == found.interface && old.address == found.address));
                    seen.push(Seen { key: found.answer.id, name: found.answer.name, version: found.answer.version, address: found.address, interface: found.interface, at: Instant::now() });
                }
                seen.retain(|old| old.at.elapsed() < FRESH && allowed.contains(&old.interface));
            }
            self.changed();
            std::thread::sleep(Duration::from_millis(1800));
        }
    }

    /// Ways to a device, the best first.
    fn ways(&self, key: &str) -> Vec<(SocketAddr, Port)> {
        let allowed = self.allowed();
        let mut ways: Vec<_> = lock(&self.seen).iter().filter(|seen| seen.key == key)
            .filter_map(|seen| Some((seen.address, allowed.iter().find(|port| port.index == seen.interface)?.clone()))).collect();
        ways.sort_by_key(|(address, port)| (port.kind, address.is_ipv4()));
        ways
    }

    fn watch(self: &Arc<Self>, paired: Paired) {
        let stop = Arc::new(AtomicBool::new(false));
        let state = LinkState { phase: Phase::Searching, name: paired.name.clone(), key: paired.key.clone(), version: String::new(), via: None, address: None, stats: None };
        let old = lock(&self.links).insert(paired.device_id.clone(), Link { state, paired: paired.clone(), stop: stop.clone() });
        if let Some(old) = old {
            old.stop.store(true, Ordering::SeqCst);
        }
        let remote = self.clone();
        std::thread::spawn(move || remote.keep(&paired, &stop));
    }

    fn update(&self, id: &str, stop: &AtomicBool, change: impl FnOnce(&mut LinkState)) {
        if let Some(link) = lock(&self.links).get_mut(id)
            && !stop.load(Ordering::SeqCst)
        {
            change(&mut link.state);
        }
        self.changed();
    }

    fn keep(&self, paired: &Paired, stop: &AtomicBool) {
        let Some(key) = key_bytes(&paired.key) else { return };
        let Ok(own) = self.own() else { return };
        let id = &paired.device_id;
        let mut before = false;
        let mut last = paired.last;
        while !stop.load(Ordering::SeqCst) {
            let mut ways: Vec<(SocketAddr, Option<Port>)> = self.ways(&paired.key).into_iter().map(|(address, port)| (address, Some(port))).collect();
            // Its last address still works where searching is blocked. An IPv6 cable address
            // belongs to one port, which may have another number now.
            if let Some(last) = last.filter(|last| last.is_ipv4() && ways.is_empty() && !self.allowed().is_empty()) {
                ways.push((last, None));
            }
            let nothing = if before { Phase::Reconnecting } else { Phase::Searching };
            if ways.is_empty() {
                self.update(id, stop, |state| (state.phase, state.via, state.address, state.stats) = (nothing, None, None, None));
            }
            let mut removed = false;
            for (address, port) in ways {
                if port.is_some() {
                    self.update(id, stop, |state| state.phase = if before { Phase::Reconnecting } else { Phase::Connecting });
                }
                let Ok((link, welcome)) = client::open(&address, &own, &key, Duration::from_secs(3)) else { continue };
                if !welcome.paired {
                    removed = true;
                    break;
                }
                let port = port.or_else(|| self.port_of(&link));
                before = true;
                if last != Some(address) {
                    last = Some(address);
                    self.remember(id, address);
                }
                self.stay(id, stop, link, &welcome, address, port);
                removed = false;
                break;
            }
            if removed {
                self.update(id, stop, |state| (state.phase, state.via, state.address, state.stats) = (Phase::Removed, None, None, None));
                pause(stop, Duration::from_secs(15));
            } else {
                pause(stop, Duration::from_millis(700));
            }
        }
    }

    /// The port a connection really uses.
    fn port_of(&self, link: &Secure) -> Option<Port> {
        let own = link.sender.local_address()?.ip();
        lock(&self.ports).iter().find(|port| port.v4.iter().any(|ip| own == *ip)).cloned()
    }

    fn stay(&self, id: &str, stop: &AtomicBool, mut link: Secure, welcome: &Welcome, address: SocketAddr, port: Option<Port>) {
        let _ = link.receiver.set_timeout(Some(Duration::from_secs(6)));
        let key = lock(&self.links).get(id).map(|link| link.paired.key.clone()).unwrap_or_default();
        loop {
            let Ok(Reply::Stats(stats)) = client::request(&mut link, &Request::Stats) else { break };
            self.update(id, stop, |state| {
                (state.phase, state.via, state.address, state.stats) = (Phase::Connected, port.clone(), Some(address), Some(stats));
                (state.name, state.version) = (welcome.name.clone(), welcome.version.clone());
            });
            for _ in 0..5 {
                std::thread::sleep(Duration::from_millis(500));
                let Some(port) = &port else { continue };
                // An unplugged cable is noticed at once, without waiting for an answer.
                let lost = !self.allowed().iter().any(|other| other.index == port.index);
                let better = self.ways(&key).first().is_some_and(|(_, best)| best.kind < port.kind);
                if lost || better || stop.load(Ordering::SeqCst) {
                    return self.lost(id, stop);
                }
            }
            if stop.load(Ordering::SeqCst) {
                return;
            }
        }
        // It may be gone. If it isn't, it answers again within seconds.
        lock(&self.seen).retain(|seen| !(seen.key == key && seen.address == address));
        self.lost(id, stop);
    }
    fn lost(&self, id: &str, stop: &AtomicBool) {
        self.update(id, stop, |state| (state.phase, state.via, state.address, state.stats) = (Phase::Reconnecting, None, None, None));
    }

    fn save(&self) -> Result<()> {
        let mut paired: Vec<Paired> = lock(&self.links).values().map(|link| link.paired.clone()).collect();
        paired.sort_by(|a, b| a.device_id.cmp(&b.device_id));
        self.keys.save(&paired)
    }
    fn remember(&self, id: &str, address: SocketAddr) {
        if let Some(link) = lock(&self.links).get_mut(id) {
            link.paired.last = Some(address);
        }
        let _ = self.save();
    }

    /// Another connection to a connected device, for files, a terminal or one question.
    fn open(&self, id: &str) -> Result<Secure> {
        let (address, key) = {
            let links = lock(&self.links);
            let link = links.get(id).ok_or_else(|| error("not-paired", ""))?;
            (link.state.address.ok_or_else(|| error("not-connected", ""))?, link.paired.key.clone())
        };
        let key = key_bytes(&key).ok_or_else(|| error("not-paired", ""))?;
        let (link, welcome) = client::open(&address, &self.own()?, &key, Duration::from_secs(4)).map_err(explain)?;
        if welcome.paired { Ok(link) } else { Err(error("not-paired", "")) }
    }

    pub fn ask(&self, id: &str, request: &Request) -> Result<Reply> {
        // The others need more than one answer and have their own functions.
        let simple = matches!(request, Request::Info | Request::List { .. } | Request::MakeFolder { .. } | Request::History | Request::RestartAgent | Request::Reboot);
        if !simple {
            return Err(error("failed", "This isn't a simple question."));
        }
        let mut link = self.open(id)?;
        let _ = link.receiver.set_timeout(Some(Duration::from_secs(20)));
        client::request(&mut link, request).map_err(explain)
    }

    pub fn pair(self: &Arc<Self>, key: &str, code: &str, device_id: &str) -> Result<Reply> {
        let bytes = key_bytes(key).ok_or_else(|| error("failed", "The key isn't valid."))?;
        if lock(&self.links).iter().any(|(id, link)| link.paired.key == key && id != device_id) {
            return Err(error("paired-elsewhere", ""));
        }
        let own = self.own()?;
        let ways = self.ways(key);
        if ways.is_empty() {
            return Err(error("not-connected", ""));
        }
        let mut problem = None;
        for (address, _) in ways {
            let (mut link, welcome) = match client::open(&address, &own, &bytes, Duration::from_secs(3)) {
                Ok(opened) => opened,
                Err(e) => {
                    problem = Some(e);
                    continue;
                }
            };
            // One way is enough: every try counts at the device.
            let reply = if welcome.paired { Reply::Done } else { client::pair(&mut link, &own, code).map_err(explain)? };
            if matches!(reply, Reply::Done) {
                self.watch(Paired { device_id: device_id.into(), key: key.into(), name: welcome.name, last: Some(address) });
                self.save()?;
                self.changed();
            }
            return Ok(reply);
        }
        Err(problem.map_or_else(|| error("not-connected", ""), explain))
    }

    /// Returns whether the device was told. If it wasn't, it still trusts this computer's key.
    pub fn unpair(&self, id: &str) -> Result<bool> {
        let told = self.open(id).is_ok_and(|mut link| matches!(client::request(&mut link, &Request::Unpair), Ok(Reply::Done)));
        if let Some(link) = lock(&self.links).remove(id) {
            link.stop.store(true, Ordering::SeqCst);
        }
        self.terminals.end_all_of(id);
        self.save()?;
        self.changed();
        Ok(told)
    }

    pub fn is_connected(&self, id: &str) -> bool {
        lock(&self.links).get(id).is_some_and(|link| link.state.address.is_some())
    }
    pub fn is_paired(&self, id: &str) -> bool {
        lock(&self.links).contains_key(id)
    }
    pub fn diagnose(&self, id: &str) -> Vec<Step> {
        diagnose(self, id)
    }
}

fn pause(stop: &AtomicBool, time: Duration) {
    let end = Instant::now() + time;
    while Instant::now() < end && !stop.load(Ordering::SeqCst) {
        std::thread::sleep(Duration::from_millis(100));
    }
}

/// One line of the connection check: what was tried, and whether it worked.
#[derive(Serialize, Debug, PartialEq)]
pub struct Step {
    step: &'static str,
    ok: bool,
    detail: String,
}

fn diagnose(remote: &Remote, id: &str) -> Vec<Step> {
    let mut steps = Vec::new();
    let mut add = |step, ok, detail: String| {
        steps.push(Step { step, ok, detail });
        ok
    };
    let ports = lock(&remote.ports).clone();
    let names = |ports: &[Port]| ports.iter().map(|port| port.hardware.clone()).collect::<Vec<_>>().join(", ");
    let up: Vec<Port> = ports.iter().filter(|port| port.up).cloned().collect();
    if !add("network", !up.is_empty(), names(&up)) {
        return steps;
    }
    let allowed = remote.allowed();
    if !add("search", !allowed.is_empty(), names(&allowed)) {
        return steps;
    }
    let Some(paired) = lock(&remote.links).get(id).map(|link| link.paired.clone()) else {
        let found = remote.snapshot().found.iter().filter(|device| device.paired_to.is_none()).map(|device| device.name.clone()).collect::<Vec<_>>();
        add("agent", !found.is_empty(), found.join(", "));
        add("paired", false, String::new());
        return steps;
    };
    let mut ways: Vec<(SocketAddr, String)> = remote.ways(&paired.key).into_iter().map(|(address, port)| (address, port.hardware)).collect();
    add("agent", !ways.is_empty(), ways.iter().map(|(_, port)| port.clone()).collect::<Vec<_>>().join(", "));
    if ways.is_empty() {
        ways.extend(paired.last.map(|last| (last, String::new())));
    }
    let (Some(key), Ok(own)) = (key_bytes(&paired.key), remote.own()) else { return steps };
    let mut result = Err(io::Error::other("Nothing to connect to"));
    for (address, _) in ways {
        result = client::open(&address, &own, &key, Duration::from_secs(3));
        if result.is_ok() {
            break;
        }
    }
    match result {
        Ok((_, welcome)) => {
            add("connection", true, String::new());
            add("paired", welcome.paired, welcome.name);
        }
        Err(e) => {
            let other = e.kind() == io::ErrorKind::PermissionDenied;
            add(if other { "identity" } else { "connection" }, false, e.to_string());
        }
    }
    steps
}
