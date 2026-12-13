//! A string of bits, written and read most significant bit first, and the one
//! kind of number a code holds: a whole number in groups of four bits, a
//! continue bit and three bits of the number, the lowest three first. A number
//! under 8 takes 4 bits, under 64 takes 8, under 512 takes 12: the small
//! numbers a code is made of (a gap between two changed tiles, a count) are cheap.

use crate::TilesError;

/// How many bits of a number each group holds.
const GROUP_BITS: u32 = 3;

#[derive(Default)]
pub(super) struct BitWriter {
    bits: Vec<bool>,
}

impl BitWriter {
    /// The lowest `width` bits of `value`, the highest first.
    pub(super) fn write(&mut self, value: u64, width: u32) {
        for shift in (0..width).rev() {
            self.bits.push((value >> shift) & 1 == 1);
        }
    }

    /// A whole number, in groups.
    pub(super) fn write_number(&mut self, value: u64) {
        self.write_number_in(value, GROUP_BITS);
    }

    /// A whole number in groups of `group_bits` bits, each with its continue bit: for numbers that
    /// are smaller than a code's usual ones (the bends of a way, `way_code`).
    pub(super) fn write_number_in(&mut self, mut value: u64, group_bits: u32) {
        loop {
            let group = value & ((1 << group_bits) - 1);
            value >>= group_bits;
            self.write(u64::from(value != 0), 1);
            self.write(group, group_bits);
            if value == 0 {
                break;
            }
        }
    }

    pub(super) fn len(&self) -> usize {
        self.bits.len()
    }

    pub(super) fn into_bits(self) -> Vec<bool> {
        self.bits
    }
}

pub(super) struct BitReader<'bits> {
    bits: &'bits [bool],
    at: usize,
}

impl<'bits> BitReader<'bits> {
    pub(super) fn new(bits: &'bits [bool]) -> BitReader<'bits> {
        BitReader { bits, at: 0 }
    }

    /// The next `width` bits as a number, or an error that says the code ends too soon.
    pub(super) fn read(&mut self, width: u32) -> Result<u64, TilesError> {
        let end = self.at + width as usize;
        let taken = self.bits.get(self.at..end).ok_or_else(|| {
            TilesError::new("the code ends too soon: it is cut short or not a whole code")
        })?;
        self.at = end;
        Ok(taken
            .iter()
            .fold(0, |value, bit| (value << 1) | u64::from(*bit)))
    }

    /// A whole number written by `write_number`.
    pub(super) fn read_number(&mut self) -> Result<u64, TilesError> {
        self.read_number_in(GROUP_BITS)
    }

    /// A whole number written by `write_number_in` with `group_bits`.
    pub(super) fn read_number_in(&mut self, group_bits: u32) -> Result<u64, TilesError> {
        let mut value = 0u64;
        let mut shift = 0;
        loop {
            let more = self.read(1)? == 1;
            let group = self.read(group_bits)?;
            let placed = group
                .checked_shl(shift)
                .filter(|placed| placed >> shift == group)
                .ok_or_else(|| TilesError::new("a number in the code is too big to be one"))?;
            value |= placed;
            if !more {
                return Ok(value);
            }
            shift += group_bits;
        }
    }

    /// The bits not read yet.
    pub(super) fn rest(&self) -> &'bits [bool] {
        &self.bits[self.at..]
    }
}
