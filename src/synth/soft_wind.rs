//! Bright, steady soft-wind texture derived from the local reference recording.
//!
//! This is intentionally distinct from [`super::field_wind::FieldWindSource`].
//! The reference has a high, stable noise floor, substantial 2-16 kHz energy,
//! and relatively modest level movement whose louder moments become brighter.
//! `soft_wind` therefore keeps a persistent mid/upper texture and lets gusts
//! open the high bands more than they change total gain.
//!
//! # Layers
//!
//! Anything generated has more than one layer. This has six, each a thing a
//! soft breeze does, and each tuned against a measure of the reference
//! (`analyse --compare "research papers/soft wind.mp3@0-28"`):
//!
//! - `low`: the rumble of the air, 35-110 Hz, flat across it as the
//!   reference's third octaves are (40-125 Hz within 2 dB). Set by its
//!   third-octave levels and its low subbands' M2 and M3 (the share of
//!   envelope variance and its skew): the gust pushes it up and it flutters.
//! - `body`: 260-1,350 Hz, the low-mid weight of the wind.
//! - `mid`: 500-2,800 Hz, a persistent texture that brightens with gusts.
//! - `presence`: 4-12 kHz, the broad wash that holds the centroid at the
//!   reference's 5.9 kHz.
//! - `air`: white noise above 4 kHz, the faint top.
//! - `rustle`: sparse grains of 3-7 kHz noise, the grass and leaves a gust
//!   sets off: few in a lull, many at a peak. Set by M3 and M4 (skew and
//!   kurtosis) of the 4-10 kHz subbands: a steady noise layer there
//!   measures Gaussian (kurtosis 3.0), the reference's up to 3.8, and its
//!   high bands move together (C 0.4-0.5 between 6 and 9 kHz).
//!
//! One shared gust moves all of them (`gust`): a low-frequency body that
//! swells and flutters, the low bands most, the bright ones least, rising
//! quickly and falling slowly so every band's level is skewed positive. One
//! gust moves everything, which is why the bands' envelopes correlate (C at
//! one subband apart 0.26 in the reference, 0.13 with independent bands; the
//! shared gust gives about 0.22). It runs on three time scales, because the
//! reference's modulation is a mixture: slow swells (a few seconds; the low
//! bands' level sd of 2.0 dB, broadband level L10-L90 of 2.6 dB), ruffles
//! (0.5-4 Hz; the 0.5-2 Hz modulation power of 2.5-2.7 % of the envelope
//! variance) and a flutter (2-12 Hz; in the reference the 58 Hz band's
//! envelope variance sits mostly at 3-13 Hz, about three quarters of it,
//! where a plain noise band of the same width has about half). The weather
//! driver's own gust (rare, from the behaviour) and eddies stay on top, as
//! before.
//!
//! Every control trajectory advances per audio sample. Graphics FPS and audio
//! callback size cannot affect the generated signal.

use atrium_core::commands::SynthParam;
use atrium_core::layers::{LayerMix, MOST_LAYERS};
use atrium_core::source::{EmitterKind, SoundSource};

use atrium_core::types::Vec3;

use super::field_wind::WindDriver;
use super::noise::{white_noise_density_scale, OnePoleHP, OnePoleLP, PinkNoiseFull, Rng};

mod gust;
mod rustle;

use gust::SharedGust;
use rustle::Rustle;

/// Its layers: low, body, mid, presence, air and rustle.
const LAYERS: usize = 6;

/// The low layer's band. The reference's third octaves from 40 to 125 Hz sit
/// within 2 dB of each other (about 35 dB under its overall level), so the
/// layer is a flat rumble over that range, not the 100-280 Hz band it began
/// as: a rumble below 100 Hz is what its low subbands (35-87 Hz) carry, and
/// the part of the gust they follow.
const LOW_HIGH_PASS_HZ: f32 = 35.0;
const LOW_LOW_PASS_HZ: f32 = 110.0;

/// How far the one shared gust moves each layer, in decibels between a lull
/// and the strongest gust (the gust's level runs 0 to 1; the layer sits at
/// its tuned gain at one half). The low bands move most: in the reference
/// the 63 Hz octave's one-second level has a standard deviation of 2.0 dB,
/// the 250 Hz-8 kHz octaves 0.8 to 1.3 dB.
const GUST_DEPTH_DB: [[f32; 3]; 5] = [
    [3.0, 3.0, 14.0],
    [1.5, 2.0, 5.0],
    [0.5, 1.6, 3.0],
    [0.5, 2.0, 2.0],
    [0.5, 2.0, 2.0],
];

/// Rustle grains per second in a lull and at the strongest gust, and the
/// steepness with which the rate rises between them (the gust level raised
/// to this power). Dense enough at the peak that the grains overlap and the
/// layer's kurtosis stays at the reference's 3.8 for its sparsest band
/// (9.4 kHz) instead of the 6 or more that a few strong grains give.
const RUSTLE_LULL_RATE: f32 = 4.0;
const RUSTLE_PEAK_RATE: f32 = 150.0;
const RUSTLE_STEEPNESS: i32 = 3;

/// The rate at which rustle grains arrive when the shared gust is at `gust`
/// (`0..1`), per second. Steep: the grains at the peak are 25 times as many
/// as in a lull (`0.1`: 4.1 a second, `0.9`: 110).
fn rustle_rate(gust: f32) -> f32 {
    RUSTLE_LULL_RATE + (RUSTLE_PEAK_RATE - RUSTLE_LULL_RATE) * gust.powi(RUSTLE_STEEPNESS)
}

/// How strong the average rustle grain is when the shared gust is at `gust`:
/// a stronger gust shakes the leaves harder, so grains are both more
/// frequent and louder at its peak.
fn rustle_strength(gust: f32) -> f32 {
    0.25 + 0.75 * gust * gust
}

/// A diffuse, bright soft-wind field with restrained level modulation.
///
/// A clone is its whole state at that moment: played on, it makes the same
/// samples the original would have. Cloning never allocates.
#[derive(Clone)]
pub struct SoftWindSource {
    driver: WindDriver,

    low_noise: PinkNoiseFull,
    low_hp: OnePoleHP,
    low_hp2: OnePoleHP,
    low_lp: OnePoleLP,

    body_noise: PinkNoiseFull,
    body_hp: OnePoleHP,
    body_hp2: OnePoleHP,
    body_lp: OnePoleLP,
    body_lp2: OnePoleLP,

    mid_noise: PinkNoiseFull,
    mid_hp: OnePoleHP,
    mid_hp2: OnePoleHP,
    mid_lp: OnePoleLP,

    presence_noise: PinkNoiseFull,
    presence_hp: OnePoleHP,
    presence_hp2: OnePoleHP,
    presence_lp: OnePoleLP,
    presence_lp2: OnePoleLP,

    air_rng: Rng,
    air_hp: OnePoleHP,
    air_lp: OnePoleLP,
    air_lp2: OnePoleLP,

    /// The one gust every layer follows, and the rustle it sets off.
    shared_gust: SharedGust,
    rustle: Rustle,

    /// Hard instantaneous airflow bounds in metres/second.
    pub min_speed: f32,
    pub max_speed: f32,
    pub gust_strength: f32,
    pub rise_bias: f32,
    pub turbulence_depth: f32,
    pub gust_brightness: f32,
    pub turbulence_brightness: f32,

    pub low_gain: f32,
    pub body_gain: f32,
    pub mid_gain: f32,
    pub presence_gain: f32,
    pub air_gain: f32,
    pub rustle_gain: f32,
    pub master_gain: f32,
    /// How far the shared gust moves the layers, as a share of the tuned
    /// depth in `GUST_DEPTH_DB`: 0 holds every layer steady, 1 is the tuned
    /// depth.
    pub shared_gust_depth: f32,

    /// Keeps the white air layer at its 48 kHz density per Hz.
    white_noise_scale: f32,
    position: Vec3,
    sample_rate_cached: f32,
}

impl SoftWindSource {
    pub fn new(position: Vec3, min_speed: f32, max_speed: f32, seed: u64) -> Self {
        let min_speed = min_speed.clamp(0.0, 25.0);
        let max_speed = max_speed.clamp(min_speed, 25.0);
        let mut driver = WindDriver::new(seed);
        driver.set_change_time_range(10.0, 24.0);
        driver.set_gust_duration_range(0.8, 4.0);
        driver.set_turbulence_time_range(0.05, 0.40);
        Self {
            driver,
            low_noise: PinkNoiseFull::new(seed.wrapping_add(1)),
            low_hp: OnePoleHP::new(LOW_HIGH_PASS_HZ, 48_000.0),
            low_hp2: OnePoleHP::new(LOW_HIGH_PASS_HZ, 48_000.0),
            low_lp: OnePoleLP::new(LOW_LOW_PASS_HZ, 48_000.0),
            body_noise: PinkNoiseFull::new(seed.wrapping_add(3)),
            body_hp: OnePoleHP::new(260.0, 48_000.0),
            body_hp2: OnePoleHP::new(260.0, 48_000.0),
            body_lp: OnePoleLP::new(1_350.0, 48_000.0),
            body_lp2: OnePoleLP::new(1_350.0, 48_000.0),
            mid_noise: PinkNoiseFull::new(seed.wrapping_add(5)),
            mid_hp: OnePoleHP::new(500.0, 48_000.0),
            mid_hp2: OnePoleHP::new(500.0, 48_000.0),
            mid_lp: OnePoleLP::new(2_800.0, 48_000.0),
            presence_noise: PinkNoiseFull::new(seed.wrapping_add(7)),
            presence_hp: OnePoleHP::new(4_000.0, 48_000.0),
            presence_hp2: OnePoleHP::new(4_000.0, 48_000.0),
            presence_lp: OnePoleLP::new(7_500.0, 48_000.0),
            presence_lp2: OnePoleLP::new(12_000.0, 48_000.0),
            air_rng: Rng::new(seed.wrapping_add(11)),
            air_hp: OnePoleHP::new(4_000.0, 48_000.0),
            air_lp: OnePoleLP::new(10_000.0, 48_000.0),
            air_lp2: OnePoleLP::new(10_000.0, 48_000.0),
            shared_gust: SharedGust::new(seed.wrapping_add(13)),
            rustle: Rustle::new(seed.wrapping_add(17)),
            min_speed,
            max_speed,
            gust_strength: 0.25,
            rise_bias: 0.10,
            turbulence_depth: 0.35,
            gust_brightness: 0.18,
            turbulence_brightness: 0.10,
            low_gain: 0.12,
            body_gain: 0.55,
            mid_gain: 1.05,
            presence_gain: 2.25,
            air_gain: 0.11,
            rustle_gain: 0.17,
            master_gain: 1.0,
            shared_gust_depth: 1.0,
            white_noise_scale: 1.0,
            position,
            sample_rate_cached: 0.0,
        }
    }

    pub fn set_speed_range(&mut self, min_speed: f32, max_speed: f32) {
        let min_speed = min_speed.clamp(0.0, 25.0);
        self.min_speed = min_speed.min(max_speed.clamp(0.0, 25.0));
        self.max_speed = min_speed.max(max_speed.clamp(0.0, 25.0));
    }

    /// Let the wind follow `behaviour`: steady, with a gust, swell or lull
    /// now and then, instead of gusting about half the time.
    pub fn set_behaviour(&mut self, behaviour: crate::synth::wind_behaviour::WindBehaviour) {
        self.driver.set_behaviour(behaviour);
    }

    /// The move of the wind's repertoire (a gust, swell or lull) that began
    /// with the sample just played, if one did. Without a repertoire there
    /// are no moves, only the gust trajectory.
    pub fn move_began(&self) -> Option<crate::synth::wind_behaviour::WindMove> {
        self.driver.move_began()
    }

    pub fn set_change_time_range(&mut self, min_seconds: f32, max_seconds: f32) {
        self.driver.set_change_time_range(min_seconds, max_seconds);
    }

    pub fn change_time_range(&self) -> (f32, f32) {
        self.driver.change_time_range()
    }

    pub fn set_gust_duration_range(&mut self, min_seconds: f32, max_seconds: f32) {
        self.driver
            .set_gust_duration_range(min_seconds, max_seconds);
    }

    pub fn gust_duration_range(&self) -> (f32, f32) {
        self.driver.gust_duration_range()
    }

    pub fn set_turbulence_time_range(&mut self, min_seconds: f32, max_seconds: f32) {
        self.driver
            .set_turbulence_time_range(min_seconds, max_seconds);
    }

    pub fn turbulence_time_range(&self) -> (f32, f32) {
        self.driver.turbulence_time_range()
    }

    fn retune(&mut self, sample_rate: f32) {
        self.low_hp.set_cutoff(LOW_HIGH_PASS_HZ, sample_rate);
        self.low_hp2.set_cutoff(LOW_HIGH_PASS_HZ, sample_rate);
        self.low_lp.set_cutoff(LOW_LOW_PASS_HZ, sample_rate);
        self.body_hp.set_cutoff(260.0, sample_rate);
        self.body_hp2.set_cutoff(260.0, sample_rate);
        self.body_lp.set_cutoff(1_350.0, sample_rate);
        self.body_lp2.set_cutoff(1_350.0, sample_rate);
        self.mid_hp.set_cutoff(500.0, sample_rate);
        self.mid_hp2.set_cutoff(500.0, sample_rate);
        self.mid_lp.set_cutoff(2_800.0, sample_rate);
        self.presence_hp.set_cutoff(4_000.0, sample_rate);
        self.presence_hp2.set_cutoff(4_000.0, sample_rate);
        self.presence_lp
            .set_cutoff(7_500.0_f32.min(sample_rate * 0.45), sample_rate);
        self.presence_lp2
            .set_cutoff(12_000.0_f32.min(sample_rate * 0.45), sample_rate);
        self.air_hp.set_cutoff(4_000.0, sample_rate);
        self.air_lp
            .set_cutoff(10_000.0_f32.min(sample_rate * 0.45), sample_rate);
        self.air_lp2
            .set_cutoff(10_000.0_f32.min(sample_rate * 0.45), sample_rate);
        self.white_noise_scale = white_noise_density_scale(sample_rate);
        self.shared_gust.retune(sample_rate);
        self.rustle.retune(sample_rate);
    }

    /// Advance one sample: its six layers before the mix, and the level
    /// gain their sum is multiplied by after it (then the master gain).
    /// `None` while the air is still: nothing sounds and nothing is mixed.
    /// Always inlined, so `next_mixed` compiles to the one function it was.
    #[inline(always)]
    fn next_layers(&mut self, sample_rate: f32) -> Option<([f32; LAYERS], f32)> {
        if self.sample_rate_cached != sample_rate {
            self.sample_rate_cached = sample_rate;
            self.retune(sample_rate);
        }

        let state = self.driver.next(
            sample_rate,
            self.min_speed,
            self.max_speed,
            self.gust_strength,
            self.rise_bias,
        );
        if state.speed <= 0.0 {
            return None;
        }

        let speed_norm = (state.speed / 5.0).clamp(0.0, 1.5);
        // Soft wind does not have one monolithic envelope. Mean airflow sets
        // the persistent bed, gust pressure creates frequent swells, and the
        // faster eddy trajectory opens/closes the bright foliage-like sheen.
        let brightness = (0.52
            + 0.18 * speed_norm
            + self.gust_brightness * state.gust
            + self.turbulence_brightness * state.eddy)
            .clamp(0.0, 1.0);

        let low = self.low_lp.process(
            self.low_hp2
                .process(self.low_hp.process(self.low_noise.next_sample())),
        );
        let body = self.body_lp2.process(
            self.body_lp.process(
                self.body_hp2
                    .process(self.body_hp.process(self.body_noise.next_sample())),
            ),
        );
        let mid = self.mid_lp.process(
            self.mid_hp2
                .process(self.mid_hp.process(self.mid_noise.next_sample())),
        );
        let presence = self.presence_lp2.process(
            self.presence_lp.process(
                self.presence_hp2
                    .process(self.presence_hp.process(self.presence_noise.next_sample())),
            ),
        );
        let air = self.air_lp2.process(
            self.air_lp.process(
                self.air_hp
                    .process(self.air_rng.next_bipolar() * self.white_noise_scale),
            ),
        );

        // The one gust: every layer rises and falls with it, the low ones
        // most, and it sets off the rustle.
        let level = self.shared_gust.next();
        let gust_gain = |layer: usize| {
            let [swell, ruffle, flutter] = GUST_DEPTH_DB[layer];
            let decibels = (swell * (level.swell - 0.5)
                + ruffle * (level.ruffle - 0.5)
                + flutter * (level.flutter - 0.5))
                * self.shared_gust_depth;
            10.0_f32.powf(decibels / 20.0)
        };
        let gust = 0.7 * level.swell + 0.3 * level.ruffle;
        let rustle = self.rustle.next(rustle_rate(gust), rustle_strength(gust));

        let layers = [
            self.low_gain * low * gust_gain(0),
            self.body_gain * body * (0.94 + 0.06 * state.weather) * gust_gain(1),
            self.mid_gain * mid * (0.62 + 0.42 * brightness) * gust_gain(2),
            self.presence_gain * presence * (0.24 + 1.00 * brightness.powf(1.20)) * gust_gain(3),
            self.air_gain * air * (0.16 + 0.90 * brightness.powf(1.45)) * gust_gain(4),
            self.rustle_gain * rustle,
        ];

        // The level floor stays high. These independent contributions are in
        // decibels so their depths remain perceptually meaningful.
        let level_db = (state.weather - 0.5) * 1.8
            + state.gust * 3.4
            + state.eddy * self.turbulence_depth * 1.65;
        let level_gain = 10.0_f32.powf(level_db / 20.0);
        Some((layers, level_gain))
    }
}

impl SoundSource for SoftWindSource {
    fn next_sample(&mut self, sample_rate: f32) -> f32 {
        self.next_mixed(sample_rate, &mut LayerMix::untouched())
    }

    /// Six layers, in this order: low, body, mid, presence, air and rustle.
    fn layer_count(&self) -> usize {
        LAYERS
    }

    #[inline]
    fn next_mixed(&mut self, sample_rate: f32, mix: &mut LayerMix) -> f32 {
        let Some((layers, level_gain)) = self.next_layers(sample_rate) else {
            return 0.0;
        };
        mix.sum(0, &layers) * level_gain * self.master_gain
    }

    /// Its layers meet in gains only (the level gain and the master gain).
    fn layers_separable(&self) -> bool {
        true
    }

    /// Each layer weighed, then times the level gain and the master gain in
    /// that order, as `next_mixed` multiplies their sum.
    fn next_stems(
        &mut self,
        sample_rate: f32,
        mix: &mut LayerMix,
        stems: &mut [f32; MOST_LAYERS],
    ) -> bool {
        let Some((layers, level_gain)) = self.next_layers(sample_rate) else {
            stems[..LAYERS].fill(0.0);
            return true;
        };
        mix.weigh(0, &layers, stems);
        for stem in &mut stems[..LAYERS] {
            *stem = *stem * level_gain * self.master_gain;
        }
        true
    }

    fn position(&self) -> Vec3 {
        self.position
    }

    fn emitter_kind(&self) -> EmitterKind {
        EmitterKind::Field
    }

    // All time-varying state advances on the audio sample clock above.
    fn tick(&mut self, _dt: f32) {}

    fn set_synth_param(&mut self, param: SynthParam, value: f32) {
        // `f32::clamp` passes NaN through, and one NaN gain or speed would
        // turn every later sample into NaN: keep the previous value instead.
        if !value.is_finite() {
            return;
        }
        match param {
            // Settings of rain, waves, flying sources and tones and binaural beats; not this one's.
            SynthParam::Intensity
            | SynthParam::DropRate
            | SynthParam::DripRate
            | SynthParam::WavePeriod
            | SynthParam::CrashChance
            | SynthParam::HoverTimeMin
            | SynthParam::HoverTimeMax
            | SynthParam::Pitch
            | SynthParam::Floor
            | SynthParam::RotationPeriod
            | SynthParam::RotationDepth
            | SynthParam::Beat
            | SynthParam::EndBeat
            | SynthParam::Duration => {}
            SynthParam::FlowSpeedMin | SynthParam::FlowSpeedMax | SynthParam::RiverSplashRate => {}
            SynthParam::MinSpeed => self.min_speed = value.clamp(0.0, self.max_speed),
            SynthParam::MaxSpeed => self.max_speed = value.clamp(self.min_speed, 25.0),
            SynthParam::ChangeTimeMin => {
                let (_, max) = self.change_time_range();
                self.set_change_time_range(value.clamp(0.05, max), max);
            }
            SynthParam::ChangeTimeMax => {
                let (min, _) = self.change_time_range();
                self.set_change_time_range(min, value.max(min));
            }
            SynthParam::GustDurationMin => {
                let (_, max) = self.gust_duration_range();
                self.set_gust_duration_range(value.clamp(0.05, max), max);
            }
            SynthParam::GustDurationMax => {
                let (min, _) = self.gust_duration_range();
                self.set_gust_duration_range(min, value.max(min));
            }
            SynthParam::TurbulenceTimeMin => {
                let (_, max) = self.turbulence_time_range();
                self.set_turbulence_time_range(value.clamp(0.02, max), max);
            }
            SynthParam::TurbulenceTimeMax => {
                let (min, _) = self.turbulence_time_range();
                self.set_turbulence_time_range(min, value.max(min));
            }
            SynthParam::GustStrength => self.gust_strength = value.clamp(0.0, 1.0),
            SynthParam::MoveRest => self.driver.set_move_rest(value),
            SynthParam::MoveStrength => self.driver.set_move_strength(value),
            SynthParam::RiseBias => self.rise_bias = value.clamp(-1.0, 1.0),
            SynthParam::GustBrightness => self.gust_brightness = value.clamp(0.0, 1.0),
            SynthParam::TurbulenceBrightness => self.turbulence_brightness = value.clamp(0.0, 1.0),
            SynthParam::LowGain => self.low_gain = value.max(0.0),
            SynthParam::BodyGain => self.body_gain = value.max(0.0),
            SynthParam::MidGain => self.mid_gain = value.max(0.0),
            SynthParam::PresenceGain => self.presence_gain = value.max(0.0),
            SynthParam::AirGain => self.air_gain = value.max(0.0),
            SynthParam::TurbulenceDepth => self.turbulence_depth = value.clamp(0.0, 1.0),
            SynthParam::MasterGain => self.master_gain = value.clamp(0.0, 2.0),
            SynthParam::FoliageDensity
            | SynthParam::LeafDryness
            | SynthParam::BranchLevel
            | SynthParam::DebrisLevel
            | SynthParam::StructureLevel => {}
        }
    }
}

#[cfg(test)]
mod tests;
