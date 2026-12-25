use std::io;

/// A device's own key pair. The public half is its name on the network, so a changed
/// address doesn't matter and another computer can't take its place.
#[derive(Clone)]
pub struct Identity {
    private: [u8; 32],
    pub public: [u8; 32],
}

impl Identity {
    pub fn new() -> io::Result<Self> {
        let pair = snow::Builder::new(crate::channel::pattern()).generate_keypair().map_err(io::Error::other)?;
        Self::from_parts(&pair.private, &pair.public)
    }
    fn from_parts(private: &[u8], public: &[u8]) -> io::Result<Self> {
        let wrong = |_| io::Error::new(io::ErrorKind::InvalidData, "The key has the wrong length");
        Ok(Self { private: private.try_into().map_err(wrong)?, public: public.try_into().map_err(wrong)? })
    }
    /// Secret. Only for storing it in a protected place.
    pub fn to_bytes(&self) -> Vec<u8> {
        [self.private, self.public].concat()
    }
    pub fn from_bytes(bytes: &[u8]) -> io::Result<Self> {
        if bytes.len() != 64 {
            return Err(io::Error::new(io::ErrorKind::InvalidData, "The key has the wrong length"));
        }
        Self::from_parts(&bytes[..32], &bytes[32..])
    }
    pub(crate) fn private(&self) -> &[u8] {
        &self.private
    }
    pub fn id(&self) -> String {
        crate::hex(&self.public)
    }
}
