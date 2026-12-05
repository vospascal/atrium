//! An Apple TV's lasting pairing (HomeKit Accessory Protocol): pair-setup
//! once with the PIN it shows, swapping long-term Ed25519 keys, then a
//! pair-verify on every connection, whose X25519 secret keys the encrypted
//! control connection as a transient pairing's secret does.
//!
//! Apple TVs refuse the transient pairing receivers take (470, "Living
//! Room", AppleTV5,3, tvOS, 2026-12-05).

use chacha20poly1305::aead::{Aead, KeyInit};
use chacha20poly1305::{ChaCha20Poly1305, Key, Nonce};
use ed25519_dalek::{Signature, Signer, SigningKey, Verifier, VerifyingKey};
use hkdf::Hkdf;
use sha2::Sha512;
use x25519_dalek::{PublicKey, StaticSecret};

use super::pairing::{tlv, tlv_value, ENCRYPTED, ERROR, IDENTIFIER, PUBLIC_KEY, SIGNATURE, STATE};

/// What a lasting pairing leaves on both sides: our identity and long-term
/// key, and the receiver's. Its debug form leaves the secret out.
#[derive(Clone, PartialEq, Eq)]
pub struct Credentials {
    our_identifier: String,
    our_seed: [u8; 32],
    their_identifier: Vec<u8>,
    their_key: [u8; 32],
}

impl std::fmt::Debug for Credentials {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("Credentials")
            .field("our_identifier", &self.our_identifier)
            .field("our_seed", &"(secret)")
            .field(
                "their_identifier",
                &String::from_utf8_lossy(&self.their_identifier),
            )
            .finish_non_exhaustive()
    }
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

fn unhex(text: &str) -> Option<Vec<u8>> {
    if !text.len().is_multiple_of(2) {
        return None;
    }
    (0..text.len())
        .step_by(2)
        .map(|at| u8::from_str_radix(text.get(at..at + 2)?, 16).ok())
        .collect()
}

impl Credentials {
    /// As text to keep: four lines. The seed is a secret: whoever has it
    /// can play on the receiver as Atrium.
    pub fn to_text(&self) -> String {
        format!(
            "atrium-pairing 1\n{}\n{}\n{}\n{}\n",
            self.our_identifier,
            hex(&self.our_seed),
            hex(&self.their_identifier),
            hex(&self.their_key)
        )
    }

    /// Read back what [`Credentials::to_text`] wrote.
    pub fn from_text(text: &str) -> Result<Self, String> {
        let mut lines = text.lines();
        if lines.next() != Some("atrium-pairing 1") {
            return Err("not an Atrium pairing".into());
        }
        let mut next = || lines.next().ok_or("the pairing is cut short");
        let our_identifier = next()?.to_owned();
        let fixed = |line: &str| -> Result<[u8; 32], String> {
            unhex(line)
                .and_then(|bytes| bytes.try_into().ok())
                .ok_or_else(|| "the pairing has a broken key".to_owned())
        };
        let our_seed = fixed(next()?)?;
        let their_identifier = unhex(next()?).ok_or("the pairing has a broken name")?;
        let their_key = fixed(next()?)?;
        Ok(Self {
            our_identifier,
            our_seed,
            their_identifier,
            their_key,
        })
    }
}

fn derive(secret: &[u8], salt: &[u8], info: &[u8]) -> [u8; 32] {
    let mut key = [0u8; 32];
    Hkdf::<Sha512>::new(Some(salt), secret)
        .expand(info, &mut key)
        .expect("32 bytes is a valid HKDF length");
    key
}

/// HomeKit's nonces: four zero bytes, then a message's 8-byte label.
fn labelled(label: &[u8; 8]) -> Nonce {
    let mut bytes = [0u8; 12];
    bytes[4..].copy_from_slice(label);
    Nonce::from(bytes)
}

fn seal(key: &[u8; 32], label: &[u8; 8], plain: &[u8]) -> Vec<u8> {
    ChaCha20Poly1305::new(Key::from_slice(key))
        .encrypt(&labelled(label), plain)
        .expect("a pairing message is far under ChaCha20's limit")
}

fn open(key: &[u8; 32], label: &[u8; 8], sealed: &[u8]) -> Result<Vec<u8>, String> {
    ChaCha20Poly1305::new(Key::from_slice(key))
        .decrypt(&labelled(label), sealed)
        .map_err(|_| "pairing: the receiver's message did not decrypt".to_owned())
}

fn refused(message: &[u8]) -> Result<(), String> {
    match tlv_value(message, ERROR) {
        Some(error) => Err(format!("the receiver refused (error {error:?})")),
        None => Ok(()),
    }
}

/// The fifth message, after SRP has given `secret`: our identity and
/// long-term key, signed, sealed with a key from the secret. `seed` is our
/// new long-term key.
pub(crate) fn fifth_message(secret: &[u8], identifier: &str, seed: &[u8; 32]) -> Vec<u8> {
    let signing = SigningKey::from_bytes(seed);
    let public = signing.verifying_key().to_bytes();
    let device = derive(
        secret,
        b"Pair-Setup-Controller-Sign-Salt",
        b"Pair-Setup-Controller-Sign-Info",
    );
    let signed = [&device[..], identifier.as_bytes(), &public].concat();
    let signature = signing.sign(&signed).to_bytes();
    let inner = tlv(&[
        (IDENTIFIER, identifier.as_bytes()),
        (PUBLIC_KEY, &public),
        (SIGNATURE, &signature),
    ]);
    let key = derive(
        secret,
        b"Pair-Setup-Encrypt-Salt",
        b"Pair-Setup-Encrypt-Info",
    );
    tlv(&[(STATE, &[5]), (ENCRYPTED, &seal(&key, b"PS-Msg05", &inner))])
}

/// The receiver's identity and long-term key from the sixth message, its
/// signature checked.
pub(crate) fn finish_setup(
    secret: &[u8],
    sixth: &[u8],
    identifier: &str,
    seed: [u8; 32],
) -> Result<Credentials, String> {
    refused(sixth)?;
    let key = derive(
        secret,
        b"Pair-Setup-Encrypt-Salt",
        b"Pair-Setup-Encrypt-Info",
    );
    let inner = open(
        &key,
        b"PS-Msg06",
        &tlv_value(sixth, ENCRYPTED).ok_or("pairing: nothing sealed")?,
    )?;
    let their_identifier = tlv_value(&inner, IDENTIFIER).ok_or("pairing: no name")?;
    let their_key: [u8; 32] = tlv_value(&inner, PUBLIC_KEY)
        .and_then(|key| key.try_into().ok())
        .ok_or("pairing: no key")?;
    let signature = tlv_value(&inner, SIGNATURE).ok_or("pairing: unsigned")?;
    let accessory = derive(
        secret,
        b"Pair-Setup-Accessory-Sign-Salt",
        b"Pair-Setup-Accessory-Sign-Info",
    );
    let signed = [&accessory[..], &their_identifier, &their_key].concat();
    check(&their_key, &signed, &signature)?;
    Ok(Credentials {
        our_identifier: identifier.to_owned(),
        our_seed: seed,
        their_identifier,
        their_key,
    })
}

fn check(key: &[u8; 32], signed: &[u8], signature: &[u8]) -> Result<(), String> {
    let key = VerifyingKey::from_bytes(key).map_err(|_| "pairing: a broken key")?;
    let signature = Signature::from_slice(signature).map_err(|_| "pairing: a broken signature")?;
    key.verify(signed, &signature)
        .map_err(|_| "pairing: the receiver's signature does not check".to_owned())
}

/// One pair-verify, from our side.
pub(crate) struct Verify {
    secret: StaticSecret,
    public: PublicKey,
}

impl Verify {
    /// From 32 random bytes, a key for this connection only.
    pub(crate) fn new(random: [u8; 32]) -> Self {
        let secret = StaticSecret::from(random);
        let public = PublicKey::from(&secret);
        Self { secret, public }
    }

    /// The first message: our key for this connection.
    pub(crate) fn first_message(&self) -> Vec<u8> {
        tlv(&[(STATE, &[1]), (PUBLIC_KEY, self.public.as_bytes())])
    }

    /// Check the second message against what pairing left, and give the
    /// third message and the secret that keys the connection.
    pub(crate) fn answer(
        self,
        credentials: &Credentials,
        second: &[u8],
    ) -> Result<(Vec<u8>, Vec<u8>), String> {
        refused(second)?;
        let theirs: [u8; 32] = tlv_value(second, PUBLIC_KEY)
            .and_then(|key| key.try_into().ok())
            .ok_or("verify: no key")?;
        let shared = self
            .secret
            .diffie_hellman(&PublicKey::from(theirs))
            .to_bytes();
        let key = derive(
            &shared,
            b"Pair-Verify-Encrypt-Salt",
            b"Pair-Verify-Encrypt-Info",
        );
        let inner = open(
            &key,
            b"PV-Msg02",
            &tlv_value(second, ENCRYPTED).ok_or("verify: nothing sealed")?,
        )?;
        if tlv_value(&inner, IDENTIFIER).as_deref() != Some(&credentials.their_identifier[..]) {
            return Err("verify: this is not the receiver Atrium paired with".into());
        }
        let signature = tlv_value(&inner, SIGNATURE).ok_or("verify: unsigned")?;
        let signed = [
            &theirs[..],
            &credentials.their_identifier,
            self.public.as_bytes(),
        ]
        .concat();
        check(&credentials.their_key, &signed, &signature)?;

        let ours = [
            self.public.as_bytes(),
            credentials.our_identifier.as_bytes(),
            &theirs[..],
        ]
        .concat();
        let signature = SigningKey::from_bytes(&credentials.our_seed)
            .sign(&ours)
            .to_bytes();
        let inner = tlv(&[
            (IDENTIFIER, credentials.our_identifier.as_bytes()),
            (SIGNATURE, &signature),
        ]);
        let third = tlv(&[(STATE, &[3]), (ENCRYPTED, &seal(&key, b"PV-Msg03", &inner))]);
        Ok((third, shared.to_vec()))
    }
}

/// Whether the fourth message says the verify was accepted.
pub(crate) fn verified(fourth: &[u8]) -> Result<(), String> {
    refused(fourth)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn credentials(their_key: [u8; 32]) -> Credentials {
        Credentials {
            our_identifier: "ATRIUM-TEST".into(),
            our_seed: [4; 32],
            their_identifier: b"AA:BB".to_vec(),
            their_key,
        }
    }

    #[test]
    fn credentials_read_back_what_they_wrote() {
        let written = credentials([9; 32]);
        assert_eq!(Credentials::from_text(&written.to_text()), Ok(written));
        assert!(Credentials::from_text("something else").is_err());
    }

    /// The receiver's side of setup's last step and of a verify, done here
    /// with its own keys: each side's signatures check on the other.
    #[test]
    fn setup_and_verify_agree_with_a_receiver() {
        let receiver = SigningKey::from_bytes(&[7; 32]);
        let receiver_public = receiver.verifying_key().to_bytes();
        let secret = b"srp secret";

        // Setup: the receiver reads our fifth message and answers.
        let fifth = fifth_message(secret, "ATRIUM-TEST", &[4; 32]);
        let key = derive(
            secret,
            b"Pair-Setup-Encrypt-Salt",
            b"Pair-Setup-Encrypt-Info",
        );
        let inner = open(&key, b"PS-Msg05", &tlv_value(&fifth, ENCRYPTED).unwrap()).unwrap();
        let ours: [u8; 32] = tlv_value(&inner, PUBLIC_KEY).unwrap().try_into().unwrap();
        let device = derive(
            secret,
            b"Pair-Setup-Controller-Sign-Salt",
            b"Pair-Setup-Controller-Sign-Info",
        );
        let signed = [&device[..], b"ATRIUM-TEST", &ours].concat();
        check(&ours, &signed, &tlv_value(&inner, SIGNATURE).unwrap()).expect("our setup signature");
        let accessory = derive(
            secret,
            b"Pair-Setup-Accessory-Sign-Salt",
            b"Pair-Setup-Accessory-Sign-Info",
        );
        let signature = receiver
            .sign(&[&accessory[..], b"AA:BB", &receiver_public].concat())
            .to_bytes();
        let answer = tlv(&[
            (IDENTIFIER, b"AA:BB"),
            (PUBLIC_KEY, &receiver_public),
            (SIGNATURE, &signature),
        ]);
        let sixth = tlv(&[
            (STATE, &[6]),
            (ENCRYPTED, &seal(&key, b"PS-Msg06", &answer)),
        ]);
        let paired = finish_setup(secret, &sixth, "ATRIUM-TEST", [4; 32]).expect("paired");
        assert_eq!(paired, credentials(receiver_public));

        // Verify: the receiver answers our first message.
        let verify = Verify::new([1; 32]);
        let first = verify.first_message();
        let our_ephemeral: [u8; 32] = tlv_value(&first, PUBLIC_KEY).unwrap().try_into().unwrap();
        let receiver_ephemeral = StaticSecret::from([2; 32]);
        let receiver_ephemeral_public = PublicKey::from(&receiver_ephemeral);
        let shared = receiver_ephemeral
            .diffie_hellman(&PublicKey::from(our_ephemeral))
            .to_bytes();
        let key = derive(
            &shared,
            b"Pair-Verify-Encrypt-Salt",
            b"Pair-Verify-Encrypt-Info",
        );
        let signed = [
            receiver_ephemeral_public.as_bytes(),
            &b"AA:BB"[..],
            &our_ephemeral,
        ]
        .concat();
        let inner = tlv(&[
            (IDENTIFIER, b"AA:BB"),
            (SIGNATURE, &receiver.sign(&signed).to_bytes()),
        ]);
        let second = tlv(&[
            (STATE, &[2]),
            (PUBLIC_KEY, receiver_ephemeral_public.as_bytes()),
            (ENCRYPTED, &seal(&key, b"PV-Msg02", &inner)),
        ]);
        let (third, our_shared) = verify.answer(&paired, &second).expect("verifies");
        assert_eq!(our_shared, shared);
        let inner = open(&key, b"PV-Msg03", &tlv_value(&third, ENCRYPTED).unwrap()).unwrap();
        let signed = [
            &our_ephemeral[..],
            b"ATRIUM-TEST",
            receiver_ephemeral_public.as_bytes(),
        ]
        .concat();
        let our_public = SigningKey::from_bytes(&[4; 32]).verifying_key().to_bytes();
        check(&our_public, &signed, &tlv_value(&inner, SIGNATURE).unwrap())
            .expect("our verify signature");
    }

    #[test]
    fn a_receiver_that_is_not_the_paired_one_is_refused() {
        let impostor = SigningKey::from_bytes(&[8; 32]);
        let verify = Verify::new([1; 32]);
        let first = verify.first_message();
        let our_ephemeral: [u8; 32] = tlv_value(&first, PUBLIC_KEY).unwrap().try_into().unwrap();
        let theirs = StaticSecret::from([2; 32]);
        let theirs_public = PublicKey::from(&theirs);
        let shared = theirs
            .diffie_hellman(&PublicKey::from(our_ephemeral))
            .to_bytes();
        let key = derive(
            &shared,
            b"Pair-Verify-Encrypt-Salt",
            b"Pair-Verify-Encrypt-Info",
        );
        let signed = [theirs_public.as_bytes(), &b"AA:BB"[..], &our_ephemeral].concat();
        let inner = tlv(&[
            (IDENTIFIER, b"AA:BB"),
            (SIGNATURE, &impostor.sign(&signed).to_bytes()),
        ]);
        let second = tlv(&[
            (STATE, &[2]),
            (PUBLIC_KEY, theirs_public.as_bytes()),
            (ENCRYPTED, &seal(&key, b"PV-Msg02", &inner)),
        ]);
        let paired = credentials(SigningKey::from_bytes(&[7; 32]).verifying_key().to_bytes());
        assert!(verify.answer(&paired, &second).is_err());
    }
}
