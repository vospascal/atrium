//! Exponents (A/52 §7.1, §8.2.7–8.2.10): each coefficient's count of leading
//! zeros, shared across blocks while the spectrum holds still, coarsened by
//! the strategy, limited to steps of ±2 and sent as grouped differences.
//!
//! An exponent may only ever be lowered: a lower exponent leaves the
//! mantissa with leading zeros, a higher one would overflow it. So a set
//! shared by several blocks or bins takes their smallest exponent.

use crate::transform::BLOCK_SAMPLES;

/// Blocks in a frame.
pub(crate) const BLOCKS: usize = 6;
/// The largest exponent (§7.1.1).
const MAX_EXPONENT: u8 = 24;
/// The largest first exponent: it is sent in 4 bits.
const MAX_FIRST_EXPONENT: u8 = 15;
/// A block starts new exponents once its exponents differ from those of
/// the block that started the current ones by more than this per bin on
/// average (summed absolute difference); below it the old ones are reused.
const NEW_SET_DIFFERENCE_PER_BIN: usize = 2;

/// A channel's exponent strategy in one block (Table 7.4).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Strategy {
    Reuse,
    D15,
    D25,
    D45,
}

impl Strategy {
    /// The 2-bit `chexpstr` code; the LFE's 1-bit `lfeexpstr` is 0 or 1.
    pub(crate) fn code(self) -> u32 {
        match self {
            Strategy::Reuse => 0,
            Strategy::D15 => 1,
            Strategy::D25 => 2,
            Strategy::D45 => 3,
        }
    }

    /// Bins one sent exponent covers.
    fn bins_per_exponent(self) -> usize {
        match self {
            Strategy::Reuse => 0,
            Strategy::D15 => 1,
            Strategy::D25 => 2,
            Strategy::D45 => 4,
        }
    }

    /// Grouped 7-bit words for a channel ending at bin `end` (§7.1.3).
    pub(crate) fn groups(self, end: usize) -> usize {
        match self {
            Strategy::Reuse => 0,
            Strategy::D15 => (end - 1) / 3,
            Strategy::D25 => (end - 1 + 3) / 6,
            Strategy::D45 => (end - 1 + 9) / 12,
        }
    }
}

/// The exponent of `coefficient`: its leading zeros, the largest e with
/// |coefficient| · 2^e < 1, at most 24.
pub(crate) fn exponent_of(coefficient: f32) -> u8 {
    // |c| = 1.f · 2^(E − 127), so |c| · 2^e < 1 exactly when e ≤ 126 − E.
    let biased = ((coefficient.to_bits() >> 23) & 0xff) as i32;
    (126 - biased).clamp(0, i32::from(MAX_EXPONENT)) as u8
}

/// Each block's strategy: new exponents in block 0 and wherever the
/// spectrum has moved, reuse between; a set used for one block goes D45,
/// two or three D25, four to six D15 (§8.2.8). The LFE can only send D15.
pub(crate) fn plan(
    raw: &[[u8; BLOCK_SAMPLES]; BLOCKS],
    end: usize,
    lfe: bool,
) -> [Strategy; BLOCKS] {
    let mut starts = vec![0];
    for block in 1..BLOCKS {
        let start = *starts.last().expect("block 0 starts a set");
        let difference: usize = (0..end)
            .map(|bin| usize::from(raw[block][bin].abs_diff(raw[start][bin])))
            .sum();
        if difference > NEW_SET_DIFFERENCE_PER_BIN * end {
            starts.push(block);
        }
    }
    let mut strategies = [Strategy::Reuse; BLOCKS];
    for (index, &start) in starts.iter().enumerate() {
        let length = starts.get(index + 1).copied().unwrap_or(BLOCKS) - start;
        strategies[start] = match (lfe, length) {
            (true, _) | (false, 4..) => Strategy::D15,
            (false, 2 | 3) => Strategy::D25,
            (false, _) => Strategy::D45,
        };
    }
    strategies
}

/// One set of exponents as sent, and as the decoder will rebuild them.
pub(crate) struct Coded {
    /// The first exponent, sent in 4 bits.
    pub(crate) first: u8,
    /// The grouped differences, 7 bits each.
    pub(crate) groups: Vec<u8>,
    /// The decoder's exponent for each bin below the channel's end.
    pub(crate) exponents: [u8; BLOCK_SAMPLES],
}

/// Code the exponents for `blocks` (the raw exponents of the blocks that
/// will share them) up to bin `end` with `strategy`.
pub(crate) fn code(blocks: &[[u8; BLOCK_SAMPLES]], end: usize, strategy: Strategy) -> Coded {
    let smallest = |bin: usize| {
        blocks
            .iter()
            .map(|raw| raw[bin])
            .min()
            .expect("a set has a block")
    };
    let per = strategy.bins_per_exponent();
    let count = strategy.groups(end) * 3;
    // sent[0] is bin 0's; sent[i] covers bins 1 + (i−1)·per onward.
    let mut sent = vec![0u8; count + 1];
    sent[0] = smallest(0).min(MAX_FIRST_EXPONENT);
    for index in 1..=count {
        let first_bin = 1 + (index - 1) * per;
        sent[index] = (first_bin..(first_bin + per).min(end))
            .map(smallest)
            .min()
            .unwrap_or(sent[index - 1]);
    }
    // Lower whichever side of a step bigger than 2, forwards then back.
    for index in 1..sent.len() {
        sent[index] = sent[index].min(sent[index - 1] + 2);
    }
    for index in (0..sent.len() - 1).rev() {
        sent[index] = sent[index].min(sent[index + 1] + 2);
    }
    let groups = sent[1..]
        .chunks_exact(3)
        .enumerate()
        .map(|(group, three)| {
            let mapped = |offset: usize| {
                let previous = sent[group * 3 + offset];
                (i32::from(three[offset]) - i32::from(previous) + 2) as u8
            };
            25 * mapped(0) + 5 * mapped(1) + mapped(2)
        })
        .collect();
    let mut exponents = [0u8; BLOCK_SAMPLES];
    exponents[0] = sent[0];
    for (bin, exponent) in exponents.iter_mut().enumerate().take(end).skip(1) {
        *exponent = sent[(bin - 1) / per + 1];
    }
    Coded {
        first: sent[0],
        groups,
        exponents,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_exponent_counts_leading_zeros() {
        assert_eq!(exponent_of(0.6), 0);
        assert_eq!(exponent_of(0.5), 0);
        assert_eq!(exponent_of(-0.49), 1);
        assert_eq!(exponent_of(0.3), 1);
        assert_eq!(exponent_of(1.5), 0);
        assert_eq!(exponent_of(0.0), 24);
        assert_eq!(exponent_of(1e-9), 24);
        for exponent in 0..24 {
            let value = 0.75 / 2f32.powi(exponent);
            assert_eq!(exponent_of(value), exponent as u8);
            assert!(value * 2f32.powi(exponent) < 1.0);
        }
    }

    /// The decoder's procedure (§7.1.3): ungroup, unbias, accumulate, expand.
    fn decode(coded: &Coded, end: usize, strategy: Strategy) -> Vec<u8> {
        let mut differences = Vec::new();
        for &group in &coded.groups {
            differences.extend([group / 25, group % 25 / 5, group % 5]);
        }
        let mut previous = i32::from(coded.first);
        let mut out = vec![coded.first];
        for difference in differences {
            previous += i32::from(difference) - 2;
            assert!((0..=24).contains(&previous));
            for _ in 0..strategy.bins_per_exponent() {
                out.push(previous as u8);
            }
        }
        out.truncate(end);
        out
    }

    /// Whatever the raw exponents, what is sent decodes to the exponents
    /// the encoder will use, and none is above any block's raw exponent.
    #[test]
    fn coded_exponents_decode_to_what_the_encoder_uses_and_never_overflow() {
        let end = 211;
        let mut blocks = [[0u8; BLOCK_SAMPLES]; 2];
        for (block, raw) in blocks.iter_mut().enumerate() {
            for (bin, exponent) in raw.iter_mut().enumerate() {
                *exponent = ((bin * 7 + block * 13) % 25) as u8;
            }
        }
        for strategy in [Strategy::D15, Strategy::D25, Strategy::D45] {
            let coded = code(&blocks, end, strategy);
            assert_eq!(coded.groups.len(), strategy.groups(end));
            assert!(coded.groups.iter().all(|&group| group < 125));
            let decoded = decode(&coded, end, strategy);
            assert_eq!(&decoded[..], &coded.exponents[..end], "{strategy:?}");
            for bin in 0..end {
                assert!(
                    blocks.iter().all(|raw| coded.exponents[bin] <= raw[bin]),
                    "{strategy:?} bin {bin}"
                );
            }
        }
    }

    #[test]
    fn a_steady_spectrum_reuses_and_a_change_starts_new_exponents() {
        let steady = [[10u8; BLOCK_SAMPLES]; BLOCKS];
        assert_eq!(
            plan(&steady, 211, false),
            [
                Strategy::D15,
                Strategy::Reuse,
                Strategy::Reuse,
                Strategy::Reuse,
                Strategy::Reuse,
                Strategy::Reuse
            ]
        );
        let mut onset = steady;
        for raw in &mut onset[4..] {
            raw.fill(3);
        }
        assert_eq!(
            plan(&onset, 211, false),
            [
                Strategy::D15,
                Strategy::Reuse,
                Strategy::Reuse,
                Strategy::Reuse,
                Strategy::D25,
                Strategy::Reuse
            ]
        );
        onset[5].fill(20);
        assert_eq!(
            plan(&onset, 211, false)[3..],
            [Strategy::Reuse, Strategy::D45, Strategy::D45]
        );
        assert_eq!(
            plan(&onset, 7, true)[3..],
            [Strategy::Reuse, Strategy::D15, Strategy::D15]
        );
    }
}
