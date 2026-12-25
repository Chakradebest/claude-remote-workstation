//! Pairing with a six-digit code, using SPAKE2. Someone in the middle, or someone who records
//! everything, learns nothing that lets them test codes later. They get one guess per try,
//! and the device allows few tries. The result is tied to this connection and both keys.

use crate::channel::Secure;
use hmac::{Hmac, KeyInit, Mac};
use sha2::Sha256;
use spake2::{Ed25519Group, Identity as Name, Password, Spake2};
use std::io;

pub const TRIES: u32 = 3;
pub const SECONDS: u64 = 300;

pub fn new_code() -> io::Result<String> {
    loop {
        let mut bytes = [0; 4];
        getrandom::fill(&mut bytes).map_err(io::Error::other)?;
        let number = u32::from_le_bytes(bytes);
        // Skips the uneven end of the range, so that every code is equally likely.
        if number < u32::MAX - u32::MAX % 1_000_000 {
            return Ok(format!("{:06}", number % 1_000_000));
        }
    }
}

fn proof(key: &[u8], side: &[u8], hash: &[u8]) -> Vec<u8> {
    let mut mac = Hmac::<Sha256>::new_from_slice(key).expect("any length works");
    mac.update(side);
    mac.update(hash);
    mac.finalize().into_bytes().to_vec()
}
fn same(one: &[u8], two: &[u8]) -> bool {
    bool::from(subtle::ConstantTimeEq::ct_eq(one, two))
}
fn refused() -> io::Error {
    io::Error::new(io::ErrorKind::PermissionDenied, "The code doesn't match")
}

/// On the computer where the code is typed. `Ok` means the device knows the same code.
pub fn ask(link: &mut Secure, code: &str, own: &[u8; 32]) -> io::Result<()> {
    let (state, message) = Spake2::<Ed25519Group>::start_a(&Password::new(code.as_bytes()), &Name::new(own), &Name::new(&link.remote));
    link.send(&message)?;
    let theirs: Vec<u8> = link.receive()?;
    let key = state.finish(&theirs).map_err(|_| refused())?;
    link.send(&proof(&key, b"asks", &link.hash.clone()))?;
    let answer: Option<Vec<u8>> = link.receive()?;
    if answer.is_some_and(|answer| same(&answer, &proof(&key, b"answers", &link.hash))) { Ok(()) } else { Err(refused()) }
}

/// On the device that shows the code. The caller counts the try before calling this.
pub fn answer(link: &mut Secure, code: &str, own: &[u8; 32], accept: impl FnOnce() -> io::Result<()>) -> io::Result<()> {
    let theirs: Vec<u8> = link.receive()?;
    let (state, message) = Spake2::<Ed25519Group>::start_b(&Password::new(code.as_bytes()), &Name::new(&link.remote), &Name::new(own));
    link.send(&message)?;
    let key = state.finish(&theirs).map_err(|_| refused())?;
    let given: Vec<u8> = link.receive()?;
    if !same(&given, &proof(&key, b"asks", &link.hash)) {
        link.send(&None::<Vec<u8>>)?;
        return Err(refused());
    }
    accept()?;
    link.send(&Some(proof(&key, b"answers", &link.hash)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::channel::tests::pair;

    fn run(typed: &'static str, shown: &'static str) -> (bool, bool, bool) {
        let (mut client, mut server, one, two) = pair();
        let device = std::thread::spawn(move || {
            let mut stored = false;
            let ok = answer(&mut server, shown, &two.public, || { stored = true; Ok(()) }).is_ok();
            (ok, stored)
        });
        let asked = ask(&mut client, typed, &one.public).is_ok();
        let (ok, stored) = device.join().unwrap();
        (asked, ok, stored)
    }

    #[test]
    fn the_right_code_pairs_both_sides() {
        assert_eq!(run("123456", "123456"), (true, true, true));
    }
    #[test]
    fn a_wrong_code_pairs_neither() {
        assert_eq!(run("123457", "123456"), (false, false, false));
    }

    /// Someone between the two, who passes every message on, has other keys and hashes.
    #[test]
    fn someone_in_the_middle_is_refused_even_with_the_right_code() {
        let (mut client, mut to_client, one, _) = pair();
        let (mut to_server, mut server, _, two) = pair();
        let device = std::thread::spawn(move || answer(&mut server, "123456", &two.public, || panic!("stored")).is_ok());
        let middle = std::thread::spawn(move || {
            let hello: Vec<u8> = to_client.receive().unwrap();
            to_server.send(&hello).unwrap();
            let reply: Vec<u8> = to_server.receive().unwrap();
            to_client.send(&reply).unwrap();
            let sent: Vec<u8> = to_client.receive().unwrap();
            to_server.send(&sent).unwrap();
            let last: Option<Vec<u8>> = to_server.receive().unwrap();
            to_client.send(&last).unwrap();
        });
        assert!(ask(&mut client, "123456", &one.public).is_err());
        middle.join().unwrap();
        assert!(!device.join().unwrap());
    }

    #[test]
    fn codes_have_six_digits() {
        for _ in 0..200 {
            let code = new_code().unwrap();
            assert!(code.len() == 6 && code.bytes().all(|b| b.is_ascii_digit()));
        }
    }
}
