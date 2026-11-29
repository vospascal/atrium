//! A part split into low, middle and high: zero-phase gains on one Fourier
//! transform of the whole part (`spectrum.rs`), the middle what is left.

use crate::spectrum::Spectrum;

/// Each crossover rolls over a third of an octave centred on its edge.
const CROSSOVER_HALF_WIDTH_OCTAVES: f64 = 1.0 / 6.0;

/// Low, middle and high of `part`, which add up to it to rounding.
pub(super) fn registers(
    part: &[f32],
    sample_rate: u32,
    low_edge_hertz: f64,
    high_edge_hertz: f64,
) -> [Vec<f32>; 3] {
    if part.is_empty() {
        return [Vec::new(), Vec::new(), Vec::new()];
    }
    let high_edge_hertz = high_edge_hertz.max(low_edge_hertz);
    let spectrum = Spectrum::of(part, sample_rate);
    let low = spectrum.filtered(|frequency| below(frequency, low_edge_hertz));
    // Never more than the low leaves, so the middle's gain is never negative
    // when the two crossovers overlap.
    let high = spectrum.filtered(|frequency| {
        (1.0 - below(frequency, high_edge_hertz)).min(1.0 - below(frequency, low_edge_hertz))
    });
    let middle = part
        .iter()
        .zip(&low)
        .zip(&high)
        .map(|((whole, low), high)| whole - low - high)
        .collect();
    [low, middle, high]
}

/// The gain of the part below `edge`: 1 a sixth of an octave under it, 0 a
/// sixth over, cos² in log frequency between (so it and 1 minus it are the
/// two halves of a crossover that adds up to one in amplitude).
fn below(frequency: f64, edge: f64) -> f64 {
    if frequency <= 0.0 {
        return 1.0;
    }
    let position = (frequency / edge).log2() / CROSSOVER_HALF_WIDTH_OCTAVES;
    if position <= -1.0 {
        1.0
    } else if position >= 1.0 {
        0.0
    } else {
        (std::f64::consts::FRAC_PI_4 * (position + 1.0))
            .cos()
            .powi(2)
    }
}
