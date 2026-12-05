//! The rustle layer: sparse grains of 3-10 kHz noise, the grass and leaves
//! a gust sets off. Few in a lull, many at a gust's peak.
//!
//! The reference's 4-10 kHz subbands are sparse (kurtosis of their envelopes
//! up to 3.8, where Gaussian noise measures 3.0): their level comes in
//! bursts, not as a steady wash. A stationary noise layer cannot do that, so
//! this one is a band of noise gated by a shot-noise envelope: each grain is
//! a quick attack and an exponential decay of a few milliseconds, and the
//! grains arrive at a rate that rises steeply with the gust.

use crate::synth::noise::{white_noise_density_scale, OnePoleHP, OnePoleLP, Rng};

/// A grain dies away with this time constant: the tick of one leaf or blade,
/// a few milliseconds, short enough to read as a tick and not as a puff.
const DECAY_SECONDS: f32 = 0.006;

/// A grain's attack, so that it begins as a tick and not as a step.
const ATTACK_SECONDS: f32 = 0.0004;

/// The grain's strength, in multiples of the average one, never above this.
const STRONGEST_GRAIN: f32 = 4.0;

/// The noise the grains gate: from 3 kHz (where the reference's rustle
/// begins to show above its hiss) to 10 kHz.
const LOW_EDGE_HZ: f32 = 3_000.0;
const HIGH_EDGE_HZ: f32 = 7_000.0;

#[derive(Clone)]
pub(super) struct Rustle {
    grain_rng: Rng,
    noise_rng: Rng,
    high_pass: OnePoleHP,
    high_pass_again: OnePoleHP,
    low_pass: OnePoleLP,
    low_pass_again: OnePoleLP,
    /// The grains alive now, their strengths summed and decaying.
    envelope: f32,
    /// `envelope` after the attack.
    smoothed: f32,
    decay: f32,
    attack_coefficient: f32,
    white_noise_scale: f32,
    sample_rate: f32,
}

impl Rustle {
    pub(super) fn new(seed: u64) -> Self {
        Self {
            grain_rng: Rng::new(seed),
            noise_rng: Rng::new(seed.wrapping_add(1)),
            high_pass: OnePoleHP::new(LOW_EDGE_HZ, 48_000.0),
            high_pass_again: OnePoleHP::new(LOW_EDGE_HZ, 48_000.0),
            low_pass: OnePoleLP::new(HIGH_EDGE_HZ, 48_000.0),
            low_pass_again: OnePoleLP::new(HIGH_EDGE_HZ, 48_000.0),
            envelope: 0.0,
            smoothed: 0.0,
            decay: 0.0,
            attack_coefficient: 0.0,
            white_noise_scale: 1.0,
            sample_rate: 48_000.0,
        }
    }

    pub(super) fn retune(&mut self, sample_rate: f32) {
        self.sample_rate = sample_rate;
        self.high_pass.set_cutoff(LOW_EDGE_HZ, sample_rate);
        self.high_pass_again.set_cutoff(LOW_EDGE_HZ, sample_rate);
        let high_edge = HIGH_EDGE_HZ.min(sample_rate * 0.45);
        self.low_pass.set_cutoff(high_edge, sample_rate);
        self.low_pass_again.set_cutoff(high_edge, sample_rate);
        self.decay = (-1.0 / (DECAY_SECONDS * sample_rate)).exp();
        self.attack_coefficient = 1.0 - (-1.0 / (ATTACK_SECONDS * sample_rate)).exp();
        self.white_noise_scale = white_noise_density_scale(sample_rate);
    }

    /// Advance one sample. `grains_per_second` is the rate at which grains
    /// arrive now; `strength` the average grain's strength.
    #[inline(always)]
    pub(super) fn next(&mut self, grains_per_second: f32, strength: f32) -> f32 {
        self.envelope *= self.decay;
        if self.grain_rng.next_f32() < grains_per_second / self.sample_rate {
            let grain = -(1.0 - self.grain_rng.next_f32()).ln();
            self.envelope += strength * grain.min(STRONGEST_GRAIN);
        }
        self.smoothed += (self.envelope - self.smoothed) * self.attack_coefficient;
        let noise = self.low_pass_again.process(
            self.low_pass.process(
                self.high_pass_again.process(
                    self.high_pass
                        .process(self.noise_rng.next_bipolar() * self.white_noise_scale),
                ),
            ),
        );
        noise * self.smoothed
    }
}

#[cfg(test)]
mod tests;
