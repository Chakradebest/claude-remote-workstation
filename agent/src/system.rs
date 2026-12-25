//! How the computer is doing, read from the files Linux keeps for this.

use crate::store::{clock, uptime};
use std::fs;
use std::path::Path;
use std::process::Command;
use workstation_link::message::{Info, Reply, Service, Stats};

fn read(path: impl AsRef<Path>) -> String {
    fs::read_to_string(path).map(|text| text.trim().to_string()).unwrap_or_default()
}
fn number(path: impl AsRef<Path>) -> Option<u64> {
    read(path).parse().ok()
}
fn folders(path: &str) -> Vec<std::path::PathBuf> {
    let mut all: Vec<_> = fs::read_dir(path).into_iter().flatten().flatten().map(|item| item.path()).collect();
    all.sort();
    all
}

pub fn host_name() -> String {
    let name = read("/proc/sys/kernel/hostname");
    if name.is_empty() { "Linux computer".into() } else { name }
}

/// Kilobytes in lines such as "MemTotal:  3939328 kB", as bytes.
fn field(text: &str, name: &str) -> u64 {
    text.lines().find_map(|line| line.strip_prefix(name)?.strip_prefix(':')?.split_whitespace().next()?.parse::<u64>().ok()).unwrap_or(0) * 1024
}

#[derive(Default)]
pub struct Cpu {
    busy: u64,
    total: u64,
}
impl Cpu {
    fn percent(&mut self, stat: &str) -> f32 {
        let times: Vec<u64> = stat.lines().next().unwrap_or_default().split_whitespace().skip(1).take(8).filter_map(|t| t.parse().ok()).collect();
        let total: u64 = times.iter().sum();
        // Idle, and waiting for the disk.
        let busy = total - times.get(3).unwrap_or(&0) - times.get(4).unwrap_or(&0);
        let (more_busy, more) = (busy.saturating_sub(self.busy), total.saturating_sub(self.total));
        (self.busy, self.total) = (busy, total);
        if more == 0 { 0.0 } else { more_busy as f32 * 100.0 / more as f32 }
    }

    pub fn stats(&mut self) -> Stats {
        let memory = read("/proc/meminfo");
        let total = field(&memory, "MemTotal");
        let (disk_total, disk_free) = disk();
        let battery = folders("/sys/class/power_supply").into_iter().find(|folder| read(folder.join("type")) == "Battery" && folder.join("capacity").exists());
        let warmest = folders("/sys/class/thermal").iter().filter_map(|zone| number(zone.join("temp"))).filter(|&t| t < 150_000).max();
        Stats {
            cpu: self.percent(&read("/proc/stat")),
            memory_used: total.saturating_sub(field(&memory, "MemAvailable")),
            memory_total: total,
            disk_used: disk_total - disk_free,
            disk_total,
            uptime: uptime(),
            temperature: warmest.map(|t| t as f32 / 1000.0),
            battery: battery.as_ref().and_then(|b| number(b.join("capacity"))).map(|percent| percent.min(100) as u8),
            charging: battery.is_some_and(|b| matches!(read(b.join("status")).as_str(), "Charging" | "Full" | "Not charging")),
            agent_memory: field(&read("/proc/self/status"), "VmRSS"),
        }
    }
}

fn disk() -> (u64, u64) {
    nix::sys::statvfs::statvfs("/").map_or((0, 0), |disk| {
        let block = disk.fragment_size() as u64;
        (disk.blocks() as u64 * block, disk.blocks_available() as u64 * block)
    })
}

fn gigabytes(bytes: u64) -> String {
    format!("{:.1} GB", bytes as f64 / (1u64 << 30) as f64)
}

fn systemctl(arguments: &[&str]) -> String {
    Command::new("systemctl").arg("--no-ask-password").args(arguments).output().map(|out| String::from_utf8_lossy(&out.stdout).into_owned()).unwrap_or_default()
}

pub fn info() -> Info {
    let release = read("/etc/os-release");
    let os = release.lines().find_map(|line| line.strip_prefix("PRETTY_NAME=")).unwrap_or("Linux").trim_matches('"').to_string();
    let lubuntu = folders("/usr/share/xsessions").iter().any(|path| path.file_name().is_some_and(|name| name.eq_ignore_ascii_case("lubuntu.desktop")));
    let cpu = read("/proc/cpuinfo").lines().find(|line| line.starts_with("model name")).and_then(|line| Some(line.split_once(':')?.1.trim().to_string()));
    let watched = ["NetworkManager", "avahi-daemon", "bluetooth", "ssh", "ufw"];
    let mut services: Vec<Service> = watched.iter().zip(systemctl(&[&["is-active"], &watched[..]].concat()).lines())
        .map(|(name, state)| Service { name: (*name).into(), state: state.into() }).collect();
    services.extend(systemctl(&["--failed", "--plain", "--no-legend"]).lines().filter_map(|line| line.split_whitespace().next())
        .map(|name| Service { name: name.into(), state: "failed".into() }));
    let ports = folders("/sys/class/net").iter().filter(|port| port.join("device").exists()).map(|port| {
        let kind = if port.join("phy80211").exists() { "Wi-Fi" } else { "Ethernet" };
        let state = if read(port.join("carrier")) == "1" { "connected" } else { "not connected" };
        format!("{kind} ({}), {state}", port.file_name().unwrap_or_default().to_string_lossy())
    }).collect();
    Info {
        model: read("/sys/class/dmi/id/product_name"),
        os: if lubuntu { os.replacen("Ubuntu", "Lubuntu", 1) } else { os },
        kernel: read("/proc/sys/kernel/osrelease"),
        architecture: std::env::consts::ARCH.into(),
        cpu: cpu.unwrap_or_default(),
        memory: gigabytes(field(&read("/proc/meminfo"), "MemTotal")),
        storage: format!("{} ({} free)", gigabytes(disk().0), gigabytes(disk().1)),
        home: crate::files::home().display().to_string(),
        clock: clock(),
        services,
        ports,
    }
}

/// A rule that comes with the package lets this user do it without a password.
pub fn reboot() -> Reply {
    match Command::new("systemctl").args(["--no-ask-password", "reboot"]).output() {
        Ok(out) if out.status.success() => Reply::Done,
        Ok(out) => crate::server::problem("not-allowed", String::from_utf8_lossy(&out.stderr).trim()),
        Err(e) => crate::server::problem("failed", e),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_processor_and_memory() {
        let mut cpu = Cpu::default();
        cpu.percent("cpu  100 0 100 800 0 0 0 0 0 0");
        assert_eq!(cpu.percent("cpu  150 0 100 850 0 0 0 0 0 0"), 50.0);
        assert_eq!(cpu.percent("cpu  150 0 100 850 0 0 0 0 0 0"), 0.0);
        assert_eq!(field("MemTotal:   3939328 kB\nMemFree: 1 kB", "MemTotal"), 3939328 * 1024);
        let stats = cpu.stats();
        assert!(stats.memory_total > 0 && stats.disk_total > 0 && stats.agent_memory > 0);
    }
}
