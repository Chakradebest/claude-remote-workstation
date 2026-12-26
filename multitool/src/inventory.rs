//! Which devices are in an approved network, and which common services they offer. It opens
//! ordinary connections, slowly, and closes them again. Nothing is sent and no login is tried.

use crate::assess::{Assessment, Target, is_private, parse_target};
use crate::jobs::Job;
use crate::run;
use serde_json::{Value, json};
use std::net::{Ipv4Addr, SocketAddr, TcpStream};
use std::sync::Mutex;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::{Duration, Instant};

/// Port, name, and for some a finding: how serious, why, and what to do.
type Service = (u16, &'static str, Option<(&'static str, &'static str, &'static str)>);
const SERVICES: &[Service] = &[
    (21, "FTP", Some(("medium", "FTP sends passwords and files without encryption.", "Turn it off, or use SFTP instead."))),
    (22, "SSH", None),
    (23, "Telnet", Some(("high", "Telnet sends everything, including passwords, without encryption.", "Turn it off and use SSH."))),
    (53, "DNS", None),
    (80, "Web (HTTP)", None),
    (139, "Windows sharing, old", Some(("medium", "This old form of file sharing has known weaknesses.", "Turn off NetBIOS and SMB 1 if no old device needs them."))),
    (443, "Web (HTTPS)", None),
    (445, "Windows sharing", None),
    (554, "Camera video (RTSP)", Some(("low", "A camera offers its video here.", "Check that it asks for a strong password and has current firmware."))),
    (1883, "Smart home messages (MQTT)", Some(("medium", "Without encryption, others in the network can read these messages.", "Use port 8883 with TLS, and require a login."))),
    (3389, "Remote Desktop", Some(("low", "This computer can be controlled from the network.", "Keep it only if you use it. Never forward it in the router."))),
    (5555, "Android debugging", Some(("high", "Anyone in the network can ask to control this device, and gets full access once it is accepted.", "Turn off ADB debugging in the device's developer options when you don't need it."))),
    (5900, "Screen sharing (VNC)", Some(("medium", "VNC is often weakly protected.", "Turn it off, or use it through SSH only."))),
    (8080, "Web, second", None),
    (8443, "Web, second, encrypted", None),
    (9100, "Printer", Some(("low", "Everyone in the network can print here.", "Normal at home. Never make it reachable from outside."))),
];

/// Lets connections start no faster than agreed, however many threads ask.
struct Pace {
    next: Mutex<Instant>,
    gap: Duration,
}
impl Pace {
    fn wait(&self) {
        let at = {
            let mut next = self.next.lock().unwrap();
            let at = (*next).max(Instant::now());
            *next = at + self.gap;
            at
        };
        std::thread::sleep(at.saturating_duration_since(Instant::now()));
    }
}

pub fn scan(job: &Job, assessment: &Assessment, target: &str) -> Result<Value, String> {
    let Target::Network { first, last } = parse_target(target)? else {
        return Err("Enter an address or network for this check, such as 192.168.1.0/24.".into());
    };
    if !(first..=last).all(is_private) {
        return Err("This check is for local networks only, such as 192.168.x.x or 10.x.x.x.".into());
    }
    // The first and last address of a network belong to the network itself.
    let hosts: Vec<u32> = if last - first > 2 { (first + 1..last).collect() } else { (first..=last).collect() };
    let pace = Pace { next: Mutex::new(Instant::now()), gap: Duration::from_secs(1) / assessment.rate };
    let still_allowed = || {
        job.check()?;
        if crate::store::now() > assessment.ends { Err("The allowed time ended during the check.".to_string()) } else { Ok(()) }
    };

    let (alive, counted) = (Mutex::new(Vec::new()), AtomicU32::new(0));
    each(&hosts, 16, &still_allowed, |&host| {
        pace.wait();
        let address = Ipv4Addr::from(host).to_string();
        if run::run("ping", &["-n", "-c", "1", "-W", "1", &address], b"", Duration::from_secs(3), Some(&job.stop)).is_ok_and(|out| out.ok) {
            alive.lock().unwrap().push(host);
        }
        let done = counted.fetch_add(1, Ordering::SeqCst) + 1;
        job.progress(done * 40 / hosts.len() as u32, &format!("Looking for devices, {done} of {}", hosts.len()));
    })?;
    // Some devices don't answer pings, but this computer has just learned their address.
    let neighbours: Value = run::text("ip", &["-j", "-4", "neigh"]).and_then(|text| serde_json::from_str(&text).ok()).unwrap_or_default();
    let neighbours: Vec<(u32, String)> = neighbours.as_array().into_iter().flatten()
        .filter_map(|item| Some((item["dst"].as_str()?.parse::<Ipv4Addr>().ok()?.into(), item["lladdr"].as_str()?.to_string()))).collect();
    let mut alive = alive.into_inner().unwrap();
    alive.extend(neighbours.iter().map(|(host, _)| *host).filter(|host| hosts.contains(host)));
    alive.sort_unstable();
    alive.dedup();

    let tries: Vec<(u32, &Service)> = alive.iter().flat_map(|host| SERVICES.iter().map(move |service| (*host, service))).collect();
    let (open, counted) = (Mutex::new(Vec::new()), AtomicU32::new(0));
    each(&tries, 16, &still_allowed, |(host, service)| {
        pace.wait();
        if TcpStream::connect_timeout(&SocketAddr::from((Ipv4Addr::from(*host), service.0)), Duration::from_millis(900)).is_ok() {
            open.lock().unwrap().push((*host, *service));
        }
        let done = counted.fetch_add(1, Ordering::SeqCst) + 1;
        job.progress(40 + done * 60 / tries.len() as u32, &format!("Asking {} devices for common services", alive.len()));
    })?;
    let mut open = open.into_inner().unwrap();
    open.sort_unstable_by_key(|(host, service)| (*host, service.0));
    let devices: Vec<Value> = alive.iter().map(|host| json!({
        "address": Ipv4Addr::from(*host).to_string(),
        "mac": neighbours.iter().find(|(other, _)| other == host).map(|(_, mac)| mac),
        "services": open.iter().filter(|(other, _)| other == host).map(|(_, service)| json!({ "port": service.0, "name": service.1 })).collect::<Vec<_>>(),
    })).collect();
    let findings: Vec<Value> = open.iter().filter_map(|(host, service)| {
        let (risk, why, fix) = service.2?;
        Some(json!({ "risk": risk, "title": format!("{} on {}", service.1, Ipv4Addr::from(*host)), "why": why, "fix": fix, "evidence": format!("Port {} accepted a connection", service.0) }))
    }).collect();
    Ok(json!({ "devices": devices, "findings": findings, "asked": hosts.len(), "ports": SERVICES.iter().map(|s| s.0).collect::<Vec<_>>() }))
}

/// Works through a list with a few threads, and ends early when it may not go on.
fn each<T: Sync>(items: &[T], threads: usize, allowed: &(dyn Fn() -> Result<(), String> + Sync), work: impl Fn(&T) + Sync) -> Result<(), String> {
    let (next, problem) = (AtomicU32::new(0), Mutex::new(None));
    std::thread::scope(|scope| {
        for _ in 0..threads {
            scope.spawn(|| {
                while let Some(item) = items.get(next.fetch_add(1, Ordering::SeqCst) as usize) {
                    if let Err(e) = allowed() {
                        problem.lock().unwrap().get_or_insert(e);
                        return;
                    }
                    work(item);
                }
            });
        }
    });
    problem.into_inner().unwrap().map_or(Ok(()), Err)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::assess::tests::sample;
    use std::net::TcpListener;

    #[test]
    fn finds_an_open_service_and_explains_it() {
        // 127.0.0.77 is this computer, but nothing else uses it.
        let Ok(_listener) = TcpListener::bind("127.0.0.77:5555") else { return };
        let a = Assessment { targets: vec!["127.0.0.77".into()], ends: u64::MAX, rate: 20, ..sample() };
        let began = Instant::now();
        let result = scan(&Job::test(), &a, "127.0.0.77").unwrap();
        assert!(began.elapsed() > Duration::from_millis(700), "17 connections at 20 per second");
        let device = &result["devices"][0];
        assert!(device["services"].as_array().unwrap().iter().any(|s| s["port"] == 5555), "{result}");
        assert_eq!(result["findings"].as_array().unwrap().iter().filter(|f| f["risk"] == "high").count(), 1);
    }
    #[test]
    fn stays_local_and_stops() {
        assert!(scan(&Job::test(), &sample(), "8.8.8.8").unwrap_err().contains("local"));
        let job = Job::test();
        job.stop.store(true, Ordering::SeqCst);
        assert_eq!(scan(&job, &Assessment { ends: u64::MAX, ..sample() }, "192.168.1.0/24").unwrap_err(), crate::jobs::STOPPED);
        assert!(scan(&Job::test(), &Assessment { ends: 1, ..sample() }, "127.0.0.1").unwrap_err().contains("time"));
    }
}
