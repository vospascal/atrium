//! The text form of a code: Crockford's base32, which has the digits and the
//! letters without I, L, O and U (so a code read out loud or over a bad print
//! is not mistaken), written in lower case in groups of five separated by `-`.
//! Reading ignores case, spaces and dashes, takes `o` for `0` and `i` and `l`
//! for `1`, and refuses any other character.

use crate::TilesError;

/// The bits a character holds.
pub(super) const CHARACTER_BITS: usize = 5;

const ALPHABET: &[u8; 32] = b"0123456789abcdefghjkmnpqrstvwxyz";
const GROUP: usize = 5;

/// The text of `bits`, which are a whole number of characters.
pub(super) fn write(bits: &[bool]) -> String {
    let mut text = String::new();
    for (index, character) in bits.chunks(CHARACTER_BITS).enumerate() {
        if index > 0 && index % GROUP == 0 {
            text.push('-');
        }
        let value = character
            .iter()
            .fold(0, |value, bit| (value << 1) | usize::from(*bit));
        text.push(char::from(ALPHABET[value]));
    }
    text
}

/// The bits of a text, or the first character that is not one of a code.
pub(super) fn read(text: &str) -> Result<Vec<bool>, TilesError> {
    let mut bits = Vec::new();
    for character in text.chars() {
        if character.is_whitespace() || character == '-' {
            continue;
        }
        let wanted = match character.to_ascii_lowercase() {
            'o' => '0',
            'i' | 'l' => '1',
            other => other,
        };
        let value = u8::try_from(wanted)
            .ok()
            .and_then(|byte| ALPHABET.iter().position(|letter| *letter == byte))
            .ok_or_else(|| {
                TilesError::new(format!(
                    "`{character}` is not a character of a share code: a code is written with the digits and the letters a to z without i, l, o and u"
                ))
            })?;
        for shift in (0..CHARACTER_BITS).rev() {
            bits.push((value >> shift) & 1 == 1);
        }
    }
    Ok(bits)
}
