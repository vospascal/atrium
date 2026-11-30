//! Tuning: how far a window's strongest spectral peaks lie from the nearest
//! equal-tempered note, A4 = 440 Hz. A piece tuned 40 cents sharp reads +40.
//!
//! The peaks are local maxima of the window's mean power spectrum between
//! 40 Hz and 4 kHz that stand 10 dB over the mean of the bins four to twelve
//! away on either side (a tone does; noise averaged over some eighty frames
//! hardly does). The strongest 24 are kept, each placed by a parabola
//! through the logarithm of its three bins, and the offset is the median of
//! their offsets in cents weighted by their power, so one loud partial
//! speaks as much as it sounds and a faint one cannot move it.

/// The range peaks are taken from (Hz).
const LOW_HERTZ: f64 = 40.0;
const HIGH_HERTZ: f64 = 4000.0;
/// The most peaks kept.
const PEAKS: usize = 24;
/// A peak must stand this many times over its surroundings: 10 dB.
const PROMINENCE: f64 = 10.0;
/// The surroundings: bins this far from the peak, nearest first and
/// furthest last. Closer bins belong to the peak's own lobe.
const NEAREST_BIN: usize = 4;
const FURTHEST_BIN: usize = 12;

/// The tuning of the mean power spectrum `power` (bin `k` at
/// `k·bin_hertz`), in cents from the nearest note; None without a peak.
pub(super) fn tuning_cents(power: &[f64], bin_hertz: f64) -> Option<f64> {
    if power.len() <= 2 * FURTHEST_BIN + 2 {
        return None;
    }
    let first = ((LOW_HERTZ / bin_hertz).ceil() as usize).max(FURTHEST_BIN);
    let last = ((HIGH_HERTZ / bin_hertz).floor() as usize).min(power.len() - 1 - FURTHEST_BIN);
    let mut peaks: Vec<(f64, f64)> = Vec::new();
    for bin in first..=last {
        let here = power[bin];
        if here <= 0.0 || here <= power[bin - 1] || here < power[bin + 1] {
            continue;
        }
        let around: f64 = (NEAREST_BIN..=FURTHEST_BIN)
            .map(|distance| power[bin - distance] + power[bin + distance])
            .sum::<f64>()
            / (2 * (FURTHEST_BIN - NEAREST_BIN + 1)) as f64;
        if here >= PROMINENCE * around {
            peaks.push((here, (bin as f64 + offset(power, bin)) * bin_hertz));
        }
    }
    peaks.sort_by(|a, b| b.0.total_cmp(&a.0));
    peaks.truncate(PEAKS);
    let mut offsets: Vec<(f64, f64)> = peaks
        .iter()
        .map(|(weight, hertz)| (cents_from_nearest_note(*hertz), *weight))
        .collect();
    weighted_median(&mut offsets)
}

/// Where between `bin - 1` and `bin + 1` the peak at `bin` lies, in bins:
/// the vertex of the parabola through the three log powers.
fn offset(power: &[f64], bin: usize) -> f64 {
    let (below, here, above) = (power[bin - 1], power[bin], power[bin + 1]);
    if below <= 0.0 || above <= 0.0 {
        return 0.0;
    }
    let (below, here, above) = (below.ln(), here.ln(), above.ln());
    let curvature = below - 2.0 * here + above;
    if curvature >= 0.0 {
        return 0.0;
    }
    (0.5 * (below - above) / curvature).clamp(-0.5, 0.5)
}

/// −50 to +50: the distance of `hertz` from the nearest note in cents.
fn cents_from_nearest_note(hertz: f64) -> f64 {
    let notes = 69.0 + 12.0 * (hertz / 440.0).log2();
    (notes - notes.round()) * 100.0
}

/// The value at which half the weight lies at or below, of (value, weight)
/// pairs.
fn weighted_median(pairs: &mut [(f64, f64)]) -> Option<f64> {
    let total: f64 = pairs.iter().map(|(_, weight)| weight).sum();
    if pairs.is_empty() || total <= 0.0 {
        return None;
    }
    pairs.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut below = 0.0;
    for (value, weight) in pairs.iter() {
        below += weight;
        if below >= total / 2.0 {
            return Some(*value);
        }
    }
    pairs.last().map(|(value, _)| *value)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn offsets_are_signed_cents_from_the_nearest_note() {
        assert!(cents_from_nearest_note(440.0).abs() < 1e-9);
        let sharp = 440.0 * 2f64.powf(0.4 / 12.0);
        assert!((cents_from_nearest_note(sharp) - 40.0).abs() < 1e-9);
        let flat = 440.0 * 2f64.powf(-0.3 / 12.0);
        assert!((cents_from_nearest_note(flat) + 30.0).abs() < 1e-9);
    }

    #[test]
    fn the_median_follows_the_weight() {
        let mut pairs = [(10.0, 1.0), (-20.0, 1.0), (30.0, 5.0)];
        assert_eq!(weighted_median(&mut pairs), Some(30.0));
        let mut pairs = [(10.0, 3.0), (-20.0, 1.0), (30.0, 1.0)];
        assert_eq!(weighted_median(&mut pairs), Some(10.0));
        assert_eq!(weighted_median(&mut []), None);
    }
}
