//! Mantissas (A/52 §7.3): each coefficient scaled by its exponent and
//! quantized to the levels its bap gives.
//!
//! baps 1–5 are symmetric quantizers of 3, 5, 7, 11 and 15 levels; three
//! 3-level, three 5-level or two 11-level codes share one word, written
//! where the group's first member falls. Groups run on across channels and
//! are padded only at the block's end. baps 6–15 are two's complement
//! fractions of 5 to 16 bits.

use crate::bits::BitWriter;

/// Bits of an ungrouped mantissa by bap (Table 7.18); grouped baps are 0.
const BITS: [u32; 16] = [0, 0, 0, 3, 0, 4, 5, 6, 7, 8, 9, 10, 11, 12, 14, 16];

/// Levels of the symmetric quantizers, bap 1 to 5.
fn levels(bap: u8) -> i32 {
    [0, 3, 5, 7, 11, 15][usize::from(bap)]
}

/// The code for `mantissa` (in (−1, 1)) at `bap` (1–15).
pub(crate) fn quantize(mantissa: f32, bap: u8) -> u32 {
    if bap <= 5 {
        // Level i stands for (2i − (L − 1)) / L.
        let levels = levels(bap);
        let code = ((mantissa * levels as f32 + (levels - 1) as f32) / 2.0).round() as i32;
        code.clamp(0, levels - 1) as u32
    } else {
        let bits = BITS[usize::from(bap)];
        let scale = (1i32 << (bits - 1)) as f32;
        let code = (mantissa * scale).round() as i32;
        let code = code.clamp(-(1 << (bits - 1)), (1 << (bits - 1)) - 1);
        (code as u32) & ((1 << bits) - 1)
    }
}

/// Bits the mantissas of one block take, given every bap in the block in
/// any order.
pub(crate) fn block_bits(baps: impl IntoIterator<Item = u8>) -> usize {
    let mut counts = [0usize; 16];
    for bap in baps {
        counts[usize::from(bap)] += 1;
    }
    let grouped = counts[1].div_ceil(3) * 5 + counts[2].div_ceil(3) * 7 + counts[4].div_ceil(2) * 7;
    let single: usize = (3..16).map(|bap| counts[bap] * BITS[bap] as usize).sum();
    grouped + single
}

/// Write one block's mantissas: `codes` holds (bap, code) for each bin in
/// the order they are sent.
pub(crate) fn write_block(codes: &[(u8, u32)], writer: &mut BitWriter) {
    // The groups, filled in order; a short last group is padded with the
    // zero level, which the decoder ignores.
    let group = |bap: u8, size: usize, base: u32, zero: u32| -> Vec<u32> {
        let members: Vec<u32> = codes
            .iter()
            .filter(|(b, _)| *b == bap)
            .map(|&(_, code)| code)
            .collect();
        members
            .chunks(size)
            .map(|chunk| {
                (0..size).fold(0, |word, index| {
                    word * base + chunk.get(index).copied().unwrap_or(zero)
                })
            })
            .collect()
    };
    let (threes, fives, elevens) = (group(1, 3, 3, 1), group(2, 3, 5, 2), group(4, 2, 11, 5));
    let mut seen = [0usize; 5];
    for &(bap, code) in codes {
        match bap {
            0 => {}
            1 | 2 | 4 => {
                let (words, size, width) = match bap {
                    1 => (&threes, 3, 5),
                    2 => (&fives, 3, 7),
                    _ => (&elevens, 2, 7),
                };
                let index = &mut seen[usize::from(bap)];
                if *index % size == 0 {
                    writer.write(words[*index / size], width);
                }
                *index += 1;
            }
            _ => writer.write(code, BITS[usize::from(bap)]),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The value a decoder gives a code (Tables 7.19–7.23, §7.3.2).
    fn value(code: u32, bap: u8) -> f32 {
        if bap <= 5 {
            let levels = levels(bap);
            (2 * code as i32 - (levels - 1)) as f32 / levels as f32
        } else {
            let bits = BITS[usize::from(bap)];
            let signed = ((code << (32 - bits)) as i32) >> (32 - bits);
            signed as f32 / (1i32 << (bits - 1)) as f32
        }
    }

    #[test]
    fn codes_come_back_within_half_a_step() {
        for bap in 1..16u8 {
            let step = if bap <= 5 {
                2.0 / levels(bap) as f32
            } else {
                2.0 / (1u32 << BITS[usize::from(bap)]) as f32
            };
            for index in 0..200 {
                let mantissa = -0.99 + index as f32 * 0.0099;
                let back = value(quantize(mantissa, bap), bap);
                let limit = if bap <= 5 {
                    (levels(bap) - 1) as f32 / levels(bap) as f32
                } else {
                    1.0 - step / 2.0
                };
                let target = mantissa.clamp(-limit, limit);
                assert!(
                    (back - target).abs() <= step / 2.0 + 1e-6,
                    "bap {bap}: {mantissa} -> {back}"
                );
            }
        }
        assert_eq!(quantize(2.0 / 3.0, 1), 2);
        assert_eq!(quantize(0.0, 5), 7);
        assert_eq!(quantize(-1.0, 6), 0b10000);
    }

    /// Groups are written at their first member and padded at the end.
    #[test]
    fn groups_go_where_their_first_member_falls() {
        let codes = [(1, 2), (6, 0b10101), (1, 0), (4, 10), (1, 1), (1, 2)];
        let mut writer = BitWriter::default();
        write_block(&codes, &mut writer);
        assert_eq!(writer.len(), block_bits(codes.iter().map(|&(bap, _)| bap)));
        assert_eq!(writer.len(), 5 + 5 + 7 + 5);
        let mut expected = BitWriter::default();
        expected.write(9 * 2 + 1, 5); // codes 2, 0, 1
        expected.write(0b10101, 5);
        expected.write(11 * 10 + 5, 7);
        expected.write(9 * 2 + 3 + 1, 5);
        assert_eq!(writer.into_bytes(), expected.into_bytes());
    }
}
