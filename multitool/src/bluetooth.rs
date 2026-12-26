//! Bluetooth devices that show themselves. Nothing is paired, connected or disturbed.

use crate::hardware::{folders, name};
use crate::jobs::Job;
use crate::run;
use serde::Serialize;
use serde_json::{Value, json};
use std::time::{Duration, Instant};

#[derive(Serialize, Debug, Clone, Default, PartialEq)]
pub struct Found {
    pub address: String,
    pub name: String,
    pub kind: String,
    pub signal: Option<i32>,
    pub paired: bool,
    pub connected: bool,
    pub services: Vec<String>,
}

fn value<'a>(text: &'a str, key: &str) -> Option<&'a str> {
    text.lines().find_map(|line| line.trim().strip_prefix(key)?.strip_prefix(": "))
}

pub fn parse_info(address: &str, text: &str) -> Found {
    let icon = value(text, "Icon").unwrap_or_default();
    let kind = match icon {
        "phone" => "Phone", "computer" => "Computer", "input-keyboard" => "Keyboard", "input-mouse" => "Mouse", "input-gaming" => "Game controller", "video-display" => "Display or TV",
        icon if icon.starts_with("audio") => "Sound", _ => "",
    };
    // "RSSI: 0xffffffc4 (-60)" or "RSSI: -60"
    let signal = value(text, "RSSI").and_then(|text| text.rsplit(['(', ' ']).next()?.trim_end_matches(')').parse().ok());
    Found {
        address: address.into(),
        name: value(text, "Name").or_else(|| value(text, "Alias")).filter(|name| name.replace('-', ":") != address).unwrap_or_default().into(),
        kind: kind.into(),
        signal,
        paired: value(text, "Paired") == Some("yes"),
        connected: value(text, "Connected") == Some("yes"),
        services: text.lines().filter_map(|line| line.trim().strip_prefix("UUID: ")).filter_map(|line| line.split('(').next()).map(|name| name.trim().to_string()).filter(|name| !name.is_empty() && name != "Vendor specific" && name != "Unknown").collect(),
    }
}

pub fn adapter() -> Value {
    let present = folders("/sys/class/bluetooth").iter().map(|path| name(path)).find(|name| !name.contains(':'));
    let shown = run::text("bluetoothctl", &["show"]).unwrap_or_default();
    let yes = |key: &str| value(&shown, key) == Some("yes");
    json!({ "present": present, "tool": run::has("bluetoothctl"), "service": run::text("systemctl", &["is-active", "bluetooth"]).is_some(),
        "name": value(&shown, "Name"), "powered": yes("Powered"), "discoverable": yes("Discoverable"),
        "services": shown.lines().filter_map(|line| line.trim().strip_prefix("UUID: ")).filter_map(|line| line.split('(').next()).map(|name| name.trim()).collect::<Vec<_>>() })
}

pub fn scan(job: &Job) -> Result<Value, String> {
    let adapter = adapter();
    if adapter["present"].is_null() {
        return Err("No Bluetooth adapter is running. See Hardware: it may be missing a driver, or be turned off.".into());
    }
    if adapter["tool"] == false {
        return Err("bluetoothctl isn't installed, which this tool uses.".into());
    }
    if adapter["powered"] == false {
        return Err("Bluetooth is turned off. Turn it on in the Bluetooth menu, then try again.".into());
    }
    const SECONDS: u64 = 15;
    let started = Instant::now();
    let done = std::sync::atomic::AtomicBool::new(false);
    std::thread::scope(|scope| {
        scope.spawn(|| {
            while !done.load(std::sync::atomic::Ordering::SeqCst) {
                job.progress((started.elapsed().as_secs() * 80 / SECONDS).min(80) as u32, "Listening for devices");
                std::thread::sleep(Duration::from_millis(500));
            }
        });
        let _ = run::run("bluetoothctl", &["--timeout", &SECONDS.to_string(), "scan", "on"], b"", Duration::from_secs(SECONDS + 5), Some(&job.stop));
        done.store(true, std::sync::atomic::Ordering::SeqCst);
    });
    job.check()?;
    let list = run::text("bluetoothctl", &["devices"]).unwrap_or_default();
    let mut found = Vec::new();
    for address in list.lines().filter_map(|line| line.strip_prefix("Device ")?.split_whitespace().next()).take(100) {
        job.check()?;
        let device = parse_info(address, &run::text("bluetoothctl", &["info", address]).unwrap_or_default());
        // Without a signal it is only remembered from before.
        if device.signal.is_some() || device.connected || device.paired {
            found.push(device);
        }
    }
    found.sort_by_key(|device| std::cmp::Reverse(device.signal.unwrap_or(-200)));
    Ok(json!({ "adapter": adapter, "devices": found }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_a_device() {
        let text = "Device AA:BB:CC:DD:EE:FF (public)\n\tName: Buds\n\tAlias: Buds\n\tIcon: audio-headset\n\tPaired: yes\n\tConnected: no\n\tUUID: Audio Sink                (0000110b-0000-1000-8000-00805f9b34fb)\n\tUUID: Vendor specific (1)\n\tRSSI: 0xffffffc4 (-60)\n";
        let found = parse_info("AA:BB:CC:DD:EE:FF", text);
        assert_eq!((found.name.as_str(), found.kind.as_str(), found.signal, found.paired, found.connected), ("Buds", "Sound", Some(-60), true, false));
        assert_eq!(found.services, ["Audio Sink"]);
        let unnamed = parse_info("AA:BB:CC:DD:EE:FF", "\tAlias: AA-BB-CC-DD-EE-FF\n\tRSSI: -71\n");
        assert_eq!((unnamed.name.as_str(), unnamed.signal), ("", Some(-71)));
    }
}
