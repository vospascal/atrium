// Generated from ATSC A/52:2018 Tables 7.12 to 7.16 by generate_tables.py reading the
// standard's text; the tests below spot-check entries against the printed tables.

/// The first bin of each of the 50 bands (Table 7.12); band 49 ends at bin 253.
pub(crate) const BAND_START: [u16; 50] = [
    0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 21, 22, 23, 24, 25,
    26, 27, 28, 31, 34, 37, 40, 43, 46, 49, 55, 61, 67, 73, 79, 85, 97, 109, 121, 133, 157, 181,
    205, 229,
];

/// The band each bin belongs to (Table 7.13).
pub(crate) const BAND_OF_BIN: [u8; 256] = [
    0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 21, 22, 23, 24, 25,
    26, 27, 28, 28, 28, 29, 29, 29, 30, 30, 30, 31, 31, 31, 32, 32, 32, 33, 33, 33, 34, 34, 34, 35,
    35, 35, 35, 35, 35, 36, 36, 36, 36, 36, 36, 37, 37, 37, 37, 37, 37, 38, 38, 38, 38, 38, 38, 39,
    39, 39, 39, 39, 39, 40, 40, 40, 40, 40, 40, 41, 41, 41, 41, 41, 41, 41, 41, 41, 41, 41, 41, 42,
    42, 42, 42, 42, 42, 42, 42, 42, 42, 42, 42, 43, 43, 43, 43, 43, 43, 43, 43, 43, 43, 43, 43, 44,
    44, 44, 44, 44, 44, 44, 44, 44, 44, 44, 44, 45, 45, 45, 45, 45, 45, 45, 45, 45, 45, 45, 45, 45,
    45, 45, 45, 45, 45, 45, 45, 45, 45, 45, 45, 46, 46, 46, 46, 46, 46, 46, 46, 46, 46, 46, 46, 46,
    46, 46, 46, 46, 46, 46, 46, 46, 46, 46, 46, 47, 47, 47, 47, 47, 47, 47, 47, 47, 47, 47, 47, 47,
    47, 47, 47, 47, 47, 47, 47, 47, 47, 47, 47, 48, 48, 48, 48, 48, 48, 48, 48, 48, 48, 48, 48, 48,
    48, 48, 48, 48, 48, 48, 48, 48, 48, 48, 48, 49, 49, 49, 49, 49, 49, 49, 49, 49, 49, 49, 49, 49,
    49, 49, 49, 49, 49, 49, 49, 49, 49, 49, 49, 0, 0, 0,
];

/// The log-addition table (Table 7.14).
pub(crate) const LOG_ADD: [i16; 256] = [
    64, 63, 62, 61, 60, 59, 58, 57, 56, 55, 54, 53, 52, 52, 51, 50, 49, 48, 47, 47, 46, 45, 44, 44,
    43, 42, 41, 41, 40, 39, 38, 38, 37, 36, 36, 35, 35, 34, 33, 33, 32, 32, 31, 30, 30, 29, 29, 28,
    28, 27, 27, 26, 26, 25, 25, 24, 24, 23, 23, 22, 22, 21, 21, 21, 20, 20, 19, 19, 19, 18, 18, 18,
    17, 17, 17, 16, 16, 16, 15, 15, 15, 14, 14, 14, 13, 13, 13, 13, 12, 12, 12, 12, 11, 11, 11, 11,
    10, 10, 10, 10, 10, 9, 9, 9, 9, 9, 8, 8, 8, 8, 8, 8, 7, 7, 7, 7, 7, 7, 6, 6, 6, 6, 6, 6, 6, 6,
    5, 5, 5, 5, 5, 5, 5, 5, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3,
    3, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1,
    1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
    0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
    0, 0,
];

/// The hearing threshold per band at 48 kHz (Table 7.15, fscod 0).
pub(crate) const HEARING_THRESHOLD_48K: [i16; 50] = [
    1232, 1232, 1088, 1024, 992, 960, 944, 944, 928, 928, 928, 928, 928, 912, 912, 912, 896, 896,
    880, 880, 864, 864, 848, 848, 832, 832, 816, 800, 784, 768, 752, 752, 752, 752, 768, 784, 832,
    912, 992, 1056, 1120, 1168, 1184, 1120, 1088, 1088, 1312, 2048, 2112, 2112,
];

/// The bit allocation pointer for each (psd - mask) >> 5 (Table 7.16).
pub(crate) const BAP: [u8; 64] = [
    0, 1, 1, 1, 1, 1, 2, 2, 3, 3, 3, 4, 4, 5, 5, 6, 6, 6, 6, 7, 7, 7, 7, 8, 8, 8, 8, 9, 9, 9, 9,
    10, 10, 10, 10, 11, 11, 11, 11, 12, 12, 12, 12, 13, 13, 13, 13, 14, 14, 14, 14, 14, 14, 14, 14,
    15, 15, 15, 15, 15, 15, 15, 15, 15,
];

/// The width of band `band` in bins (Table 7.12's `bndsz`).
pub(crate) fn band_size(band: usize) -> usize {
    let next = BAND_START
        .get(band + 1)
        .map_or(253, |&start| usize::from(start));
    next - usize::from(BAND_START[band])
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Entries read off the printed tables by eye, against the parsed ones.
    #[test]
    fn spot_checks_against_the_printed_tables() {
        assert_eq!(BAND_START[29], 31);
        assert_eq!(BAND_START[45], 133);
        assert_eq!(band_size(49), 24);
        assert_eq!(band_size(40), 6);
        assert_eq!(BAND_OF_BIN[28], 28);
        assert_eq!(BAND_OF_BIN[252], 49);
        assert_eq!(BAND_OF_BIN[96], 41);
        assert_eq!(LOG_ADD[0], 0x40);
        assert_eq!(LOG_ADD[13], 0x34);
        assert_eq!(LOG_ADD[209], 0x1);
        assert_eq!(LOG_ADD[210], 0);
        assert_eq!(HEARING_THRESHOLD_48K[0], 0x4d0);
        assert_eq!(HEARING_THRESHOLD_48K[47], 0x800);
        assert_eq!(BAP[13], 5);
        assert_eq!(BAP[63], 15);
    }

    /// Every bin up to 253 lies in the band whose range holds it.
    #[test]
    fn the_band_tables_agree() {
        for (bin, &band) in BAND_OF_BIN.iter().enumerate().take(253) {
            let band = usize::from(band);
            let start = usize::from(BAND_START[band]);
            assert!((start..start + band_size(band)).contains(&bin), "bin {bin}");
        }
    }
}
