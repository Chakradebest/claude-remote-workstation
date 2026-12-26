//! What is inside and plugged in, read from the files Linux keeps for this.

use crate::run;
use serde::Serialize;
use std::fs;
use std::path::{Path, PathBuf};

pub fn read(path: impl AsRef<Path>) -> String {
    fs::read_to_string(path).map(|text| text.trim().to_string()).unwrap_or_default()
}
fn number(path: impl AsRef<Path>) -> Option<i64> {
    read(path).parse().ok()
}
pub fn folders(path: impl AsRef<Path>) -> Vec<PathBuf> {
    let mut all: Vec<_> = fs::read_dir(path).into_iter().flatten().flatten().map(|item| item.path()).collect();
    all.sort();
    all
}
pub fn name(path: &Path) -> String {
    path.file_name().unwrap_or_default().to_string_lossy().into_owned()
}
fn link(path: impl AsRef<Path>) -> Option<String> {
    fs::read_link(path).ok().map(|target| name(&target))
}

#[derive(Serialize, Clone, Copy, Debug, PartialEq)]
#[serde(rename_all = "kebab-case")]
pub enum State {
    /// A driver runs it.
    Working,
    /// This system has a driver for it, which isn't running.
    DriverIdle,
    /// This system has no driver for it.
    NoDriver,
    /// It doesn't need one of its own.
    Passive,
}
#[derive(Serialize, Clone, Debug)]
pub struct Device {
    pub bus: &'static str,
    pub kind: String,
    pub name: String,
    pub id: String,
    pub driver: String,
    pub state: State,
    pub detail: String,
}

#[derive(Serialize, Debug)]
pub struct System {
    pub model: String,
    pub host: String,
    pub os: String,
    pub kernel: String,
    pub architecture: String,
    pub cpu: String,
    pub cores: usize,
    pub memory: u64,
    pub disk: String,
    pub firmware: String,
}
#[derive(Serialize, Debug)]
pub struct Health {
    /// Busy and total time since the start. The interface compares two answers.
    pub cpu: [u64; 2],
    pub load: String,
    pub memory: [u64; 2],
    pub swap: [u64; 2],
    pub disk: [u64; 2],
    pub uptime: u64,
    pub temperatures: Vec<(String, f32)>,
    pub battery: Option<Battery>,
    pub failed: Vec<String>,
}
#[derive(Serialize, Debug)]
pub struct Battery {
    pub percent: i64,
    pub status: String,
    /// What it holds now, compared with when it was new.
    pub wear: Option<i64>,
}

pub fn system() -> System {
    let release = read("/etc/os-release");
    let os = release.lines().find_map(|line| line.strip_prefix("PRETTY_NAME=")).unwrap_or("Linux").trim_matches('"').to_string();
    let lubuntu = folders("/usr/share/xsessions").iter().any(|path| name(path).eq_ignore_ascii_case("lubuntu.desktop"));
    let cpuinfo = read("/proc/cpuinfo");
    let disks: Vec<String> = folders("/sys/block").iter().filter(|disk| disk.join("device").exists())
        .map(|disk| format!("{} {}, {:.1} GB, {}", read(disk.join("device/model")), name(disk), number(disk.join("size")).unwrap_or(0) as f64 * 512.0 / 1e9,
            if read(disk.join("removable")) == "1" { "removable" } else if read(disk.join("queue/rotational")) == "0" { "solid state" } else { "hard disk" }).trim().to_string())
        .collect();
    System {
        model: format!("{} {}", read("/sys/class/dmi/id/sys_vendor"), read("/sys/class/dmi/id/product_name")).trim().into(),
        host: read("/proc/sys/kernel/hostname"),
        os: if lubuntu { os.replacen("Ubuntu", "Lubuntu", 1) } else { os },
        kernel: read("/proc/sys/kernel/osrelease"),
        architecture: std::env::consts::ARCH.into(),
        cpu: cpuinfo.lines().find(|line| line.starts_with("model name")).and_then(|line| line.split_once(':')).map(|(_, model)| model.trim().into()).unwrap_or_default(),
        cores: std::thread::available_parallelism().map_or(1, usize::from),
        memory: field(&read("/proc/meminfo"), "MemTotal"),
        disk: disks.join("; "),
        firmware: read("/sys/class/dmi/id/bios_version"),
    }
}

/// Kilobytes in lines such as "MemTotal:  3939328 kB", as bytes.
fn field(text: &str, name: &str) -> u64 {
    text.lines().find_map(|line| line.strip_prefix(name)?.strip_prefix(':')?.split_whitespace().next()?.parse::<u64>().ok()).unwrap_or(0) * 1024
}

pub fn health() -> Health {
    let times: Vec<u64> = read("/proc/stat").lines().next().unwrap_or_default().split_whitespace().skip(1).take(8).filter_map(|t| t.parse().ok()).collect();
    let total: u64 = times.iter().sum();
    let idle = times.get(3).unwrap_or(&0) + times.get(4).unwrap_or(&0);
    let memory = read("/proc/meminfo");
    let mut temperatures = Vec::new();
    for sensor in folders("/sys/class/hwmon") {
        let chip = read(sensor.join("name"));
        for file in folders(&sensor) {
            let file = name(&file);
            let Some(base) = file.strip_suffix("_input").filter(|base| base.starts_with("temp")) else { continue };
            // Broken sensors report nonsense, such as 0 or 255 degrees.
            let Some(value) = number(sensor.join(&file)).filter(|t| (1_000..150_000).contains(t)) else { continue };
            let label = read(sensor.join(format!("{base}_label")));
            temperatures.push((format!("{chip} {label}").trim().to_string(), value as f32 / 1000.0));
        }
    }
    let battery = folders("/sys/class/power_supply").into_iter().find(|folder| read(folder.join("type")) == "Battery" && read(folder.join("scope")) != "Device").and_then(|folder| {
        let full = |what: &str| number(folder.join(format!("energy_{what}"))).or_else(|| number(folder.join(format!("charge_{what}"))));
        let wear = full("full").zip(full("full_design")).filter(|(_, new)| *new > 0).map(|(now, new)| (now * 100 / new).min(100));
        Some(Battery { percent: number(folder.join("capacity"))?, status: read(folder.join("status")), wear })
    });
    // Number and place of the disk's root: free space for normal users.
    let disk = run::text("df", &["-B1", "--output=used,avail", "/"]).and_then(|text| {
        let mut numbers = text.lines().nth(1)?.split_whitespace().map(|n| n.parse::<u64>().ok());
        let (used, free) = (numbers.next()??, numbers.next()??);
        Some([used, used + free])
    });
    Health {
        cpu: [total - idle, total],
        load: read("/proc/loadavg").split_whitespace().take(3).collect::<Vec<_>>().join(" "),
        memory: [field(&memory, "MemTotal").saturating_sub(field(&memory, "MemAvailable")), field(&memory, "MemTotal")],
        swap: [field(&memory, "SwapTotal").saturating_sub(field(&memory, "SwapFree")), field(&memory, "SwapTotal")],
        disk: disk.unwrap_or_default(),
        uptime: read("/proc/uptime").split('.').next().and_then(|t| t.parse().ok()).unwrap_or(0),
        temperatures,
        battery,
        failed: run::text("systemctl", &["--failed", "--plain", "--no-legend"]).unwrap_or_default().lines().filter_map(|line| line.split_whitespace().next()).map(Into::into).collect(),
    }
}

/// Whether this system has a driver for a device, by the patterns that drivers announce.
struct Drivers(Vec<(String, String)>);
impl Drivers {
    fn load() -> Self {
        let folder = PathBuf::from("/lib/modules").join(read("/proc/sys/kernel/osrelease"));
        let mut all = Vec::new();
        for file in ["modules.alias", "modules.builtin.alias"] {
            for line in fs::read_to_string(folder.join(file)).unwrap_or_default().lines() {
                let mut words = line.split_whitespace().skip(1);
                if let (Some(pattern), Some(module)) = (words.next(), words.next())
                    && (pattern.starts_with("usb:") || pattern.starts_with("pci:"))
                {
                    all.push((pattern.to_string(), module.to_string()));
                }
            }
        }
        Self(all)
    }
    fn find(&self, alias: &str) -> Option<&str> {
        self.0.iter().find(|(pattern, _)| fits(pattern.as_bytes(), alias.as_bytes())).map(|(_, module)| module.as_str())
    }
}
/// `*` stands for anything, as in "usb:v0489pE04Ed*". `[...]` for one of several characters.
fn fits(pattern: &[u8], text: &[u8]) -> bool {
    match (pattern.first(), text.first()) {
        (None, None) => true,
        (Some(b'*'), _) => fits(&pattern[1..], text) || (!text.is_empty() && fits(pattern, &text[1..])),
        (Some(b'?'), Some(_)) => fits(&pattern[1..], &text[1..]),
        (Some(b'['), Some(c)) => {
            let Some(end) = pattern.iter().position(|b| *b == b']') else { return false };
            let set = &pattern[1..end];
            let inside = set.contains(c) || set.windows(3).any(|w| w[1] == b'-' && (w[0]..=w[2]).contains(c));
            inside && fits(&pattern[end + 1..], &text[1..])
        }
        (Some(a), Some(b)) => a == b && fits(&pattern[1..], &text[1..]),
        _ => false,
    }
}

/// Names from the lists that come with Lubuntu.
struct Names(String);
impl Names {
    fn load(file: &str) -> Self {
        Self(["/usr/share/misc", "/usr/share/hwdata", "/var/lib/usbutils"].iter().find_map(|folder| {
            let bytes = fs::read(Path::new(folder).join(file)).ok()?;
            Some(String::from_utf8_lossy(&bytes).into_owned())
        }).unwrap_or_default())
    }
    fn find(&self, vendor: &str, product: &str) -> String {
        let mut lines = self.0.lines().skip_while(|line| !line.starts_with(vendor));
        let Some(maker) = lines.next().and_then(|line| line.get(4..)).map(str::trim) else { return String::new() };
        let model = lines.take_while(|line| line.starts_with('\t') || line.starts_with('#')).find_map(|line| line.strip_prefix('\t')?.strip_prefix(product)).map(str::trim);
        format!("{maker} {}", model.unwrap_or_default()).trim().into()
    }
}

fn usb_kind(class: &str, interfaces: &[(String, String)]) -> String {
    let main = if class == "00" || class == "ef" { interfaces.first().map(|(class, _)| class.as_str()).unwrap_or(class) } else { class };
    match main {
        "01" => "Sound", "02" | "0a" => "Network or serial", "03" => "Keyboard, mouse or controller", "06" => "Camera", "07" => "Printer", "08" => "Storage",
        "09" => "USB hub", "0b" => "Card reader", "0e" => "Video", "e0" => "Wireless", _ => "Other",
    }.into()
}

fn usb(drivers: &Drivers) -> Vec<Device> {
    let names = Names::load("usb.ids");
    folders("/sys/bus/usb/devices").into_iter().filter(|path| path.join("idVendor").exists()).map(|path| {
        let (vendor, product) = (read(path.join("idVendor")), read(path.join("idProduct")));
        let parts: Vec<PathBuf> = folders(&path).into_iter().filter(|part| part.join("bInterfaceClass").exists()).collect();
        let interfaces: Vec<(String, String)> = parts.iter().map(|part| (read(part.join("bInterfaceClass")), read(part.join("bInterfaceProtocol")))).collect();
        let mut running: Vec<String> = parts.iter().filter_map(|part| link(part.join("driver"))).collect();
        running.dedup();
        let possible = parts.iter().find_map(|part| drivers.find(&read(part.join("modalias"))).map(String::from));
        let kind = usb_kind(&read(path.join("bDeviceClass")), &interfaces);
        let own = format!("{} {}", read(path.join("manufacturer")), read(path.join("product")));
        let listed = names.find(&vendor, &product);
        let speed = number(path.join("speed")).unwrap_or(0);
        Device {
            bus: "USB",
            state: if !running.is_empty() { State::Working } else if possible.is_some() { State::DriverIdle } else if parts.is_empty() { State::Passive } else { State::NoDriver },
            driver: if running.is_empty() { possible.unwrap_or_default() } else { running.join(", ") },
            name: if own.trim().is_empty() { if listed.is_empty() { "Unnamed device".into() } else { listed } } else { own.trim().into() },
            id: format!("{vendor}:{product}"),
            detail: format!("USB {}, {speed} Mbit/s, port {}", read(path.join("version")).trim(), name(&path)),
            kind,
        }
    }).collect()
}

fn pci(drivers: &Drivers) -> Vec<Device> {
    let names = Names::load("pci.ids");
    folders("/sys/bus/pci/devices").into_iter().map(|path| {
        let hex = |file: &str| read(path.join(file)).trim_start_matches("0x").to_string();
        let (vendor, product, class) = (hex("vendor"), hex("device"), hex("class"));
        let kind = match class.get(..4).unwrap_or_default() {
            "0200" => "Ethernet", "0280" => "Wi-Fi", "0300" | "0380" => "Graphics", "0403" | "0401" => "Sound", "0106" | "0101" | "0108" => "Storage",
            "0c03" => "USB controller", "0c05" => "Sensors", "0600" | "0601" | "0604" => "Internal", "0780" | "1180" | "0880" => "Internal", _ => "Other",
        };
        let running = link(path.join("driver"));
        let possible = drivers.find(&read(path.join("modalias"))).map(String::from);
        let listed = names.find(&vendor, &product);
        Device {
            bus: "PCI",
            state: if running.is_some() { State::Working } else if kind == "Internal" { State::Passive } else if possible.is_some() { State::DriverIdle } else { State::NoDriver },
            driver: running.or(possible).unwrap_or_default(),
            name: if listed.is_empty() { format!("Unnamed {} device", kind.to_lowercase()) } else { listed },
            id: format!("{vendor}:{product}"),
            detail: format!("slot {}", name(&path)),
            kind: kind.into(),
        }
    }).collect()
}

pub fn devices() -> Vec<Device> {
    let drivers = Drivers::load();
    let mut all = usb(&drivers);
    all.extend(pci(&drivers));
    all
}

#[derive(Serialize, Debug)]
pub struct Ability {
    pub name: &'static str,
    /// "yes", "no" or "unknown".
    pub state: &'static str,
    pub detail: String,
}

/// 2.4 GHz, 5 GHz and the Wi-Fi generation, from what `iw phy` prints.
fn radio_facts(text: &str) -> (bool, bool, u8) {
    let channel = |from: f32, to: f32| text.lines().filter(|line| !line.contains("disabled")).filter_map(|line| line.trim().strip_prefix("* ")?.split_once(" MHz")?.0.parse::<f32>().ok()).any(|mhz| (from..to).contains(&mhz));
    let generation = if text.contains("EHT ") { 7 } else if text.contains("HE Iftypes") || text.contains("HE PHY") { 6 } else if text.contains("VHT Capabilities") { 5 } else { 4 };
    (channel(2400.0, 2500.0), channel(5000.0, 5900.0), generation)
}

/// What this hardware can and can't do, stated plainly.
pub fn abilities() -> Vec<Ability> {
    let ability = |name, yes: Option<bool>, detail: String| Ability { name, state: match yes { Some(true) => "yes", Some(false) => "no", None => "unknown" }, detail };
    let nets = folders("/sys/class/net");
    let wifi = nets.iter().find(|port| port.join("phy80211").exists());
    let ethernet = nets.iter().find(|port| port.join("device").exists() && !port.join("phy80211").exists());
    let radio = wifi.and_then(|port| link(port.join("phy80211"))).and_then(|phy| run::text("iw", &["phy", &phy, "info"]));
    let bands = radio.as_deref().map(radio_facts);
    let modes = |mode: &str| radio.as_ref().map(|text| text.lines().any(|line| line.trim() == format!("* {mode}")));
    let video: Vec<String> = folders("/sys/class/video4linux").iter().map(|path| read(path.join("name"))).collect();
    let bluetooth = folders("/sys/class/bluetooth");
    let needs_iw = || "iw isn't installed, so this can't be read".to_string();
    vec![
        ability("Wi-Fi", Some(wifi.is_some()), wifi.map(|port| format!("{}, driver {}", name(port), link(port.join("device/driver")).unwrap_or_default())).unwrap_or("No adapter found".into())),
        ability("2.4 GHz Wi-Fi", if wifi.is_none() { Some(false) } else { bands.map(|b| b.0) }, if radio.is_some() { "Reaches further, but is often crowded".into() } else { needs_iw() }),
        ability("5 GHz Wi-Fi", if wifi.is_none() { Some(false) } else { bands.map(|b| b.1) }, if radio.is_some() { "Faster and quieter, but reaches less far".into() } else { needs_iw() }),
        ability("Wi-Fi 5 or newer", if wifi.is_none() { Some(false) } else { bands.map(|b| b.2 >= 5) }, bands.map_or_else(needs_iw, |b| format!("This card is Wi-Fi {}. Only another card could change that", b.2))),
        ability("Wi-Fi monitor mode", if wifi.is_none() { Some(false) } else { modes("monitor") }, if radio.is_some() { "What the driver says. The Multitool doesn't use it".into() } else { needs_iw() }),
        ability("Hosting a Wi-Fi network", if wifi.is_none() { Some(false) } else { modes("AP") }, if radio.is_some() { "What the driver says".into() } else { needs_iw() }),
        ability("Ethernet", Some(ethernet.is_some()), ethernet.map(|port| format!("{}, driver {}", name(port), link(port.join("device/driver")).unwrap_or_default())).unwrap_or("No port found".into())),
        ability("Bluetooth", Some(!bluetooth.is_empty()), bluetooth.first().map(|path| name(path)).unwrap_or("No running adapter found".into())),
        ability("Cameras and video sources", Some(!video.is_empty()), if video.is_empty() { "None found".into() } else { video.join(", ") }),
        ability("HDMI input", Some(false), "Built-in HDMI ports only send a picture out. Receiving one needs extra hardware".into()),
        ability("Acting as a USB device", Some(!folders("/sys/class/udc").is_empty()), "Needed for a direct USB cable to another computer".into()),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn patterns_find_drivers() {
        assert!(fits(b"usb:v0489pE04Ed*dc*dsc*", b"usb:v0489pE04Ed0002dcE0dsc01"));
        assert!(fits(b"usb:v*p*d*dc*dsc*dp*ic08isc06ip[56]*", b"usb:v1p2d3dc0dsc0dp0ic08isc06ip50in00"));
        assert!(!fits(b"pci:v00008086d*", b"pci:v000014E4d000016B5"));
    }
    #[test]
    fn names_come_from_the_right_maker() {
        let names = Names("0489  Foxconn / Hon Hai\n\te04e  Bluetooth\n04f2  Chicony\n\tb336  HD WebCam\n".into());
        assert_eq!(names.find("04f2", "b336"), "Chicony HD WebCam");
        assert_eq!(names.find("0489", "b336"), "Foxconn / Hon Hai");
        assert_eq!(names.find("ffff", "0000"), "");
    }
    #[test]
    fn this_computer_can_be_read() {
        let (system, health) = (system(), health());
        assert!(!system.os.is_empty() && system.memory > 0 && health.memory[1] == system.memory && health.disk[1] > 0, "{system:?} {health:?}");
        assert_eq!(abilities().len(), 11);
    }
    #[test]
    fn reads_the_bands_of_the_card() {
        let ar9462 = "Band 1:\n\t\tHT20/HT40\n\t\t\t* 2412.0 MHz [1] (20.0 dBm)\n\tBand 2:\n\t\t\t* 5180.0 MHz [36] (20.0 dBm)\n";
        assert_eq!(radio_facts(ar9462), (true, true, 4));
        assert_eq!(radio_facts("* 2412 MHz [1] (20.0 dBm)\n* 5180 MHz [36] (disabled)\n"), (true, false, 4));
        assert_eq!(radio_facts("* 5180 MHz [36] (20.0 dBm)\n\t\tVHT Capabilities (0x338):\n").2, 5);
    }
}
