//! An encrypted, authenticated connection: the Noise protocol, pattern XX. Each side proves
//! it holds its key. Whether that key is trusted is for the caller to decide. No certificates,
//! so a device with a wrong clock still connects.

use crate::identity::Identity;
use serde::{Serialize, de::DeserializeOwned};
use snow::{Builder, StatelessTransportState, params::NoiseParams};
use std::io::{self, Read, Write};
use std::net::{Shutdown, SocketAddr, TcpStream};
use std::sync::Arc;
use std::time::Duration;

const PROLOGUE: &[u8] = b"claude-remote-workstation link 1";
const MAX_PACKET: usize = 65535;
const TAG: usize = 16;
/// File data in one frame. One packet holds it, with its tag and header.
pub const CHUNK: usize = 60 * 1024;
/// Enough for a list of files. A stranger gets far less: see `Receiver::limit`.
const MAX_MESSAGE: usize = 8 * 1024 * 1024;

const JSON: u8 = 0;
const DATA: u8 = 1;
const MORE: u8 = 0x80;

pub(crate) fn pattern() -> NoiseParams {
    "Noise_XX_25519_ChaChaPoly_BLAKE2s".parse().expect("a valid pattern")
}

#[derive(Debug, PartialEq)]
pub enum Frame {
    Json(Vec<u8>),
    Data(Vec<u8>),
}

pub struct Sender {
    stream: TcpStream,
    state: Arc<StatelessTransportState>,
    nonce: u64,
}
pub struct Receiver {
    stream: TcpStream,
    state: Arc<StatelessTransportState>,
    nonce: u64,
    pub limit: usize,
}
pub struct Secure {
    pub sender: Sender,
    pub receiver: Receiver,
    /// The other side's proven public key.
    pub remote: [u8; 32],
    /// Unique to this connection. Pairing is tied to it.
    pub hash: Vec<u8>,
}

fn bad(problem: impl ToString) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, problem.to_string())
}

fn write_packet(stream: &mut TcpStream, bytes: &[u8]) -> io::Result<()> {
    let length = u16::try_from(bytes.len()).map_err(bad)?;
    let mut packet = Vec::with_capacity(bytes.len() + 2);
    packet.extend(length.to_be_bytes());
    packet.extend(bytes);
    stream.write_all(&packet)
}
/// Fills the buffer. Each time the stream's time limit passes, asks whether to go on, and
/// keeps what has arrived so far.
fn read_all(stream: &mut TcpStream, buffer: &mut [u8], wait: &dyn Fn() -> bool) -> io::Result<()> {
    let mut have = 0;
    while have < buffer.len() {
        match stream.read(&mut buffer[have..]) {
            Ok(0) => return Err(io::ErrorKind::UnexpectedEof.into()),
            Ok(length) => have += length,
            Err(e) if e.kind() == io::ErrorKind::Interrupted => {}
            Err(e) if matches!(e.kind(), io::ErrorKind::WouldBlock | io::ErrorKind::TimedOut) && wait() => {}
            Err(e) => return Err(e),
        }
    }
    Ok(())
}
fn read_packet(stream: &mut TcpStream, wait: &dyn Fn() -> bool) -> io::Result<Vec<u8>> {
    let mut length = [0; 2];
    read_all(stream, &mut length, wait)?;
    let mut bytes = vec![0; u16::from_be_bytes(length) as usize];
    read_all(stream, &mut bytes, wait)?;
    Ok(bytes)
}

impl Secure {
    pub fn connect(stream: TcpStream, identity: &Identity) -> io::Result<Self> {
        Self::shake(stream, identity, true)
    }
    pub fn accept(stream: TcpStream, identity: &Identity) -> io::Result<Self> {
        Self::shake(stream, identity, false)
    }

    fn shake(mut stream: TcpStream, identity: &Identity, first: bool) -> io::Result<Self> {
        stream.set_nodelay(true)?;
        stream.set_read_timeout(Some(Duration::from_secs(5)))?;
        stream.set_write_timeout(Some(Duration::from_secs(15)))?;
        let builder = Builder::new(pattern()).prologue(PROLOGUE).and_then(|b| b.local_private_key(identity.private())).map_err(bad)?;
        let mut noise = if first { builder.build_initiator() } else { builder.build_responder() }.map_err(bad)?;
        let mut buffer = vec![0; MAX_PACKET];
        while !noise.is_handshake_finished() {
            if noise.is_my_turn() {
                let length = noise.write_message(&[], &mut buffer).map_err(bad)?;
                write_packet(&mut stream, &buffer[..length])?;
            } else {
                let packet = read_packet(&mut stream, &|| false)?;
                noise.read_message(&packet, &mut buffer).map_err(bad)?;
            }
        }
        let remote = noise.get_remote_static().and_then(|key| key.try_into().ok()).ok_or_else(|| bad("The other side sent no key"))?;
        let hash = noise.get_handshake_hash().to_vec();
        let state = Arc::new(noise.into_stateless_transport_mode().map_err(bad)?);
        Ok(Self {
            sender: Sender { stream: stream.try_clone()?, state: state.clone(), nonce: 0 },
            receiver: Receiver { stream, state, nonce: 0, limit: MAX_MESSAGE },
            remote,
            hash,
        })
    }

    pub fn send(&mut self, message: &impl Serialize) -> io::Result<()> {
        self.sender.json(message)
    }
    pub fn receive<T: DeserializeOwned>(&mut self) -> io::Result<T> {
        self.receiver.json()
    }
}

impl Sender {
    fn frame(&mut self, kind: u8, bytes: &[u8]) -> io::Result<()> {
        let mut parts = bytes.chunks(CHUNK).peekable();
        let mut part = parts.next().unwrap_or_default();
        let mut packet = vec![0; CHUNK + 1 + TAG];
        loop {
            let more = if parts.peek().is_some() { MORE } else { 0 };
            let mut plain = Vec::with_capacity(part.len() + 1);
            plain.push(kind | more);
            plain.extend(part);
            let length = self.state.write_message(self.nonce, &plain, &mut packet).map_err(bad)?;
            self.nonce += 1;
            write_packet(&mut self.stream, &packet[..length])?;
            match parts.next() {
                Some(next) => part = next,
                None => return Ok(()),
            }
        }
    }
    pub fn json(&mut self, message: &impl Serialize) -> io::Result<()> {
        self.frame(JSON, &serde_json::to_vec(message)?)
    }
    pub fn data(&mut self, bytes: &[u8]) -> io::Result<()> {
        self.frame(DATA, bytes)
    }
    pub fn local_address(&self) -> Option<SocketAddr> {
        self.stream.local_addr().ok()
    }
    pub fn close(&self) {
        let _ = self.stream.shutdown(Shutdown::Both);
    }
}

impl Receiver {
    pub fn set_timeout(&self, timeout: Option<Duration>) -> io::Result<()> {
        self.stream.set_read_timeout(timeout)
    }
    /// An error ends the connection: after one, the two sides no longer agree on the count.
    pub fn frame(&mut self) -> io::Result<Frame> {
        self.frame_while(&|| false)
    }
    /// Waits as long as `wait` says so, which is asked each time the time limit passes.
    pub fn frame_while(&mut self, wait: &dyn Fn() -> bool) -> io::Result<Frame> {
        let mut whole = Vec::new();
        let mut first = None;
        loop {
            let packet = read_packet(&mut self.stream, wait)?;
            let mut plain = vec![0; packet.len()];
            let length = self.state.read_message(self.nonce, &packet, &mut plain).map_err(bad)?;
            self.nonce += 1;
            let (&head, body) = plain[..length].split_first().ok_or_else(|| bad("An empty frame"))?;
            let kind = head & !MORE;
            if *first.get_or_insert(kind) != kind || whole.len() + body.len() > self.limit {
                return Err(bad("A frame that isn't allowed"));
            }
            whole.extend(body);
            if head & MORE == 0 {
                return match kind {
                    JSON => Ok(Frame::Json(whole)),
                    DATA => Ok(Frame::Data(whole)),
                    _ => Err(bad("An unknown kind of frame")),
                };
            }
        }
    }
    pub fn json<T: DeserializeOwned>(&mut self) -> io::Result<T> {
        match self.frame()? {
            Frame::Json(bytes) => serde_json::from_slice(&bytes).map_err(bad),
            Frame::Data(_) => Err(bad("Expected a message, not data")),
        }
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use std::net::TcpListener;

    pub fn pair() -> (Secure, Secure, Identity, Identity) {
        let (one, two) = (Identity::new().unwrap(), Identity::new().unwrap());
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let theirs = two.clone();
        let server = std::thread::spawn(move || Secure::accept(listener.accept().unwrap().0, &theirs).unwrap());
        let client = Secure::connect(TcpStream::connect(address).unwrap(), &one).unwrap();
        (client, server.join().unwrap(), one, two)
    }

    #[test]
    fn both_sides_prove_their_keys_and_share_a_hash() {
        let (client, server, one, two) = pair();
        assert_eq!((client.remote, server.remote), (two.public, one.public));
        assert_eq!(client.hash, server.hash);
    }

    #[test]
    fn carries_messages_and_data_of_any_size() {
        let (mut client, mut server, ..) = pair();
        for size in [0, 1, CHUNK, CHUNK + 1, 3 * CHUNK + 7] {
            let bytes = vec![7; size];
            let expected = bytes.clone();
            let sending = std::thread::spawn(move || { client.sender.data(&bytes).unwrap(); client });
            assert_eq!(server.receiver.frame().unwrap(), Frame::Data(expected));
            client = sending.join().unwrap();
        }
        server.send(&["back"]).unwrap();
        assert_eq!(client.receive::<Vec<String>>().unwrap(), ["back"]);
    }

    #[test]
    fn a_changed_repeated_or_oversized_packet_is_refused() {
        let (mut client, mut server, ..) = pair();
        server.receiver.limit = 10;
        client.sender.data(&[1; 11]).unwrap();
        assert!(server.receiver.frame().is_err());

        let (client, mut server, ..) = pair();
        let mut raw = client.sender.stream.try_clone().unwrap();
        let mut packet = vec![0; 64];
        let length = client.sender.state.write_message(0, &[DATA, 1], &mut packet).unwrap();
        write_packet(&mut raw, &packet[..length]).unwrap();
        write_packet(&mut raw, &packet[..length]).unwrap();
        assert_eq!(server.receiver.frame().unwrap(), Frame::Data(vec![1]));
        assert!(server.receiver.frame().is_err(), "a repeated packet");

        let (client, mut server, ..) = pair();
        let mut raw = client.sender.stream.try_clone().unwrap();
        let length = client.sender.state.write_message(0, &[DATA, 1], &mut packet).unwrap();
        packet[1] ^= 1;
        write_packet(&mut raw, &packet[..length]).unwrap();
        assert!(server.receiver.frame().is_err(), "a changed packet");
    }

    #[test]
    fn a_slow_packet_stays_whole_and_waiting_can_be_ended() {
        let (client, mut server, ..) = pair();
        server.receiver.set_timeout(Some(Duration::from_millis(30))).unwrap();
        let mut raw = client.sender.stream.try_clone().unwrap();
        let mut packet = vec![0; 64];
        let length = client.sender.state.write_message(0, &[DATA, 5, 6], &mut packet).unwrap();
        let mut whole = (length as u16).to_be_bytes().to_vec();
        whole.extend(&packet[..length]);
        let slow = std::thread::spawn(move || {
            for byte in whole {
                raw.write_all(&[byte]).unwrap();
                std::thread::sleep(Duration::from_millis(15));
            }
        });
        assert_eq!(server.receiver.frame_while(&|| true).unwrap(), Frame::Data(vec![5, 6]));
        slow.join().unwrap();
        assert!(server.receiver.frame_while(&|| false).is_err());
    }

    #[test]
    fn someone_who_speaks_something_else_is_refused() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let mut stream = TcpStream::connect(listener.local_addr().unwrap()).unwrap();
        stream.write_all(b"GET / HTTP/1.1\r\n\r\n").unwrap();
        stream.shutdown(Shutdown::Write).unwrap();
        assert!(Secure::accept(listener.accept().unwrap().0, &Identity::new().unwrap()).is_err());
    }
}
