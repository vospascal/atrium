//! The two CRC words (A/52 §7.10.1): generator x^16 + x^15 + x^2 + 1, the
//! register starting at zero, bits in the order they are sent, the syncword
//! left out.
//!
//! crc1 is not the CRC of the first 5/8 of the frame: it is the word that
//! makes the register zero once the first 5/8 has passed through, crc1
//! itself included. crc2 then makes it zero again at the frame's end.

/// The generator without its x^16 term.
const GENERATOR: u16 = 0x8005;

/// The CRC of `bytes` from a zero register.
pub(crate) fn crc16(bytes: &[u8]) -> u16 {
    let mut register: u16 = 0;
    for &byte in bytes {
        register ^= u16::from(byte) << 8;
        for _ in 0..8 {
            register = if register & 0x8000 != 0 {
                (register << 1) ^ GENERATOR
            } else {
                register << 1
            };
        }
    }
    register
}

/// `value` · x^-`times` modulo the generator: x^-1 exists because the
/// generator has an x^0 term, so an odd value is made even by adding it.
fn divide_by_x(mut value: u16, times: usize) -> u16 {
    for _ in 0..times {
        value = if value & 1 != 0 {
            ((value ^ GENERATOR) >> 1) | 0x8000
        } else {
            value >> 1
        };
    }
    value
}

/// Bytes in the first 5/8 of a frame of `words` 16-bit words (syncword
/// included, as Table 7.34 counts it).
pub(crate) fn five_eighths_bytes(words: usize) -> usize {
    2 * ((words >> 1) + (words >> 3))
}

/// Fill in crc1 (bytes 2–3) and crc2 (the last two bytes) of a whole frame.
/// If crc2 would read as a syncword, the reserved bit before it is turned.
pub(crate) fn seal(frame: &mut [u8]) {
    let five_eighths = five_eighths_bytes(frame.len() / 2);
    // CRC(crc1 ‖ rest) = crc1·x^(bits of rest + 16) + CRC(rest) must be 0.
    let rest = &frame[4..five_eighths];
    let crc1 = divide_by_x(crc16(rest), 8 * rest.len() + 16);
    frame[2..4].copy_from_slice(&crc1.to_be_bytes());
    let end = frame.len() - 2;
    let mut crc2 = crc16(&frame[five_eighths..end]);
    if crc2 == 0x0B77 {
        frame[end - 1] ^= 1;
        crc2 = crc16(&frame[five_eighths..end]);
    }
    frame[end..].copy_from_slice(&crc2.to_be_bytes());
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The standard check value of CRC-16/UMTS (this polynomial, zero start,
    /// no reflection) for "123456789".
    #[test]
    fn the_register_matches_the_published_check_value() {
        assert_eq!(crc16(b"123456789"), 0xFEE8);
    }

    #[test]
    fn dividing_undoes_multiplying_by_x() {
        for value in [1u16, 0x8000, 0x1234, 0xFFFF] {
            let times_x = if value & 0x8000 != 0 {
                (value << 1) ^ GENERATOR
            } else {
                value << 1
            };
            assert_eq!(divide_by_x(times_x, 1), value);
        }
    }

    /// The decoder's check: a zero register at the 5/8 point and at the end.
    #[test]
    fn a_sealed_frame_checks_at_five_eighths_and_at_the_end() {
        let words = 896;
        let mut frame: Vec<u8> = (0..2 * words)
            .map(|index| (index * 37 % 251) as u8)
            .collect();
        frame[0] = 0x0B;
        frame[1] = 0x77;
        seal(&mut frame);
        assert_eq!(
            five_eighths_bytes(words),
            1120,
            "Table 7.34: 560 words at 448 kbps"
        );
        assert_eq!(crc16(&frame[2..1120]), 0);
        assert_eq!(crc16(&frame[2..]), 0);
    }
}
