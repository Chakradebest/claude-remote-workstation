//! This computer's own connections, and a step-by-step check of them.

use crate::hardware::{folders, name, read};
use crate::jobs::Job;
use crate::run;
use serde::Serialize;
use serde_json::{Value, json};
use std::net::{TcpStream, ToSocketAddrs};
use std::time::{Duration, Instant};

#[derive(Serialize, Debug, Clone)]
pub struct Interface {
    pub name: String,
    pub kind: &'static str,
    pub driver: String,
    pub up: bool,
    pub speed: Option<i64>,
    pub duplex: String,
    pub mac: String,
    pub addresses: Vec<String>,
    pub received: u64,
    pub sent: u64,
    pub errors: u64,
}

pub fn interfaces() -> Vec<Interface> {
    let addresses: Value = run::text("ip", &["-j", "address"]).and_then(|text| serde_json::from_str(&text).ok()).unwrap_or_default();
    folders("/sys/class/net").into_iter().filter(|port| port.join("device").exists()).map(|port| {
        let interface = name(&port);
        let count = |file: &str| read(port.join("statistics").join(file)).parse::<u64>().unwrap_or(0);
        let own = addresses.as_array().into_iter().flatten().find(|item| item["ifname"] == interface.as_str());
        Interface {
            kind: if port.join("phy80211").exists() { "Wi-Fi" } else { "Ethernet" },
            driver: std::fs::read_link(port.join("device/driver")).map(|path| name(&path)).unwrap_or_default(),
            up: read(port.join("carrier")) == "1",
            speed: read(port.join("speed")).parse().ok().filter(|speed| *speed > 0),
            duplex: read(port.join("duplex")),
            mac: read(port.join("address")),
            addresses: own.and_then(|item| item["addr_info"].as_array()).into_iter().flatten()
                .map(|info| format!("{}/{}", info["local"].as_str().unwrap_or_default(), info["prefixlen"])).collect(),
            received: count("rx_bytes"), sent: count("tx_bytes"), errors: count("rx_errors") + count("tx_errors"),
            name: interface,
        }
    }).collect()
}

pub fn gateways() -> Vec<(String, String)> {
    let routes: Value = run::text("ip", &["-j", "route", "show", "default"]).and_then(|text| serde_json::from_str(&text).ok()).unwrap_or_default();
    routes.as_array().into_iter().flatten().filter_map(|route| Some((route["gateway"].as_str()?.to_string(), route["dev"].as_str()?.to_string()))).collect()
}

/// What the system's own repair found last: see desktop/repair.
pub fn repair() -> Value {
    serde_json::from_str(&read("/run/multitool-net.json")).unwrap_or_default()
}

pub fn name_servers() -> Vec<String> {
    // The real ones, not Ubuntu's own in between.
    let text = ["/run/systemd/resolve/resolv.conf", "/etc/resolv.conf"].iter().map(read).find(|text| text.contains("nameserver")).unwrap_or_default();
    let mut servers: Vec<String> = text.lines().filter_map(|line| line.strip_prefix("nameserver")).map(|server| server.trim().to_string()).collect();
    servers.dedup();
    servers
}

#[derive(Debug, PartialEq, Serialize)]
pub struct Ping {
    pub sent: u32,
    pub received: u32,
    /// Milliseconds: shortest, average, longest, variation.
    pub times: Option<[f32; 4]>,
}
pub fn parse_ping(text: &str) -> Option<Ping> {
    let summary = text.lines().find(|line| line.contains("packets transmitted"))?;
    let mut numbers = summary.split(", ").filter_map(|part| part.split_whitespace().next()?.trim_start_matches('+').parse().ok());
    let (sent, received) = (numbers.next()?, numbers.next()?);
    let times = text.lines().find_map(|line| line.split_once("min/avg/max/mdev = ")).and_then(|(_, rest)| {
        let all: Vec<f32> = rest.split_whitespace().next()?.split('/').filter_map(|n| n.parse().ok()).collect();
        all.try_into().ok()
    });
    Some(Ping { sent, received, times })
}
pub fn ping(address: &str, count: u32, job: &Job) -> Option<Ping> {
    let count_text = count.to_string();
    let out = run::run("ping", &["-n", "-c", &count_text, "-i", "0.25", "-W", "2", address], b"", Duration::from_secs(count as u64 + 6), Some(&job.stop)).ok()?;
    parse_ping(&out.text)
}

/// Goes from the plug outward and stops explaining at the first thing that is broken.
pub fn check(job: &Job) -> Result<Value, String> {
    let mut steps: Vec<Value> = Vec::new();
    let mut add = |name: &str, state: &str, detail: String, advice: &str| steps.push(json!({ "name": name, "state": state, "detail": detail, "advice": advice }));
    job.progress(5, "Looking at the interfaces");
    let interfaces = interfaces();
    let up: Vec<&Interface> = interfaces.iter().filter(|port| port.up).collect();
    for port in &interfaces {
        let speed = port.speed.map(|speed| format!(", {speed} Mbit/s {}", port.duplex)).unwrap_or_default();
        let slow = port.kind == "Ethernet" && port.up && port.speed.is_some_and(|speed| speed < 1000);
        let state = if !port.up { "none" } else if slow || port.errors > 100 { "warn" } else { "good" };
        let advice = if !port.up { "" } else if slow { "Slower than Gigabit. Another cable often helps: old or damaged ones connect only two of four wire pairs. The other side may also be the limit." } else if port.errors > 100 { "This interface counted transmission errors. Try another cable or port." } else { "" };
        add(&format!("{} {}", port.kind, port.name), state, if port.up { format!("connected{speed}") } else { "not connected".into() }, advice);
    }
    if up.is_empty() {
        add("Connection", "bad", "Nothing is connected".into(), "Plug in a cable or join a Wi-Fi network.");
        return Ok(json!({ "steps": steps }));
    }
    let v4 = up.iter().flat_map(|port| &port.addresses).any(|address| !address.contains(':') && !address.starts_with("169.254"));
    let direct = up.iter().any(|port| port.addresses.iter().any(|address| address.starts_with("fe80")));
    add("Address", if v4 { "good" } else if direct { "warn" } else { "bad" }, up.iter().flat_map(|port| &port.addresses).cloned().collect::<Vec<_>>().join(", "),
        if v4 { "" } else if direct { "Only addresses for a direct cable. That is right for a cable to another computer, but there is no router and no internet." } else { "No address was given out. Check the router, or connect again." });

    job.progress(20, "Asking the router");
    let gateways = gateways();
    if gateways.is_empty() {
        add("Router", "none", "None is set".into(), "Normal for a direct cable. For internet, join a network with a router.");
        return Ok(json!({ "steps": steps }));
    }
    for (gateway, port) in &gateways {
        let Some(ping) = ping(gateway, 20, job) else { add("Router", "warn", format!("{gateway}: couldn't be measured"), ""); continue };
        let lost = 100 - ping.received * 100 / ping.sent.max(1);
        let times = ping.times.map(|t| format!(", {:.1} ms on average, up to {:.1} ms", t[1], t[2])).unwrap_or_default();
        let shaky = lost > 0 || ping.times.is_some_and(|t| t[1] > 30.0 || t[3] > 20.0);
        add("Router", if ping.received == 0 { "warn" } else if shaky { "warn" } else { "good" }, format!("{gateway} on {port}: {lost}% lost{times}"),
            if ping.received == 0 { "It doesn't answer pings. Some routers never do, so see whether the next steps work." } else if shaky { "Uneven or lost answers. On Wi-Fi, move closer or change the channel. On a cable, try another." } else { "" });
    }
    job.check()?;
    job.progress(60, "Asking for names");
    let start = Instant::now();
    let names: Vec<(&str, bool, u128)> = ["ubuntu.com", "example.com", "wikipedia.org"].iter().map(|host| {
        let began = Instant::now();
        (*host, (*host, 443).to_socket_addrs().is_ok_and(|mut found| found.next().is_some()), began.elapsed().as_millis())
    }).collect();
    let found = names.iter().filter(|(_, ok, _)| *ok).count();
    let slowest = names.iter().map(|(.., time)| *time).max().unwrap_or(0);
    add("Names (DNS)", if found == 3 && slowest < 500 { "good" } else if found > 0 { "warn" } else { "bad" }, format!("{found} of 3 found, slowest {slowest} ms, servers {}", name_servers().join(", ")),
        if found == 0 { "Names can't be found. If the internet step works, set another DNS server, such as your router's address." } else if slowest >= 500 { "Slow answers make every website feel slow. Another DNS server may help." } else { "" });
    let _ = start;
    job.check()?;
    job.progress(85, "Trying the internet");
    // By number, so that a DNS problem doesn't look like a missing connection.
    let internet = ["1.1.1.1:443", "8.8.8.8:443"].iter().find_map(|address| {
        let began = Instant::now();
        TcpStream::connect_timeout(&address.parse().ok()?, Duration::from_secs(3)).ok().map(|_| began.elapsed().as_millis())
    });
    add("Internet", if internet.is_some() { "good" } else { "bad" }, internet.map(|time| format!("reachable, {time} ms")).unwrap_or("not reachable".into()),
        if internet.is_some() { "" } else { "The router answers, but nothing behind it does. Restart it, or ask the provider." });
    Ok(json!({ "steps": steps }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_ping() {
        let text = "PING 192.168.1.1\n\n--- 192.168.1.1 ping statistics ---\n20 packets transmitted, 19 received, 5% packet loss, time 4790ms\nrtt min/avg/max/mdev = 1.100/2.250/9.400/1.700 ms\n";
        assert_eq!(parse_ping(text), Some(Ping { sent: 20, received: 19, times: Some([1.1, 2.25, 9.4, 1.7]) }));
        let none = "3 packets transmitted, 0 received, +3 errors, 100% packet loss, time 2ms";
        assert_eq!(parse_ping(none), Some(Ping { sent: 3, received: 0, times: None }));
        assert_eq!(parse_ping("ping: unknown host"), None);
    }
}
