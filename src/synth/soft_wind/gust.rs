//! The one gust every layer of the soft wind shares: shot-noise envelopes
//! that rise quickly and fall slowly, so their level is positively skewed.
//!
//! Gusts arrive at random (a Poisson process, each with its own strength).
//! Each leaves a decaying push; the push is then smoothed with a short rise,
//! so a gust swells and dies away. Their sum is a skewed signal: mostly low
//! with now and then a peak. Three such processes, on three scales, make the
//! shared gust: slow swells that last a few seconds, the quicker ruffles of
//! 0.5 to 4 Hz on top of them, and a flutter of 2 to 12 Hz on top of those. The recording has all three: slow motion that the low bands follow
//! most, and 0.5 to 6 Hz motion that is a larger share of every band's
//! envelope than a steady noise puts there (independent noise bands measured
//! 1.4-2.2 % of the envelope variance at 0.5-1.8 Hz, the reference 2.4-2.7 %).
//!
//! Why this shape: in the reference recording the level of every band moves
//! together (envelope correlation 0.26 between neighbouring bands, 0.1 far
//! apart), the low bands most, and they spend most of the time low with
//! brief pushes up (skewness of their envelopes +0.2, where a generator
//! with an independent noise per band measures -0.4).

use crate::synth::noise::Rng;

/// The strongest a single gust's push may be, in multiples of the average
/// one, so that no single gust takes the whole range.
const STRONGEST_GUST: f32 = 3.0;

/// One scale of gust: arrivals, a decaying push, a quick rise.
#[derive(Clone)]
struct ShotNoise {
    rng: Rng,
    /// Gusts per second.
    arrival_rate: f32,
    fall_seconds: f32,
    rise_seconds: f32,
    /// The push of the gusts so far, decaying with `fall_seconds`.
    push: f32,
    /// The push smoothed with `rise_seconds`.
    swell: f32,
    fall_decay: f32,
    rise_coefficient: f32,
    arrival_probability: f32,
    /// The push the average of arrivals leaves behind at any moment.
    average_push: f32,
}

impl ShotNoise {
    fn new(seed: u64, arrival_rate: f32, rise_seconds: f32, fall_seconds: f32) -> Self {
        // Start in the middle of the process, as the weather driver does,
        // so that every seed's first seconds are representative.
        let average_push = arrival_rate * fall_seconds;
        Self {
            rng: Rng::new(seed),
            arrival_rate,
            fall_seconds,
            rise_seconds,
            push: average_push,
            swell: average_push,
            fall_decay: 0.0,
            rise_coefficient: 0.0,
            arrival_probability: 0.0,
            average_push,
        }
    }

    fn retune(&mut self, sample_rate: f32) {
        self.fall_decay = (-1.0 / (self.fall_seconds * sample_rate)).exp();
        self.rise_coefficient = 1.0 - (-1.0 / (self.rise_seconds * sample_rate)).exp();
        self.arrival_probability = self.arrival_rate / sample_rate;
    }

    /// Advance one sample: the swell in units of its average.
    #[inline(always)]
    fn next(&mut self) -> f32 {
        self.push *= self.fall_decay;
        if self.rng.next_f32() < self.arrival_probability {
            // Exponentially distributed strength, mean one.
            let strength = -(1.0 - self.rng.next_f32()).ln();
            self.push += strength.min(STRONGEST_GUST);
        }
        self.swell += (self.push - self.swell) * self.rise_coefficient;
        self.swell / self.average_push
    }
}

/// A gust in units of its average, `relative`, as a level in `0..1`:
/// `x / 2 / (1 + (x / 2)^3)^(1/3)`, which is 0.48 at the average, 0.79 at
/// twice it and saturates at 1. Nearly linear below the average, so the skew
/// of the shot noise survives into the level: the squashing curve
/// `x / (1 + x)` made it symmetric (skewness -0.03 measured).
#[inline(always)]
fn level_of(relative: f32) -> f32 {
    let ratio = relative * 0.5;
    0.5 * relative / (1.0 + ratio * ratio * ratio).cbrt()
}

/// The one gust, on three scales at once.
#[derive(Clone)]
pub(super) struct SharedGust {
    swells: ShotNoise,
    ruffles: ShotNoise,
    flutters: ShotNoise,
}

/// The three scales of the gust at one moment, each in `0..1`: low in a
/// lull, about one half at the average, near one at the strongest gusts.
#[derive(Clone, Copy)]
pub(super) struct GustLevel {
    /// The slow swells.
    pub(super) swell: f32,
    /// The quick ruffles on top of them.
    pub(super) ruffle: f32,
    /// The flutter of the air on top of those.
    pub(super) flutter: f32,
}

/// The slow swells: about one every three seconds, rising over half a
/// second and dying away over two, a peak a few seconds long.
const SWELL_RATE: f32 = 0.30;
const SWELL_RISE_SECONDS: f32 = 0.5;
const SWELL_FALL_SECONDS: f32 = 2.2;

/// The quick ruffles: three a second, rising over 50 ms and dying away over
/// a third of a second: level motion of 0.5 to 4 Hz.
const RUFFLE_RATE: f32 = 3.0;
const RUFFLE_RISE_SECONDS: f32 = 0.05;
const RUFFLE_FALL_SECONDS: f32 = 0.30;

/// The flutter: twenty a second, rising over 8 ms and dying away over 35 ms:
/// level motion of 2 to 12 Hz. The reference's 58 Hz band has about three
/// quarters of its envelope variance at 3-13 Hz (a steady noise band of the
/// same width about half): the buffeting of the air on the microphone.
const FLUTTER_RATE: f32 = 20.0;
const FLUTTER_RISE_SECONDS: f32 = 0.008;
const FLUTTER_FALL_SECONDS: f32 = 0.035;

impl SharedGust {
    pub(super) fn new(seed: u64) -> Self {
        Self {
            swells: ShotNoise::new(seed, SWELL_RATE, SWELL_RISE_SECONDS, SWELL_FALL_SECONDS),
            ruffles: ShotNoise::new(
                seed.wrapping_add(1),
                RUFFLE_RATE,
                RUFFLE_RISE_SECONDS,
                RUFFLE_FALL_SECONDS,
            ),
            flutters: ShotNoise::new(
                seed.wrapping_add(2),
                FLUTTER_RATE,
                FLUTTER_RISE_SECONDS,
                FLUTTER_FALL_SECONDS,
            ),
        }
    }

    pub(super) fn retune(&mut self, sample_rate: f32) {
        self.swells.retune(sample_rate);
        self.ruffles.retune(sample_rate);
        self.flutters.retune(sample_rate);
    }

    /// Advance one sample.
    #[inline(always)]
    pub(super) fn next(&mut self) -> GustLevel {
        let swell = self.swells.next();
        let ruffle = self.ruffles.next();
        let flutter = self.flutters.next();
        GustLevel {
            swell: level_of(swell),
            ruffle: level_of(ruffle),
            flutter: level_of(flutter),
        }
    }
}

#[cfg(test)]
mod tests;
