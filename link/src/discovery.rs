//! Finding devices without a router, server or internet. The app asks everyone on one network
//! port; agents answer only the one who asked. An answer proves nothing: the encrypted
//! connection that follows does.

use crate::PORT;
use serde::{Deserialize, Serialize};
use socket2::{Domain, Protocol, Socket, Type};
use std::io;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr, SocketAddrV6, UdpSocket};
use std::time::{Duration, Instant};

const ASK: &[u8] = b"workstation-link 1 who is there?";
/// Questions are padded, so an answer is never larger than what caused it. Otherwise the
/// agent could be used to flood someone else.
const SIZE: usize = 512;

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Answer {
    nonce: String,
    pub id: String,
    pub name: String,
    pub port: u16,
    pub version: String,
}
#[derive(Clone, Debug)]
pub struct Found {
    pub answer: Answer,
    pub address: SocketAddr,
    /// The network port it answered on.
    pub interface: u32,
}
/// A network port to ask on.
#[derive(Clone, Debug)]
pub struct Place {
    pub interface: u32,
    pub v4: Vec<Ipv4Addr>,
    pub v6: bool,
}

/// The agent's side. Runs until the socket fails.
pub fn serve(socket: &UdpSocket, id: &str, name: &str, version: &str) -> io::Result<()> {
    let port = socket.local_addr()?.port();
    let mut buffer = [0; SIZE + 1];
    loop {
        let (length, from) = match socket.recv_from(&mut buffer) {
            Ok(got) => got,
            // Windows reports an earlier answer that didn't arrive as an error here.
            Err(e) if e.kind() == io::ErrorKind::ConnectionReset => continue,
            Err(e) => return Err(e),
        };
        if length != SIZE || !buffer.starts_with(ASK) || !is_local(from.ip()) {
            continue;
        }
        let nonce = crate::hex(&buffer[ASK.len()..ASK.len() + 16]);
        let answer = Answer { nonce, id: id.into(), name: name.chars().take(40).collect(), port, version: version.into() };
        let bytes = serde_json::to_vec(&answer)?;
        if bytes.len() <= SIZE {
            let _ = socket.send_to(&bytes, from);
        }
    }
}

/// Private and link-local addresses only: the same network or cable.
pub fn is_local(ip: IpAddr) -> bool {
    match ip.to_canonical() {
        IpAddr::V4(ip) => ip.is_private() || ip.is_link_local() || ip.is_loopback(),
        IpAddr::V6(ip) => ip.is_unicast_link_local() || ip.is_unique_local() || ip.is_loopback(),
    }
}

/// One socket for IPv4 and IPv6.
pub fn listen(port: u16) -> io::Result<UdpSocket> {
    let socket = Socket::new(Domain::IPV6, Type::DGRAM, Some(Protocol::UDP))?;
    socket.set_only_v6(false)?;
    socket.bind(&SocketAddr::from((Ipv6Addr::UNSPECIFIED, port)).into())?;
    Ok(socket.into())
}

/// Asks on every place at once and collects answers for `wait`.
pub fn ask(places: &[Place], wait: Duration) -> Vec<Found> {
    let mut nonce = [0; 16];
    if getrandom::fill(&mut nonce).is_err() {
        return Vec::new();
    }
    let mut question = ASK.to_vec();
    question.extend(nonce);
    question.resize(SIZE, 0);
    let nonce = crate::hex(&nonce);

    std::thread::scope(|scope| {
        let mut waiting = Vec::new();
        for place in places {
            // The cable works with IPv6 alone: both ends always have such an address.
            let v6 = place.v6.then(|| open_v6(place.interface, &question));
            let v4 = place.v4.iter().map(|&own| open_v4(own, &question));
            for socket in v4.chain(v6).flatten() {
                let (nonce, interface) = (&nonce, place.interface);
                waiting.push(scope.spawn(move || collect(&socket, nonce, interface, wait)));
            }
        }
        waiting.into_iter().flat_map(|thread| thread.join().unwrap_or_default()).collect()
    })
}

fn open_v4(own: Ipv4Addr, question: &[u8]) -> io::Result<UdpSocket> {
    let socket = UdpSocket::bind((own, 0))?;
    socket.set_broadcast(true)?;
    let to = if own.is_loopback() { own } else { Ipv4Addr::BROADCAST };
    socket.send_to(question, (to, PORT))?;
    Ok(socket)
}
fn open_v6(interface: u32, question: &[u8]) -> io::Result<UdpSocket> {
    let socket = Socket::new(Domain::IPV6, Type::DGRAM, Some(Protocol::UDP))?;
    socket.set_only_v6(true)?;
    socket.set_multicast_if_v6(interface)?;
    socket.bind(&SocketAddr::from((Ipv6Addr::UNSPECIFIED, 0)).into())?;
    // Every computer on the link listens to this address, but no router passes it on.
    let everyone = Ipv6Addr::new(0xff02, 0, 0, 0, 0, 0, 0, 1);
    socket.send_to(question, &SocketAddr::V6(SocketAddrV6::new(everyone, PORT, 0, interface)).into())?;
    Ok(socket.into())
}

fn collect(socket: &UdpSocket, nonce: &str, interface: u32, wait: Duration) -> Vec<Found> {
    let end = Instant::now() + wait;
    let mut found: Vec<Found> = Vec::new();
    let mut buffer = [0; SIZE];
    while let Some(left) = end.checked_duration_since(Instant::now()).filter(|left| !left.is_zero()) {
        if socket.set_read_timeout(Some(left)).is_err() {
            break;
        }
        let Ok((length, from)) = socket.recv_from(&mut buffer) else { continue };
        let Ok(answer) = serde_json::from_slice::<Answer>(&buffer[..length]) else { continue };
        let known = crate::unhex(&answer.id).is_some_and(|id| id.len() == 32);
        if answer.nonce == nonce && known && is_local(from.ip()) && found.len() < 64 {
            let mut address = from;
            address.set_port(answer.port);
            found.push(Found { answer, address, interface });
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn answers_a_real_question_and_ignores_the_rest() {
        let agent = listen(0).unwrap();
        let port = agent.local_addr().unwrap().port();
        let id = "ab".repeat(32);
        std::thread::spawn(move || serve(&agent, &id, "Parrot", "1"));
        let socket = UdpSocket::bind("127.0.0.1:0").unwrap();
        let to = ("127.0.0.1", port);
        socket.send_to(b"hello", to).unwrap();
        socket.send_to(ASK, to).unwrap();
        let mut question = ASK.to_vec();
        question.resize(SIZE, 1);
        socket.send_to(&question, to).unwrap();
        let nonce = crate::hex(&[1; 16]);
        let found = collect(&socket, &nonce, 3, Duration::from_millis(500));
        assert_eq!(found.len(), 1);
        assert_eq!((found[0].answer.name.as_str(), found[0].address.port(), found[0].interface), ("Parrot", port, 3));

        socket.send_to(&question, to).unwrap();
        assert!(collect(&socket, "another question", 3, Duration::from_millis(300)).is_empty());
    }

    #[test]
    fn only_local_addresses_count() {
        for good in ["192.168.1.5", "10.0.0.1", "169.254.3.4", "fe80::1", "fd00::1", "::ffff:192.168.1.5"] {
            assert!(is_local(good.parse().unwrap()), "{good}");
        }
        for bad in ["8.8.8.8", "2001:4860::1", "::ffff:8.8.8.8"] {
            assert!(!is_local(bad.parse().unwrap()), "{bad}");
        }
    }
}
