//! The parametric bit allocation (A/52 §7.2.2), in the exact integer steps
//! every decoder repeats: exponents to a power spectrum, banded, spread into
//! a masking curve, and each bin's distance above the mask, lowered by the
//! SNR offset, looked up as a bit allocation pointer (bap).
//!
//! The parameters are the basic encoder's fixed ones (§8.2.12); only the
//! SNR offset moves, chosen per frame to fill it.

use crate::tables::{band_size, BAND_OF_BIN, BAND_START, BAP, HEARING_THRESHOLD_48K, LOG_ADD};
use crate::transform::BLOCK_SAMPLES;

/// The basic encoder's codes (§8.2.12), as sent in block 0.
pub(crate) const SLOW_DECAY_CODE: u32 = 2;
pub(crate) const FAST_DECAY_CODE: u32 = 1;
pub(crate) const SLOW_GAIN_CODE: u32 = 1;
pub(crate) const DB_PER_BIT_CODE: u32 = 2;
pub(crate) const FLOOR_CODE: u32 = 4;
pub(crate) const FAST_GAIN_CODE: u32 = 4;

/// What those codes stand for (Tables 7.6–7.11).
const SLOW_DECAY: i32 = 0x13;
const FAST_DECAY: i32 = 0x53;
const SLOW_GAIN: i32 = 0x4d8;
const DB_KNEE: i32 = 0x900;
const FLOOR: i32 = 0x1f0;
const FAST_GAIN: i32 = 0x280;

/// Bands.
const BANDS: usize = 50;

/// The SNR offset of a coarse (6-bit) and fine (4-bit) code (§7.2.2.1).
pub(crate) fn snr_offset(coarse: u32, fine: u32) -> i32 {
    (((coarse as i32 - 15) << 4) + fine as i32) << 2
}

fn log_add(a: i32, b: i32) -> i32 {
    let difference = a - b;
    let address = ((difference.abs() >> 1) as usize).min(255);
    if difference >= 0 {
        a + i32::from(LOG_ADD[address])
    } else {
        b + i32::from(LOG_ADD[address])
    }
}

/// §7.2.2.4's calc_lowcomp. The standard prints a stray `;` after the
/// first `if`, which would make the assignment unconditional; the `else`
/// that follows shows it is a misprint.
fn low_compensation(previous: i32, band_power: i32, next_band_power: i32, band: usize) -> i32 {
    if band < 7 {
        if band_power + 256 == next_band_power {
            384
        } else if band_power > next_band_power {
            (previous - 64).max(0)
        } else {
            previous
        }
    } else if band < 20 {
        if band_power + 256 == next_band_power {
            320
        } else if band_power > next_band_power {
            (previous - 64).max(0)
        } else {
            previous
        }
    } else {
        (previous - 128).max(0)
    }
}

/// One channel's spectrum and masking curve: everything but the SNR
/// offset, which the frame searches over.
pub(crate) struct Masking {
    end: usize,
    power: [i32; BLOCK_SAMPLES],
    mask: [i32; BANDS],
}

impl Masking {
    /// §7.2.2.2–7.2.2.5 for a channel starting at bin 0 and ending at `end`
    /// (7 for the LFE), with no delta bit allocation.
    pub(crate) fn new(exponents: &[u8; BLOCK_SAMPLES], end: usize) -> Self {
        let mut power = [0i32; BLOCK_SAMPLES];
        for bin in 0..end {
            power[bin] = 3072 - (i32::from(exponents[bin]) << 7);
        }

        let mut band_power = [0i32; BANDS];
        let mut bin = 0;
        let mut band = usize::from(BAND_OF_BIN[0]);
        loop {
            let last = (usize::from(BAND_START[band]) + band_size(band)).min(end);
            band_power[band] = power[bin];
            bin += 1;
            while bin < last {
                band_power[band] = log_add(band_power[band], power[bin]);
                bin += 1;
            }
            band += 1;
            if end <= last {
                break;
            }
        }

        let band_end = usize::from(BAND_OF_BIN[end - 1]) + 1;
        // The LFE's last band has no band above it to compare with.
        let compare = |band: usize| band_end != 7 || band != 6;
        let mut excite = [0i32; BANDS];
        let mut low = low_compensation(0, band_power[0], band_power[1], 0);
        excite[0] = band_power[0] - FAST_GAIN - low;
        low = low_compensation(low, band_power[1], band_power[2], 1);
        excite[1] = band_power[1] - FAST_GAIN - low;
        let mut begin = 7;
        let (mut fast_leak, mut slow_leak) = (0, 0);
        for band in 2..7 {
            if compare(band) {
                low = low_compensation(low, band_power[band], band_power[band + 1], band);
            }
            fast_leak = band_power[band] - FAST_GAIN;
            slow_leak = band_power[band] - SLOW_GAIN;
            excite[band] = fast_leak - low;
            if compare(band) && band_power[band] <= band_power[band + 1] {
                begin = band + 1;
                break;
            }
        }
        for band in begin..band_end.min(22) {
            if compare(band) {
                low = low_compensation(low, band_power[band], band_power[band + 1], band);
            }
            fast_leak = (fast_leak - FAST_DECAY).max(band_power[band] - FAST_GAIN);
            slow_leak = (slow_leak - SLOW_DECAY).max(band_power[band] - SLOW_GAIN);
            excite[band] = (fast_leak - low).max(slow_leak);
        }
        for band in 22..band_end {
            fast_leak = (fast_leak - FAST_DECAY).max(band_power[band] - FAST_GAIN);
            slow_leak = (slow_leak - SLOW_DECAY).max(band_power[band] - SLOW_GAIN);
            excite[band] = fast_leak.max(slow_leak);
        }

        let mut mask = [0i32; BANDS];
        for band in 0..band_end {
            if band_power[band] < DB_KNEE {
                excite[band] += (DB_KNEE - band_power[band]) >> 2;
            }
            mask[band] = excite[band].max(i32::from(HEARING_THRESHOLD_48K[band]));
        }
        Self { end, power, mask }
    }

    /// §7.2.2.7: each bin's bap at `snr_offset`. All-zero SNR codes mean no
    /// bits at all (§7.2.2.1.1); the caller passes `None` for that.
    pub(crate) fn allocate(&self, snr_offset: Option<i32>, baps: &mut [u8; BLOCK_SAMPLES]) {
        baps.fill(0);
        let Some(snr_offset) = snr_offset else {
            return;
        };
        let mut bin = 0;
        let mut band = 0;
        loop {
            let last = (usize::from(BAND_START[band]) + band_size(band)).min(self.end);
            let mut mask = (self.mask[band] - snr_offset - FLOOR).max(0);
            mask &= 0x1fe0;
            mask += FLOOR;
            while bin < last {
                let address = ((self.power[bin] - mask) >> 5).clamp(0, 63) as usize;
                baps[bin] = BAP[address];
                bin += 1;
            }
            band += 1;
            if self.end <= last {
                break;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_snr_offset_steps_in_coarse_and_fine_codes() {
        assert_eq!(snr_offset(15, 0), 0);
        assert_eq!(snr_offset(0, 0), -960);
        assert_eq!(snr_offset(16, 1), 68);
    }

    /// Louder bins and higher offsets get more bits; silence gets none.
    #[test]
    fn baps_follow_level_and_offset() {
        let mut exponents = [24u8; BLOCK_SAMPLES];
        exponents[40] = 1;
        exponents[41] = 3;
        let masking = Masking::new(&exponents, 211);
        let mut low = [0u8; BLOCK_SAMPLES];
        let mut high = [0u8; BLOCK_SAMPLES];
        masking.allocate(Some(snr_offset(15, 0)), &mut low);
        masking.allocate(Some(snr_offset(40, 0)), &mut high);
        assert!(low[40] > 0 && low[40] >= low[41], "{:?}", &low[38..44]);
        assert!(high[40] > low[40]);
        assert_eq!(low[200], 0, "far from the tone, at the hearing threshold");
        assert!(low.iter().zip(&high).all(|(low, high)| high >= low));
        masking.allocate(None, &mut high);
        assert!(high.iter().all(|&bap| bap == 0));
    }

    /// The LFE's seven bins run the short path without reading band 7.
    #[test]
    fn the_lfe_allocates_its_seven_bins() {
        let exponents = [2u8; BLOCK_SAMPLES];
        let masking = Masking::new(&exponents, 7);
        let mut baps = [0u8; BLOCK_SAMPLES];
        masking.allocate(Some(snr_offset(30, 0)), &mut baps);
        assert!(baps[..7].iter().all(|&bap| bap > 0), "{:?}", &baps[..7]);
        assert!(baps[7..].iter().all(|&bap| bap == 0));
    }
}
