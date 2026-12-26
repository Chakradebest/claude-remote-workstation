//! Networks nearby, from what they announce themselves. Listening only: NetworkManager does
//! the same scan as the system's own Wi-Fi menu.

use crate::jobs::Job;
use crate::run;
use serde::Serialize;
use serde_json::{Value, json};
use std::time::Duration;

#[derive(Serialize, Debug, Clone, PartialEq)]
pub struct Network {
    pub name: String,
    pub address: String,
    pub channel: u32,
    pub frequency: u32,
    /// 0 to 100.
    pub signal: u32,
    pub rate: String,
    pub security: String,
    pub rating: &'static str,
    pub connected: bool,
}

/// Splits nmcli's short lines at ":" and undoes "\:".
fn fields(line: &str) -> Vec<String> {
    let mut all = vec![String::new()];
    let mut letters = line.chars();
    while let Some(letter) = letters.next() {
        match letter {
            '\\' => all.last_mut().unwrap().extend(letters.next()),
            ':' => all.push(String::new()),
            _ => all.last_mut().unwrap().push(letter),
        }
    }
    all
}

fn rating(security: &str) -> &'static str {
    let has = |word: &str| security.split_whitespace().any(|part| part.starts_with(word));
    if security.is_empty() || security == "--" { "open" }
    else if has("WEP") || (has("WPA1") && !has("WPA2") && !has("WPA3")) { "broken" }
    else if has("WPA1") { "weak" }
    else if has("WPA3") { "strong" }
    else if has("OWE") { "strong" }
    else { "good" }
}

pub fn parse(text: &str) -> Vec<Network> {
    let mut all: Vec<Network> = text.lines().filter_map(|line| {
        let part = fields(line);
        let [connected, name, address, channel, frequency, rate, signal, security] = part.as_slice() else { return None };
        Some(Network {
            name: name.clone(), address: address.clone(), channel: channel.parse().ok()?, frequency: frequency.split_whitespace().next()?.parse().ok()?,
            signal: signal.parse().ok()?, rate: rate.clone(), security: if security == "--" { String::new() } else { security.clone() }, rating: rating(security), connected: connected == "*",
        })
    }).collect();
    all.sort_by_key(|network| std::cmp::Reverse(network.signal));
    all
}

/// How crowded each 2.4 GHz channel is: every network also disturbs four channels to each side.
fn crowding(networks: &[Network]) -> Vec<(u32, u32)> {
    [1, 6, 11].iter().map(|&channel| {
        let load = networks.iter().filter(|network| network.frequency < 3000 && !network.connected)
            .map(|network| { let away = network.channel.abs_diff(channel); if away > 4 { 0 } else { network.signal * (5 - away) / 5 } }).sum();
        (channel, load)
    }).collect()
}

pub fn advice(networks: &[Network]) -> Vec<Value> {
    let mut all = Vec::new();
    let mut say = |state: &str, title: String, text: String| all.push(json!({ "state": state, "title": title, "text": text }));
    if let Some(own) = networks.iter().find(|network| network.connected) {
        match own.rating {
            "open" => say("bad", format!("“{}” has no password", own.name), "Anyone nearby can join and read unencrypted traffic. If it is yours, turn on WPA2 or WPA3 in the router.".into()),
            "broken" => say("bad", format!("“{}” uses {}", own.name, own.security), "This protection can be broken quickly. If it is yours, change it to WPA2 (AES) or WPA3 in the router.".into()),
            "weak" => say("warn", format!("“{}” still allows WPA1", own.name), "Turn off WPA1 and TKIP in the router, and keep WPA2 (AES) or WPA3.".into()),
            _ => say("good", format!("“{}” uses {}", own.name, own.security), "That is up to date.".into()),
        }
        if own.signal < 45 {
            say("warn", format!("Weak signal, {}%", own.signal), "Move closer to the router, or away from walls and metal.".into());
        }
        if own.frequency < 3000 {
            if networks.iter().any(|network| network.name == own.name && network.frequency > 4900 && network.signal > 45) {
                say("warn", "The same network is available at 5 GHz".into(), "5 GHz is usually faster and less crowded. Connect to that one if you have the choice.".into());
            }
            let crowding = crowding(networks);
            let near = crowding.iter().min_by_key(|(channel, _)| channel.abs_diff(own.channel)).unwrap();
            let best = crowding.iter().min_by_key(|(_, load)| *load).unwrap();
            if ![1, 6, 11].contains(&own.channel) {
                say("warn", format!("Channel {} overlaps two others", own.channel), format!("At 2.4 GHz only channels 1, 6 and 11 keep apart. Channel {} is the quietest here.", best.0));
            } else if best.1 + 40 < near.1 {
                say("warn", format!("Channel {} is crowded", own.channel), format!("Channel {} is quieter here. You can change it in the router.", best.0));
            }
        }
    }
    let open = networks.iter().filter(|network| network.rating == "open").count();
    if open > 0 {
        say("none", format!("{open} nearby without a password"), "Don't use networks you don't know for anything private.".into());
    }
    all
}

pub fn scan(job: &Job) -> Result<Value, String> {
    if !run::has("nmcli") {
        return Err("NetworkManager isn't installed, which this tool uses to look for networks.".into());
    }
    let radio = run::text("nmcli", &["-t", "-f", "WIFI-HW,WIFI", "radio"]).unwrap_or_default();
    match radio.trim() {
        text if text.starts_with("missing") => return Err("This computer has no Wi-Fi adapter with a working driver.".into()),
        text if text.ends_with("disabled") => return Err("Wi-Fi is turned off. Turn it on in the network menu, then try again.".into()),
        _ => {}
    }
    job.progress(20, "Listening for networks");
    let out = run::run("nmcli", &["-t", "-f", "IN-USE,SSID,BSSID,CHAN,FREQ,RATE,SIGNAL,SECURITY", "device", "wifi", "list", "--rescan", "yes"], b"", Duration::from_secs(40), Some(&job.stop))?;
    job.check()?;
    if !out.ok {
        return Err(format!("The scan didn't work. {}", out.errors.trim()));
    }
    let networks = parse(&out.text);
    Ok(json!({ "advice": advice(&networks), "crowding": crowding(&networks), "networks": networks }))
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = "*:Home: upstairs:20\\:BE\\:B8\\:00\\:00\\:01:3:2422 MHz:130 Mbit/s:80:WPA1 WPA2\n :Home\\: upstairs:20\\:BE\\:B8\\:00\\:00\\:02:36:5180 MHz:270 Mbit/s:70:WPA2 WPA3\n :Café:20\\:BE\\:B8\\:00\\:00\\:03:6:2437 MHz:54 Mbit/s:60:--\n ::20\\:BE\\:B8\\:00\\:00\\:04:6:2437 MHz:54 Mbit/s:30:WEP\n";

    #[test]
    fn reads_names_with_colons_and_rates_protection() {
        let networks = parse(&SAMPLE.replacen("Home: up", "Home\\: up", 1));
        assert_eq!(networks.len(), 4);
        assert_eq!((networks[0].name.as_str(), networks[0].address.as_str(), networks[0].connected), ("Home: upstairs", "20:BE:B8:00:00:01", true));
        assert_eq!(networks.iter().map(|n| n.rating).collect::<Vec<_>>(), ["weak", "strong", "open", "broken"]);
    }
    #[test]
    fn gives_advice_for_the_own_network_only() {
        let networks = parse(&SAMPLE.replacen("Home: up", "Home\\: up", 1));
        let titles: Vec<String> = advice(&networks).iter().map(|a| a["title"].as_str().unwrap().to_string()).collect();
        assert!(titles[0].contains("WPA1") && titles.iter().any(|t| t.contains("5 GHz")) && titles.iter().any(|t| t.contains("Channel 3")), "{titles:?}");
        assert!(!titles.iter().any(|t| t.contains("WEP")));
    }
}
