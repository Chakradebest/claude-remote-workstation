//! What the app and the device agent share: an encrypted channel between two known keys,
//! pairing with a short code, and finding devices on a cable or local network.

pub mod channel;
pub mod client;
pub mod discovery;
pub mod identity;
pub mod message;
pub mod pairing;

/// The same number for TCP (connections) and UDP (discovery).
pub const PORT: u16 = 47800;

pub fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

pub fn unhex(text: &str) -> Option<Vec<u8>> {
    if !text.is_ascii() || text.len() % 2 != 0 {
        return None;
    }
    (0..text.len()).step_by(2).map(|i| u8::from_str_radix(&text[i..i + 2], 16).ok()).collect()
}
