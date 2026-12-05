//! HomeKit's pair-setup, its first four messages: SRP-6a (3072-bit group,
//! SHA-512) proving a PIN. AirPlay 2's transient pairing is these four with
//! the fixed PIN 3939 and the transient flag; its shared secret keys the
//! encrypted control connection and nothing is stored, so the receiver
//! never has to be told about Atrium. A lasting pairing (an Apple TV's,
//! `homekit`) proves the PIN on its screen and goes on to swap keys.
//!
//! From HomeKit Accessory Protocol's pair-setup and the open notes on AirPlay
//! 2 senders (the PIN, the flag, the `X-Apple-HKP: 4` header). The Denon
//! AVR-X2800H refuses a SETUP without it (403, 2026-12-05).

use num_bigint::BigUint;
use sha2::{Digest, Sha512};

/// RFC 5054's 3072-bit group, generator 5, as HomeKit uses.
const PRIME: &str = "FFFFFFFFFFFFFFFFC90FDAA22168C234C4C6628B80DC1CD129024E088A67CC74\
020BBEA63B139B22514A08798E3404DDEF9519B3CD3A431B302B0A6DF25F1437\
4FE1356D6D51C245E485B576625E7EC6F44C42E9A637ED6B0BFF5CB6F406B7ED\
EE386BFB5A899FA5AE9F24117C4B1FE649286651ECE45B3DC2007CB8A163BF05\
98DA48361C55D39A69163FA8FD24CF5F83655D23DCA3AD961C62F356208552BB\
9ED529077096966D670C354E4ABC9804F1746C08CA18217C32905E462E36CE3B\
E39E772C180E86039B2783A2EC07A28FB5C55DF06F4C52C9DE2BCBF695581718\
3995497CEA956AE515D2261898FA051015728E5A8AAAC42DAD33170D04507A33\
A85521ABDF1CBA64ECFB850458DBEF0A8AEA71575D060C7DB3970F85A6E1E4C7\
ABF5AE8CDB0933D71E8C94E04A25619DCEE3D2261AD2EE6BF12FFA06D98A0864\
D87602733EC86A64521F2B18177B200CBBE117577A615D6C770988C0BAD946E2\
08E24FA074E5AB3143DB5BFCE0FD108E4B82D120A93AD2CAFFFFFFFFFFFFFFFF";
const GENERATOR: u32 = 5;
const PRIME_BYTES: usize = 384;

const USERNAME: &[u8] = b"Pair-Setup";
/// The PIN every transient pairing uses.
pub(crate) const TRANSIENT_PIN: &[u8] = b"3939";

/// TLV8 item types.
const METHOD: u8 = 0;
pub(crate) const IDENTIFIER: u8 = 1;
const SALT: u8 = 2;
pub(crate) const PUBLIC_KEY: u8 = 3;
const PROOF: u8 = 4;
pub(crate) const ENCRYPTED: u8 = 5;
pub(crate) const STATE: u8 = 6;
pub(crate) const ERROR: u8 = 7;
pub(crate) const SIGNATURE: u8 = 10;
const FLAGS: u8 = 19;
/// The flag that makes a pairing transient: no keys are exchanged or kept.
const TRANSIENT: u8 = 0x10;

/// HomeKit's TLV8: type, length, value, a value over 255 bytes split into
/// items of the same type.
pub(crate) fn tlv(items: &[(u8, &[u8])]) -> Vec<u8> {
    let mut out = Vec::new();
    for (kind, value) in items {
        if value.is_empty() {
            out.extend_from_slice(&[*kind, 0]);
        }
        for piece in value.chunks(255) {
            out.push(*kind);
            out.push(piece.len() as u8);
            out.extend_from_slice(piece);
        }
    }
    out
}

/// The value of `kind` in a TLV8 body, its pieces joined.
pub(crate) fn tlv_value(body: &[u8], kind: u8) -> Option<Vec<u8>> {
    let mut value: Option<Vec<u8>> = None;
    let mut at = 0;
    while at + 2 <= body.len() {
        let (item, length) = (body[at], usize::from(body[at + 1]));
        let piece = body.get(at + 2..at + 2 + length)?;
        if item == kind {
            value.get_or_insert_with(Vec::new).extend_from_slice(piece);
        }
        at += 2 + length;
    }
    value
}

/// The first message: transient pair-setup.
pub(crate) fn first_message() -> Vec<u8> {
    tlv(&[(METHOD, &[0]), (STATE, &[1]), (FLAGS, &[TRANSIENT])])
}

/// The first message of a lasting pair-setup, proven with the PIN the
/// receiver shows.
pub(crate) fn first_lasting_message() -> Vec<u8> {
    tlv(&[(METHOD, &[0]), (STATE, &[1])])
}

/// The client's side of SRP, from the receiver's salt and public key.
pub(crate) struct Client {
    /// The third message: our public key and proof.
    pub(crate) message: Vec<u8>,
    /// The shared secret, once the receiver's proof checks.
    secret: Vec<u8>,
    expected_proof: Vec<u8>,
}

fn hash(parts: &[&[u8]]) -> Vec<u8> {
    let mut hasher = Sha512::new();
    for part in parts {
        hasher.update(part);
    }
    hasher.finalize().to_vec()
}

fn padded(number: &BigUint) -> Vec<u8> {
    let bytes = number.to_bytes_be();
    let mut out = vec![0; PRIME_BYTES.saturating_sub(bytes.len())];
    out.extend_from_slice(&bytes);
    out
}

impl Client {
    /// Answer the second message with `private` (32 random bytes) as our
    /// secret exponent, proving `pin`; an error names what the receiver
    /// said instead.
    pub(crate) fn answer(second: &[u8], private: &[u8; 32], pin: &[u8]) -> Result<Self, String> {
        if let Some(error) = tlv_value(second, ERROR) {
            return Err(format!("the receiver refused to pair (error {error:?})"));
        }
        let salt = tlv_value(second, SALT).ok_or("pairing: no salt")?;
        let server_public = tlv_value(second, PUBLIC_KEY).ok_or("pairing: no public key")?;
        let prime = BigUint::parse_bytes(PRIME.as_bytes(), 16).expect("the group's prime");
        let generator = BigUint::from(GENERATOR);
        let server_key = BigUint::from_bytes_be(&server_public);
        if (&server_key % &prime) == BigUint::ZERO {
            return Err("pairing: the receiver's key is not usable".into());
        }
        let private = BigUint::from_bytes_be(private);
        let public = generator.modpow(&private, &prime);
        let multiplier =
            BigUint::from_bytes_be(&hash(&[&prime.to_bytes_be(), &padded(&generator)]));
        let scrambler = BigUint::from_bytes_be(&hash(&[&padded(&public), &padded(&server_key)]));
        let inner = hash(&[USERNAME, b":", pin]);
        let exponent = BigUint::from_bytes_be(&hash(&[&salt, &inner]));
        let subtract = (&multiplier * generator.modpow(&exponent, &prime)) % &prime;
        let base = (&server_key % &prime + &prime - subtract) % &prime;
        let shared = base.modpow(&(&private + &scrambler * &exponent), &prime);
        let secret = hash(&[&shared.to_bytes_be()]);
        let prime_hash = hash(&[&prime.to_bytes_be()]);
        let generator_hash = hash(&[&generator.to_bytes_be()]);
        let mixed: Vec<u8> = prime_hash
            .iter()
            .zip(&generator_hash)
            .map(|(first, second)| first ^ second)
            .collect();
        let public_bytes = public.to_bytes_be();
        let proof = hash(&[
            &mixed,
            &hash(&[USERNAME]),
            &salt,
            &public_bytes,
            &server_key.to_bytes_be(),
            &secret,
        ]);
        let expected_proof = hash(&[&public_bytes, &proof, &secret]);
        Ok(Self {
            message: tlv(&[(STATE, &[3]), (PUBLIC_KEY, &public_bytes), (PROOF, &proof)]),
            secret,
            expected_proof,
        })
    }

    /// The shared secret, if the fourth message proves the receiver has it too.
    pub(crate) fn finish(self, fourth: &[u8]) -> Result<Vec<u8>, String> {
        if let Some(error) = tlv_value(fourth, ERROR) {
            return Err(format!("the receiver refused to pair (error {error:?})"));
        }
        match tlv_value(fourth, PROOF) {
            Some(proof) if proof == self.expected_proof => Ok(self.secret),
            _ => Err("pairing: the receiver's proof does not match".into()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn long_values_are_split_and_joined() {
        let long: Vec<u8> = (0..300).map(|byte| byte as u8).collect();
        let body = tlv(&[(STATE, &[3]), (PUBLIC_KEY, &long)]);
        assert_eq!(&body[..3], &[STATE, 1, 3]);
        assert_eq!(&body[3..5], &[PUBLIC_KEY, 255]);
        assert_eq!(body[5 + 255..5 + 257], [PUBLIC_KEY, 45]);
        assert_eq!(tlv_value(&body, PUBLIC_KEY), Some(long));
        assert_eq!(tlv_value(&body, SALT), None);
    }

    #[test]
    fn the_first_message_asks_for_a_transient_pairing() {
        assert_eq!(first_message(), [0, 1, 0, 6, 1, 1, 19, 1, 0x10]);
    }

    /// The receiver's side of SRP, computed here, agrees on the secret and
    /// on both proofs: the formulas match each other end to end.
    #[test]
    fn both_sides_reach_the_same_secret() {
        let prime = BigUint::parse_bytes(PRIME.as_bytes(), 16).unwrap();
        let generator = BigUint::from(GENERATOR);
        let salt = [7u8; 16];
        let exponent =
            BigUint::from_bytes_be(&hash(&[&salt, &hash(&[USERNAME, b":", TRANSIENT_PIN])]));
        let verifier = generator.modpow(&exponent, &prime);
        let server_private = BigUint::from_bytes_be(&[9u8; 32]);
        let multiplier =
            BigUint::from_bytes_be(&hash(&[&prime.to_bytes_be(), &padded(&generator)]));
        let server_public =
            (&multiplier * &verifier + generator.modpow(&server_private, &prime)) % &prime;
        let second = tlv(&[
            (STATE, &[2]),
            (SALT, &salt),
            (PUBLIC_KEY, &server_public.to_bytes_be()),
        ]);

        let client = Client::answer(&second, &[5u8; 32], TRANSIENT_PIN).expect("answers");
        let client_public =
            BigUint::from_bytes_be(&tlv_value(&client.message, PUBLIC_KEY).unwrap());
        let scrambler =
            BigUint::from_bytes_be(&hash(&[&padded(&client_public), &padded(&server_public)]));
        let shared = (&client_public * verifier.modpow(&scrambler, &prime)) % &prime;
        let server_secret = hash(&[&shared.modpow(&server_private, &prime).to_bytes_be()]);
        let proof = tlv_value(&client.message, PROOF).unwrap();
        let fourth = tlv(&[
            (STATE, &[4]),
            (
                PROOF,
                &hash(&[&client_public.to_bytes_be(), &proof, &server_secret]),
            ),
        ]);
        assert_eq!(client.finish(&fourth), Ok(server_secret));
    }

    #[test]
    fn a_wrong_proof_or_an_error_is_refused() {
        assert!(Client::answer(
            &tlv(&[(STATE, &[2]), (ERROR, &[2])]),
            &[1; 32],
            TRANSIENT_PIN
        )
        .is_err());
        let second = tlv(&[(STATE, &[2]), (SALT, &[1; 16]), (PUBLIC_KEY, &[3; 384])]);
        let client = Client::answer(&second, &[1; 32], TRANSIENT_PIN).expect("answers");
        assert!(client
            .finish(&tlv(&[(STATE, &[4]), (PROOF, &[0; 64])]))
            .is_err());
    }
}
