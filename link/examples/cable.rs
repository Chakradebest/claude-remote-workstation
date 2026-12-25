//! For tests: finds an agent on one network port and tries it.
//!   cable <interface number> <key file> find | pair <code> | check
use std::time::Duration;
use workstation_link::{client, discovery, identity::Identity, message::*, unhex};

fn main() -> std::io::Result<()> {
    let words: Vec<String> = std::env::args().collect();
    let place = discovery::Place { interface: words[1].parse().unwrap(), v4: vec![], v6: true };
    let identity = match std::fs::read(&words[2]) {
        Ok(bytes) => Identity::from_bytes(&bytes)?,
        Err(_) => {
            let identity = Identity::new()?;
            std::fs::write(&words[2], identity.to_bytes())?;
            identity
        }
    };
    let found = discovery::ask(&[place], Duration::from_millis(1500));
    let found = found.first().ok_or_else(|| std::io::Error::other("no device found"))?;
    println!("found {} at {}", found.answer.name, found.address);
    if words[3] == "find" {
        return Ok(());
    }
    let key = unhex(&found.answer.id).unwrap().try_into().unwrap();
    let own = client::Own { identity: &identity, name: "Test PC", version: "0" };
    let (mut link, welcome) = client::open(&found.address, &own, &key, Duration::from_secs(3))?;
    let reply = if words[3] == "pair" { client::pair(&mut link, &own, &words[4])? } else { client::request(&mut link, &Request::Stats)? };
    println!("paired before: {}, reply: {reply:?}", welcome.paired);
    if matches!(reply, Reply::Problem { .. }) { Err(std::io::Error::other("refused")) } else { Ok(()) }
}
