//! Events on top of the chords: pings (struck notes, each on a note of the
//! chord playing, ringing out) and swooshes (a soft swell of noise in a
//! band, now and then). After Astral Ambience "Calm" (docs/ambient-recipes.md):
//! pings of more than one kind, lower and higher, each ringing out for
//! seconds, one now and then and maybe another some seconds later; a swoosh
//! every 15–40 s, rising over 1.5–5.5 s and fading over 1.5–5 s, in about
//! 1.5–4 kHz.
//!
//! Measured properly after that (`crates/recipe/README.md`, after round 6),
//! the clip's tings keep a beat (0.857 s, in phrases of four), carry their
//! octave and linger in a wavering tail, and its swooshes fall 6 dB an
//! octave up to 17.8 kHz: a kind of ping may say so (`beat`, `partials`,
//! `tail`) and a swoosh its `colour`. The bells of "it wasn't always empty"
//! are notes of the scale whatever the pad holds, each carrying a struck
//! bar's 5.40 mode: a kind of ping may give its `notes` in place of a range.
//! Each is optional; left out, a ping is as it was.
//!
//! Decided here from a seed, like the chords; the engine's voice picks the
//! note (from the chord sounding at the ping's time, or from the kind's
//! notes) and makes the sound.

use serde::Deserialize;

use crate::api::{refuse_unknown, Unknown};
use crate::noise::NoiseColour;
use crate::note;
use crate::random::Random;
use crate::span::{Span, SpanDef};
use crate::RecipeError;

/// The most notes a kind of ping's `notes` may list, a note written twice
/// counted twice: what [`Pings`] holds room for, inline, so the engine's
/// voice copies a kind without allocating. The bells of "it wasn't always
/// empty" need eleven (B4 twice); sixteen leave room for two octaves of a
/// scale with a few doubled.
pub const MOST_PING_NOTES: usize = 16;

/// The most partials a kind of ping may carry. A struck bar's audible modes
/// above its note are three (2.756, 5.404 and 8.933 times; the fourth, at
/// 13.34 times, lies above 6 kHz for any note from B4 up), and an octave
/// makes four. Each costs every ringing ping a sine read per sample.
pub const MOST_PARTIALS: usize = 4;

/// One kind of ping; a recipe may have several (`pings: [{...}, {...}]`).
#[derive(Deserialize, Clone, Debug, PartialEq)]
pub(crate) struct PingsDef {
    /// The lowest and highest note a ping may sound (`[E4, D5]`): the
    /// chord's note is moved by octaves into it. E4 to D5 when neither this
    /// nor `notes` is given.
    #[serde(default)]
    range: Option<[String; 2]>,
    /// The notes a ping takes, exactly, in place of a chord note moved into
    /// a range: `[B4, B4, E5, F#5]`, a note written twice twice as likely.
    #[serde(default)]
    notes: Option<Vec<String>>,
    /// From one run to the next (s, or beats when there is a beat).
    #[serde(default)]
    every: Option<SpanDef>,
    /// How many pings a run has.
    #[serde(default)]
    run: Option<SpanDef>,
    /// From one ping of a run to the next (s, or beats when there is a beat).
    #[serde(default)]
    gap: Option<SpanDef>,
    /// The beat every strike falls on (s): `0.857 s`, 70 a minute. None when
    /// left out: strikes fall where they are drawn.
    #[serde(default)]
    beat: Option<SpanDef>,
    /// How long a ping takes to fall 20 dB (s).
    #[serde(default)]
    ring: Option<SpanDef>,
    /// Its peak against one chord note at full (dB): a number, or a range
    /// drawn anew for each ping (`-34..-26 dB`), so struck notes differ in
    /// how hard they are struck.
    #[serde(default)]
    level: Option<SpanDef>,
    /// Sines over the note, following the strike: `[{ ratio: 5.40, level:
    /// -31 }]`. None when left out: a pure tone.
    #[serde(default)]
    partials: Vec<PartialDef>,
    /// What lingers after the strike. None when left out.
    #[serde(default)]
    tail: Option<TailDef>,
    #[serde(flatten)]
    unknown: Unknown,
}

/// `{ ratio: 5.40, level: -31 }`: a sine at `ratio` times the note, `level`
/// dB under the strike's fundamental. Both must be given.
#[derive(Deserialize, Clone, Debug, PartialEq)]
struct PartialDef {
    #[serde(default)]
    ratio: Option<f64>,
    #[serde(default)]
    level: Option<f64>,
    #[serde(flatten)]
    unknown: Unknown,
}

/// `tail: { level: -12, ring: 6..10 s, detune: 8 cents }`; what is left out
/// is the clip's: −12 dB, 6–10 s, 8 cents.
#[derive(Deserialize, Clone, Debug, PartialEq)]
struct TailDef {
    /// The two voices together (RMS) against the strike's peak (dB), at most 0.
    #[serde(default)]
    level: Option<f64>,
    /// How long it takes to fall 20 dB (s), drawn per ping.
    #[serde(default)]
    ring: Option<SpanDef>,
    /// How far apart its two voices are (cents): they beat, so it wavers.
    #[serde(default)]
    detune: Option<SpanDef>,
    #[serde(flatten)]
    unknown: Unknown,
}

#[derive(Deserialize, Clone, Debug, PartialEq)]
pub(crate) struct SwooshDef {
    #[serde(default)]
    every: Option<SpanDef>,
    #[serde(default)]
    rise: Option<SpanDef>,
    #[serde(default)]
    fall: Option<SpanDef>,
    /// The band its noise fills: `1500..4000 Hz`.
    #[serde(default)]
    band: Option<SpanDef>,
    /// `white` (flat across the band), `pink` (falling 3 dB an octave) or
    /// `brown` (falling 6 dB an octave). White when left out.
    #[serde(default)]
    colour: Option<String>,
    /// Its peak against one chord note at full (dB).
    #[serde(default)]
    level: Option<f64>,
    #[serde(flatten)]
    unknown: Unknown,
}

/// The notes a kind of ping may strike.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum PingNotes {
    /// A note of the chord sounding, moved by octaves into
    /// `low_hertz..=high_hertz`.
    Range { low_hertz: f64, high_hertz: f64 },
    /// One of these exactly, whatever the chord.
    List(NoteList),
}

/// A kind of ping's own notes (Hz), in the order written, a note written
/// twice held twice.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct NoteList {
    hertz: [f64; MOST_PING_NOTES],
    count: usize,
}

impl NoteList {
    /// The note a ping's [`PingEvent::choice`] (0 to 1) takes: each place in
    /// the list an equal share of the choice, so a note written twice is
    /// twice as likely as one written once.
    pub fn pick(&self, choice: f64) -> f64 {
        let place = ((choice * self.count as f64) as usize).min(self.count - 1);
        self.hertz[place]
    }
}

/// A sine over a ping's note, following its strike.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
#[non_exhaustive]
pub struct Partial {
    /// Its frequency against the note's, above 0.
    pub ratio: f64,
    /// Its peak against the strike's fundamental (dB), at most 0.
    pub level_db: f64,
}

/// One kind of ping, ready to plan.
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub struct Pings {
    /// Its place in the recipe's list: each kind plans from its own seed.
    kind: usize,
    /// The section whose own kind this is, which sounds only while that
    /// section plays; none for a kind of the whole recipe.
    owner: Option<usize>,
    pub notes: PingNotes,
    /// From one run to the next (s; written in beats, already in seconds).
    pub every: Span,
    pub run: Span,
    /// From one ping of a run to the next (s; as `every`).
    pub gap: Span,
    pub ring: Span,
    /// Its peak against one chord note at full (dB), drawn per ping into
    /// [`PingEvent::level_db`].
    pub level: Span,
    /// The beat every strike falls on (s), counted from time 0.
    pub beat_seconds: Option<f64>,
    partials: [Partial; MOST_PARTIALS],
    partial_count: usize,
    pub tail: Option<Tail>,
}

impl Pings {
    /// The section this kind belongs to, as an index into the recipe's
    /// sections; none for a kind that sounds all piece long.
    pub fn section(&self) -> Option<usize> {
        self.owner
    }

    /// Whether a ping of this kind sounds while `current` (the section whose
    /// chord turn came last, none for a recipe without sections) plays. A
    /// kind of the whole recipe always does; a section's own only in it.
    /// The kind's planner draws on either way: a ping that does not sound is
    /// skipped, never moved or planned again.
    pub fn plays_in(&self, current: Option<usize>) -> bool {
        match self.owner {
            None => true,
            Some(owner) => current == Some(owner),
        }
    }

    /// The sines over its note, following the strike; none for a pure tone.
    pub fn partials(&self) -> &[Partial] {
        &self.partials[..self.partial_count]
    }
}

/// What lingers after a ping's strike: two equal sines, on the note and
/// `detune_cents` above it, beating.
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub struct Tail {
    /// The two voices together (RMS, over their beat) against the strike's
    /// peak (RMS of its sine at the top of its envelope), dB; at most 0.
    pub level_db: f64,
    /// How long it takes to fall 20 dB (s); drawn per ping, into
    /// [`PingEvent::tail_ring`].
    pub ring: Span,
    pub detune_cents: f64,
}

/// Swooshes, ready to plan.
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub struct Swoosh {
    pub every: Span,
    pub rise: Span,
    pub fall: Span,
    pub low_hertz: f64,
    pub high_hertz: f64,
    pub colour: NoiseColour,
    pub level_db: f64,
}

fn span(
    def: &Option<SpanDef>,
    field: &str,
    unit: &str,
    default: (f64, f64),
) -> Result<Span, RecipeError> {
    let span = match def {
        Some(def) => def.resolve(field, unit, 0.0)?,
        None => Span {
            low: default.0,
            high: default.1,
        },
    };
    if span.low <= 0.0 {
        return Err(RecipeError::new(
            field,
            format!("must be more than 0 {unit}"),
        ));
    }
    Ok(span)
}

/// A level as written (dB), fixed or a range, checked as [`level`] is: at
/// most +12.
fn level_span(def: &Option<SpanDef>, field: &str, default: f64) -> Result<Span, RecipeError> {
    let span = match def {
        Some(def) => def.resolve(field, "dB", f64::NEG_INFINITY)?,
        None => Span::fixed(default),
    };
    if span.high > 12.0 {
        return Err(RecipeError::new(field, "is a level in dB, at most +12"));
    }
    Ok(span)
}

/// A level as written (dB), checked: finite, at most +12.
pub(crate) fn level(value: Option<f64>, field: &str, default: f64) -> Result<f64, RecipeError> {
    let level = value.unwrap_or(default);
    if !level.is_finite() || level > 12.0 {
        return Err(RecipeError::new(field, "is a level in dB, at most +12"));
    }
    Ok(level)
}

/// One value, not a range: a beat or a detune is the same every time.
pub(crate) fn one_value(def: &SpanDef, field: &str, unit: &str) -> Result<f64, RecipeError> {
    let span = def.resolve(field, unit, 0.0)?;
    if span.low != span.high {
        return Err(RecipeError::new(
            field,
            format!("is one value in {unit}, not a range"),
        ));
    }
    Ok(span.low)
}

/// A time between pings: in seconds, or with a beat in beats (`2..5 beats`),
/// turned into seconds. A drawn time is then rounded to the beat's grid, so
/// `2..5 beats` lands on 2, 3, 4 or 5 beats.
fn time_between(
    def: &Option<SpanDef>,
    field: &str,
    default: (f64, f64),
    beat_seconds: Option<f64>,
) -> Result<Span, RecipeError> {
    match def {
        Some(written) if written.is_written_in("beats") => {
            let Some(beat_seconds) = beat_seconds else {
                return Err(RecipeError::new(
                    field,
                    "is in beats, which needs the kind's `beat`, such as `beat: 0.857 s`",
                ));
            };
            let beats = span(def, field, "beats", default)?;
            Ok(Span {
                low: beats.low * beat_seconds,
                high: beats.high * beat_seconds,
            })
        }
        _ => span(def, field, "s", default),
    }
}

impl TailDef {
    fn resolve(&self, field: &str) -> Result<Tail, RecipeError> {
        refuse_unknown(&self.unknown, field)?;
        let level_db = self.level.unwrap_or(-12.0);
        if !level_db.is_finite() || level_db > 0.0 {
            return Err(RecipeError::new(
                format!("{field}.level"),
                "is a level in dB against the strike's peak, at most 0",
            ));
        }
        let detune_cents = match &self.detune {
            Some(def) => one_value(def, &format!("{field}.detune"), "cents")?,
            None => 8.0,
        };
        Ok(Tail {
            level_db,
            ring: span(&self.ring, &format!("{field}.ring"), "s", (6.0, 10.0))?,
            detune_cents,
        })
    }
}

impl PartialDef {
    fn resolve(&self, field: &str) -> Result<Partial, RecipeError> {
        refuse_unknown(&self.unknown, field)?;
        let ratio = self
            .ratio
            .ok_or_else(|| RecipeError::new(format!("{field}.ratio"), "is needed"))?;
        if !ratio.is_finite() || ratio <= 0.0 {
            return Err(RecipeError::new(
                format!("{field}.ratio"),
                "is a finite number above 0: the partial's frequency against the note's",
            ));
        }
        let level_db = self
            .level
            .ok_or_else(|| RecipeError::new(format!("{field}.level"), "is needed"))?;
        if !level_db.is_finite() || level_db > 0.0 {
            return Err(RecipeError::new(
                format!("{field}.level"),
                "is a level in dB under the strike's fundamental, at most 0",
            ));
        }
        Ok(Partial { ratio, level_db })
    }
}

impl PingsDef {
    /// The notes a ping of this kind takes: its `notes`, or its `range`, or
    /// E4 to D5.
    fn notes(&self, a4: f64, field: &dyn Fn(&str) -> String) -> Result<PingNotes, RecipeError> {
        match (&self.notes, &self.range) {
            (Some(_), Some(_)) => Err(RecipeError::new(
                field("notes"),
                "a kind of ping takes `notes` or a `range`, not both",
            )),
            (Some(written), None) => {
                if written.is_empty() {
                    return Err(RecipeError::new(field("notes"), "needs at least one note"));
                }
                if written.len() > MOST_PING_NOTES {
                    return Err(RecipeError::new(
                        field("notes"),
                        format!("has {} notes; at most {MOST_PING_NOTES}", written.len()),
                    ));
                }
                let mut hertz = [0.0; MOST_PING_NOTES];
                for (at, text) in written.iter().enumerate() {
                    hertz[at] = note::frequency(text, a4, &format!("{}[{at}]", field("notes")))?;
                }
                Ok(PingNotes::List(NoteList {
                    hertz,
                    count: written.len(),
                }))
            }
            (None, range) => {
                let (low_hertz, high_hertz) = match range {
                    Some([low, high]) => (
                        note::frequency(low, a4, &format!("{}[0]", field("range")))?,
                        note::frequency(high, a4, &format!("{}[1]", field("range")))?,
                    ),
                    None => (
                        note::frequency("E4", a4, &field("range"))?,
                        note::frequency("D5", a4, &field("range"))?,
                    ),
                };
                if low_hertz >= high_hertz {
                    return Err(RecipeError::new(
                        field("range"),
                        "runs from a low note to a higher one",
                    ));
                }
                Ok(PingNotes::Range {
                    low_hertz,
                    high_hertz,
                })
            }
        }
    }

    /// The `kind`th in the recipe's list of pings, written at `place`
    /// (`pings[0]`, or `sections[2].pings[0]`), and owned by the section
    /// `owner` when it is a section's.
    pub(crate) fn resolve(
        &self,
        a4: f64,
        kind: usize,
        owner: Option<usize>,
        place: &str,
    ) -> Result<Pings, RecipeError> {
        let field = |name: &str| format!("{place}.{name}");
        refuse_unknown(&self.unknown, place)?;
        let notes = self.notes(a4, &field)?;
        if self.partials.len() > MOST_PARTIALS {
            return Err(RecipeError::new(
                field("partials"),
                format!(
                    "has {} partials; at most {MOST_PARTIALS}",
                    self.partials.len()
                ),
            ));
        }
        let mut partials = [Partial::default(); MOST_PARTIALS];
        for (at, partial) in self.partials.iter().enumerate() {
            partials[at] = partial.resolve(&format!("{}[{at}]", field("partials")))?;
        }
        let run = span(&self.run, &field("run"), "", (1.0, 1.0))?;
        if run.low < 1.0 {
            return Err(RecipeError::new(field("run"), "is at least 1 ping"));
        }
        let beat_seconds = match &self.beat {
            Some(def) => {
                let seconds = one_value(def, &field("beat"), "s")?;
                if seconds <= 0.0 {
                    return Err(RecipeError::new(field("beat"), "must be more than 0 s"));
                }
                Some(seconds)
            }
            None => None,
        };
        Ok(Pings {
            kind,
            owner,
            notes,
            every: time_between(&self.every, &field("every"), (5.0, 12.0), beat_seconds)?,
            run,
            gap: time_between(&self.gap, &field("gap"), (1.0, 3.0), beat_seconds)?,
            ring: span(&self.ring, &field("ring"), "s", (1.0, 3.0))?,
            level: level_span(&self.level, &field("level"), -6.0)?,
            beat_seconds,
            partials,
            partial_count: self.partials.len(),
            tail: self
                .tail
                .as_ref()
                .map(|tail| tail.resolve(&field("tail")))
                .transpose()?,
        })
    }
}

impl SwooshDef {
    pub(crate) fn resolve(&self) -> Result<Swoosh, RecipeError> {
        refuse_unknown(&self.unknown, "swoosh")?;
        let band = span(&self.band, "swoosh.band", "Hz", (1500.0, 4000.0))?;
        if band.low < 20.0 || band.low >= band.high {
            return Err(RecipeError::new(
                "swoosh.band",
                "runs from at least 20 Hz up to a higher frequency, such as `1500..4000 Hz`",
            ));
        }
        let colour = NoiseColour::read(self.colour.as_deref(), "swoosh.colour")?;
        Ok(Swoosh {
            every: span(&self.every, "swoosh.every", "s", (15.0, 40.0))?,
            rise: span(&self.rise, "swoosh.rise", "s", (1.5, 5.5))?,
            fall: span(&self.fall, "swoosh.fall", "s", (1.5, 5.0))?,
            low_hertz: band.low,
            high_hertz: band.high,
            colour,
            level_db: level(self.level, "swoosh.level", -20.0)?,
        })
    }
}

/// One ping.
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub struct PingEvent {
    /// When it strikes (s from the start).
    pub at: f64,
    /// Which of the sounding chord's notes, or of the kind's own `notes`
    /// ([`NoteList::pick`]), as a share from 0 to 1 of them.
    pub choice: f64,
    /// Which octave of that note, as a share from 0 to 1 of the octaves in
    /// which it fits the kind's range. Drawn only when the kind has a range
    /// spanning an octave or more (so a note can fit twice); 0 otherwise,
    /// and always 0 for a kind with its own notes.
    pub octave_choice: f64,
    /// How long it takes to fall 20 dB (s).
    pub ring: f64,
    /// How long its tail takes to fall 20 dB (s), when the kind has a tail.
    pub tail_ring: Option<f64>,
    /// Its peak against one chord note at full (dB): the kind's level, drawn
    /// when it is a range.
    pub level_db: f64,
}

/// One kind of ping's times, run by run. Allocation-free.
#[derive(Clone, Debug)]
pub struct PingPlanner {
    pings: Pings,
    seed: u64,
    random: Random,
    at: f64,
    left_in_run: u32,
}

impl PingPlanner {
    pub fn new(pings: &Pings, seed: u64) -> Self {
        // Each kind its own stream, so adding a kind leaves the others as
        // they were.
        let seed =
            seed ^ 0x0050_494E_4753 ^ (pings.kind as u64 + 1).wrapping_mul(0x9E37_79B9_7F4A_7C15);
        let mut planner = Self {
            pings: *pings,
            seed,
            random: Random::new(seed),
            at: 0.0,
            left_in_run: 0,
        };
        planner.restart();
        planner
    }

    pub fn restart(&mut self) {
        self.random = Random::new(self.seed);
        // The first run comes after one gap between runs, not at once.
        let every = self.pings.every;
        self.at = self.after(0.0, every);
        self.left_in_run = 0;
    }

    /// The time a drawn `interval` after `previous`. With a beat, rounded to
    /// the nearest whole beat counted from 0, and never less than a beat
    /// after `previous` (on the grid itself: time 0 or the last strike).
    fn after(&mut self, previous: f64, interval: Span) -> f64 {
        let drawn = previous + interval.draw(&mut self.random);
        match self.pings.beat_seconds {
            None => drawn,
            Some(beat) => {
                let previous_beat = (previous / beat).round();
                (drawn / beat).round().max(previous_beat + 1.0) * beat
            }
        }
    }

    /// A ping's note can fit its range in two octaves only when the range
    /// spans an octave (within rounding: `[C4, C5]` does). A kind with its
    /// own notes moves none.
    fn holds_an_octave(&self) -> bool {
        match self.pings.notes {
            PingNotes::Range {
                low_hertz,
                high_hertz,
            } => high_hertz >= 2.0 * low_hertz * (1.0 - 1e-9),
            PingNotes::List(_) => false,
        }
    }
}

impl Iterator for PingPlanner {
    type Item = PingEvent;

    fn next(&mut self) -> Option<PingEvent> {
        if self.left_in_run == 0 {
            self.left_in_run = self.pings.run.draw(&mut self.random).round().max(1.0) as u32;
        }
        // Draws only what the kind uses, so a kind without a tail, or whose
        // range holds every note once, keeps the stream it always had.
        let event = PingEvent {
            at: self.at,
            choice: self.random.unit(),
            octave_choice: if self.holds_an_octave() {
                self.random.unit()
            } else {
                0.0
            },
            ring: self.pings.ring.draw(&mut self.random),
            tail_ring: self.pings.tail.map(|tail| tail.ring.draw(&mut self.random)),
            // Last, and drawn only for a range: a kind of one level keeps the
            // stream it always had.
            level_db: self.pings.level.draw(&mut self.random),
        };
        self.left_in_run -= 1;
        let interval = if self.left_in_run > 0 {
            self.pings.gap
        } else {
            self.pings.every
        };
        self.at = self.after(self.at, interval);
        Some(event)
    }
}

/// One swoosh.
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub struct SwooshEvent {
    /// When it begins to rise (s from the start).
    pub at: f64,
    pub rise: f64,
    pub fall: f64,
}

/// The swooshes' times. Allocation-free.
#[derive(Clone, Debug)]
pub struct SwooshPlanner {
    swoosh: Swoosh,
    seed: u64,
    random: Random,
    at: f64,
}

impl SwooshPlanner {
    pub fn new(swoosh: &Swoosh, seed: u64) -> Self {
        let mut planner = Self {
            swoosh: *swoosh,
            seed,
            random: Random::new(seed ^ 0x5357_4F4F_5348),
            at: 0.0,
        };
        planner.restart();
        planner
    }

    pub fn restart(&mut self) {
        self.random = Random::new(self.seed ^ 0x5357_4F4F_5348);
        self.at = self.swoosh.every.draw(&mut self.random);
    }
}

impl Iterator for SwooshPlanner {
    type Item = SwooshEvent;

    fn next(&mut self) -> Option<SwooshEvent> {
        let event = SwooshEvent {
            at: self.at,
            rise: self.swoosh.rise.draw(&mut self.random),
            fall: self.swoosh.fall.draw(&mut self.random),
        };
        // The next begins after this one is over, and a gap drawn after it.
        self.at += event.rise + event.fall + self.swoosh.every.draw(&mut self.random);
        Some(event)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pings(yaml: &str) -> Pings {
        serde_yaml::from_str::<PingsDef>(yaml)
            .expect("parses")
            .resolve(440.0, 0, None, "pings[0]")
            .expect("valid")
    }

    /// Runs of 1–6 pings 0.1–0.7 s apart, a run every 4–12 s.
    #[test]
    fn pings_come_in_runs() {
        let plan = pings("{ every: 4..12 s, run: 1..6, gap: 0.1..0.7 s, ring: 0.2..0.6 s }");
        let events: Vec<PingEvent> = PingPlanner::new(&plan, 3).take(400).collect();
        let mut run = 1;
        let mut runs = Vec::new();
        for pair in events.windows(2) {
            let gap = pair[1].at - pair[0].at;
            assert!(
                (0.1..=0.7).contains(&gap) || (4.0..=12.0).contains(&gap),
                "{gap}"
            );
            if gap <= 0.7 {
                run += 1;
            } else {
                runs.push(run);
                run = 1;
            }
            assert!((0.2..=0.6).contains(&pair[0].ring));
            assert!((0.0..1.0).contains(&pair[0].choice));
        }
        assert!(runs.iter().all(|count| (1..=6).contains(count)), "{runs:?}");
        assert!(runs.iter().any(|count| *count > 1) && runs.contains(&1));
        assert!((4.0..=12.0).contains(&events[0].at), "the first run waits");
    }

    #[test]
    fn the_same_seed_gives_the_same_pings_and_swooshes() {
        let plan = pings("{}");
        let first: Vec<PingEvent> = PingPlanner::new(&plan, 5).take(20).collect();
        assert_eq!(
            first,
            PingPlanner::new(&plan, 5).take(20).collect::<Vec<_>>()
        );
        let swoosh = serde_yaml::from_str::<SwooshDef>("{}")
            .unwrap()
            .resolve()
            .unwrap();
        let mut planner = SwooshPlanner::new(&swoosh, 5);
        let swooshes: Vec<SwooshEvent> = planner.by_ref().take(5).collect();
        planner.restart();
        assert_eq!(swooshes, planner.take(5).collect::<Vec<_>>());
    }

    /// A swoosh every 15–40 s after the last has faded, rising 1.5–5.5 s and
    /// fading 1.5–5 s, in 1500–4000 Hz by default.
    #[test]
    fn swooshes_come_now_and_then() {
        let swoosh = serde_yaml::from_str::<SwooshDef>("{}")
            .unwrap()
            .resolve()
            .unwrap();
        assert_eq!((swoosh.low_hertz, swoosh.high_hertz), (1500.0, 4000.0));
        let events: Vec<SwooshEvent> = SwooshPlanner::new(&swoosh, 7).take(50).collect();
        for pair in events.windows(2) {
            let gap = pair[1].at - (pair[0].at + pair[0].rise + pair[0].fall);
            assert!((15.0..=40.0).contains(&gap), "{gap}");
            assert!((1.5..=5.5).contains(&pair[0].rise) && (1.5..=5.0).contains(&pair[0].fall));
        }
    }

    /// A level written as a range is drawn anew for each ping, within it, and
    /// spread across it: over 1000 pings of `-34..-26 dB` every level lies
    /// in it and the mean is the middle, −30 dB, within 0.4 (a uniform draw
    /// over 8 dB has a standard deviation of 2.31 dB, so the mean of 1000 one
    /// of 0.073). A fixed level is that level every time and draws nothing:
    /// a kind of one level keeps its times as they were.
    #[test]
    fn a_level_written_as_a_range_is_drawn_for_each_ping() {
        let varied: Vec<PingEvent> = PingPlanner::new(&pings("{ level: -34..-26 dB }"), 4)
            .take(1000)
            .collect();
        assert!(varied
            .iter()
            .all(|event| (-34.0..=-26.0).contains(&event.level_db)));
        let mean = varied.iter().map(|event| event.level_db).sum::<f64>() / 1000.0;
        assert!((mean + 30.0).abs() < 0.4, "{mean}");
        let fixed: Vec<PingEvent> = PingPlanner::new(&pings("{ level: -9 }"), 4)
            .take(50)
            .collect();
        let default: Vec<PingEvent> = PingPlanner::new(&pings("{}"), 4).take(50).collect();
        assert!(fixed.iter().all(|event| event.level_db == -9.0));
        assert!(fixed
            .iter()
            .zip(&default)
            .all(|(one, other)| one.at == other.at && one.choice == other.choice));
        assert_eq!(
            serde_yaml::from_str::<PingsDef>("{ level: -20..14 dB }")
                .unwrap()
                .resolve(440.0, 0, None, "pings[0]")
                .unwrap_err()
                .field,
            "pings[0].level"
        );
    }

    /// By default a ping comes alone, every 5–12 s, and rings 1–3 s to fall
    /// 20 dB: "ping, and some seconds later maybe again".
    #[test]
    fn a_ping_comes_alone_and_rings_out() {
        let events: Vec<PingEvent> = PingPlanner::new(&pings("{}"), 2).take(200).collect();
        for pair in events.windows(2) {
            let gap = pair[1].at - pair[0].at;
            assert!((5.0..=12.0).contains(&gap), "{gap}");
            assert!((1.0..=3.0).contains(&pair[0].ring));
        }
    }

    /// Two kinds with the same settings and seed still ping at different
    /// times: each plans from its own stream.
    #[test]
    fn each_kind_of_ping_has_its_own_times() {
        let def = serde_yaml::from_str::<PingsDef>("{}").unwrap();
        let first = def.resolve(440.0, 0, None, "pings[0]").unwrap();
        let second = def.resolve(440.0, 1, None, "pings[1]").unwrap();
        let times = |pings: &Pings| -> Vec<f64> {
            PingPlanner::new(pings, 9)
                .take(10)
                .map(|event| event.at)
                .collect()
        };
        assert_ne!(times(&first), times(&second));
    }

    #[test]
    fn mistakes_are_named() {
        let error = serde_yaml::from_str::<PingsDef>("{ range: [D5, E4] }")
            .unwrap()
            .resolve(440.0, 1, None, "pings[1]")
            .unwrap_err();
        assert_eq!(error.field, "pings[1].range");
        let error = serde_yaml::from_str::<SwooshDef>("{ band: 4000..1500 Hz }")
            .unwrap()
            .resolve()
            .unwrap_err();
        assert_eq!(error.field, "swoosh.band");
        let error = serde_yaml::from_str::<PingsDef>("{ run: 0 }")
            .unwrap()
            .resolve(440.0, 0, None, "pings[0]")
            .unwrap_err();
        assert_eq!(error.field, "pings[0].run");
    }

    /// The clip's beat, 0.857 s.
    const BEAT: f64 = 0.857;

    /// How many beats from one time to the next.
    fn beats_between(events: &[PingEvent]) -> Vec<f64> {
        events
            .windows(2)
            .map(|pair| (pair[1].at - pair[0].at) / BEAT)
            .collect()
    }

    /// With a beat, every strike falls on a whole multiple of it counted
    /// from 0 (within 1e-9 s) and two strikes are at least a beat apart, even
    /// when the drawn times are shorter than a beat (0.1–3 s within a run).
    #[test]
    fn strikes_fall_on_the_beat_and_at_least_a_beat_apart() {
        for yaml in [
            "{ beat: 0.857 s, run: 4, gap: 2..5 beats, every: 10..25 beats }",
            "{ beat: 0.857 s, run: 1..6, gap: 0.1..3 s, every: 2..9 s }",
        ] {
            let events: Vec<PingEvent> = PingPlanner::new(&pings(yaml), 4).take(400).collect();
            for event in &events {
                let off_grid = event.at - (event.at / BEAT).round() * BEAT;
                assert!(off_grid.abs() < 1e-9, "{} is {off_grid} off", event.at);
                assert!(event.at >= BEAT - 1e-9, "the first waits at least a beat");
            }
            for beats in beats_between(&events) {
                assert!(beats > 1.0 - 1e-9, "{beats} beats apart in {yaml}");
            }
        }
    }

    /// `gap: 2..5 beats` within a run of four: 2, 3, 4 or 5 beats, each of
    /// them occurring; `every: 10..25 beats`: rests of 10 to 25 whole beats.
    /// A run is the four pings `run: 4` asks for, so phrases are told apart
    /// by position, not by the length of the gap.
    #[test]
    fn gaps_and_rests_in_beats_are_whole_beats_in_their_spans() {
        let plan = pings("{ beat: 0.857 s, run: 4, gap: 2..5 beats, every: 10..25 beats }");
        let events: Vec<PingEvent> = PingPlanner::new(&plan, 6).take(400).collect();
        let mut seen = [false; 4];
        for (index, beats) in beats_between(&events).into_iter().enumerate() {
            let whole = beats.round();
            assert!((beats - whole).abs() < 1e-6, "{beats}");
            // Pings 0–3 are the first phrase: after the fourth comes a rest.
            if index % 4 == 3 {
                assert!((10.0..=25.0).contains(&whole), "a rest of {whole} beats");
            } else {
                assert!((2.0..=5.0).contains(&whole), "a gap of {whole} beats");
                seen[whole as usize - 2] = true;
            }
        }
        assert_eq!(seen, [true; 4], "2, 3, 4 and 5 beats all occur");
    }

    /// `run: 4` with gaps of at most 5 beats and rests of at least 10:
    /// counted by the gaps alone, every phrase has four pings.
    #[test]
    fn a_run_of_four_gives_phrases_of_four() {
        let plan = pings("{ beat: 0.857 s, run: 4, gap: 2..5 beats, every: 10..25 beats }");
        let events: Vec<PingEvent> = PingPlanner::new(&plan, 8).take(400).collect();
        let mut phrases = Vec::new();
        let mut count = 1;
        for beats in beats_between(&events) {
            if beats > 7.5 {
                phrases.push(count);
                count = 1;
            } else {
                count += 1;
            }
        }
        assert!(phrases.len() > 90, "{}", phrases.len());
        assert!(phrases.iter().all(|count| *count == 4), "{phrases:?}");
    }

    #[test]
    fn beats_without_a_beat_are_refused_by_name() {
        let error = serde_yaml::from_str::<PingsDef>("{ gap: 2..5 beats }")
            .unwrap()
            .resolve(440.0, 0, None, "pings[0]")
            .unwrap_err();
        assert_eq!(error.field, "pings[0].gap");
        let error = serde_yaml::from_str::<PingsDef>("{ every: 10..25 beats }")
            .unwrap()
            .resolve(440.0, 2, None, "pings[2]")
            .unwrap_err();
        assert_eq!(error.field, "pings[2].every");
    }

    /// A tail's ring is drawn per ping within its span (6–10 s), and the
    /// octave choice is drawn (in [0, 1), not always 0) when the range, C4 to
    /// F5, spans more than an octave. Without a tail there is no tail ring;
    /// with a range under an octave (E4–D5 by default) the choice is 0.
    #[test]
    fn a_tails_ring_and_the_octave_are_drawn_per_ping() {
        let plan =
            pings("{ range: [C4, F5], tail: { level: -12, ring: 6..10 s, detune: 8 cents } }");
        let tail = plan.tail.expect("a tail");
        assert_eq!((tail.level_db, tail.detune_cents), (-12.0, 8.0));
        let events: Vec<PingEvent> = PingPlanner::new(&plan, 1).take(200).collect();
        for event in &events {
            let ring = event.tail_ring.expect("a tail ring");
            assert!((6.0..=10.0).contains(&ring), "{ring}");
            assert!((0.0..1.0).contains(&event.octave_choice));
        }
        assert!(events.iter().any(|event| event.octave_choice > 0.5));
        assert!(events.iter().any(|event| event.octave_choice < 0.5));
        let plain: Vec<PingEvent> = PingPlanner::new(&pings("{}"), 1).take(20).collect();
        assert!(plain
            .iter()
            .all(|event| event.tail_ring.is_none() && event.octave_choice == 0.0));
    }

    #[test]
    fn the_new_mistakes_are_named() {
        let field = |yaml: &str| {
            serde_yaml::from_str::<PingsDef>(yaml)
                .unwrap()
                .resolve(440.0, 0, None, "pings[0]")
                .unwrap_err()
                .field
        };
        assert_eq!(field("{ tail: { ring: 0 } }"), "pings[0].tail.ring");
        assert_eq!(field("{ tail: { level: 3 } }"), "pings[0].tail.level");
        assert_eq!(
            field("{ tail: { detune: -2 cents } }"),
            "pings[0].tail.detune"
        );
        assert_eq!(field("{ beat: 0 }"), "pings[0].beat");
        assert_eq!(field("{ beat: 0.5..1 s }"), "pings[0].beat");
        let error = serde_yaml::from_str::<SwooshDef>("{ colour: blue }")
            .unwrap()
            .resolve()
            .unwrap_err();
        assert_eq!(error.field, "swoosh.colour");
    }

    /// The bells of "it wasn't always empty": eleven places, B4 written
    /// twice. Over 2000 pings every note is one of the list, exactly, and
    /// B4 is taken 2/11 = 0.182 of the time, each other note 1/11 = 0.091:
    /// B4 within 0.03 (a share over 2000 draws has a standard deviation of
    /// √(0.182 · 0.818 / 2000) = 0.009), each other within 0.025 (0.006).
    /// No octave is drawn: a kind with its own notes moves none.
    #[test]
    fn a_ping_takes_one_of_its_notes_and_a_note_written_twice_twice_as_often() {
        let plan =
            pings("{ notes: [D#4, E4, F#4, G#4, B4, B4, E5, F#5, B5, C#6, E6], every: 2..9 s }");
        let PingNotes::List(list) = plan.notes else {
            panic!("a list of notes: {:?}", plan.notes);
        };
        let written: Vec<f64> = list.hertz[..list.count].to_vec();
        assert_eq!(written.len(), 11);
        let b4 = 493.883;
        let events: Vec<PingEvent> = PingPlanner::new(&plan, 12).take(2000).collect();
        let mut counts = vec![0usize; written.len()];
        for event in &events {
            assert_eq!(event.octave_choice, 0.0);
            let note = list.pick(event.choice);
            let place = written
                .iter()
                .position(|known| *known == note)
                .unwrap_or_else(|| panic!("{note} Hz is not one of the list"));
            counts[place] += 1;
        }
        // B4's two places both count as B4; the first finds it.
        let b4_share = counts[4] as f64 / 2000.0;
        assert!((written[4] - b4).abs() < 0.01 && written[5] == written[4]);
        assert!((b4_share - 2.0 / 11.0).abs() < 0.03, "B4 {b4_share}");
        for (place, count) in counts.iter().enumerate() {
            if place == 4 || place == 5 {
                continue;
            }
            let share = *count as f64 / 2000.0;
            assert!((share - 1.0 / 11.0).abs() < 0.025, "{place}: {share}");
        }
    }

    /// `partials: [{ ratio: 5.40, level: -31 }, { ratio: 2, level: -24 }]`:
    /// both kept in order; none when left out.
    #[test]
    fn partials_are_read_in_order() {
        let plan = pings("{ partials: [{ ratio: 5.40, level: -31 }, { ratio: 2, level: -24 }] }");
        let partials: Vec<(f64, f64)> = plan
            .partials()
            .iter()
            .map(|partial| (partial.ratio, partial.level_db))
            .collect();
        assert_eq!(partials, [(5.40, -31.0), (2.0, -24.0)]);
        assert!(pings("{}").partials().is_empty());
    }

    #[test]
    fn notes_and_partials_mistakes_are_named() {
        let field = |yaml: &str| {
            serde_yaml::from_str::<PingsDef>(yaml)
                .unwrap()
                .resolve(440.0, 0, None, "pings[0]")
                .unwrap_err()
                .field
        };
        assert_eq!(field("{ notes: [B4], range: [C4, C5] }"), "pings[0].notes");
        assert_eq!(field("{ notes: [] }"), "pings[0].notes");
        assert_eq!(field("{ notes: [B4, E5, H5] }"), "pings[0].notes[2]");
        assert_eq!(
            field(
                "{ notes: [C4, C4, C4, C4, C4, C4, C4, C4, C4, C4, C4, C4, C4, C4, C4, C4, C4] }"
            ),
            "pings[0].notes"
        );
        assert_eq!(
            field("{ partials: [{ ratio: 2, level: -1 }, { ratio: 3, level: -1 }, { ratio: 4, level: -1 }, { ratio: 5, level: -1 }, { ratio: 6, level: -1 }] }"),
            "pings[0].partials"
        );
        assert_eq!(
            field("{ partials: [{ ratio: 0, level: -31 }] }"),
            "pings[0].partials[0].ratio"
        );
        assert_eq!(
            field("{ partials: [{ ratio: 2, level: -24 }, { ratio: .inf, level: -31 }] }"),
            "pings[0].partials[1].ratio"
        );
        assert_eq!(
            field("{ partials: [{ level: -31 }] }"),
            "pings[0].partials[0].ratio"
        );
        assert_eq!(
            field("{ partials: [{ ratio: 5.4, level: 3 }] }"),
            "pings[0].partials[0].level"
        );
        assert_eq!(
            field("{ partials: [{ ratio: 5.4, level: .nan }] }"),
            "pings[0].partials[0].level"
        );
        assert_eq!(
            field("{ partials: [{ ratio: 5.4 }] }"),
            "pings[0].partials[0].level"
        );
    }

    /// `octave` is gone, replaced by `partials`: a kind of ping that still
    /// says it is refused by name, as is any field a part does not have.
    #[test]
    fn a_field_that_is_not_there_is_refused_by_name() {
        let field = |yaml: &str| {
            serde_yaml::from_str::<PingsDef>(yaml)
                .unwrap()
                .resolve(440.0, 1, None, "pings[1]")
                .unwrap_err()
                .field
        };
        assert_eq!(field("{ octave: -24 }"), "pings[1].octave");
        assert_eq!(field("{ tail: { levle: -12 } }"), "pings[1].tail.levle");
        assert_eq!(
            field("{ partials: [{ ratio: 2, level: -24, ring: 1 s }] }"),
            "pings[1].partials[0].ring"
        );
        let error = serde_yaml::from_str::<SwooshDef>("{ colour: brown, width: 2 }")
            .unwrap()
            .resolve()
            .unwrap_err();
        assert_eq!(error.field, "swoosh.width");
    }

    /// White by default; pink or brown when asked; a band up to 17.8 kHz is
    /// allowed.
    #[test]
    fn a_swoosh_is_white_unless_it_says_pink_or_brown() {
        let swoosh = |yaml: &str| {
            serde_yaml::from_str::<SwooshDef>(yaml)
                .unwrap()
                .resolve()
                .unwrap()
        };
        assert_eq!(swoosh("{}").colour, NoiseColour::White);
        assert_eq!(swoosh("{ colour: pink }").colour, NoiseColour::Pink);
        let brown = swoosh("{ band: 1800..17800 Hz, colour: brown }");
        assert_eq!(brown.colour, NoiseColour::Brown);
        assert_eq!(brown.high_hertz, 17800.0);
    }

    /// A kind of the whole recipe sounds in every section, and before any
    /// (a recipe without sections has none); a section's own only in its
    /// own.
    #[test]
    fn a_sections_own_kind_sounds_only_in_its_section() {
        let def = serde_yaml::from_str::<PingsDef>("{}").unwrap();
        let whole = def.resolve(440.0, 0, None, "pings[0]").unwrap();
        let second = def
            .resolve(440.0, 1, Some(2), "sections[2].pings[0]")
            .unwrap();
        assert_eq!((whole.section(), second.section()), (None, Some(2)));
        for current in [None, Some(0), Some(2), Some(5)] {
            assert!(whole.plays_in(current), "{current:?}");
        }
        assert!(second.plays_in(Some(2)));
        for current in [None, Some(0), Some(1), Some(3)] {
            assert!(!second.plays_in(current), "{current:?}");
        }
    }
}
