//! DIN 45692:2009 sharpness, acum, of one specific loudness pattern.
//!
//! S = k · ∫₀²⁴ N'(z)·g(z)·z dz / ∫₀²⁴ N'(z) dz, with k = 0.11 acum and the
//! standard's weighting g(z) = 1 up to 15.8 Bark and
//! 0.15·e^(0.42·(z − 15.8)) + 0.85 above (DIN 45692, section 4): the centre
//! of gravity of the specific loudness on the critical-band rate scale, with
//! the top bands counted extra. k is the standard's: it makes the reference
//! sound, a narrow band of noise at 1 kHz, 60 dB, one acum.
//!
//! The pattern is ISO 532-1's specific loudness at 0.1 Bark steps (the
//! standard asks for Zwicker loudness, DIN 45631, which ISO 532-1 is), and
//! the integrals are sums over its 240 points. The denominator is the same
//! pattern's integral, not the temporally weighted total loudness of
//! ISO 532-1 6.5: the sharpness is then the weighted centre of the pattern it
//! is computed from even while a sound starts or stops; for a steady sound
//! the two are the same.
//!
//! A pattern quieter than [`LOUD_ENOUGH_SONE`] has no sharpness: near the
//! threshold the little that is left of a sound is shaped by the threshold
//! in quiet, not by the sound, and its centre wanders. 0.1 sone is about
//! 18 phon (ISO 532-1's sone-to-phon relation, 40·(N + 0.0005)^0.35 below
//! one sone), the cut MoSQITo (Apache-2.0,
//! `mosqito/sq_metrics/sharpness/sharpness_din`) also uses.

/// The total loudness, sone, below which a pattern's sharpness is not taken.
pub(super) const LOUD_ENOUGH_SONE: f64 = 0.1;

/// k, acum.
const SCALE_ACUM: f64 = 0.11;
/// The pattern's step, Bark: point `index` is at (index + 1) · 0.1 Bark.
const BARK_STEP: f64 = 0.1;

/// The sharpness of one pattern of specific loudness, sone per Bark at 0.1,
/// 0.2 … Bark, in acum; None when its total is below [`LOUD_ENOUGH_SONE`].
pub(super) fn sharpness_acum(specific_loudness: &[f64]) -> Option<f64> {
    let mut weighted = 0.0;
    let mut total = 0.0;
    for (index, specific) in specific_loudness.iter().enumerate() {
        let bark = (index + 1) as f64 * BARK_STEP;
        weighted += specific * weighting(bark) * bark * BARK_STEP;
        total += specific * BARK_STEP;
    }
    (total >= LOUD_ENOUGH_SONE).then(|| SCALE_ACUM * weighted / total)
}

/// DIN 45692's g(z).
fn weighting(bark: f64) -> f64 {
    if bark <= 15.8 {
        1.0
    } else {
        0.15 * (0.42 * (bark - 15.8)).exp() + 0.85
    }
}
