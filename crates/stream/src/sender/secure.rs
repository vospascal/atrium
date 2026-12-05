//! The encrypted control connection after pairing, and the encrypted audio.
//!
//! Control: each direction has its own key, derived from the pairing's
//! secret by HKDF-SHA512 (salt `Control-Salt`), and its own counter. Bytes go
//! in blocks of at most 1024: a two-byte little-endian length (the
//! associated data), the ChaCha20-Poly1305 ciphertext, its 16-byte tag. The
//! nonce is four zero bytes and the counter as eight little-endian bytes.
//!
//! Audio: each packet's payload is sealed with the stream's own key (`shk`,
//! sent in SETUP), the RTP header's timestamp and source as associated data,
//! and the packet's 8-byte nonce appended after the tag.

use chacha20poly1305::aead::{AeadInPlace, KeyInit};
use chacha20poly1305::{ChaCha20Poly1305, Key, Nonce, Tag};
use hkdf::Hkdf;
use sha2::Sha512;

const BLOCK: usize = 1024;
const TAG: usize = 16;

/// One direction's key and count.
pub(crate) struct Direction {
    cipher: ChaCha20Poly1305,
    counter: u64,
}

fn nonce(counter: u64) -> Nonce {
    let mut bytes = [0u8; 12];
    bytes[4..].copy_from_slice(&counter.to_le_bytes());
    Nonce::from(bytes)
}

impl Direction {
    fn new(key: &[u8; 32]) -> Self {
        Self {
            cipher: ChaCha20Poly1305::new(Key::from_slice(key)),
            counter: 0,
        }
    }

    /// `plain` as encrypted blocks.
    pub(crate) fn seal(&mut self, plain: &[u8]) -> Vec<u8> {
        let mut out = Vec::with_capacity(plain.len() + plain.len().div_ceil(BLOCK) * (2 + TAG));
        for piece in plain.chunks(BLOCK) {
            let length = (piece.len() as u16).to_le_bytes();
            let mut block = piece.to_vec();
            let tag = self
                .cipher
                .encrypt_in_place_detached(&nonce(self.counter), &length, &mut block)
                .expect("a block is far under ChaCha20's limit");
            self.counter += 1;
            out.extend_from_slice(&length);
            out.extend_from_slice(&block);
            out.extend_from_slice(&tag);
        }
        out
    }

    /// Take every whole block off the front of `sealed` and append its
    /// plain bytes to `plain`; a block that does not check is an error.
    pub(crate) fn open(&mut self, sealed: &mut Vec<u8>, plain: &mut Vec<u8>) -> Result<(), String> {
        loop {
            if sealed.len() < 2 {
                return Ok(());
            }
            let length = usize::from(u16::from_le_bytes([sealed[0], sealed[1]]));
            if sealed.len() < 2 + length + TAG {
                return Ok(());
            }
            let associated = [sealed[0], sealed[1]];
            let mut block = sealed[2..2 + length].to_vec();
            let tag = Tag::clone_from_slice(&sealed[2 + length..2 + length + TAG]);
            self.cipher
                .decrypt_in_place_detached(&nonce(self.counter), &associated, &mut block, &tag)
                .map_err(|_| "the receiver's reply did not decrypt".to_owned())?;
            self.counter += 1;
            sealed.drain(..2 + length + TAG);
            plain.extend_from_slice(&block);
        }
    }
}

/// The two directions of the control connection from the pairing's secret:
/// (ours to the receiver, the receiver's to us).
pub(crate) fn control_keys(secret: &[u8]) -> (Direction, Direction) {
    directions(
        secret,
        b"Control-Salt",
        b"Control-Write-Encryption-Key",
        b"Control-Read-Encryption-Key",
    )
}

/// The two directions of the event connection, on which the receiver
/// sends requests and we answer: (ours, the receiver's). The keys are named
/// from the receiver's side, so ours is the "read" key.
pub(crate) fn event_keys(secret: &[u8]) -> (Direction, Direction) {
    directions(
        secret,
        b"Events-Salt",
        b"Events-Read-Encryption-Key",
        b"Events-Write-Encryption-Key",
    )
}

/// Two directions keyed from `secret` by HKDF-SHA512 with `salt`.
fn directions(secret: &[u8], salt: &[u8], ours: &[u8], theirs: &[u8]) -> (Direction, Direction) {
    let derive = |info: &[u8]| {
        let mut key = [0u8; 32];
        Hkdf::<Sha512>::new(Some(salt), secret)
            .expand(info, &mut key)
            .expect("32 bytes is a valid HKDF length");
        key
    };
    (
        Direction::new(&derive(ours)),
        Direction::new(&derive(theirs)),
    )
}

/// Seal one audio packet in place: `packet` holds the 12-byte RTP header
/// and the payload; the tag and `nonce` are appended.
pub(crate) fn seal_audio(cipher: &ChaCha20Poly1305, nonce_counter: u64, packet: &mut Vec<u8>) {
    let nonce_bytes = nonce_counter.to_le_bytes();
    let (header, payload) = packet.split_at_mut(12);
    let tag = cipher
        .encrypt_in_place_detached(&nonce(nonce_counter), &header[4..12], payload)
        .expect("a packet is far under ChaCha20's limit");
    packet.extend_from_slice(&tag);
    packet.extend_from_slice(&nonce_bytes);
}

/// The audio cipher for the stream key `shk`.
pub(crate) fn audio_cipher(key: &[u8; 32]) -> ChaCha20Poly1305 {
    ChaCha20Poly1305::new(Key::from_slice(key))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What one side seals the other opens, across block boundaries and
    /// whichever way the bytes arrive.
    #[test]
    fn sealed_blocks_open_in_order() {
        let key = [3u8; 32];
        let (mut writer, mut reader) = (Direction::new(&key), Direction::new(&key));
        let message: Vec<u8> = (0..2500).map(|byte| byte as u8).collect();
        let sealed = writer.seal(&message);
        assert_eq!(sealed.len(), 2500 + 3 * (2 + TAG), "three blocks");
        let mut plain = Vec::new();
        let mut arriving = Vec::new();
        for piece in sealed.chunks(700) {
            arriving.extend_from_slice(piece);
            reader.open(&mut arriving, &mut plain).expect("opens");
        }
        assert_eq!(plain, message);
        assert!(arriving.is_empty());
    }

    #[test]
    fn a_tampered_block_is_refused() {
        let key = [3u8; 32];
        let mut sealed = Direction::new(&key).seal(b"RTSP/1.0 200 OK\r\n\r\n");
        sealed[4] ^= 1;
        assert!(Direction::new(&key)
            .open(&mut sealed, &mut Vec::new())
            .is_err());
    }

    #[test]
    fn the_two_directions_have_different_keys() {
        let (mut ours, mut theirs) = control_keys(b"secret");
        assert_ne!(ours.seal(b"same"), theirs.seal(b"same"));
    }

    /// The receiver opens an audio packet with the stream key, the header's
    /// timestamp and source as associated data, and the nonce at the end.
    #[test]
    fn an_audio_packet_carries_its_nonce_and_opens() {
        let key = [8u8; 32];
        let header = [0x80, 0x60, 0, 1, 0, 0, 1, 0, 0x12, 0x34, 0x56, 0x78];
        let mut packet = header.to_vec();
        packet.extend_from_slice(b"audio");
        seal_audio(&audio_cipher(&key), 41, &mut packet);
        assert_eq!(packet.len(), 12 + 5 + TAG + 8);
        assert_eq!(&packet[..12], &header);
        assert_eq!(&packet[packet.len() - 8..], &41u64.to_le_bytes());
        let mut payload = packet[12..17].to_vec();
        let tag = Tag::clone_from_slice(&packet[17..17 + TAG]);
        audio_cipher(&key)
            .decrypt_in_place_detached(&nonce(41), &header[4..12], &mut payload, &tag)
            .expect("opens");
        assert_eq!(payload, b"audio");
    }
}
