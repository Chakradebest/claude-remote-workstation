//! What someone allowed: which systems, which checks, when and how fast. Every active check
//! goes through `allow`, and the checks themselves can't go beyond it.

use crate::jobs::Kind;
use serde::{Deserialize, Serialize};
use std::net::Ipv4Addr;

pub const MAX_ADDRESSES: u32 = 1024;

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct Assessment {
    pub id: String,
    pub name: String,
    pub owner: String,
    /// Who allowed it, when and where that is written down.
    pub authorization: String,
    pub targets: Vec<String>,
    pub methods: Vec<String>,
    /// Seconds since 1970.
    pub starts: u64,
    pub ends: u64,
    /// New connections per second.
    pub rate: u32,
    pub contact: String,
    pub stop_conditions: String,
    pub confirmed: bool,
    pub closed: bool,
    pub created: u64,
}

#[derive(Debug, PartialEq, Clone)]
pub enum Target {
    Network { first: u32, last: u32 },
    Host(String),
}

pub fn is_host(text: &str) -> bool {
    text.len() <= 253 && text.contains('.') && text.split('.').all(|part| {
        !part.is_empty() && part.len() <= 63 && part.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-') && !part.starts_with('-') && !part.ends_with('-')
    })
}

pub fn parse_target(text: &str) -> Result<Target, String> {
    let text = text.trim().to_ascii_lowercase();
    let (address, size) = text.split_once('/').unwrap_or((&text, "32"));
    if let Ok(ip) = address.parse::<Ipv4Addr>() {
        let size: u32 = size.parse().ok().filter(|size| *size <= 32).ok_or_else(|| format!("“{text}” isn't a valid network."))?;
        let count = 1u64 << (32 - size);
        if count > MAX_ADDRESSES as u64 {
            return Err(format!("“{text}” has {count} addresses. Up to {MAX_ADDRESSES} are allowed, such as 192.168.1.0/24."));
        }
        let first = u32::from(ip) & !((count - 1) as u32);
        return Ok(Target::Network { first, last: first + (count - 1) as u32 });
    }
    // "1.2.3.4.5" or "999.1.1.1" is a mistyped number, not a name.
    let ends_in_number = text.rsplit('.').next().is_some_and(|end| end.bytes().all(|b| b.is_ascii_digit()));
    if !text.contains('/') && is_host(&text) && !ends_in_number {
        return Ok(Target::Host(text));
    }
    Err(format!("“{text}” isn't an address, a network such as 192.168.1.0/24, or a name such as example.com."))
}

/// Addresses of a home, office or lab, as opposed to the internet.
pub fn is_private(address: u32) -> bool {
    let ip = Ipv4Addr::from(address);
    ip.is_private() || ip.is_link_local() || ip.is_loopback()
}

pub fn check(a: &Assessment) -> Vec<(&'static str, String)> {
    let mut errors = Vec::new();
    let mut need = |field, text: &str, message: &str| if text.trim().chars().count() < 3 { errors.push((field, message.to_string())) };
    need("name", &a.name, "Enter a name.");
    need("owner", &a.owner, "Enter who owns the systems. For your own, enter your name.");
    need("authorization", &a.authorization, "Say who allowed this, when, and where it is written down.");
    need("contact", &a.contact, "Enter who to call if something goes wrong.");
    need("stopConditions", &a.stop_conditions, "Say when you will stop, such as when a service becomes slow.");
    if a.targets.is_empty() {
        errors.push(("targets", "Enter at least one target.".into()));
    }
    if let Some(problem) = a.targets.iter().find_map(|target| parse_target(target).err()) {
        errors.push(("targets", problem));
    }
    if a.methods.is_empty() || a.methods.iter().any(|m| m != "inventory" && m != "website") {
        errors.push(("methods", "Choose at least one kind of check.".into()));
    }
    if a.ends <= a.starts {
        errors.push(("ends", "The end must be after the start.".into()));
    } else if a.ends - a.starts > 90 * 86400 {
        errors.push(("ends", "Up to 90 days. Make a new one after that.".into()));
    }
    if !(1..=20).contains(&a.rate) {
        errors.push(("rate", "Use 1 to 20 connections per second.".into()));
    }
    if !a.confirmed {
        errors.push(("confirmed", "Confirm that you own these systems or have written permission.".into()));
    }
    errors
}

pub fn allow(a: &Assessment, kind: Kind, target: &str, now: u64) -> Result<(), String> {
    if a.closed {
        return Err("This assessment is closed.".into());
    }
    if let Some((_, problem)) = check(a).into_iter().next() {
        return Err(problem);
    }
    if now < a.starts {
        return Err("The allowed time hasn't started yet. If that seems wrong, check this computer's clock.".into());
    }
    if now > a.ends {
        return Err("The allowed time is over. If that seems wrong, check this computer's clock.".into());
    }
    let method = if kind == Kind::Website { "website" } else { "inventory" };
    if !a.methods.iter().any(|allowed| allowed == method) {
        return Err("This assessment doesn't allow this kind of check.".into());
    }
    let wanted = parse_target(target)?;
    let inside = a.targets.iter().filter_map(|text| parse_target(text).ok()).any(|allowed| match (&allowed, &wanted) {
        (Target::Network { first, last }, Target::Network { first: from, last: to }) => first <= from && to <= last,
        // Names match exactly. A permission for example.com doesn't cover its subdomains.
        (one, two) => one == two,
    });
    if inside { Ok(()) } else { Err(format!("“{target}” isn't among the approved targets.")) }
}

#[cfg(test)]
pub mod tests {
    use super::*;

    pub fn sample() -> Assessment {
        Assessment {
            id: "a".into(), name: "Home".into(), owner: "Me".repeat(2), authorization: "My own network".into(), targets: vec!["192.168.1.0/24".into(), "Example.com".into()],
            methods: vec!["inventory".into(), "website".into()], starts: 100, ends: 200, rate: 10, contact: "Me, 555".into(), stop_conditions: "Anything slow".into(), confirmed: true, closed: false, created: 0,
        }
    }

    #[test]
    fn understands_targets() {
        assert_eq!(parse_target("192.168.1.77/24").unwrap(), Target::Network { first: 0xc0a80100, last: 0xc0a801ff });
        assert_eq!(parse_target("10.0.0.5").unwrap(), Target::Network { first: 0x0a000005, last: 0x0a000005 });
        assert_eq!(parse_target(" Shop.Example.com ").unwrap(), Target::Host("shop.example.com".into()));
        for bad in ["10.0.0.0/8", "0.0.0.0/0", "10.0.0.0/33", "999.1.1.1", "-x.com", "a b.com", "http://a.com", "a.com/x", "localhost", "", "a..com", "x.com;ls"] {
            assert!(parse_target(bad).is_err(), "{bad}");
        }
    }
    #[test]
    fn allows_only_what_was_agreed() {
        let a = sample();
        for good in ["192.168.1.0/24", "192.168.1.9", "192.168.1.128/25"] {
            assert_eq!(allow(&a, Kind::Inventory, good, 150), Ok(()), "{good}");
        }
        assert_eq!(allow(&a, Kind::Website, "example.com", 150), Ok(()));
        for bad in ["192.168.2.1", "192.168.0.0/23", "www.example.com", "8.8.8.8"] {
            assert!(allow(&a, Kind::Inventory, bad, 150).is_err(), "{bad}");
        }
        assert!(allow(&a, Kind::Inventory, "192.168.1.9", 99).is_err() && allow(&a, Kind::Inventory, "192.168.1.9", 201).is_err());
        assert!(allow(&Assessment { closed: true, ..sample() }, Kind::Website, "example.com", 150).is_err());
        assert!(allow(&Assessment { methods: vec!["website".into()], ..sample() }, Kind::Inventory, "192.168.1.9", 150).is_err());
    }
    #[test]
    fn every_part_is_required() {
        assert!(check(&sample()).is_empty());
        let empty = Assessment::default();
        let fields: Vec<_> = check(&empty).into_iter().map(|(field, _)| field).collect();
        assert_eq!(fields, ["name", "owner", "authorization", "contact", "stopConditions", "targets", "methods", "ends", "rate", "confirmed"]);
        assert!(!check(&Assessment { rate: 500, ..sample() }).is_empty());
    }
}
