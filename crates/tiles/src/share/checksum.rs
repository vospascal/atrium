//! The checksum that ends a code: a 16-bit cyclic redundancy check (CRC-16/CCITT,
//! the polynomial 0x1021, started from all ones) over every bit before it.
//! A code is written in characters of five bits, so a mistyped character
//! changes a run of at most five bits in a row, and a CRC of 16 bits detects
//! every such run, not only most: no single wrong character is ever read as
//! another code.

/// The bits of a checksum.
pub(super) const CHECKSUM_BITS: u32 = 16;

const POLYNOMIAL: u16 = 0x1021;

pub(super) fn checksum(bits: &[bool]) -> u16 {
    bits.iter().fold(0xFFFF, |register: u16, bit| {
        let carry = (register >> 15 == 1) != *bit;
        let shifted = register << 1;
        if carry {
            shifted ^ POLYNOMIAL
        } else {
            shifted
        }
    })
}
