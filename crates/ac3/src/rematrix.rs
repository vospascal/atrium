//! Rematrixing (A/52 §7.5, §8.2.6): in 2/0, a band may carry (L+R)/2 and
//! (L−R)/2 instead of L and R, and the decoder rebuilds L = L′ + R′ and
//! R = L′ − R′. When left and right are much alike, the difference is
//! nearly silent and its bits go to the sum.
//!
//! Decided once a frame from the energy over all six blocks, so exponents
//! shared across blocks are shared by one kind of signal. A band is
//! rematrixed when the weaker of L+R and L−R is weaker than the weaker of
//! L and R: that is where a channel is nearly free.

use crate::exponents::BLOCKS;
use crate::transform::BLOCK_SAMPLES;

/// Rematrixing bands without coupling.
pub(crate) const BANDS: usize = 4;
/// Each band's first bin (Table 7.25); the last runs to bin 252.
const BAND_START: [usize; BANDS + 1] = [13, 25, 37, 61, 253];

type Coefficients = [[f32; BLOCK_SAMPLES]; BLOCKS];

/// Choose each band's flag and rematrix `left` and `right` in place up to
/// bin `end`.
pub(crate) fn apply(
    left: &mut Coefficients,
    right: &mut Coefficients,
    end: usize,
) -> [bool; BANDS] {
    let mut flags = [false; BANDS];
    for (band, flag) in flags.iter_mut().enumerate() {
        let bins = BAND_START[band]..BAND_START[band + 1].min(end);
        let mut energy = [0.0f64; 4];
        for block in 0..BLOCKS {
            for bin in bins.clone() {
                let (l, r) = (f64::from(left[block][bin]), f64::from(right[block][bin]));
                energy[0] += l * l;
                energy[1] += r * r;
                energy[2] += (l + r) * (l + r);
                energy[3] += (l - r) * (l - r);
            }
        }
        *flag = energy[2].min(energy[3]) < energy[0].min(energy[1]);
        if *flag {
            for block in 0..BLOCKS {
                for bin in bins.clone() {
                    let (l, r) = (left[block][bin], right[block][bin]);
                    left[block][bin] = 0.5 * (l + r);
                    right[block][bin] = 0.5 * (l - r);
                }
            }
        }
    }
    flags
}

#[cfg(test)]
mod tests {
    use super::*;

    fn spectrum(seed: f32) -> Coefficients {
        let mut coefficients = [[0.0; BLOCK_SAMPLES]; BLOCKS];
        for (block, row) in coefficients.iter_mut().enumerate() {
            for (bin, value) in row.iter_mut().enumerate() {
                *value = ((bin as f32 * seed + block as f32).sin()) * 0.1;
            }
        }
        coefficients
    }

    /// Mono in both channels: every band rematrixed, the difference silent,
    /// and the decoder's sum and difference give both channels back.
    #[test]
    fn two_channel_mono_leaves_the_difference_silent() {
        let original = spectrum(0.37);
        let (mut left, mut right) = (original, original);
        assert_eq!(apply(&mut left, &mut right, 211), [true; BANDS]);
        for block in 0..BLOCKS {
            for bin in 13..211 {
                assert_eq!(right[block][bin], 0.0);
                assert_eq!(left[block][bin] + right[block][bin], original[block][bin]);
            }
            assert_eq!(
                left[block][..13],
                original[block][..13],
                "below band 0 untouched"
            );
        }
    }

    #[test]
    fn unrelated_channels_stay_as_they_are() {
        let (mut left, mut right) = (spectrum(0.37), spectrum(1.91));
        let (before_left, before_right) = (left, right);
        assert_eq!(apply(&mut left, &mut right, 211), [false; BANDS]);
        assert_eq!((left, right), (before_left, before_right));
    }
}
