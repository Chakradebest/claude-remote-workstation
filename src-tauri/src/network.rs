//! Asks a device whether it is there, by opening one connection and closing it.

use serde::Serialize;
use std::io::ErrorKind;
use std::net::{TcpStream, ToSocketAddrs};
use std::time::Duration;

#[derive(Serialize, Debug, PartialEq)]
#[serde(rename_all = "kebab-case")]
pub enum Reach {
    /// Something answers on the port.
    Open,
    /// The device answers, but nothing listens on the port.
    PortClosed,
    /// No answer: off, asleep, elsewhere, or behind a firewall.
    NoAnswer,
    /// The name isn't known on this network.
    UnknownName,
}

pub fn check(address: &str, port: u16, timeout: Duration) -> Reach {
    let Ok(found) = (address.trim_matches(['[', ']']), port).to_socket_addrs() else {
        return Reach::UnknownName;
    };
    let mut result = Reach::NoAnswer;
    // A name can have several addresses. Two keep the wait short.
    for socket in found.take(2) {
        match TcpStream::connect_timeout(&socket, timeout) {
            Ok(_) => return Reach::Open,
            Err(e) if e.kind() == ErrorKind::ConnectionRefused => result = Reach::PortClosed,
            Err(_) => {}
        }
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::TcpListener;

    #[test]
    fn tells_the_cases_apart() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        // Windows retries a refused connection for about two seconds.
        let wait = Duration::from_secs(4);
        assert_eq!(check("127.0.0.1", port, wait), Reach::Open);
        drop(listener);
        // Not the port from above: Linux can connect a freed one to itself.
        assert_eq!(check("127.0.0.1", 1, wait), Reach::PortClosed);
        assert_eq!(check("no-such-device.invalid", 22, wait), Reach::UnknownName);
        // TEST-NET-1 is reserved for documentation and never answers.
        assert_eq!(check("192.0.2.1", 22, Duration::from_millis(300)), Reach::NoAnswer);
    }
}
