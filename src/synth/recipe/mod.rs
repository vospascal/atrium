//! The `recipe` voice: plays a recipe's chords as its planner decides them
//! (`atrium_recipe`), each note a pair of voices a few cents apart whose
//! pitch drifts and whose level wanders on its own, each chord swelling in
//! and out over the next. Measured from Astral Ambience "Calm"
//! (docs/ambient-recipes.md, docs/recipe-design.md).
//!
//! What plays when is the planner's; this file only makes the sound. All
//! storage is made in [`RecipeSource::new`]: the chords sounding at once, a
//! wavetable for the timbre, the notes' voices, the pedal's and the noise
//! layers'. The audio thread then asks the planner for the next chord when
//! its time comes, which allocates nothing.

use atrium_core::layers::{LayerMix, MOST_LAYERS};
use atrium_core::source::{EmitterKind, SoundSource};
use atrium_core::types::Vec3;
use atrium_recipe::{
    ChordEvent, Noise, NoiseColour, PingEvent, PingNotes, PingPlanner, Pings, Planner, Recipe,
    Span, Swoosh, SwooshEvent, SwooshPlanner, Voice, MOST_NOTES, MOST_PARTIALS, MOST_PEDAL_NOTES,
    MOST_VOICES,
};

use super::noise::{KelletPinkFilter, OnePoleLP, Rng};
use crackle::CrackleLayer;

mod crackle;

/// The layers it hands its sound over in, as a scene names them: the chords
/// and their colour always, then the pedal, pings and swoosh when the recipe
/// has them, then its noises, then its crackles, in that order
/// (`Recipe::layers`).
const CHORDS_LAYER: usize = 0;
const COLOUR_LAYER: usize = 1;

// A recipe the crate accepts never has more layers than a stem array holds.
const _: () = assert!(atrium_recipe::MOST_LAYERS == MOST_LAYERS);

/// Pings ringing at once, of every kind. One without a tail rings for four
/// `ring`s (80 dB down), so two kinds ringing 1–4 s, each every 5 s or more,
/// keep about six going. One with a tail lasts three tail rings (60 dB
/// down): tails of up to 10 s to −20 dB are 30 s to −60 dB, and Calm 2's
/// phrases (four strikes 2–5 beats apart, then 10–25 beats' rest: 28 beats,
/// 24 s, on average) strike about 10 a minute, so about 5 linger at once;
/// its busiest stretch (gaps of 2 and rests of 10 beats, 4 strikes every
/// 13.7 s) keeps at most 10. The bells of "it wasn't always empty", about
/// 11 a minute with tails of 10–20 s to −20 dB (30–60 s to −60 dB), keep
/// about 8. Past twelve the quietest gives way: by then over 40 dB down.
const MOST_PINGS: usize = 12;
/// Within this share of a range's ends a note counts as inside it: a note
/// moved by octaves (D3 · 4) and the range's end written as a name (D5) are
/// the same pitch computed two ways.
const RANGE_TOLERANCE: f64 = 1e-9;
/// A ping's strike (s): instant to the ear, no click.
const PING_ATTACK: f64 = 0.003;

/// Chords sounding at once. A turn's fade out may outlast the next turn's
/// hold (Calm: holds of 10–14 s, fades of up to 24 s), so up to three overlap.
const MOST_SOUNDING: usize = 3;
/// One cycle of the timbre, read with linear interpolation.
const TABLE_SIZE: usize = 2048;
/// The harmonics in the timbre's wavetable.
const HARMONICS: usize = 8;
/// Drift and wander are updated every this many samples, then held.
const CONTROL_SAMPLES: u32 = 32;
/// A voice's peak amplitude before calibration; a pair shares it.
const VOICE_AMPLITUDE: f32 = 0.05;
/// The piece's fade-in at the very start (s): it swells in, it does not
/// strike. (It costs the 20 s calibration preview about 0.6 dB, played that
/// much louder: a raised cosine squared averages 3/8 over its 4 s.)
const ONSET_SECONDS: f64 = 4.0;
/// The shortest rise of a note (s). The first chord has no swell of its own,
/// and a note staggered into it would otherwise begin at full level.
const SHORTEST_NOTE_RISE: f64 = 1.0;

/// A value moving smoothly between random targets in [−1, 1], each move
/// taking a time drawn from a span, eased in and out (raised cosine).
#[derive(Clone, Copy, Debug, Default)]
struct Wander {
    from: f32,
    to: f32,
    elapsed: f32,
    duration: f32,
}

impl Wander {
    fn new(random: &mut Rng, shortest: f32, longest: f32) -> Self {
        let mut wander = Self {
            from: random.next_bipolar(),
            to: random.next_bipolar(),
            elapsed: 0.0,
            duration: 1.0,
        };
        wander.duration = Self::draw_duration(random, shortest, longest);
        // Begin somewhere along the first move, not at its start.
        wander.elapsed = random.next_f32() * wander.duration;
        wander
    }

    fn draw_duration(random: &mut Rng, shortest: f32, longest: f32) -> f32 {
        (shortest + random.next_f32() * (longest - shortest)).max(0.05)
    }

    fn step(&mut self, seconds: f32, random: &mut Rng, shortest: f32, longest: f32) -> f32 {
        self.elapsed += seconds;
        if self.elapsed >= self.duration {
            self.elapsed -= self.duration;
            self.from = self.to;
            self.to = random.next_bipolar();
            self.duration = Self::draw_duration(random, shortest, longest);
            self.elapsed = self.elapsed.min(self.duration);
        }
        let share = self.elapsed / self.duration;
        let eased = 0.5 - 0.5 * (std::f32::consts::PI * share).cos();
        self.from + (self.to - self.from) * eased
    }
}

/// A second-order Butterworth's quality: 12 dB an octave, 3 dB down at the
/// corner.
const BUTTERWORTH: f64 = std::f64::consts::FRAC_1_SQRT_2;
/// A fourth-order Butterworth as two second-order sections: their qualities,
/// 1 / (2 cos(π/8)) = 0.5412 and 1 / (2 cos(3π/8)) = 1.3066. Together 3 dB
/// down at the corner and 24 dB an octave beyond it.
const FOURTH_ORDER_BUTTERWORTH: [f64; 2] = [0.541_196_100_146_197, 1.306_562_964_876_376_4];

/// A two-pole filter (RBJ, bilinear with the corner prewarped): with
/// [`BUTTERWORTH`] a low-pass for the voice's `cutoff` (a warm pad, its
/// harmonics above the corner rolled off), a high-pass and a low-pass for
/// the swoosh's band; two in a row with [`FOURTH_ORDER_BUTTERWORTH`] each
/// edge of a noise layer's band. In f64: at a corner of a few hundred hertz
/// and 96 kHz the poles sit close to 1.
#[derive(Clone, Copy, Debug, Default)]
struct Biquad {
    b0: f64,
    b1: f64,
    b2: f64,
    a1: f64,
    a2: f64,
    z1: f64,
    z2: f64,
}

impl Biquad {
    fn tune_low_pass(&mut self, corner_hertz: f64, sample_rate: f32, quality: f64) {
        let omega = std::f64::consts::TAU * corner_hertz.min(0.45 * sample_rate as f64)
            / sample_rate as f64;
        let alpha = omega.sin() / (2.0 * quality);
        let cosine = omega.cos();
        let a0 = 1.0 + alpha;
        self.b0 = (1.0 - cosine) / 2.0 / a0;
        self.b1 = (1.0 - cosine) / a0;
        self.b2 = self.b0;
        self.a1 = -2.0 * cosine / a0;
        self.a2 = (1.0 - alpha) / a0;
    }

    /// A band-pass of 0 dB gain at `centre_hertz` (RBJ): 6 dB an octave on
    /// either side, narrower the higher `quality`.
    fn tune_band_pass(&mut self, centre_hertz: f64, sample_rate: f32, quality: f64) {
        let omega = std::f64::consts::TAU * centre_hertz.min(0.45 * sample_rate as f64)
            / sample_rate as f64;
        let alpha = omega.sin() / (2.0 * quality);
        let cosine = omega.cos();
        let a0 = 1.0 + alpha;
        self.b0 = alpha / a0;
        self.b1 = 0.0;
        self.b2 = -alpha / a0;
        self.a1 = -2.0 * cosine / a0;
        self.a2 = (1.0 - alpha) / a0;
    }

    fn tune_high_pass(&mut self, corner_hertz: f64, sample_rate: f32, quality: f64) {
        let omega = std::f64::consts::TAU * corner_hertz.min(0.45 * sample_rate as f64)
            / sample_rate as f64;
        let alpha = omega.sin() / (2.0 * quality);
        let cosine = omega.cos();
        let a0 = 1.0 + alpha;
        self.b0 = (1.0 + cosine) / 2.0 / a0;
        self.b1 = -(1.0 + cosine) / a0;
        self.b2 = self.b0;
        self.a1 = -2.0 * cosine / a0;
        self.a2 = (1.0 - alpha) / a0;
    }

    fn process(&mut self, input: f32) -> f32 {
        let input = input as f64;
        let output = self.b0 * input + self.z1;
        self.z1 = self.b1 * input - self.a1 * output + self.z2;
        self.z2 = self.b2 * input - self.a2 * output;
        output as f32
    }
}

/// One note of a sounding chord: its voices, spread across the detune.
#[derive(Clone, Copy, Debug, Default)]
struct Note {
    frequency: f64,
    colour: bool,
    /// The timbre's table, or a pure sine for a note too high for it.
    pure: bool,
    /// How much later than its chord it begins (s): the chord's stagger.
    delay: f64,
    phases: [f64; MOST_VOICES],
    /// Each voice's frequency ratio to the note now: its detune and drift.
    ratios: [f64; MOST_VOICES],
    /// Each voice's own greatest drift (cents), drawn from the voice's span.
    drift_cents: [f32; MOST_VOICES],
    drift: [Wander; MOST_VOICES],
    wander: Wander,
    /// The level wander's gain now.
    gain: f32,
}

/// A chord's turn, as the planner decided it.
#[derive(Clone, Copy, Debug, Default)]
struct Turn {
    at: f64,
    hold: f64,
    swell_in: f64,
    swell_out: f64,
}

/// A ping ringing: its note, its phase, how long since its strike and how
/// fast it dies. The strike is a sine, with its partials when the kind has
/// some; the tail, when it has one, two equal sines on the note and a few
/// cents above it, beating.
#[derive(Clone, Copy, Debug, Default)]
struct Ping {
    active: bool,
    /// Its kind's level: the strike's peak amplitude.
    amplitude: f32,
    frequency: f64,
    phase: f64,
    age: f64,
    ring: f64,
    /// Its partials: how many, each one's frequency against the note's and
    /// amplitude against the strike's.
    partial_count: usize,
    partial_ratios: [f64; MOST_PARTIALS],
    partial_gains: [f32; MOST_PARTIALS],
    /// Each partial's phase where the note's cycle begins: its ratio times
    /// the note's whole cycles so far, in cycles, less whole ones. A
    /// partial's phase is then `ratio · phase + offset`, continuous across
    /// the note's wrap whatever the ratio (and exactly `2 · phase` for an
    /// octave, whose offset stays 0).
    partial_offsets: [f64; MOST_PARTIALS],
    /// Each tail voice's amplitude against the strike's peak; 0 without a
    /// tail.
    tail_gain: f32,
    tail_ring: f64,
    /// The detuned tail voice: its frequency against the note, and its phase.
    tail_ratio: f64,
    tail_phase: f64,
}

impl Ping {
    /// The strike's level now and the tail's, each from 1 at its start: a
    /// raised-cosine attack shared by both, then 20 dB down every `ring`
    /// (strike) or `tail_ring` (tail) seconds.
    fn levels(&self) -> (f32, f32) {
        let attack = if self.age < PING_ATTACK {
            0.5 - 0.5 * (std::f64::consts::PI * self.age / PING_ATTACK).cos()
        } else {
            1.0
        };
        let fall = |ring: f64| (attack * (-std::f64::consts::LN_10 * self.age / ring).exp()) as f32;
        let tail = if self.tail_gain > 0.0 {
            fall(self.tail_ring)
        } else {
            0.0
        };
        (fall(self.ring), tail)
    }

    /// How loud it is now against its own peak, strike and tail: which ping
    /// gives way when every place is taken.
    fn loudness(&self) -> f32 {
        let (strike, tail) = self.levels();
        strike + std::f32::consts::SQRT_2 * self.tail_gain * tail
    }

    /// Gone once the strike is 80 dB down (four rings, as it always was) and
    /// the tail, if any, 60 dB down (three tail rings).
    fn over(&self) -> bool {
        self.age > 4.0 * self.ring && (self.tail_gain <= 0.0 || self.age > 3.0 * self.tail_ring)
    }
}

/// The octave in which a ping sounds `frequency`, a note of the chord: of
/// the octaves of it inside `[low, high]`, the one `choice` (0 to 1) picks,
/// lowest first. When no octave fits (a range under an octave wide, the note
/// falling between its ends), the octave just under `low`, as the voice has
/// always done.
fn ping_octave(frequency: f64, low: f64, high: f64, choice: f64) -> f64 {
    let (low, high) = (
        low * (1.0 - RANGE_TOLERANCE),
        high * (1.0 + RANGE_TOLERANCE),
    );
    let mut lowest = frequency;
    while lowest < low {
        lowest *= 2.0;
    }
    while lowest * 0.5 >= low {
        lowest *= 0.5;
    }
    if lowest > high {
        return lowest * 0.5;
    }
    let mut fitting = 1;
    while lowest * 2f64.powi(fitting) <= high {
        fitting += 1;
    }
    let pick = ((choice * fitting as f64) as i32).min(fitting - 1);
    lowest * 2f64.powi(pick)
}

/// A swoosh swelling: its turn.
#[derive(Clone, Copy, Debug, Default)]
struct Swelling {
    active: bool,
    at: f64,
    rise: f64,
    fall: f64,
}

impl Swelling {
    fn level(&self, time: f64) -> f64 {
        let since = time - self.at;
        if since < 0.0 || since >= self.rise + self.fall {
            0.0
        } else if since < self.rise {
            0.5 - 0.5 * (std::f64::consts::PI * since / self.rise).cos()
        } else {
            0.5 + 0.5 * (std::f64::consts::PI * (since - self.rise) / self.fall).cos()
        }
    }
}

/// A noise's colour within its band, applied to white noise: as it is
/// (white), through Kellet's pink filter (pink), or through a one-pole
/// low-pass an octave under the band (brown, [`brown_tilt_corner`]). A
/// swoosh's and each noise layer's own.
#[derive(Clone)]
struct Colouring {
    colour: NoiseColour,
    tilt: OnePoleLP,
    pink: KelletPinkFilter,
}

impl Colouring {
    fn new(colour: NoiseColour) -> Self {
        Self {
            colour,
            tilt: OnePoleLP::new(1000.0, 48_000.0),
            pink: KelletPinkFilter::default(),
        }
    }

    /// Tune its tilt for a band from `low_hertz` at `sample_rate`.
    fn tune(&mut self, low_hertz: f64, sample_rate: f32) {
        self.tilt
            .set_cutoff(brown_tilt_corner(low_hertz) as f32, sample_rate);
    }

    fn process(&mut self, white: f32) -> f32 {
        match self.colour {
            NoiseColour::White => white,
            NoiseColour::Pink => self.pink.process(white),
            NoiseColour::Brown => self.tilt.process(white),
        }
    }
}

/// A steady noise in a band, from the first sample to the end (under the
/// piece's common fade-in): white noise from a stream of its own, coloured,
/// then through a fourth-order Butterworth high-pass at the band's low edge
/// and a fourth-order Butterworth low-pass at its high edge (each 3 dB down
/// at its corner and 24.1 dB down an octave beyond it: an analogue
/// fourth-order Butterworth gives 1 / (1 + 2⁸) there, and the bilinear map
/// adds 0.6 dB an octave over a 2 kHz corner at 48 kHz). Made in
/// [`RecipeSource::new`], never grown.
struct NoiseLayer {
    low_hertz: f64,
    high_hertz: f64,
    /// Its RMS: a chord note's peak amplitude at full times its level.
    amplitude: f32,
    random: Rng,
    colouring: Colouring,
    high_pass: [Biquad; 2],
    low_pass: [Biquad; 2],
    /// The white noise's scale to RMS 1 within the band for its colour at
    /// that rate ([`noise_scale`]), and the rate its filters were tuned for.
    scale: f32,
    rate: f32,
}

impl NoiseLayer {
    /// The `index`th of the recipe's noises: its stream is the recipe's
    /// seed mixed with a constant and its place, so adding one leaves the
    /// chords, pings, swoosh and other noises as they were.
    fn new(noise: &Noise, index: usize, seed: u64) -> Self {
        Self {
            low_hertz: noise.low_hertz(),
            high_hertz: noise.high_hertz(),
            amplitude: VOICE_AMPLITUDE * 10f32.powf(noise.level_db() as f32 / 20.0),
            random: Rng::new(
                seed ^ 0x004E_4F49_5345 ^ (index as u64 + 1).wrapping_mul(0x9E37_79B9_7F4A_7C15),
            ),
            colouring: Colouring::new(noise.colour()),
            high_pass: [Biquad::default(); 2],
            low_pass: [Biquad::default(); 2],
            scale: 0.0,
            rate: 0.0,
        }
    }

    fn sample(&mut self, sample_rate: f32) -> f32 {
        if self.rate != sample_rate {
            self.rate = sample_rate;
            for (section, quality) in FOURTH_ORDER_BUTTERWORTH.iter().enumerate() {
                self.high_pass[section].tune_high_pass(self.low_hertz, sample_rate, *quality);
                self.low_pass[section].tune_low_pass(self.high_hertz, sample_rate, *quality);
            }
            self.colouring.tune(self.low_hertz, sample_rate);
            self.scale = noise_scale(
                self.colouring.colour,
                self.low_hertz,
                self.high_hertz,
                sample_rate as f64,
            ) as f32;
        }
        let mut banded = self
            .colouring
            .process(self.random.next_bipolar() * self.scale);
        for section in self.high_pass.iter_mut().chain(&mut self.low_pass) {
            banded = section.process(banded);
        }
        banded * self.amplitude
    }
}

/// The pedal: its notes, held from the first sample to the end, played by a
/// voice of its own. Made in [`RecipeSource::new`], never grown.
struct Pedalling {
    voice: Voice,
    /// Each voice's peak amplitude: a chord note's at full, times the pedal's
    /// level, shared among its voices.
    amplitude: f32,
    notes: [Note; MOST_PEDAL_NOTES],
    count: usize,
    /// Its own timbre, for its own brightness.
    table: Vec<f32>,
    /// Its drift and wander, from a stream of its own, so a recipe given a
    /// pedal keeps its chords exactly as before.
    random: Rng,
    /// The rate its notes' choice of timbre or sine was made for.
    rate: f32,
    /// Its own low-pass, when its voice has a cutoff, and the rate tuned for.
    filter: Biquad,
    filter_rate: f32,
}

impl Pedalling {
    fn new(pedal: &atrium_recipe::Pedal, seed: u64) -> Self {
        let voice = *pedal.voice();
        let mut random = Rng::new(seed ^ 0x0050_4544_414C);
        let mut notes = [Note::default(); MOST_PEDAL_NOTES];
        let count = pedal.notes().len().min(MOST_PEDAL_NOTES);
        for (note, frequency) in notes.iter_mut().zip(pedal.notes()) {
            // Whether it is too high for the timbre is settled at the first
            // sample, when the rate is known.
            *note = place_note(*frequency, false, f64::INFINITY, &voice, None, &mut random);
            move_note(note, &voice, 0.0, &mut random);
        }
        Self {
            voice,
            amplitude: VOICE_AMPLITUDE * 10f32.powf(pedal.level_db() as f32 / 20.0)
                / voice.voices as f32,
            notes,
            count,
            table: timbre(voice.brightness),
            random,
            rate: 0.0,
            filter: Biquad::default(),
            filter_rate: 0.0,
        }
    }

    /// Move each voice's drift and each note's wander on by `seconds`.
    fn control(&mut self, seconds: f32) {
        for note in self.notes.iter_mut().take(self.count) {
            move_note(note, &self.voice, seconds, &mut self.random);
        }
    }

    /// Its notes now, through its own cutoff when it has one: always at
    /// full, never turning with the chords.
    fn sample(&mut self, sine: &[f32], step: f64, sample_rate: f32) -> f32 {
        if self.rate != sample_rate {
            self.rate = sample_rate;
            let ceiling = 0.45 * sample_rate as f64;
            for note in &mut self.notes {
                note.pure = note.frequency * HARMONICS as f64 > ceiling;
            }
        }
        let mut sum = 0.0;
        for note in self.notes.iter_mut().take(self.count) {
            let table = if note.pure { sine } else { &self.table };
            let mut sample = 0.0;
            for side in 0..self.voice.voices {
                sample += read(table, note.phases[side]);
                note.phases[side] =
                    (note.phases[side] + note.frequency * note.ratios[side] * step).fract();
            }
            sum += sample * note.gain * self.amplitude;
        }
        if let Some(corner) = self.voice.cutoff_hertz {
            if self.filter_rate != sample_rate {
                self.filter_rate = sample_rate;
                self.filter.tune_low_pass(corner, sample_rate, BUTTERWORTH);
            }
            sum = self.filter.process(sum);
        }
        sum
    }
}

/// A note of `frequency` played by `voice`: each of its voices with its own
/// greatest drift, its drift's first move and a phase out of step; then its
/// delay within the chord (drawn from `stagger` when there is one) and its
/// level wander's first move, in that order from `random`. A note whose
/// eighth harmonic is over `ceiling` (Hz) plays a pure sine.
fn place_note(
    frequency: f64,
    colour: bool,
    ceiling: f64,
    voice: &Voice,
    stagger: Option<Span>,
    random: &mut Rng,
) -> Note {
    let (drift_shortest, drift_longest) = (
        voice.drift_seconds.low() as f32,
        voice.drift_seconds.high() as f32,
    );
    let mut drift_cents = [0.0; MOST_VOICES];
    let mut drift = [Wander::default(); MOST_VOICES];
    let mut phases = [0.0; MOST_VOICES];
    for side in 0..voice.voices {
        drift_cents[side] = voice.drift_cents.at(random.next_f32() as f64) as f32;
        drift[side] = Wander::new(random, drift_shortest, drift_longest);
        // Voices out of step, so a chord does not start with every wave at
        // its peak together.
        phases[side] = random.next_f32() as f64;
    }
    Note {
        frequency,
        colour,
        pure: frequency * HARMONICS as f64 > ceiling,
        delay: stagger.map_or(0.0, |stagger| stagger.at(random.next_f32() as f64)),
        phases,
        ratios: [1.0; MOST_VOICES],
        drift_cents,
        drift,
        wander: Wander::new(
            random,
            voice.wander_seconds.low() as f32,
            voice.wander_seconds.high() as f32,
        ),
        gain: 1.0,
    }
}

/// Move a note's voices' drift and its level wander on by `seconds`.
fn move_note(note: &mut Note, voice: &Voice, seconds: f32, random: &mut Rng) {
    let (drift_shortest, drift_longest) = (
        voice.drift_seconds.low() as f32,
        voice.drift_seconds.high() as f32,
    );
    let (wander_shortest, wander_longest) = (
        voice.wander_seconds.low() as f32,
        voice.wander_seconds.high() as f32,
    );
    for side in 0..voice.voices {
        // Spread evenly from −detune to +detune: two voices at the two ends,
        // three with one on the note, and so on.
        let detune = if voice.voices == 1 {
            0.0
        } else {
            voice.detune_cents * (2.0 * side as f64 / (voice.voices - 1) as f64 - 1.0)
        };
        let drift = note.drift[side].step(seconds, random, drift_shortest, drift_longest)
            * note.drift_cents[side];
        note.ratios[side] = 2f64.powf((detune + drift as f64) / 1200.0);
    }
    let wander = note
        .wander
        .step(seconds, random, wander_shortest, wander_longest);
    note.gain = 10f32.powf(voice.wander_db as f32 * wander / 20.0);
}

/// A chord sounding: its turn and its notes.
#[derive(Clone, Copy, Debug, Default)]
struct Sounding {
    active: bool,
    turn: Turn,
    /// Its colour notes' gain: its own colour level.
    colour_gain: f32,
    /// Every note's gain: its own level plus its section's, 1 when neither
    /// names one.
    chord_gain: f32,
    /// Its section's timbre (an index into [`RecipeSource::tables`]) and
    /// low-pass ([`RecipeSource::filters`]), kept for as long as it rings:
    /// a join between two sections is two chords each in its own colour.
    table: usize,
    filter: usize,
    notes: [Note; MOST_NOTES],
    count: usize,
}

impl Turn {
    /// The level at `time` (s) of a note beginning `delay` after the chord: 0
    /// before it, rising over the chord's swell in (at least
    /// [`SHORTEST_NOTE_RISE`]), 1 while the chord holds, falling over its swell
    /// out once the next chord arrives. Every note leaves together; they
    /// arrive one by one.
    fn envelope(&self, time: f64, delay: f64) -> f64 {
        let since = time - self.at;
        let rising_since = since - delay;
        if rising_since < 0.0 {
            return 0.0;
        }
        let rise = self.swell_in.max(SHORTEST_NOTE_RISE);
        let rising = if rising_since < rise {
            0.5 - 0.5 * (std::f64::consts::PI * rising_since / rise).cos()
        } else {
            1.0
        };
        let fading = since - self.hold;
        if fading <= 0.0 {
            return rising;
        }
        if self.swell_out <= 0.0 || fading >= self.swell_out {
            return 0.0;
        }
        rising * (0.5 + 0.5 * (std::f64::consts::PI * fading / self.swell_out).cos())
    }

    fn ended(&self, time: f64) -> bool {
        time - self.at >= self.hold + self.swell_out
    }
}

/// One chord of the recipe as the voice holds it.
struct ChordNotes {
    notes: Vec<f64>,
    colour: Vec<f64>,
    colour_gain: f32,
    /// The chord's own level (dB), its section's added when it begins.
    level_db: f32,
}

/// How a section's chords sound: which timbre, which low-pass, how much
/// louder. Made in [`RecipeSource::new`] from the recipe's section voices.
#[derive(Clone, Copy, Debug)]
struct Place {
    table: usize,
    filter: usize,
    level_db: f32,
}

/// The low-pass of one cutoff, a filter for each of the two layers the
/// chords sound in. Every chord with this cutoff is summed into `input`
/// before it, so the chords of one cutoff are filtered together (one filter
/// for a recipe whose sections set none) and a chord of another cutoff
/// stays out of it: during a join each chord is warm as its own section
/// says, and nothing is retuned under a sounding chord.
struct LowPass {
    /// The corner (Hz); none passes the sound as it is.
    corner_hertz: Option<f64>,
    /// The layers' samples this sample, not yet filtered.
    input: [f32; 2],
    filters: [Biquad; 2],
    rate: f32,
}

impl LowPass {
    fn new(corner_hertz: Option<f64>) -> Self {
        Self {
            corner_hertz,
            input: [0.0; 2],
            filters: [Biquad::default(); 2],
            rate: 0.0,
        }
    }

    /// The layers' sum this sample through the corner, and `input` cleared
    /// for the next.
    fn process(&mut self, sample_rate: f32) -> [f32; 2] {
        let mut layers = std::mem::take(&mut self.input);
        if let Some(corner) = self.corner_hertz {
            if self.rate != sample_rate {
                self.rate = sample_rate;
                for filter in &mut self.filters {
                    filter.tune_low_pass(corner, sample_rate, BUTTERWORTH);
                }
            }
            for (layer, filter) in layers.iter_mut().zip(&mut self.filters) {
                *layer = filter.process(*layer);
            }
        }
        layers
    }
}

pub struct RecipeSource {
    position: Vec3,
    /// Each chord's notes and colour notes (Hz), its colour gain and its own
    /// gain, copied from the recipe.
    chords: Vec<ChordNotes>,
    voice: Voice,
    stagger: Span,
    master_gain: f32,
    /// How each section's chords sound, by section index; empty for a recipe
    /// without sections, whose chords sound as the recipe's voice.
    places: Vec<Place>,
    /// Each timbre the chords sound in, one for each distinct brightness
    /// (the recipe's first), and each low-pass, one for each distinct cutoff
    /// (the recipe's first); a section is given an index into each.
    tables: Vec<Vec<f32>>,
    filters: Vec<LowPass>,
    /// Each kind of ping, its planner and its next ping; made here, never
    /// grown.
    pings: Vec<(Pings, PingPlanner, PingEvent)>,
    ringing: [Ping; MOST_PINGS],
    swoosh: Option<(Swoosh, SwooshPlanner, SwooshEvent)>,
    swelling: Swelling,
    /// The swoosh's band: a high-pass and a low-pass, and the rate tuned for.
    band: [Biquad; 2],
    band_rate: f32,
    /// The swoosh's colour, and its noise's scale to RMS 1 within the band
    /// for its colour at that rate.
    colouring: Colouring,
    swoosh_scale: f32,
    /// Its steady noises, each a layer, in the order written.
    noises: Vec<NoiseLayer>,
    /// Its crackles, each a layer, in the order written (after the noises).
    crackles: Vec<CrackleLayer>,
    planner: Planner,
    /// The next chord's turn; none once a chord holds for good.
    upcoming: Option<ChordEvent>,
    /// The section of the latest chord turn begun: the place a section's own
    /// kinds of ping are heard in. None before the first turn, and for a
    /// recipe without sections.
    section: Option<usize>,
    sounding: [Sounding; MOST_SOUNDING],
    pedal: Option<Pedalling>,
    sine: Vec<f32>,
    random: Rng,
    /// The swoosh's noise, from its own stream, so a recipe given a swoosh
    /// keeps its chords' drift and wander exactly as before.
    noise: Rng,
    time: f64,
    control_countdown: u32,
}

/// The index of `value` in `known`, added when it is not there: for the
/// brightnesses and cutoffs the sections share.
fn index_or_push<T: PartialEq>(known: &mut Vec<T>, value: T) -> usize {
    known
        .iter()
        .position(|seen| *seen == value)
        .unwrap_or_else(|| {
            known.push(value);
            known.len() - 1
        })
}

impl RecipeSource {
    pub fn new(position: Vec3, recipe: &Recipe, master_gain: f32, seed: u64) -> Self {
        let mut planner = Planner::new(recipe, seed);
        let upcoming = planner.next();
        let voice = *recipe.voice();
        // Compared as bits: a brightness or a cutoff is shared by sections
        // that wrote the same number, and 0.0 is not -0.0 here.
        let mut brightnesses = vec![voice.brightness.to_bits()];
        let mut cutoffs = vec![voice.cutoff_hertz.map(f64::to_bits)];
        let places = recipe
            .section_voices()
            .map(|section| Place {
                table: index_or_push(&mut brightnesses, section.brightness.to_bits()),
                filter: index_or_push(&mut cutoffs, section.cutoff_hertz.map(f64::to_bits)),
                level_db: section.level_db as f32,
            })
            .collect();
        Self {
            position,
            chords: recipe
                .chords()
                .iter()
                .map(|chord| ChordNotes {
                    notes: chord.notes().to_vec(),
                    colour: chord.colour().to_vec(),
                    colour_gain: 10f32.powf(chord.colour_level_db() as f32 / 20.0),
                    level_db: chord.level_db() as f32,
                })
                .collect(),
            places,
            tables: brightnesses
                .iter()
                .map(|bits| timbre(f64::from_bits(*bits)))
                .collect(),
            filters: cutoffs
                .iter()
                .map(|bits| LowPass::new(bits.map(f64::from_bits)))
                .collect(),
            voice,
            stagger: recipe.swell_stagger(),
            pings: recipe
                .pings()
                .iter()
                .map(|pings| {
                    let mut planner = PingPlanner::new(pings, seed);
                    let first = planner.next().expect("a planner never ends");
                    (*pings, planner, first)
                })
                .collect(),
            ringing: [Ping::default(); MOST_PINGS],
            swoosh: recipe.swoosh().map(|swoosh| {
                let mut planner = SwooshPlanner::new(swoosh, seed);
                let first = planner.next().expect("a planner never ends");
                (*swoosh, planner, first)
            }),
            swelling: Swelling::default(),
            band: [Biquad::default(); 2],
            band_rate: 0.0,
            colouring: Colouring::new(
                recipe
                    .swoosh()
                    .map_or(NoiseColour::White, |swoosh| swoosh.colour),
            ),
            swoosh_scale: 0.0,
            noises: recipe
                .noises()
                .iter()
                .enumerate()
                .map(|(index, noise)| NoiseLayer::new(noise, index, seed))
                .collect(),
            crackles: recipe
                .crackles()
                .iter()
                .map(|crackle| CrackleLayer::new(crackle, seed))
                .collect(),
            master_gain: if master_gain.is_finite() {
                master_gain.max(0.0)
            } else {
                1.0
            },
            planner,
            upcoming,
            section: None,
            sounding: [Sounding::default(); MOST_SOUNDING],
            pedal: recipe.pedal().map(|pedal| Pedalling::new(pedal, seed)),
            sine: (0..TABLE_SIZE)
                .map(|index| {
                    (std::f64::consts::TAU * index as f64 / TABLE_SIZE as f64).sin() as f32
                })
                .collect(),
            random: Rng::new(seed ^ 0x5EED_C40D),
            noise: Rng::new(seed ^ 0x0000_5A5A_7E15),
            time: 0.0,
            control_countdown: 0,
        }
    }

    /// The chord whose turn has come starts sounding, in a free place or in
    /// the place of the one furthest into its fade.
    fn begin(&mut self, turn: ChordEvent, sample_rate: f32) {
        self.section = turn.section;
        let slot = self
            .sounding
            .iter()
            .position(|sounding| !sounding.active)
            .unwrap_or_else(|| {
                (0..MOST_SOUNDING)
                    .min_by(|&a, &b| {
                        let end = |s: &Sounding| s.turn.at + s.turn.hold;
                        end(&self.sounding[a]).total_cmp(&end(&self.sounding[b]))
                    })
                    .unwrap_or(0)
            });
        // A chord of a recipe without sections sounds as the recipe's voice.
        let place = turn
            .section
            .and_then(|section| self.places.get(section))
            .copied()
            .unwrap_or(Place {
                table: 0,
                filter: 0,
                level_db: 0.0,
            });
        let ChordNotes {
            notes,
            colour,
            colour_gain,
            level_db,
        } = &self.chords[turn.chord];
        let colour_gain = *colour_gain;
        let chord_gain = 10f32.powf((*level_db + place.level_db) / 20.0);
        let ceiling = 0.45 * sample_rate as f64;
        let voice = self.voice;
        let stagger = self.stagger;
        let random = &mut self.random;
        let mut count = 0;
        let mut placed = [Note::default(); MOST_NOTES];
        for (frequency, is_colour) in notes
            .iter()
            .map(|frequency| (*frequency, false))
            .chain(colour.iter().map(|frequency| (*frequency, true)))
            .take(MOST_NOTES)
        {
            placed[count] =
                place_note(frequency, is_colour, ceiling, &voice, Some(stagger), random);
            count += 1;
        }
        self.sounding[slot] = Sounding {
            active: true,
            colour_gain,
            chord_gain,
            table: place.table,
            filter: place.filter,
            turn: Turn {
                at: turn.at,
                hold: turn.hold,
                swell_in: turn.swell_in,
                swell_out: turn.swell_out,
            },
            notes: placed,
            count,
        };
        // Its drift and wander from the first sample, not after a control step.
        self.control(slot, 0.0);
    }

    /// Move each voice's drift and each note's wander on by `seconds`.
    fn control(&mut self, slot: usize, seconds: f32) {
        let voice = self.voice;
        let random = &mut self.random;
        let sounding = &mut self.sounding[slot];
        for note in sounding.notes.iter_mut().take(sounding.count) {
            move_note(note, &voice, seconds, random);
        }
    }
}

impl RecipeSource {
    /// The place of the chord most recently arrived and still sounding,
    /// whose notes and colour notes a ping chooses from.
    fn latest_chord(&self) -> Option<usize> {
        (0..MOST_SOUNDING)
            .filter(|&slot| {
                let sounding = &self.sounding[slot];
                sounding.active && sounding.turn.at <= self.time
            })
            .max_by(|&a, &b| {
                self.sounding[a]
                    .turn
                    .at
                    .total_cmp(&self.sounding[b].turn.at)
            })
    }

    /// A ping of this kind strikes a note of the latest chord, moved by
    /// octaves into the kind's range, or one of the kind's own notes, in the
    /// quietest (or a free) place.
    fn strike(&mut self, pings: &Pings, due: &PingEvent) {
        let frequency = match pings.notes {
            PingNotes::List(list) => list.pick(due.choice),
            PingNotes::Range {
                low_hertz,
                high_hertz,
            } => {
                let Some(slot) = self.latest_chord() else {
                    return;
                };
                let sounding = &self.sounding[slot];
                if sounding.count == 0 {
                    return;
                }
                let pick = ((due.choice * sounding.count as f64) as usize).min(sounding.count - 1);
                ping_octave(
                    sounding.notes[pick].frequency,
                    low_hertz,
                    high_hertz,
                    due.octave_choice,
                )
            }
        };
        let place = (0..MOST_PINGS)
            .min_by(|&a, &b| {
                let level = |ping: &Ping| if ping.active { ping.loudness() } else { -1.0 };
                level(&self.ringing[a]).total_cmp(&level(&self.ringing[b]))
            })
            .unwrap_or(0);
        // The tail's two voices of amplitude a beat; over the beat they hold
        // a power of a² (a²/2 each), against the strike's sine at its peak,
        // A²/2. So a = A · 10^(level/20) / √2.
        let (tail_gain, tail_ring, tail_ratio) = match (pings.tail, due.tail_ring) {
            (Some(tail), Some(ring)) => (
                10f32.powf(tail.level_db as f32 / 20.0) * std::f32::consts::FRAC_1_SQRT_2,
                ring,
                2f64.powf(tail.detune_cents / 1200.0),
            ),
            _ => (0.0, 1.0, 1.0),
        };
        let mut partial_ratios = [0.0; MOST_PARTIALS];
        let mut partial_gains = [0.0; MOST_PARTIALS];
        for (at, partial) in pings.partials().iter().enumerate() {
            partial_ratios[at] = partial.ratio;
            partial_gains[at] = 10f32.powf(partial.level_db as f32 / 20.0);
        }
        self.ringing[place] = Ping {
            active: true,
            amplitude: VOICE_AMPLITUDE * 10f32.powf(due.level_db as f32 / 20.0),
            frequency,
            phase: 0.0,
            age: 0.0,
            ring: due.ring,
            partial_count: pings.partials().len(),
            partial_ratios,
            partial_gains,
            partial_offsets: [0.0; MOST_PARTIALS],
            tail_gain,
            tail_ring,
            tail_ratio,
            // Half a cycle off the note's: the two tail voices cancel at the
            // strike, so its peak is the strike's own, and the tail swells in
            // over a quarter of its beat.
            tail_phase: 0.5,
        };
    }

    /// The pings due, of every kind, strike; then the ringing ones sound.
    fn ping_sample(&mut self, step: f64) -> f32 {
        for kind in 0..self.pings.len() {
            while self.pings[kind].2.at <= self.time {
                let (pings, planner, upcoming) = &mut self.pings[kind];
                let (pings, due) = (*pings, *upcoming);
                *upcoming = planner.next().expect("a planner never ends");
                // A section's own kind is skipped, not moved, while another
                // section plays: its planner has drawn on all the same.
                if pings.plays_in(self.section) {
                    self.strike(&pings, &due);
                }
            }
        }
        let mut sum = 0.0;
        for ping in self.ringing.iter_mut().filter(|ping| ping.active) {
            let (strike, tail) = ping.levels();
            let note = read(&self.sine, ping.phase);
            let mut sample = strike * note;
            for partial in 0..ping.partial_count {
                let ratio = ping.partial_ratios[partial];
                // At or over the rate's Nyquist it would alias: silent.
                if ping.frequency * ratio * step < 0.5 {
                    let phase = (ratio * ping.phase + ping.partial_offsets[partial]).fract();
                    sample += strike * ping.partial_gains[partial] * read(&self.sine, phase);
                }
            }
            if ping.tail_gain > 0.0 {
                sample += tail * ping.tail_gain * (note + read(&self.sine, ping.tail_phase));
                ping.tail_phase =
                    (ping.tail_phase + ping.frequency * ping.tail_ratio * step).fract();
            }
            sum += ping.amplitude * sample;
            let advanced = ping.phase + ping.frequency * step;
            if advanced >= 1.0 {
                for partial in 0..ping.partial_count {
                    ping.partial_offsets[partial] =
                        (ping.partial_offsets[partial] + ping.partial_ratios[partial]).fract();
                }
            }
            ping.phase = advanced.fract();
            ping.age += step;
            if ping.over() {
                ping.active = false;
            }
        }
        sum
    }

    /// The swoosh due begins to swell; then its noise, in its band, sounds.
    fn swoosh_sample(&mut self, sample_rate: f32) -> f32 {
        let Some((swoosh, planner, upcoming)) = &mut self.swoosh else {
            return 0.0;
        };
        let swoosh = *swoosh;
        if upcoming.at <= self.time {
            self.swelling = Swelling {
                active: true,
                at: upcoming.at,
                rise: upcoming.rise,
                fall: upcoming.fall,
            };
            *upcoming = planner.next().expect("a planner never ends");
        }
        if self.band_rate != sample_rate {
            self.band_rate = sample_rate;
            self.band[0].tune_high_pass(swoosh.low_hertz, sample_rate, BUTTERWORTH);
            self.band[1].tune_low_pass(swoosh.high_hertz, sample_rate, BUTTERWORTH);
            self.colouring.tune(swoosh.low_hertz, sample_rate);
            self.swoosh_scale = noise_scale(
                swoosh.colour,
                swoosh.low_hertz,
                swoosh.high_hertz,
                sample_rate as f64,
            ) as f32;
        }
        let noise = self
            .colouring
            .process(self.noise.next_bipolar() * self.swoosh_scale);
        let above_low = self.band[0].process(noise);
        let banded = self.band[1].process(above_low);
        if !self.swelling.active {
            return 0.0;
        }
        let level = self.swelling.level(self.time) as f32;
        if self.time - self.swelling.at >= self.swelling.rise + self.swelling.fall {
            self.swelling.active = false;
        }
        banded * level * VOICE_AMPLITUDE * 10f32.powf(swoosh.level_db as f32 / 20.0)
    }
}

/// A brown noise's one-pole low-pass corner: an octave under its band's
/// low edge, so across the band its power per hertz, ∝ 1/(1 + (f/corner)²),
/// is within 1 dB of 1/f² (an octave's power falls 2.6 dB from the low edge
/// to the next octave, 3.0 dB for 1/f²). At the edge itself the first octave
/// would fall only 1.7 dB.
fn brown_tilt_corner(low_hertz: f64) -> f64 {
    0.5 * low_hertz
}

/// The white noise's scale to an RMS of 1 within a band from `low_hertz` to
/// `high_hertz`, once coloured, whatever its colour and the rate, so a
/// `level` means the same for white, pink and brown and for any band: a
/// swoosh's and a noise layer's. The band runs from its low edge to its high
/// one or 0.45 of the rate, where the band's low-pass is held (the same
/// clamp as [`Biquad::tune_low_pass`]). "Within the band" is between its
/// edges as the colour lays it there, before the band's skirts.
///
/// Uniform noise in [−1, 1] has a power of 1/3, spread evenly over
/// ω = 0 … π (radians per sample). White: the band holds
/// (ω_high − ω_low) / π of it, so scale² = 3π / (ω_high − ω_low), which is
/// 3 · (rate / 2) / (high − low).
///
/// Brown: the tilt is a one-pole low-pass y += α (x − y), β = 1 − α =
/// e^(−2π corner / rate), whose power gain is α² / (1 + β² − 2β cos ω). Its
/// integral is ∫ dω / (1 + β² − 2β cos ω) = 2 / (1 − β²) · atan(K tan(ω/2)),
/// K = (1 + β) / (1 − β) (`pole_ratio`), so the band holds
/// α² · 2 / (1 − β²) · [atan(K tan(ω/2))] from ω_low to ω_high, over π, of the
/// noise's power, and scale² = 3π (1 − β²) / (2 α² [atan(K tan(ω/2))]).
/// (With β = 0 this is white's: K = 1 and the bracket (ω_high − ω_low) / 2.)
/// This is the digital filter's own response: near the top it falls less
/// than the analogue 1/(1 + (f/corner)²) (at 17.8 kHz with a 900 Hz corner,
/// 2.5 dB less at 44.1 kHz, 2.1 dB at 48 kHz), and the band's share is
/// computed for what it does.
///
/// Pink: Kellet's filter has a power gain |H(ω)|² = P/ω within −0.02 to
/// +0.04 dB from 40 Hz to 0.45 of the rate, P one constant
/// ([`KelletPinkFilter`]). Then ∫ |H|² dω from ω_low to ω_high is
/// P · ln(ω_high / ω_low), and P is read at the band's middle, ω_middle =
/// √(ω_low ω_high): P = ω_middle · |H(ω_middle)|². So scale² =
/// 3π / (ω_middle |H(ω_middle)|² ln(ω_high / ω_low)): within 0.03 dB of the
/// filter's exact integral for every band from 20 Hz to 20 kHz tried at
/// 44.1, 48 and 96 kHz (150–260 Hz, 500–2000 Hz, 1.5–9 kHz, 3.6–17.8 kHz
/// and 20 Hz–20 kHz).
fn noise_scale(colour: NoiseColour, low_hertz: f64, high_hertz: f64, sample_rate: f64) -> f64 {
    let top = high_hertz.min(0.45 * sample_rate);
    let bottom = low_hertz.min(top);
    let radians = |hertz: f64| std::f64::consts::TAU * hertz / sample_rate;
    let (omega_low, omega_high) = (radians(bottom), radians(top));
    let share = match colour {
        NoiseColour::White => omega_high - omega_low,
        NoiseColour::Brown => {
            let beta = (-radians(brown_tilt_corner(low_hertz))).exp();
            let alpha = 1.0 - beta;
            let pole_ratio = (1.0 + beta) / (1.0 - beta);
            let integral = |omega: f64| (pole_ratio * (0.5 * omega).tan()).atan();
            alpha * alpha * 2.0 / (1.0 - beta * beta) * (integral(omega_high) - integral(omega_low))
        }
        NoiseColour::Pink => {
            let omega_middle = (omega_low * omega_high).sqrt();
            omega_middle
                * KelletPinkFilter::power_gain(omega_middle)
                * (omega_high / omega_low.max(f64::MIN_POSITIVE)).ln()
        }
    };
    (3.0 * std::f64::consts::PI / share.max(f64::MIN_POSITIVE)).sqrt()
}

/// One cycle of the timbre: harmonics 1 to 8 at k^−(2 − brightness), so 0 is
/// soft (1/k², nearly a triangle's balance) and 1 bright (1/k, a saw's),
/// scaled to a peak of 1.
fn timbre(brightness: f64) -> Vec<f32> {
    let exponent = 2.0 - brightness.clamp(0.0, 1.0);
    let mut table: Vec<f64> = (0..TABLE_SIZE)
        .map(|index| {
            let phase = std::f64::consts::TAU * index as f64 / TABLE_SIZE as f64;
            (1..=HARMONICS)
                .map(|harmonic| (harmonic as f64 * phase).sin() / (harmonic as f64).powf(exponent))
                .sum()
        })
        .collect();
    let peak = table
        .iter()
        .fold(0.0f64, |peak, value| peak.max(value.abs()));
    if peak > 0.0 {
        table.iter_mut().for_each(|value| *value /= peak);
    }
    table.into_iter().map(|value| value as f32).collect()
}

fn read(table: &[f32], phase: f64) -> f32 {
    let position = phase * TABLE_SIZE as f64;
    let index = position as usize % TABLE_SIZE;
    let next = (index + 1) % TABLE_SIZE;
    let share = (position - position.floor()) as f32;
    table[index] + (table[next] - table[index]) * share
}

impl SoundSource for RecipeSource {
    fn next_sample(&mut self, sample_rate: f32) -> f32 {
        self.next_mixed(sample_rate, &mut LayerMix::untouched())
    }

    fn layer_count(&self) -> usize {
        2 + usize::from(self.pedal.is_some())
            + usize::from(!self.pings.is_empty())
            + usize::from(self.swoosh.is_some())
            + self.noises.len()
            + self.crackles.len()
    }

    /// The sum of its stems, in layer order: one code path for the whole
    /// sound and for its layers placed apart.
    fn next_mixed(&mut self, sample_rate: f32, mix: &mut LayerMix) -> f32 {
        let mut stems = [0.0f32; MOST_LAYERS];
        self.next_stems(sample_rate, mix, &mut stems);
        stems[..self.layer_count()]
            .iter()
            .fold(0.0, |sum, stem| sum + stem)
    }

    /// Its layers end in gains (the onset and the master gain), so each is
    /// heard as it is weighed times those.
    fn layers_separable(&self) -> bool {
        true
    }

    fn next_stems(
        &mut self,
        sample_rate: f32,
        mix: &mut LayerMix,
        stems: &mut [f32; MOST_LAYERS],
    ) -> bool {
        while let Some(turn) = self.upcoming.filter(|turn| self.time >= turn.at) {
            self.upcoming = self.planner.next();
            self.begin(turn, sample_rate);
        }
        if self.control_countdown == 0 {
            self.control_countdown = CONTROL_SAMPLES;
            let seconds = CONTROL_SAMPLES as f32 / sample_rate;
            for slot in 0..MOST_SOUNDING {
                if self.sounding[slot].active {
                    self.control(slot, seconds);
                }
            }
            if let Some(pedal) = &mut self.pedal {
                pedal.control(seconds);
            }
        }
        self.control_countdown -= 1;

        let step = 1.0 / sample_rate as f64;
        let voices = self.voice.voices;
        let voice_amplitude = VOICE_AMPLITUDE / voices as f32;
        for sounding in self.sounding.iter_mut().filter(|sounding| sounding.active) {
            if sounding.turn.ended(self.time) {
                sounding.active = false;
                continue;
            }
            let (time, turn) = (self.time, sounding.turn);
            for note in sounding.notes.iter_mut().take(sounding.count) {
                let envelope = turn.envelope(time, note.delay) as f32;
                if envelope <= 0.0 {
                    // Not yet begun, or gone: its phases wait.
                    continue;
                }
                let table = if note.pure {
                    &self.sine
                } else {
                    &self.tables[sounding.table]
                };
                let mut sample = 0.0;
                for side in 0..voices {
                    sample += read(table, note.phases[side]);
                    note.phases[side] =
                        (note.phases[side] + note.frequency * note.ratios[side] * step).fract();
                }
                let level = envelope * note.gain * voice_amplitude * sounding.chord_gain;
                let input = &mut self.filters[sounding.filter].input;
                if note.colour {
                    input[COLOUR_LAYER] += sample * level * sounding.colour_gain;
                } else {
                    input[CHORDS_LAYER] += sample * level;
                }
            }
        }
        let onset = if self.time < ONSET_SECONDS {
            (0.5 - 0.5 * (std::f64::consts::PI * self.time / ONSET_SECONDS).cos()) as f32
        } else {
            1.0
        };
        // Each cutoff's chords through its own low-pass, then together; a
        // recipe with one cutoff is one filter, as it always was.
        let mut filters = self.filters.iter_mut();
        let mut layers = filters
            .next()
            .map_or([0.0; 2], |filter| filter.process(sample_rate));
        for filter in filters {
            let more = filter.process(sample_rate);
            layers[CHORDS_LAYER] += more[CHORDS_LAYER];
            layers[COLOUR_LAYER] += more[COLOUR_LAYER];
        }
        let mut all = [0.0f32; MOST_LAYERS];
        all[CHORDS_LAYER] = layers[CHORDS_LAYER];
        all[COLOUR_LAYER] = layers[COLOUR_LAYER];
        let mut count = 2;
        if let Some(pedal) = &mut self.pedal {
            all[count] = pedal.sample(&self.sine, step, sample_rate);
            count += 1;
        }
        if !self.pings.is_empty() {
            all[count] = self.ping_sample(step);
            count += 1;
        }
        if self.swoosh.is_some() {
            all[count] = self.swoosh_sample(sample_rate);
            count += 1;
        }
        for noise in &mut self.noises {
            all[count] = noise.sample(sample_rate);
            count += 1;
        }
        for crackle in &mut self.crackles {
            all[count] = crackle.sample(self.time, sample_rate);
            count += 1;
        }
        self.time += step;
        mix.weigh(0, &all[..count], &mut stems[..count]);
        let gain = onset * self.master_gain;
        for stem in &mut stems[..count] {
            *stem *= gain;
        }
        true
    }

    fn position(&self) -> Vec3 {
        self.position
    }

    /// Heard all round, like the focus tone: music to sit in. A scene's
    /// `shape.ambient: false` makes it a point.
    fn emitter_kind(&self) -> EmitterKind {
        EmitterKind::Field
    }

    // Everything advances on the sample clock above.
    fn tick(&mut self, _dt: f32) {}
}

#[cfg(test)]
mod tests;
