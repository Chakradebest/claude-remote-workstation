//! What the app can ask and what the agent answers. Fields are only ever added, with a
//! default, so versions that differ a little still understand each other.

use serde::{Deserialize, Serialize};

/// The first message after the handshake.
#[derive(Serialize, Deserialize, Debug)]
pub struct Hello {
    pub name: String,
    pub version: String,
}
#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct Welcome {
    pub name: String,
    pub version: String,
    pub paired: bool,
}

#[derive(Serialize, Deserialize, Debug, Clone)]
#[serde(tag = "ask", rename_all = "kebab-case")]
pub enum Request {
    /// Allowed before pairing. `pairing::ask` follows.
    Pair,
    Stats,
    Info,
    List { path: String },
    MakeFolder { path: String },
    /// Answer: `File`, the data from `offset`, then `Hash`.
    Get { path: String, offset: u64 },
    /// Answer: `Resume`, then the app sends the rest, then `Done`.
    Put { path: String, size: u64, sha256: String, replace: bool },
    /// Answer: `Session`, then data both ways. The app may send `TerminalSize` in between.
    Terminal { session: Option<String>, rows: u16, cols: u16 },
    EndTerminal { session: String },
    History,
    RestartAgent,
    Reboot,
    /// Removes the app's own key from the device.
    Unpair,
}

#[derive(Serialize, Deserialize, Debug, Clone)]
#[serde(tag = "reply", rename_all = "kebab-case")]
pub enum Reply {
    Done,
    Stats(Stats),
    Info(Info),
    List { path: String, parent: Option<String>, entries: Vec<Entry>, cut: bool },
    File { size: u64, modified: u64 },
    Hash { sha256: String },
    Resume { offset: u64 },
    Session { session: String },
    History { lines: Vec<String> },
    Problem { code: String, detail: String },
}

#[derive(Serialize, Deserialize, Debug, Clone, Copy)]
pub struct TerminalSize {
    pub rows: u16,
    pub cols: u16,
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub struct Entry {
    pub name: String,
    pub folder: bool,
    pub size: u64,
    /// Seconds since 1970, by the device's own clock.
    pub modified: u64,
}

#[derive(Serialize, Deserialize, Debug, Clone, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct Stats {
    /// Percent, over the time since the last question.
    pub cpu: f32,
    pub memory_used: u64,
    pub memory_total: u64,
    pub disk_used: u64,
    pub disk_total: u64,
    pub uptime: u64,
    pub temperature: Option<f32>,
    pub battery: Option<u8>,
    pub charging: bool,
    /// The agent's own memory.
    pub agent_memory: u64,
}

#[derive(Serialize, Deserialize, Debug, Clone, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct Info {
    pub model: String,
    pub os: String,
    pub kernel: String,
    pub architecture: String,
    pub cpu: String,
    pub memory: String,
    pub storage: String,
    pub home: String,
    /// Seconds since 1970 by the device's clock, to notice a wrong one.
    pub clock: u64,
    pub services: Vec<Service>,
    pub ports: Vec<String>,
}
#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct Service {
    pub name: String,
    pub state: String,
}
