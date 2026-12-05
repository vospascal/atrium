//! A crackle layer: the ticks `atrium_recipe::CracklePlanner` plans, each an
//! impulse through a filter that makes it a dull click. Like a record
//! player's crackle (docs/living-recipes-plan.md, "everything you know will
//! fade"): many faint ticks, a few loud ones, none sharp.
//!
//! **A tick's level is its peak.** A tick at `level_db` has, on its own, a
//! largest sample of `VOICE_AMPLITUDE · 10^(level_db / 20)`: the peak of one
//! chord note at full times the level, as a ping's `level` is. The impulse is
//! scaled for that: the filter is run once on a unit impulse when it is tuned
//! for a sample rate, and every impulse is divided by the largest sample that
//! gave ([`click_peak`]). So a scene sets a crackle against the whole by what
//! it hears, whatever the `peak` frequency and the sample rate. (A tick's RMS
//! is far lower than its peak: a click is a few milliseconds long.)
//!
//! **A tick's colour.** The impulse's spectrum is flat; the click's is the
//! filter's: a second-order band-pass at the `peak` frequency (quality 2.5,
//! rising 6 dB an octave under it and falling 6 above) and a one-pole
//! low-pass at 4/3 of it (6 dB more an octave above), so above the peak the
//! click falls 12 dB an octave, which is **about 9 dB an octave in octave
//! bands' energy** (a density falling as f⁻⁴ puts f⁻³ in an octave). For a
//! peak of 1500 Hz the octave 2-4 kHz holds −7.4 dB of the energy of 1-2 kHz,
//! 4-8 kHz −18.2 dB, 8-16 kHz −29.6 dB at 48 kHz (−27.4 at 96 kHz, −30.2 at
//! 44.1: the bilinear map bends the response down towards the Nyquist
//! frequency); the measured crackle has −9, −18, −27. The shape was chosen
//! by a grid over the two numbers against those three, scaled to the peak.
//!
//! Its random stream is the planner's, from the recipe's seed mixed with
//! constants of the crackle's own and its place (`CracklePlanner::new`); no
//! other layer draws from it, so adding a crackle changes no other layer.

use atrium_recipe::{Crackle, CracklePlanner, CrackleTick};

use super::{Biquad, VOICE_AMPLITUDE};

/// The band-pass's quality: how narrow the click's peak is.
const QUALITY: f64 = 2.5;
/// The low-pass's corner over the peak frequency.
const LOW_PASS_OVER_PEAK: f64 = 4.0 / 3.0;
/// How long a click's peak is looked for, in cycles of its peak frequency:
/// it comes within the first, the band-pass's envelope only falls after it.
const PEAK_SEARCH_CYCLES: f64 = 10.0;

/// A one-pole low-pass (bilinear, corner prewarped): 3 dB down at the corner
/// and 6 dB an octave beyond it. In f64, as the [`Biquad`]s are.
#[derive(Clone, Copy, Debug, Default)]
struct OnePole {
    gain: f64,
    pole: f64,
    previous_input: f64,
    previous_output: f64,
}

impl OnePole {
    fn tune(&mut self, corner_hertz: f64, sample_rate: f32) {
        let k = (std::f64::consts::PI * corner_hertz.min(0.45 * sample_rate as f64)
            / sample_rate as f64)
            .tan();
        self.gain = k / (1.0 + k);
        self.pole = (1.0 - k) / (1.0 + k);
    }

    fn process(&mut self, input: f32) -> f32 {
        let input = input as f64;
        let output = self.gain * (input + self.previous_input) + self.pole * self.previous_output;
        self.previous_input = input;
        self.previous_output = output;
        output as f32
    }
}

/// The click: an impulse through the band-pass and then the low-pass.
#[derive(Clone, Copy, Debug, Default)]
struct Click {
    band_pass: Biquad,
    low_pass: OnePole,
}

impl Click {
    /// The click for a peak at `peak_hertz` at `sample_rate`, at rest.
    fn tuned(peak_hertz: f64, sample_rate: f32) -> Self {
        let mut click = Self::default();
        click
            .band_pass
            .tune_band_pass(peak_hertz, sample_rate, QUALITY);
        click
            .low_pass
            .tune(LOW_PASS_OVER_PEAK * peak_hertz, sample_rate);
        click
    }

    fn process(&mut self, input: f32) -> f32 {
        self.low_pass.process(self.band_pass.process(input))
    }
}

/// The largest sample of the click a unit impulse makes (always above 0).
fn click_peak(peak_hertz: f64, sample_rate: f32) -> f32 {
    let mut click = Click::tuned(peak_hertz, sample_rate);
    let length = (PEAK_SEARCH_CYCLES * sample_rate as f64 / peak_hertz).ceil() as usize;
    let mut largest = click.process(1.0).abs();
    for _ in 1..length {
        largest = largest.max(click.process(0.0).abs());
    }
    largest
}

/// One crackle layer. Made in `RecipeSource::new`, never grown; its filters
/// are tuned when the first sample is asked for, and again if the sample
/// rate ever changes.
pub(super) struct CrackleLayer {
    peak_hertz: f64,
    planner: CracklePlanner,
    upcoming: CrackleTick,
    click: Click,
    /// The impulse of a tick at 0 dB: `VOICE_AMPLITUDE` over the click's
    /// peak for a unit impulse ([`click_peak`]).
    unit_impulse: f32,
    rate: f32,
}

impl CrackleLayer {
    pub(super) fn new(crackle: &Crackle, seed: u64) -> Self {
        let mut planner = CracklePlanner::new(crackle, seed);
        let upcoming = planner.next().expect("a planner never ends");
        Self {
            peak_hertz: crackle.peak_hertz(),
            planner,
            upcoming,
            click: Click::default(),
            unit_impulse: 0.0,
            rate: 0.0,
        }
    }

    /// The layer's sample at `time` (s from the start): the ticks now due,
    /// each its impulse at its level and its sign, through the click's
    /// filters. Ticks are placed on the sample, at most half a sample from
    /// their time.
    pub(super) fn sample(&mut self, time: f64, sample_rate: f32) -> f32 {
        if self.rate != sample_rate {
            self.rate = sample_rate;
            self.click = Click::tuned(self.peak_hertz, sample_rate);
            self.unit_impulse = VOICE_AMPLITUDE / click_peak(self.peak_hertz, sample_rate);
        }
        let half_sample = 0.5 / sample_rate as f64;
        let mut impulse = 0.0f32;
        while self.upcoming.at <= time + half_sample {
            let tick = self.upcoming;
            let amplitude = self.unit_impulse * 10f32.powf(tick.level_db as f32 / 20.0);
            impulse += if tick.positive { amplitude } else { -amplitude };
            self.upcoming = self.planner.next().expect("a planner never ends");
        }
        self.click.process(impulse)
    }
}
