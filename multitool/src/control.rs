//! The settings a computer needs every day: Wi-Fi, sound, brightness, clock and power. All go
//! through the system's own services, which decide what this user may do.

use crate::hardware::{folders, name, read};
use crate::run::{self, run};
use serde::Deserialize;
use serde_json::{Value, json};
use std::time::Duration;

const LIMIT: Duration = Duration::from_secs(45);

fn screen() -> Option<(String, i64, i64)> {
    let path = folders("/sys/class/backlight").into_iter().next()?;
    Some((name(&path), read(path.join("brightness")).parse().ok()?, read(path.join("max_brightness")).parse().ok().filter(|max| *max > 0)?))
}

pub fn state() -> Value {
    // "Volume: 0.45 [MUTED]"
    let sound = run::text("wpctl", &["get-volume", "@DEFAULT_AUDIO_SINK@"]).and_then(|text| {
        let volume: f32 = text.split_whitespace().nth(1)?.parse().ok()?;
        Some(json!({ "volume": (volume * 100.0).round().min(100.0), "muted": text.contains("MUTED") }))
    });
    let clock = run::text("timedatectl", &["show", "-p", "NTPSynchronized", "-p", "Timezone"]).unwrap_or_default();
    let field = |key: &str| clock.lines().find_map(|line| line.strip_prefix(key)?.strip_prefix('=')).unwrap_or_default().to_string();
    json!({ "sound": sound, "brightness": screen().map(|(_, now, max)| (now * 100 + max / 2) / max), "synchronized": field("NTPSynchronized") == "yes", "zone": field("Timezone") })
}

#[derive(Deserialize)]
#[serde(tag = "set", rename_all = "kebab-case")]
pub enum Change {
    Volume { value: u32 },
    Mute { value: bool },
    Brightness { value: u32 },
    /// "2026-12-26 21:30", by this computer's own time zone.
    Clock { value: String },
    Power { value: String },
}

fn done(result: Result<run::Output, String>, problem: &str) -> Result<(), String> {
    match result {
        Ok(out) if out.ok => Ok(()),
        Ok(out) => Err(format!("{problem} {}", out.errors.trim().lines().last().unwrap_or_default()).trim().into()),
        Err(e) => Err(e),
    }
}

pub fn change(change: Change) -> Result<(), String> {
    match change {
        Change::Volume { value } => done(run("wpctl", &["set-volume", "@DEFAULT_AUDIO_SINK@", &format!("{}%", value.min(100))], b"", LIMIT, None), "The volume couldn't be changed."),
        Change::Mute { value } => done(run("wpctl", &["set-mute", "@DEFAULT_AUDIO_SINK@", if value { "1" } else { "0" }], b"", LIMIT, None), "The sound couldn't be changed."),
        Change::Brightness { value } => {
            let (name, _, max) = screen().ok_or("This screen's brightness can't be changed.")?;
            // Never fully dark: the way back would be hard to see.
            let value = (max * i64::from(value.clamp(5, 100)) / 100).to_string();
            done(run("busctl", &["call", "org.freedesktop.login1", "/org/freedesktop/login1/session/auto", "org.freedesktop.login1.Session", "SetBrightness", "ssu", "backlight", &name, &value], b"", LIMIT, None), "The brightness couldn't be changed.")
        }
        Change::Clock { value } => {
            let right = value.len() == 16 && value.bytes().enumerate().all(|(i, b)| match i { 4 | 7 => b == b'-', 10 => b == b' ', 13 => b == b':', _ => b.is_ascii_digit() });
            if !right {
                return Err("Enter a date and time.".into());
            }
            let wait = Duration::from_secs(180);
            // The system asks for the password. Afterwards the clock follows the internet again.
            done(run("timedatectl", &["set-ntp", "false"], b"", wait, None), "The clock couldn't be set.")?;
            let set = done(run("timedatectl", &["set-time", &format!("{value}:00")], b"", wait, None), "The clock couldn't be set.");
            let _ = run("timedatectl", &["set-ntp", "true"], b"", wait, None);
            set
        }
        Change::Power { value } => match value.as_str() {
            "sleep" => done(run("systemctl", &["suspend"], b"", LIMIT, None), "It couldn't go to sleep."),
            "restart" => done(run("systemctl", &["reboot"], b"", LIMIT, None), "It couldn't restart."),
            "off" => done(run("systemctl", &["poweroff"], b"", LIMIT, None), "It couldn't shut down."),
            "leave" => done(run("openbox", &["--exit"], b"", LIMIT, None), "The session couldn't be ended."),
            _ => Err("Unknown.".into()),
        },
    }
}

#[derive(Deserialize)]
pub struct Join {
    name: String,
    security: String,
    #[serde(default)]
    password: String,
    /// "2.4", "5", or empty for whichever is better at the moment.
    #[serde(default)]
    band: String,
}

/// One value of a saved network, without nmcli's escaping. `secret` also shows passwords,
/// which NetworkManager only allows this computer's own user.
fn saved_value(id: &str, field: &str, secret: bool) -> Result<String, String> {
    let mut arguments = vec!["-e", "no", "-g", field, "connection", "show", "uuid", id];
    if secret {
        arguments.insert(0, "-s");
    }
    let out = run("nmcli", &arguments, b"", Duration::from_secs(90), None)?;
    if out.ok { Ok(out.text.trim_end_matches('\n').to_string()) } else { Err(out.errors.trim().to_string()) }
}

/// Wi-Fi networks this computer remembers. Never with their passwords.
pub fn saved() -> Vec<Value> {
    let list = run::text("nmcli", &["-t", "-f", "UUID,TYPE,TIMESTAMP,ACTIVE", "connection", "show"]).unwrap_or_default();
    let mut all: Vec<Value> = list.lines().filter_map(|line| {
        let part: Vec<&str> = line.split(':').collect();
        let [id, "802-11-wireless", used, active] = part.as_slice() else { return None };
        let value = |field: &str| saved_value(id, field, false).unwrap_or_default();
        let kind = value("802-11-wireless-security.key-mgmt");
        Some(json!({ "id": id, "name": value("802-11-wireless.ssid"), "used": used.parse::<u64>().unwrap_or(0), "active": *active == "yes", "automatic": value("connection.autoconnect") == "yes",
            "band": match value("802-11-wireless.band").as_str() { "a" => "5", "bg" => "2.4", _ => "" }, "protected": !kind.is_empty(), "hasPassword": kind == "wpa-psk" || kind == "sae" }))
    }).collect();
    all.sort_by_key(|item| (item["active"] != true, std::cmp::Reverse(item["used"].as_u64())));
    all
}

/// Name servers of the network in use: well-known public ones, or its own again. For networks
/// whose own server doesn't answer, such as some hotspots.
pub fn name_servers(public: bool) -> Result<(), String> {
    let list = run::text("nmcli", &["-t", "-f", "UUID,TYPE,DEVICE", "connection", "show", "--active"]).unwrap_or_default();
    let ports: Vec<Vec<&str>> = list.lines().map(|line| line.split(':').collect::<Vec<_>>()).filter(|part| part.len() == 3).collect();
    let part = ["802-11-wireless", "802-3-ethernet"].iter().find_map(|kind| ports.iter().find(|part| part[1] == *kind)).ok_or("Join a network first.")?;
    let (four, six, own) = if public { ("1.1.1.1 9.9.9.9", "2606:4700:4700::1111", "yes") } else { ("", "", "no") };
    done(run("nmcli", &["connection", "modify", "uuid", part[0], "ipv4.dns", four, "ipv4.ignore-auto-dns", own, "ipv6.dns", six, "ipv6.ignore-auto-dns", own], b"", LIMIT, None), "The name servers couldn't be changed.")?;
    done(run("nmcli", &["device", "reapply", part[2]], b"", LIMIT, None), "It is saved, and works after you reconnect.")
}

/// Only what `saved` lists: other connections, such as the cable's, can't be reached here.
fn known(id: &str) -> Result<(), String> {
    if saved().iter().any(|item| item["id"] == id) { Ok(()) } else { Err("This network isn't saved any more.".into()) }
}
pub fn password(id: &str) -> Result<String, String> {
    known(id)?;
    let secret = saved_value(id, "802-11-wireless-security.psk", true).map_err(|_| "The system didn't allow showing it.".to_string())?;
    if secret.is_empty() { Err("No password is saved for this network, or the system didn't allow showing it.".into()) } else { Ok(secret) }
}
pub fn forget(id: &str) -> Result<(), String> {
    known(id)?;
    done(run("nmcli", &["connection", "delete", "uuid", id], b"", Duration::from_secs(90), None), "It couldn't be deleted.")
}

/// The kind of protection as NetworkManager names it, or none for an open network.
fn protection(security: &str) -> Result<Option<&'static str>, String> {
    let has = |word: &str| security.split_whitespace().any(|part| part.starts_with(word));
    if security.is_empty() { Ok(None) }
    else if has("802.1X") { Err("This network needs a user name. Use the network symbol in the bar for it.".into()) }
    else if has("WPA2") || has("WPA1") { Ok(Some("wpa-psk")) }
    else if has("WPA3") { Ok(Some("sae")) }
    else { Err("This network's protection is outdated and unsafe. Use the network symbol in the bar if you must.".into()) }
}

/// The password goes in through a pipe, so it never shows up in the list of programs, and
/// isn't logged. NetworkManager keeps it where only the system can read it.
/// How the last attempt to join a network went. The browser drops its requests when the network
/// changes, so joining runs by itself, and the interface asks for the result afterwards.
static JOINING: std::sync::Mutex<Option<(bool, Result<(), String>)>> = std::sync::Mutex::new(None);
fn joining() -> std::sync::MutexGuard<'static, Option<(bool, Result<(), String>)>> {
    JOINING.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}
pub fn start_join(wanted: Join) -> Result<(), String> {
    let mut state = joining();
    if matches!(*state, Some((true, _))) {
        return Err("Another network is being joined. Wait a moment.".into());
    }
    *state = Some((true, Ok(())));
    drop(state);
    std::thread::spawn(move || {
        let result = std::panic::catch_unwind(|| join(&wanted)).unwrap_or_else(|_| Err("Something went wrong while joining.".into()));
        *joining() = Some((false, result));
    });
    Ok(())
}
pub fn join_state() -> Value {
    match &*joining() {
        None => json!({ "state": "idle" }),
        Some((true, _)) => json!({ "state": "busy" }),
        Some((false, Ok(()))) => json!({ "state": "good" }),
        Some((false, Err(text))) => json!({ "state": "bad", "text": text }),
    }
}

fn join(join: &Join) -> Result<(), String> {
    if join.name.is_empty() || join.name.len() > 32 {
        return Err("This network's name can't be used.".into());
    }
    let known = run::text("nmcli", &["-t", "-f", "NAME,TYPE", "connection", "show"]).unwrap_or_default().lines().any(|line| *line == format!("{}:802-11-wireless", join.name.replace('\\', "\\\\").replace(':', "\\:")));
    let kind = protection(&join.security)?;
    let band = match join.band.as_str() { "" => "", "2.4" => "bg", "5" => "a", _ => return Err("Choose 2.4 GHz, 5 GHz or automatic.".into()) };
    let fresh = !known || !join.password.is_empty();
    if fresh {
        if kind.is_some() && !(8..=63).contains(&join.password.len()) {
            return Err("The password has 8 to 63 characters.".into());
        }
        if join.password.contains(['\n', '\r']) {
            return Err("The password contains a character that can't be used.".into());
        }
        if known {
            let _ = run("nmcli", &["connection", "delete", "id", &join.name], b"", LIMIT, None);
        }
        let mut arguments = vec!["connection", "add", "type", "wifi", "con-name", &join.name, "ssid", &join.name];
        arguments.extend(kind.iter().flat_map(|kind| ["wifi-sec.key-mgmt", kind]));
        done(run("nmcli", &arguments, b"", LIMIT, None), "The network couldn't be saved.")?;
        if kind.is_some() {
            let secret = format!("set wifi-sec.psk {}\nsave persistent\nquit\n", join.password);
            if let Err(e) = done(run("nmcli", &["connection", "edit", "id", &join.name], secret.as_bytes(), LIMIT, None), "The password couldn't be saved.") {
                let _ = run("nmcli", &["connection", "delete", "id", &join.name], b"", LIMIT, None);
                return Err(e);
            }
        }
    }
    done(run("nmcli", &["connection", "modify", "id", &join.name, "802-11-wireless.band", band], b"", LIMIT, None), "The band couldn't be chosen.")?;
    let up = run("nmcli", &["--wait", "35", "connection", "up", "id", &join.name], b"", LIMIT, None)?;
    if up.ok {
        return Ok(());
    }
    if fresh {
        // A wrong password isn't kept, or it would be tried again and again.
        let _ = run("nmcli", &["connection", "delete", "id", &join.name], b"", LIMIT, None);
    } else if !band.is_empty() {
        // A network that worked before shouldn't stay tied to a band that doesn't reach here.
        let _ = run("nmcli", &["connection", "modify", "id", &join.name, "802-11-wireless.band", ""], b"", LIMIT, None);
        let _ = run("nmcli", &["--wait", "35", "connection", "up", "id", &join.name], b"", LIMIT, None);
        return Err(format!("It didn't connect at {} GHz, so it is back to automatic.", join.band));
    }
    Err(if up.errors.contains("Secrets were required") || up.errors.contains("secrets") { "The network refused the connection. Usually the password isn't right. Check capital letters and which network it belongs to.".into() } else { format!("It didn't connect. {}", up.errors.trim().lines().last().unwrap_or_default()) })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chooses_the_protection() {
        assert_eq!(protection(""), Ok(None));
        assert_eq!(protection("WPA1 WPA2"), Ok(Some("wpa-psk")));
        assert_eq!(protection("WPA2 WPA3"), Ok(Some("wpa-psk")));
        assert_eq!(protection("WPA3"), Ok(Some("sae")));
        assert!(protection("WEP").is_err() && protection("WPA2 802.1X").is_err());
    }
    #[test]
    fn refuses_a_clock_that_isnt_one() {
        for bad in ["", "tomorrow", "2026-12-26 21:3", "2026-12-26 21:30; reboot"] {
            assert!(change(Change::Clock { value: bad.into() }).is_err(), "{bad}");
        }
    }
}
