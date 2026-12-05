//! Writing fields most significant bit first, as every AC-3 field arrives.

/// A growing run of bits.
#[derive(Default)]
pub(crate) struct BitWriter {
    bytes: Vec<u8>,
    bits: usize,
}

impl BitWriter {
    pub(crate) fn with_capacity(bytes: usize) -> Self {
        Self {
            bytes: Vec::with_capacity(bytes),
            bits: 0,
        }
    }

    /// The low `width` bits of `value`, the highest first.
    pub(crate) fn write(&mut self, value: u32, width: u32) {
        debug_assert!(width <= 32);
        debug_assert!(
            width == 32 || value >> width == 0,
            "{value} in {width} bits"
        );
        for shift in (0..width).rev() {
            if self.bits.is_multiple_of(8) {
                self.bytes.push(0);
            }
            let bit = ((value >> shift) & 1) as u8;
            let last = self.bytes.len() - 1;
            self.bytes[last] |= bit << (7 - self.bits % 8);
            self.bits += 1;
        }
    }

    /// One flag.
    pub(crate) fn flag(&mut self, on: bool) {
        self.write(u32::from(on), 1);
    }

    /// Bits written so far.
    pub(crate) fn len(&self) -> usize {
        self.bits
    }

    /// Zeros up to `bits` in all.
    pub(crate) fn pad_to(&mut self, bits: usize) {
        debug_assert!(self.bits <= bits);
        while self.bits < bits {
            let width = (bits - self.bits).min(32) as u32;
            self.write(0, width);
        }
    }

    pub(crate) fn into_bytes(self) -> Vec<u8> {
        self.bytes
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fields_pack_highest_bit_first_across_bytes() {
        let mut writer = BitWriter::default();
        writer.write(0x0B77, 16);
        writer.write(0b101, 3);
        writer.flag(true);
        writer.pad_to(32);
        assert_eq!(writer.len(), 32);
        assert_eq!(writer.into_bytes(), [0x0B, 0x77, 0b1011_0000, 0]);
    }
}
