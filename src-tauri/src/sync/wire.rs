//! Messages between Macs: length-prefixed frames over TCP, encrypted with
//! ChaCha20-Poly1305.
//!
//! Synced Macs share a random 32-byte group key, set when a Mac joins. The
//! key is handed over with a 6-digit pairing code using SPAKE2, so someone
//! watching the network learns nothing about the code or the key, and
//! guessing the code takes one attempt per connection (a few are allowed).

use chacha20poly1305::aead::{Aead, KeyInit};
use chacha20poly1305::{ChaCha20Poly1305, Key, Nonce};
use serde_json::Value;
use spake2::{Ed25519Group, Identity, Password, Spake2};
use std::io::{Read, Write};
use std::net::TcpStream;

/// The biggest message accepted: well above the data of a large business.
const MAX_FRAME: usize = 64 * 1024 * 1024;

const PLAIN: u8 = 0;
const SEALED: u8 = 1;

#[derive(Debug)]
pub enum WireError {
    Io(std::io::Error),
    /// The message couldn't be decrypted: a different group, or a wrong code.
    Locked,
    Invalid(String),
}

impl std::fmt::Display for WireError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            WireError::Io(e) => write!(f, "{e}"),
            WireError::Locked => f.write_str("the message couldn't be unlocked"),
            WireError::Invalid(e) => f.write_str(e),
        }
    }
}

impl From<std::io::Error> for WireError {
    fn from(error: std::io::Error) -> Self {
        WireError::Io(error)
    }
}

pub type WireResult<T> = Result<T, WireError>;

/// Encrypts and decrypts messages with one key.
pub struct Cipher(ChaCha20Poly1305);

impl Cipher {
    pub fn new(key: &[u8]) -> WireResult<Cipher> {
        if key.len() != 32 {
            return Err(WireError::Invalid("a key must be 32 bytes".into()));
        }
        Ok(Cipher(ChaCha20Poly1305::new(Key::from_slice(key))))
    }

    fn seal(&self, plain: &[u8]) -> Vec<u8> {
        let nonce = super::clock::random_bytes::<12>();
        let mut out = nonce.to_vec();
        // Encrypting into a Vec only fails on absurd sizes.
        out.extend(self.0.encrypt(Nonce::from_slice(&nonce), plain).unwrap_or_default());
        out
    }

    fn open(&self, sealed: &[u8]) -> WireResult<Vec<u8>> {
        if sealed.len() < 12 {
            return Err(WireError::Locked);
        }
        let (nonce, body) = sealed.split_at(12);
        self.0.decrypt(Nonce::from_slice(nonce), body).map_err(|_| WireError::Locked)
    }
}

fn write_frame(stream: &mut TcpStream, kind: u8, body: &[u8]) -> WireResult<()> {
    let length = u32::try_from(body.len() + 1).map_err(|_| WireError::Invalid("message too big".into()))?;
    stream.write_all(&length.to_be_bytes())?;
    stream.write_all(&[kind])?;
    stream.write_all(body)?;
    stream.flush()?;
    Ok(())
}

fn read_frame(stream: &mut TcpStream) -> WireResult<(u8, Vec<u8>)> {
    let mut length = [0u8; 4];
    stream.read_exact(&mut length)?;
    let length = u32::from_be_bytes(length) as usize;
    if length == 0 || length > MAX_FRAME {
        return Err(WireError::Invalid("bad message length".into()));
    }
    let mut frame = vec![0u8; length];
    stream.read_exact(&mut frame)?;
    let body = frame.split_off(1);
    Ok((frame[0], body))
}

fn parse(bytes: &[u8]) -> WireResult<Value> {
    serde_json::from_slice(bytes).map_err(|e| WireError::Invalid(e.to_string()))
}

/// Send an encrypted message.
pub fn send(stream: &mut TcpStream, cipher: &Cipher, message: &Value) -> WireResult<()> {
    write_frame(stream, SEALED, &cipher.seal(message.to_string().as_bytes()))
}

/// Receive an encrypted message.
pub fn receive(stream: &mut TcpStream, cipher: &Cipher) -> WireResult<Value> {
    match read_frame(stream)? {
        (SEALED, body) => parse(&cipher.open(&body)?),
        _ => Err(WireError::Invalid("expected an encrypted message".into())),
    }
}

/// Send a plain message (only the start of pairing, which holds nothing secret).
pub fn send_plain(stream: &mut TcpStream, message: &Value) -> WireResult<()> {
    write_frame(stream, PLAIN, message.to_string().as_bytes())
}

/// The first message of a connection: plain (pairing) or encrypted (syncing).
pub enum First {
    Plain(Value),
    Sealed(Vec<u8>),
}

pub fn receive_first(stream: &mut TcpStream) -> WireResult<First> {
    match read_frame(stream)? {
        (PLAIN, body) => Ok(First::Plain(parse(&body)?)),
        (SEALED, body) => Ok(First::Sealed(body)),
        _ => Err(WireError::Invalid("unknown message".into())),
    }
}

/// Decrypt the first message of a sync connection.
pub fn open_first(cipher: &Cipher, sealed: &[u8]) -> WireResult<Value> {
    parse(&cipher.open(sealed)?)
}

/// One side of pairing: send our SPAKE2 message and get a key from theirs.
/// Both sides get the same key only if they used the same code.
pub struct Pairing(Spake2<Ed25519Group>);

impl Pairing {
    pub fn start(code: &str) -> (Pairing, String) {
        let (state, message) =
            Spake2::<Ed25519Group>::start_symmetric(&Password::new(code.as_bytes()), &Identity::new(b"DressCost pairing"));
        (Pairing(state), super::clock::hex(&message))
    }

    pub fn finish(self, theirs: &str) -> WireResult<Cipher> {
        let message = super::clock::unhex(theirs).ok_or_else(|| WireError::Invalid("bad pairing message".into()))?;
        let key = self.0.finish(&message).map_err(|_| WireError::Locked)?;
        Cipher::new(&key)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use std::net::TcpListener;

    fn pair_of_streams() -> (TcpStream, TcpStream) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let client = TcpStream::connect(listener.local_addr().unwrap()).unwrap();
        let (server, _) = listener.accept().unwrap();
        (client, server)
    }

    #[test]
    fn sealed_messages_need_the_same_key() {
        let (mut a, mut b) = pair_of_streams();
        let key = [7u8; 32];
        send(&mut a, &Cipher::new(&key).unwrap(), &json!({ "hello": "Galle" })).unwrap();
        assert_eq!(receive(&mut b, &Cipher::new(&key).unwrap()).unwrap()["hello"], "Galle");

        send(&mut a, &Cipher::new(&key).unwrap(), &json!({ "secret": 1 })).unwrap();
        assert!(matches!(receive(&mut b, &Cipher::new(&[8u8; 32]).unwrap()), Err(WireError::Locked)));
    }

    #[test]
    fn pairing_agrees_on_a_key_only_with_the_same_code() {
        let (a, message_a) = Pairing::start("482913");
        let (b, message_b) = Pairing::start("482913");
        let (key_a, key_b) = (a.finish(&message_b).unwrap(), b.finish(&message_a).unwrap());
        assert_eq!(key_b.open(&key_a.seal(b"ok")).unwrap(), b"ok");

        let (a, message_a) = Pairing::start("482913");
        let (wrong, message_wrong) = Pairing::start("000000");
        let (key_a, key_wrong) = (a.finish(&message_wrong).unwrap(), wrong.finish(&message_a).unwrap());
        assert!(key_wrong.open(&key_a.seal(b"ok")).is_err());
    }
}
