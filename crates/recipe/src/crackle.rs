//! A crackle under the piece, like a record player's: many tiny ticks at
//! random times, most of them faint and few of them loud, each a short dull
//! click. After spiritual brother's "everything you know will fade" (its
//! crackle measured in docs/living-recipes-plan.md): Poisson ticks at a
//! steady rate, every 5 dB louder about four times rarer, a click's colour
//! highest at 1-2 kHz and falling away above it.
//!
//! ```yaml
//! crackle:
//!   - name: crackle-left
//!     rate: 18          # ticks a second, all of them at or above `level`
//!     level: -40        # the faintest tick's peak, dB against one chord note at full
//!     rarer: 5 dB       # every this much louder, four times rarer
//!     loudest: 25 dB    # no tick more than this over `level`
//!     peak: 1500 Hz     # where a click's spectrum peaks
//! ```
//!
//! Each entry is a layer of its own with a random stream of its own, so a
//! scene that places two (`crackle-left`, `crackle-right`) puts a different
//! set of ticks in each ear. There is no hiss in it: a hiss is a `noise:`
//! layer. This file decides when the ticks come and how loud; what a tick
//! sounds like is the engine voice's (`src/synth/recipe/crackle.rs`).

use serde::Deserialize;

use crate::api::{refuse_unknown, Unknown};
use crate::events::{level, one_value};
use crate::noise::{is_plain_key, Noise, BUILT_IN_LAYERS};
use crate::random::Random;
use crate::span::SpanDef;
use crate::RecipeError;

/// The most ticks a second an entry may have. The record being copied has
/// about 18; at 200 a tick is 220 samples apart on average at 44.1 kHz, still
/// separate clicks.
const MOST_TICKS_PER_SECOND: f64 = 200.0;

/// The measured crackle's steps: every 5 dB louder, four times rarer.
const DEFAULT_RARER_DB: f64 = 5.0;
/// Four times rarer in five steps of that: one tick in 1024 is a step of
/// 25 dB above the faintest, and none above it.
const DEFAULT_LOUDEST_DB: f64 = 25.0;
/// Where the measured click is highest: its octave 1-2 kHz.
const DEFAULT_PEAK_HERTZ: f64 = 1500.0;

/// The most that `rarer` and `loudest` may be (dB): a tick 60 dB over the
/// faintest is a different layer, not a rarer tick.
const MOST_SPREAD_DB: f64 = 60.0;
/// The click's peak may lie in these (Hz): above 100 Hz so that it is a click
/// and not a thump, below 8 kHz so that its octave above fits under every
/// sample rate's Nyquist frequency.
const LOWEST_PEAK_HERTZ: f64 = 100.0;
const HIGHEST_PEAK_HERTZ: f64 = 8000.0;

/// `{ name: crackle-left, rate: 18, level: -40, rarer: 5 dB, loudest: 25 dB,
/// peak: 1500 Hz }`.
#[derive(Deserialize, Clone, Debug, PartialEq)]
pub(crate) struct CrackleDef {
    /// Its layer's key, as a scene names it (`sound.layers.crackle-left`).
    #[serde(default)]
    name: Option<String>,
    /// Ticks a second, every one of them at or above `level` (`18` or
    /// `18 per s`); on average, as a Poisson process's.
    #[serde(default)]
    rate: Option<SpanDef>,
    /// The faintest tick's peak against one chord note at full (dB); see
    /// [`Crackle::peak`]. Needed: there is no sensible default for how loud
    /// a crackle is.
    #[serde(default)]
    level: Option<f64>,
    /// Every this much louder (dB, `5 dB`), four times rarer; 5 dB when left
    /// out. The levels over `level` are exponentially distributed with mean
    /// `rarer` / ln 4.
    #[serde(default)]
    rarer: Option<SpanDef>,
    /// No tick is more than this over `level` (dB, `25 dB`); 25 dB when left
    /// out.
    #[serde(default)]
    loudest: Option<SpanDef>,
    /// Where a click's spectrum peaks (`1500 Hz`, 100 to 8000); 1500 Hz when
    /// left out. Above it a click's octave bands fall about 9 dB an octave.
    #[serde(default)]
    peak: Option<SpanDef>,
    #[serde(flatten)]
    unknown: Unknown,
}

/// A crackle, ready to play: one layer of ticks.
#[derive(Clone, Debug, PartialEq)]
pub struct Crackle {
    name: String,
    /// Its place among the recipe's crackles: its stream's.
    index: usize,
    rate: f64,
    level_db: f64,
    rarer_db: f64,
    loudest_db: f64,
    peak_hertz: f64,
}

impl Crackle {
    /// Its layer's key: lowercase letters, digits and hyphens, unique among
    /// all the recipe's layers.
    pub(crate) fn name(&self) -> &str {
        &self.name
    }

    /// Where a click's spectrum peaks (Hz). The engine's voice tunes its click
    /// to it.
    pub fn peak_hertz(&self) -> f64 {
        self.peak_hertz
    }
}

impl CrackleDef {
    /// The `index`th of the recipe's crackles; `noises` and `earlier` the
    /// layers before it, whose names it may not take.
    pub(crate) fn resolve(
        &self,
        index: usize,
        noises: &[Noise],
        earlier: &[Crackle],
    ) -> Result<Crackle, RecipeError> {
        let place = format!("crackle[{index}]");
        let field = |name: &str| format!("{place}.{name}");
        refuse_unknown(&self.unknown, &place)?;
        let name = self
            .name
            .as_deref()
            .ok_or_else(|| RecipeError::new(field("name"), "is needed: the layer's key"))?;
        if !is_plain_key(name) {
            return Err(RecipeError::new(
                field("name"),
                format!("`{name}` is not a plain key: lowercase letters, digits and hyphens"),
            ));
        }
        if BUILT_IN_LAYERS.contains(&name) {
            return Err(RecipeError::new(
                field("name"),
                format!("`{name}` is a built-in layer's key"),
            ));
        }
        if noises.iter().any(|noise| noise.name() == name)
            || earlier.iter().any(|crackle| crackle.name == name)
        {
            return Err(RecipeError::new(
                field("name"),
                format!("`{name}` is named twice"),
            ));
        }
        let rate = self
            .rate
            .as_ref()
            .ok_or_else(|| RecipeError::new(field("rate"), "is needed: ticks a second"))
            .and_then(|written| one_value(written, &field("rate"), "per s"))?;
        if !(rate > 0.0 && rate <= MOST_TICKS_PER_SECOND) {
            return Err(RecipeError::new(
                field("rate"),
                format!("is ticks a second, more than 0 and at most {MOST_TICKS_PER_SECOND}"),
            ));
        }
        let level_db = level(
            Some(self.level.ok_or_else(|| {
                RecipeError::new(field("level"), "is needed: the faintest tick's peak in dB")
            })?),
            &field("level"),
            0.0,
        )?;
        let spread = |written: &Option<SpanDef>, name: &str, default: f64| {
            let value = match written {
                Some(written) => one_value(written, &field(name), "dB")?,
                None => default,
            };
            if !(value > 0.0 && value <= MOST_SPREAD_DB) {
                return Err(RecipeError::new(
                    field(name),
                    format!("is a step in dB, more than 0 and at most {MOST_SPREAD_DB}"),
                ));
            }
            Ok(value)
        };
        let rarer_db = spread(&self.rarer, "rarer", DEFAULT_RARER_DB)?;
        let loudest_db = spread(&self.loudest, "loudest", DEFAULT_LOUDEST_DB)?;
        if level_db + loudest_db > 12.0 {
            return Err(RecipeError::new(
                field("loudest"),
                "puts the loudest tick (`level` plus `loudest`) over +12 dB",
            ));
        }
        let peak_hertz = match &self.peak {
            Some(written) => one_value(written, &field("peak"), "Hz")?,
            None => DEFAULT_PEAK_HERTZ,
        };
        if !(LOWEST_PEAK_HERTZ..=HIGHEST_PEAK_HERTZ).contains(&peak_hertz) {
            return Err(RecipeError::new(
                field("peak"),
                format!("is a frequency from {LOWEST_PEAK_HERTZ} to {HIGHEST_PEAK_HERTZ} Hz"),
            ));
        }
        Ok(Crackle {
            name: name.to_owned(),
            index,
            rate,
            level_db,
            rarer_db,
            loudest_db,
            peak_hertz,
        })
    }
}

/// One tick.
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub struct CrackleTick {
    /// When it sounds (s from the start).
    pub at: f64,
    /// Its peak against one chord note at full (dB): the crackle's `level`
    /// plus a draw from the levels' distribution, at most `loudest` over it.
    pub level_db: f64,
    /// Which way its click first swings. Each tick's sign is a coin toss, so
    /// a crackle has no direction to it.
    pub positive: bool,
}

/// One crackle's ticks, in time order. Allocation-free.
#[derive(Clone, Debug)]
pub struct CracklePlanner {
    rate: f64,
    level_db: f64,
    /// The levels' scale, dB: `rarer` / ln 4.
    scale_db: f64,
    /// The share of the exponential's mass at most `loudest` over the
    /// faintest: 1 − 4^(−loudest / rarer).
    mass_below_loudest: f64,
    seed: u64,
    random: Random,
    at: f64,
}

impl CracklePlanner {
    pub fn new(crackle: &Crackle, seed: u64) -> Self {
        // Each crackle its own stream, so adding one leaves the others (and
        // everything else in the recipe) as they were.
        let seed = seed
            ^ 0x0043_5241_434B_4C45
            ^ (crackle.index as u64 + 1).wrapping_mul(0x9E37_79B9_7F4A_7C15);
        let scale_db = crackle.rarer_db / 4f64.ln();
        let mut planner = Self {
            rate: crackle.rate,
            level_db: crackle.level_db,
            scale_db,
            mass_below_loudest: 1.0 - (-crackle.loudest_db / scale_db).exp(),
            seed,
            random: Random::new(seed),
            at: 0.0,
        };
        planner.restart();
        planner
    }

    pub fn restart(&mut self) {
        self.random = Random::new(self.seed);
        // The first tick comes after one gap, as every other does.
        self.at = self.gap();
    }

    /// An exponential gap with mean 1 / rate: the inverse of its distribution
    /// at a draw in [0, 1), so 1 − draw is above 0 and the gap is finite.
    fn gap(&mut self) -> f64 {
        -(1.0 - self.random.unit()).ln() / self.rate
    }
}

impl Iterator for CracklePlanner {
    type Item = CrackleTick;

    fn next(&mut self) -> Option<CrackleTick> {
        // The excess over `level`: the exponential cut off at `loudest` by
        // inverting its distribution on the part of it below the cut, so a
        // tick is one draw and every tick is kept (the rate is exactly the
        // entry's), where redrawing would loop and dropping would thin it.
        let excess_db = -self.scale_db * (1.0 - self.random.unit() * self.mass_below_loudest).ln();
        let tick = CrackleTick {
            at: self.at,
            level_db: self.level_db + excess_db,
            positive: self.random.unit() < 0.5,
        };
        self.at += self.gap();
        Some(tick)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn crackle(yaml: &str) -> Result<Crackle, RecipeError> {
        serde_yaml::from_str::<CrackleDef>(yaml)
            .expect("parses")
            .resolve(0, &[], &[])
    }

    const MEASURED: &str =
        "{ name: crackle-left, rate: 18, level: -40, rarer: 5 dB, loudest: 25 dB, peak: 1500 Hz }";

    fn ticks(yaml: &str, seed: u64, count: usize) -> Vec<CrackleTick> {
        CracklePlanner::new(&crackle(yaml).unwrap(), seed)
            .take(count)
            .collect()
    }

    /// Every field as written; the steps and the peak take the measured
    /// crackle's when left out.
    #[test]
    fn a_crackle_is_read_as_written_and_defaults_fill_the_rest() {
        let written = crackle(MEASURED).unwrap();
        assert_eq!(written.name(), "crackle-left");
        assert_eq!(written.peak_hertz(), 1500.0);
        assert_eq!(
            (
                written.rate,
                written.level_db,
                written.rarer_db,
                written.loudest_db
            ),
            (18.0, -40.0, 5.0, 25.0)
        );
        let plain = crackle("{ name: dust, rate: 2 per s, level: -30 }").unwrap();
        assert_eq!(plain, {
            let mut expected = written.clone();
            expected.name = "dust".to_owned();
            expected.rate = 2.0;
            expected.level_db = -30.0;
            expected
        });
        let other =
            crackle("{ name: dust, rate: 4, level: -30, rarer: 3, loudest: 12, peak: 900 }")
                .unwrap();
        assert_eq!(
            (other.rarer_db, other.loudest_db, other.peak_hertz()),
            (3.0, 12.0, 900.0)
        );
    }

    /// Over 1000 s at 18 a second: 18 000 ticks, and a Poisson count's
    /// standard deviation is its square root (134, 0.75 %); within 2 %.
    #[test]
    fn the_rate_is_ticks_a_second_on_average() {
        let planned = ticks(MEASURED, 1, 18_000);
        let seconds = planned.last().unwrap().at;
        assert!((seconds - 1000.0).abs() < 20.0, "{seconds} s for 18000");
        let slow = ticks("{ name: x, rate: 0.5, level: -40 }", 2, 5000);
        let rate = slow.len() as f64 / slow.last().unwrap().at;
        assert!((rate - 0.5).abs() < 0.01, "{rate}");
    }

    /// A Poisson process's gaps are exponential: coefficient of variation 1,
    /// as the measured crackle's 1.02-1.04 (100 000 gaps: 0.3 % either way).
    #[test]
    fn the_gaps_vary_as_a_poisson_process_does() {
        let planned = ticks(MEASURED, 3, 100_000);
        let gaps: Vec<f64> = planned
            .windows(2)
            .map(|pair| pair[1].at - pair[0].at)
            .collect();
        let mean = gaps.iter().sum::<f64>() / gaps.len() as f64;
        let variance = gaps.iter().map(|gap| (gap - mean).powi(2)).sum::<f64>() / gaps.len() as f64;
        let variation = variance.sqrt() / mean;
        assert!((variation - 1.0).abs() < 0.03, "{variation}");
        assert!((mean * 18.0 - 1.0).abs() < 0.02, "{mean}");
        assert!(gaps.iter().all(|gap| *gap > 0.0));
    }

    /// Every 5 dB louder, four times rarer: the share of ticks at least
    /// 5 dB over `level` is 1/4 and at least 10 dB 1/16, each corrected for
    /// the cut at 25 dB (4^-5 = 1/1024 of the mass): (1/4 - 4^-5) / (1 - 4^-5)
    /// = 0.2493 and (1/16 - 4^-5) / (1 - 4^-5) = 0.0615. 100 000 ticks: a
    /// standard error of 0.14 % and 0.08 %, within 1 % and 0.5 %.
    #[test]
    fn every_five_decibels_louder_is_four_times_rarer() {
        let planned = ticks(MEASURED, 4, 100_000);
        let share = |over: f64| {
            planned
                .iter()
                .filter(|tick| tick.level_db >= -40.0 + over)
                .count() as f64
                / planned.len() as f64
        };
        let cut = 4f64.powi(-5);
        assert!((share(0.0) - 1.0).abs() < 1e-12);
        assert!(
            (share(5.0) - (0.25 - cut) / (1.0 - cut)).abs() < 0.01,
            "{}",
            share(5.0)
        );
        assert!(
            (share(10.0) - (1.0 / 16.0 - cut) / (1.0 - cut)).abs() < 0.005,
            "{}",
            share(10.0)
        );
        // 20 dB over: (4^-4 - 4^-5) / (1 - 4^-5) = 0.00293, 293 of 100 000
        // (a standard error of 17: within 0.001); 25 dB over: none beyond it.
        assert!((share(20.0) - (4f64.powi(-4) - cut) / (1.0 - cut)).abs() < 0.001);
    }

    /// Nothing is louder than `loudest` over `level`, nor fainter than
    /// `level`, however many are drawn; and a small `loudest` is reached, not
    /// dropped: with `loudest: 2 dB` against `rarer: 5 dB` the levels are
    /// nearly uniform over 2 dB, and the rate is still the entry's.
    #[test]
    fn no_tick_is_outside_level_and_loudest() {
        for tick in ticks(MEASURED, 5, 100_000) {
            assert!(
                (-40.0..=-15.0).contains(&tick.level_db),
                "{}",
                tick.level_db
            );
        }
        let tight = ticks(
            "{ name: x, rate: 10, level: -40, loudest: 2 dB }",
            6,
            20_000,
        );
        assert!(tight
            .iter()
            .all(|tick| (-40.0..=-38.0).contains(&tick.level_db)));
        let mean = tight.iter().map(|tick| tick.level_db + 40.0).sum::<f64>() / 20_000.0;
        // The mean of an exponential of scale 5/ln 4 = 3.607 dB cut at 2 dB:
        // s - 2 e^(-2/s) / (1 - e^(-2/s)) = 3.607 - 2 · 0.5744 / 0.4256 = 0.908.
        assert!((mean - 0.908).abs() < 0.02, "{mean}");
        let rate = tight.len() as f64 / tight.last().unwrap().at;
        assert!((rate - 10.0).abs() < 0.3, "{rate}");
    }

    /// Both signs, as a coin toss.
    #[test]
    fn each_tick_swings_either_way() {
        let planned = ticks(MEASURED, 7, 10_000);
        let positive = planned.iter().filter(|tick| tick.positive).count() as f64 / 10_000.0;
        assert!((positive - 0.5).abs() < 0.03, "{positive}");
    }

    #[test]
    fn the_same_seed_gives_the_same_ticks_and_restart_goes_back() {
        let first = ticks(MEASURED, 9, 500);
        assert_eq!(first, ticks(MEASURED, 9, 500));
        assert_ne!(first, ticks(MEASURED, 10, 500));
        let mut planner = CracklePlanner::new(&crackle(MEASURED).unwrap(), 9);
        let beginning: Vec<_> = planner.by_ref().take(100).collect();
        planner.restart();
        assert_eq!(planner.take(100).collect::<Vec<_>>(), beginning);
    }

    /// Two crackles of the same seed draw different ticks: each its own
    /// stream by its place, which is how two ears get different ticks.
    #[test]
    fn two_crackles_have_streams_of_their_own() {
        let def = serde_yaml::from_str::<CrackleDef>(MEASURED).unwrap();
        let left = def.resolve(0, &[], &[]).unwrap();
        let right = def.resolve(1, &[], &[]).unwrap();
        let a: Vec<_> = CracklePlanner::new(&left, 3).take(50).collect();
        let b: Vec<_> = CracklePlanner::new(&right, 3).take(50).collect();
        assert!(a.iter().zip(&b).all(|(x, y)| x.at != y.at));
    }

    #[test]
    fn a_malformed_crackle_is_refused_by_field() {
        let field = |yaml: &str| crackle(yaml).unwrap_err().field;
        assert_eq!(field("{ rate: 18, level: -40 }"), "crackle[0].name");
        assert_eq!(
            field("{ name: Left, rate: 18, level: -40 }"),
            "crackle[0].name"
        );
        assert_eq!(
            field("{ name: swoosh, rate: 18, level: -40 }"),
            "crackle[0].name"
        );
        assert_eq!(field("{ name: x, level: -40 }"), "crackle[0].rate");
        assert_eq!(field("{ name: x, rate: 0, level: -40 }"), "crackle[0].rate");
        assert_eq!(
            field("{ name: x, rate: -3, level: -40 }"),
            "crackle[0].rate"
        );
        assert_eq!(
            field("{ name: x, rate: 500, level: -40 }"),
            "crackle[0].rate"
        );
        assert_eq!(
            field("{ name: x, rate: 2..4, level: -40 }"),
            "crackle[0].rate"
        );
        assert_eq!(field("{ name: x, rate: 18 }"), "crackle[0].level");
        assert_eq!(
            field("{ name: x, rate: 18, level: 13 }"),
            "crackle[0].level"
        );
        assert_eq!(
            field("{ name: x, rate: 18, level: -40, rarer: 0 dB }"),
            "crackle[0].rarer"
        );
        assert_eq!(
            field("{ name: x, rate: 18, level: -40, rarer: 5 Hz }"),
            "crackle[0].rarer"
        );
        assert_eq!(
            field("{ name: x, rate: 18, level: -40, loudest: 90 dB }"),
            "crackle[0].loudest"
        );
        // -40 + 55 dB is +15, over the +12 any level may reach.
        assert_eq!(
            field("{ name: x, rate: 18, level: -40, loudest: 55 dB }"),
            "crackle[0].loudest"
        );
        assert_eq!(
            field("{ name: x, rate: 18, level: -40, peak: 50 Hz }"),
            "crackle[0].peak"
        );
        assert_eq!(
            field("{ name: x, rate: 18, level: -40, peak: 12000 Hz }"),
            "crackle[0].peak"
        );
        assert_eq!(
            field("{ name: x, rate: 18, level: -40, hiss: 3 }"),
            "crackle[0].hiss"
        );
    }

    /// A name already taken by a noise or by an earlier crackle is refused,
    /// naming the later one.
    #[test]
    fn a_name_may_not_be_taken_by_another_layer() {
        let def = serde_yaml::from_str::<CrackleDef>(MEASURED).unwrap();
        let first = def.resolve(0, &[], &[]).unwrap();
        let error = def.resolve(1, &[], &[first]).unwrap_err();
        assert_eq!(error.field, "crackle[1].name");
        let noise = serde_yaml::from_str::<crate::noise::NoiseDef>(
            "{ name: crackle-left, band: 150..260 Hz }",
        )
        .unwrap()
        .resolve(0, &[])
        .unwrap();
        assert_eq!(
            def.resolve(0, &[noise], &[]).unwrap_err().field,
            "crackle[0].name"
        );
    }
}
