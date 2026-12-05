//! Per-line absorptive damping: the filter that sets each line's
//! frequency-dependent decay, solved from three RT60s.
//!
//! A one-pole low-pass meets the decay at 500 Hz and at 4 kHz (Jot and
//! Chaigne 1991). It cannot also set the bass: below 500 Hz it only rises a
//! little toward its DC gain, so every room's bass would decay a shade slower
//! than its mids, whatever its walls. Glass panels absorb bass (α 0.35 at
//! 125 Hz against 0.18 at 500 Hz) and stone does not (0.02 against 0.03), so
//! a glass hall's bass dies faster than its mids and a stone one's slower. A
//! first-order low shelf after the one-pole, with its corner between the
//! bands at 250 Hz and unity gain at high frequencies, sets the gain at
//! 125 Hz: the third band, as IRCAM's Spat gives its reverberator a low
//! band (Carpentier, Noisternig and Warusfel, "Twenty years of Ircam Spat",
//! ICMC 2015; Jot, "Efficient models for reverberation and distance
//! rendering", ICMC 1997). The shelf is not quite flat at 500 Hz, so the
//! one-pole and the shelf are solved together, a few rounds each, until all
//! three gains are met.

use crate::pipeline::room_acoustics;

/// Frequency (Hz) at which each line's damping filter meets the low-band RT60:
/// `room_acoustics::reverb_decay_seconds`: Sabine at 500 Hz, or the explicit RT60 override.
const LOW_DECAY_FREQUENCY_HZ: f64 = 500.0;
/// Frequency (Hz) at which each line's damping filter meets the bass RT60:
/// Sabine band 0, or the override times the materials' own bass ratio.
pub(super) const BASS_DECAY_FREQUENCY_HZ: f64 = 125.0;
/// Corner of the low shelf: an octave above the bass band and below the low
/// one, the geometric middle.
const SHELF_CORNER_HZ: f64 = 250.0;
/// Rounds of solving the one-pole for 500 Hz and 4 kHz through the shelf,
/// then the shelf for 125 Hz through the one-pole. Each round shrinks the
/// error by about the shelf's own departure from unity at 500 Hz, a few
/// percent of a few percent: after eight, the gains are exact to f32.
const DESIGN_ROUNDS: usize = 8;
/// The shelf never takes the bass below this fraction of what reaches it:
/// −26 dB per pass, far beyond any material's bass absorption.
const SMALLEST_SHELF_GAIN: f64 = 0.05;
/// Frequency (Hz) at which each line's damping filter meets the high-band RT60:
/// Sabine band 5 (`RT60_HIGH_BAND`), or the override × `HF_DECAY_RATIO`.
const HIGH_DECAY_FREQUENCY_HZ: f64 = 4000.0;
/// Passivity ceiling on any line's loop gain at any frequency. An infinite RT60
/// would make the network lossless (gain exactly 1); 0.9999 per pass still
/// decays over minutes (≥ 3 min on the shortest line) but can never build up.
pub(super) const MAXIMUM_LOOP_GAIN: f64 = 0.9999;
/// Longest decay the damping filter may give DC, as a multiple of the 500 Hz
/// RT60. A one-pole steep enough to reach a short 4 kHz decay lifts its DC gain
/// above the 500 Hz gain; unchecked, a strongly HF-absorbing room would turn
/// into a sub-bass drone. Typical rooms stay well inside it (carpeted
/// 6×4×3 m: DC decays at 1.1–2.0× the 500 Hz RT60, only the longest line binds).
const MAXIMUM_LOW_FREQUENCY_DECAY_RATIO: f64 = 2.0;

/// Jot's one-pole absorptive filter, `y[n] = k·x[n] + p·y[n−1]`, with
/// `|H(e^{jω})| = k / √(1 + p² − 2p·cos ω)`, then the low shelf.
#[derive(Clone, Copy)]
pub(super) struct DampingFilter {
    pub(super) k: f32,
    pub(super) p: f32,
    pub(super) state: f32,
    pub(super) shelf: LowShelf,
}

/// A first-order low shelf with gain `bass_gain` at DC and 1 at Nyquist,
/// its corner at `SHELF_CORNER_HZ`, by the bilinear transform of
/// `(s + A·ω_c) / (s + ω_c)` with the corner prewarped. With
/// `Ω = tan(ω/2) / tan(π·f_c/f_s)`, `|H(e^{jω})|² = (Ω² + A²) / (Ω² + 1)`.
#[derive(Clone, Copy)]
pub(super) struct LowShelf {
    pub(super) bass_gain: f32,
    /// `tan(π·f_c/f_s)`.
    warped_corner: f64,
    b0: f32,
    b1: f32,
    a1: f32,
    previous_input: f32,
    previous_output: f32,
}

impl LowShelf {
    /// The shelf with gain `bass_gain` at DC at `sample_rate`.
    fn new(bass_gain: f64, sample_rate: f64) -> Self {
        let warped_corner = (std::f64::consts::PI * SHELF_CORNER_HZ / sample_rate).tan();
        let normaliser = 1.0 + warped_corner;
        Self {
            bass_gain: bass_gain as f32,
            warped_corner,
            b0: ((1.0 + bass_gain * warped_corner) / normaliser) as f32,
            b1: ((bass_gain * warped_corner - 1.0) / normaliser) as f32,
            a1: ((warped_corner - 1.0) / normaliser) as f32,
            previous_input: 0.0,
            previous_output: 0.0,
        }
    }

    /// No shelf: unity at every frequency.
    fn flat() -> Self {
        Self::new(1.0, 48_000.0)
    }

    /// `Ω² ` at angular frequency `angle` (radians per sample).
    fn warped_squared(&self, angle: f64) -> f64 {
        ((angle / 2.0).tan() / self.warped_corner).powi(2)
    }

    /// `|H(e^{jω})|` at angular frequency `angle`.
    pub(super) fn gain(&self, angle: f64) -> f64 {
        let omega_squared = self.warped_squared(angle.min(std::f64::consts::PI * 0.999_999));
        let bass = f64::from(self.bass_gain);
        ((omega_squared + bass * bass) / (omega_squared + 1.0)).sqrt()
    }

    /// The shelf, at `sample_rate`, whose gain at `angle` is `wanted`.
    fn with_gain_at(wanted: f64, angle: f64, sample_rate: f64) -> Self {
        let mut shelf = Self::new(1.0, sample_rate);
        let omega_squared = shelf.warped_squared(angle);
        let bass_squared = wanted * wanted * (omega_squared + 1.0) - omega_squared;
        let bass_gain = bass_squared.max(SMALLEST_SHELF_GAIN.powi(2)).sqrt();
        shelf = Self::new(bass_gain, sample_rate);
        shelf
    }

    #[inline(always)]
    fn process(&mut self, input: f32) -> f32 {
        let output =
            self.b0 * input + self.b1 * self.previous_input - self.a1 * self.previous_output;
        self.previous_input = input;
        self.previous_output = output;
        output
    }
}

impl DampingFilter {
    pub(super) fn new() -> Self {
        Self {
            k: 0.0,
            p: 0.0,
            state: 0.0,
            shelf: LowShelf::flat(),
        }
    }

    /// The whole filter's gain `|H(e^{jω})|` at angular frequency `angle`.
    pub(super) fn gain(&self, angle: f64) -> f64 {
        one_pole_gain(f64::from(self.k), f64::from(self.p), angle) * self.shelf.gain(angle)
    }

    /// Damping filter for a line of `delay_samples` whose gain is the Jot
    /// per-pass gain of `rt60_bass` at 125 Hz, of `rt60_low` at 500 Hz and
    /// of `rt60_high` at 4 kHz.
    ///
    /// The one-pole is solved for 500 Hz and 4 kHz with the shelf's gain
    /// there divided out (`one_pole`), the shelf for 125 Hz with the
    /// one-pole's gain there divided out, and round again (`DESIGN_ROUNDS`).
    /// The one-pole's own limits stand (see `one_pole`), and the whole
    /// filter's DC gain, its peak when the bass decays longest, is held where
    /// the one-pole holds its own: at most the square root of the larger of
    /// the bass and 500 Hz gains, and below `MAXIMUM_LOOP_GAIN`, by lowering
    /// the shelf.
    pub(super) fn design(
        delay_samples: usize,
        sample_rate: f32,
        rt60_bass: f32,
        rt60_low: f32,
        rt60_high: f32,
    ) -> Self {
        let delay_seconds = delay_samples as f32 / sample_rate;
        let bass_gain = f64::from(room_acoustics::jot_feedback_gain(delay_seconds, rt60_bass));
        let low_gain = f64::from(room_acoustics::jot_feedback_gain(delay_seconds, rt60_low));
        let high_gain = f64::from(room_acoustics::jot_feedback_gain(delay_seconds, rt60_high));
        if low_gain.is_nan() || low_gain <= 0.0 {
            return Self::new();
        }
        let rate = f64::from(sample_rate);
        let angle =
            |frequency: f64| (std::f64::consts::TAU * frequency / rate).min(std::f64::consts::PI);
        let (bass_angle, low_angle, high_angle) = (
            angle(BASS_DECAY_FREQUENCY_HZ),
            angle(LOW_DECAY_FREQUENCY_HZ),
            angle(HIGH_DECAY_FREQUENCY_HZ),
        );
        let bass_gain = if bass_gain.is_nan() || bass_gain <= 0.0 {
            low_gain
        } else {
            bass_gain.min(MAXIMUM_LOOP_GAIN)
        };

        // The whole filter's DC gain, the one-pole's times the shelf's, is
        // held at this.
        let dc_ceiling = bass_gain
            .max(low_gain.min(MAXIMUM_LOOP_GAIN))
            .powf(1.0 / MAXIMUM_LOW_FREQUENCY_DECAY_RATIO)
            .min(MAXIMUM_LOOP_GAIN);
        let one_pole_through = |shelf: &LowShelf| {
            one_pole(
                low_gain / shelf.gain(low_angle),
                high_gain / shelf.gain(high_angle),
                low_angle,
                high_angle,
            )
        };
        let capped = |shelf: LowShelf, (k, p): (f64, f64)| {
            let one_pole_dc = k / (1.0 - p);
            if one_pole_dc * f64::from(shelf.bass_gain) > dc_ceiling {
                LowShelf::new((dc_ceiling / one_pole_dc).max(SMALLEST_SHELF_GAIN), rate)
            } else {
                shelf
            }
        };

        let mut shelf = LowShelf::new(1.0, rate);
        for _ in 0..DESIGN_ROUNDS {
            let (k, p) = one_pole_through(&shelf);
            shelf = capped(
                LowShelf::with_gain_at(
                    bass_gain / one_pole_gain(k, p, bass_angle),
                    bass_angle,
                    rate,
                ),
                (k, p),
            );
        }
        // The last word is the one-pole's, so 500 Hz and 4 kHz are exact for
        // the shelf as it stands; the bass has converged with them.
        let (k, p) = one_pole_through(&shelf);
        Self {
            k: k as f32,
            p: p as f32,
            state: 0.0,
            shelf: capped(shelf, (k, p)),
        }
    }

    /// Steady-state energy build-up of a loop closed through this filter, for a
    /// white input: the mean over frequency of `1 / (1 − |H(e^{jω})|²)`. For
    /// the one-pole alone it has a closed form, `1 + k² / √(((1 − p)² − k²)·
    /// ((1 + p)² − k²))` (from `(1/π)∫₀^π dω / (a − b·cos ω) = 1/√(a² − b²)`);
    /// with the shelf it is summed by the midpoint rule over enough points that
    /// the narrowest peak, at DC, is resolved. Infinite if the gain reaches 1
    /// anywhere. Runs at init.
    pub(super) fn white_noise_energy_buildup(&self) -> f32 {
        const POINTS: usize = 16_384;
        let mut sum = 0.0f64;
        for point in 0..POINTS {
            let angle = std::f64::consts::PI * (point as f64 + 0.5) / POINTS as f64;
            let gain_squared = self.gain(angle).powi(2);
            if gain_squared >= 1.0 {
                return f32::INFINITY;
            }
            sum += 1.0 / (1.0 - gain_squared);
        }
        (sum / POINTS as f64) as f32
    }

    #[inline(always)]
    pub(super) fn process(&mut self, input: f32) -> f32 {
        let output = self.k * input + self.p * self.state;
        self.state = output;
        self.shelf.process(output)
    }

    /// Back to silence, keeping the coefficients.
    pub(super) fn clear(&mut self) {
        self.state = 0.0;
        self.shelf.previous_input = 0.0;
        self.shelf.previous_output = 0.0;
    }
}

/// The one-pole's gain at angular frequency `angle`.
fn one_pole_gain(k: f64, p: f64, angle: f64) -> f64 {
    k / ((1.0 - p).powi(2) + 2.0 * p * 2.0 * (angle / 2.0).sin().powi(2)).sqrt()
}

/// Jot's one-pole `(k, p)` whose gain is `low_gain` at `low_angle` and
/// `high_gain` at `high_angle`, solved in closed form.
///
/// Writing `1 + p² − 2p·cos ω = (1 − p)² + 2p·v(ω)` with the versine
/// `v(ω) = 1 − cos ω`, the ratio of the squared target gains
/// `r = (g_low / g_high)²` fixes the pole through
/// `(1 − p)² / (2p) = (v_high − r·v_low) / (r − 1)`; the stable root of that
/// quadratic is `p = 1 + s − √(s·(2 + s))` (see `pole_with_shape`), and then
/// `k = g_low · √((1 − p)² + 2p·v_low)`.
///
/// Edge cases, all keeping the low gain exact:
/// - `high_gain ≥ low_gain`: no damping, `p = 0`, `k = g_low`.
/// - A ratio no one-pole can reach (`v_high ≤ r·v_low`, ≈ 18 dB per pass
///   between 500 Hz and 4 kHz): the pole goes as far as the DC cap allows.
/// - Passivity: the gain peaks at DC, `k / (1 − p)`, and is capped at
///   `min(g_low^(1/MAXIMUM_LOW_FREQUENCY_DECAY_RATIO), MAXIMUM_LOOP_GAIN)`
///   by lowering the pole, so every line's loop gain stays below 1.
///
/// In f64: at 96 kHz `v_low` is 5.4e-4, close to f32 rounding of `cos ω`.
pub(super) fn one_pole(
    low_gain: f64,
    high_gain: f64,
    low_angle: f64,
    high_angle: f64,
) -> (f64, f64) {
    let low_gain = low_gain.min(MAXIMUM_LOOP_GAIN);
    let high_gain = high_gain.min(low_gain);
    let low_angle = low_angle.min(high_angle);
    // 1 − cos ω = 2·sin²(ω/2), computed without the cancellation of 1 − cos ω.
    let low_versine = 2.0 * (low_angle / 2.0).sin().powi(2);
    let high_versine = 2.0 * (high_angle / 2.0).sin().powi(2);

    let mut pole = if high_gain >= low_gain || high_versine <= low_versine {
        0.0
    } else {
        let squared_gain_ratio = (low_gain / high_gain).powi(2);
        let shape = (high_versine - squared_gain_ratio * low_versine) / (squared_gain_ratio - 1.0);
        // shape ≤ 0: unreachable ratio; pole 1 here, pulled back by the DC cap below.
        pole_with_shape(shape.max(0.0))
    };

    let dc_ceiling = low_gain
        .powf(1.0 / MAXIMUM_LOW_FREQUENCY_DECAY_RATIO)
        .min(MAXIMUM_LOOP_GAIN);
    if dc_ceiling > low_gain {
        // Largest pole whose DC gain, with the low gain held, is the ceiling:
        // ceiling²·(1 − p)² = g_low²·((1 − p)² + 2p·v_low).
        let low_gain_squared = low_gain * low_gain;
        let dc_shape =
            low_gain_squared * low_versine / (dc_ceiling * dc_ceiling - low_gain_squared);
        pole = pole.min(pole_with_shape(dc_shape));
    } else {
        pole = 0.0;
    }

    let gain = low_gain * ((1.0 - pole).powi(2) + 2.0 * pole * low_versine).sqrt();
    (gain, pole)
}

/// The pole `0 < p ≤ 1` with `(1 − p)² / (2p) = shape`: the root inside the
/// unit circle of `p² − 2(1 + shape)·p + 1 = 0` (the roots multiply to 1).
/// Written as `1 / (1 + shape + √(shape·(2 + shape)))` so a large shape (a
/// pole near 0) does not cancel. `shape = 0` gives 1, `shape → ∞` gives 0.
fn pole_with_shape(shape: f64) -> f64 {
    1.0 / (1.0 + shape + (shape * (2.0 + shape)).sqrt())
}
