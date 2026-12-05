//! The recipe as a preset writes it ([`RecipeDef`]) and as it plays
//! ([`Recipe`]): checked, every note in hertz, every name a chord's index.

use std::collections::BTreeMap;

use serde::de::IgnoredAny;
use serde::Deserialize;

use crate::crackle::{Crackle, CrackleDef};
use crate::events::{level, one_value, Pings, PingsDef, Swoosh, SwooshDef};
use crate::noise::{Noise, NoiseDef, BUILT_IN_LAYERS};
use crate::note;
use crate::sections::{self, SectionDef, SectionVoice, Sections};
use crate::span::{Span, SpanDef};
use crate::RecipeError;

/// The most notes, colour notes included, one chord may have: what the
/// engine's voice holds room for.
pub const MOST_NOTES: usize = 12;

/// The most voices one note may have: what the engine's voice holds room for.
pub const MOST_VOICES: usize = 6;

/// The most notes a pedal may hold: what the engine's voice holds room for,
/// apart from the chords' (so a pedal never takes a chord note's place).
/// The references' pedals are one note each (E2, C2); four leave room for a
/// root with its fifth and octaves.
pub const MOST_PEDAL_NOTES: usize = 4;

/// The most layers a recipe may hand its sound over in, built-in, noise and
/// crackle together: the engine's `atrium_core::layers::MOST_LAYERS`, which
/// the engine's voice checks this against when it is compiled. The built-in
/// layers are at most five, so a recipe with all of them has room for three
/// noises or crackles.
pub const MOST_LAYERS: usize = 8;

const DEFAULT_A4_HERTZ: f64 = 440.0;
const DEFAULT_HOLD_SECONDS: f64 = 14.0;
const DEFAULT_SWELL_IN_SECONDS: f64 = 3.0;
const DEFAULT_SWELL_OUT_SECONDS: f64 = 8.0;
/// Calm's colour notes sit about 10 dB under its chords.
const DEFAULT_COLOUR_LEVEL_DB: f64 = -10.0;
/// A chord at the level its notes are written for, unless it says otherwise.
const DEFAULT_CHORD_LEVEL_DB: f64 = 0.0;
/// A pedal note as loud as a chord note at full, unless it says otherwise.
const DEFAULT_PEDAL_LEVEL_DB: f64 = 0.0;
/// One move of a voice's pitch drift: slow enough to be a living pitch, not
/// a vibrato.
const DEFAULT_DRIFT_SECONDS: (f64, f64) = (4.0, 12.0);

/// A recipe as a preset writes it. Every field may be left out but the
/// chords; see `docs/recipe-design.md`.
///
/// ```yaml
/// chords:
///   - { name: D, notes: [D2, A2, D3, A3, D4], colour: [E4, F4] }
///   - { name: C, notes: [G2, C3, G3, C4], colour: [D4, F4], level: 2.5 }
/// change: alternate
/// hold: 12..16 s
/// swell: { in: 0.5..6 s, out: 5..24 s }
/// voice: { voices: 2, detune: 27 cents, drift: 2..11 cents }
/// ```
#[derive(Deserialize, Clone, Debug, Default, PartialEq)]
pub struct RecipeDef {
    /// The frequency of A4: `A = 449 Hz`. 440 Hz when left out.
    #[serde(default)]
    tuning: Option<String>,
    #[serde(default)]
    voice: Option<VoiceDef>,
    #[serde(default)]
    chords: Vec<ChordDef>,
    /// The chord it begins with; the first written when left out. With
    /// `sections`, the section it begins with.
    #[serde(default)]
    start: Option<String>,
    #[serde(default)]
    change: Option<ChangeDef>,
    /// Parts of the piece that take turns, each with chords and a change of
    /// its own (instead of `change`).
    #[serde(default)]
    sections: Vec<SectionDef>,
    /// How one section follows another, as `change` does for chords.
    #[serde(default)]
    section_change: Option<ChangeDef>,
    #[serde(default)]
    hold: Option<HoldDef>,
    #[serde(default)]
    swell: Option<SwellDef>,
    /// How far under the chord its colour notes sound (dB).
    #[serde(default)]
    colour_level: Option<f64>,
    /// Struck notes on top, of one or more kinds (lower, higher, ...).
    #[serde(default)]
    pings: Vec<PingsDef>,
    /// A soft swell of noise now and then.
    #[serde(default)]
    swoosh: Option<SwooshDef>,
    /// Notes held from the first sample to the end, under the chords.
    #[serde(default)]
    pedal: Option<PedalDef>,
    /// Steady noises in bands, each a layer of its own.
    #[serde(default)]
    noise: Vec<NoiseDef>,
    /// Record-player ticks, each entry a layer of its own.
    #[serde(default)]
    crackle: Vec<CrackleDef>,
}

/// The fields a part of a recipe was given that it does not have, by name:
/// each is refused when the recipe is resolved, naming it
/// (`pings[0].octave`), instead of left unread. Collected rather than
/// refused by serde (`deny_unknown_fields`), because the engine reads a
/// preset through an untagged enum that would hide why it failed. The
/// recipe's own top level cannot refuse them: it shares its map with the
/// preset's fields (`name`, `about`, `reference_spl`, ...).
pub(crate) type Unknown = BTreeMap<String, IgnoredAny>;

/// The first field in `unknown`, refused by its place: `{field}.{name}`.
pub(crate) fn refuse_unknown(unknown: &Unknown, field: &str) -> Result<(), RecipeError> {
    match unknown.keys().next() {
        None => Ok(()),
        Some(name) => Err(RecipeError::new(
            format!("{field}.{name}"),
            format!("`{name}` is not a field of `{field}`"),
        )),
    }
}

/// `pedal: { notes: [E2], level: 9, voice: { voices: 1, ... } }`.
#[derive(Deserialize, Clone, Debug, PartialEq)]
struct PedalDef {
    #[serde(default)]
    notes: Vec<String>,
    /// Against one chord note at full (dB); see [`Pedal::level_db`].
    #[serde(default)]
    level: Option<f64>,
    /// Its own voice; the default voice when left out, as the chords'.
    #[serde(default)]
    voice: Option<VoiceDef>,
    #[serde(flatten)]
    unknown: Unknown,
}

#[derive(Deserialize, Clone, Debug, PartialEq)]
struct ChordDef {
    name: String,
    notes: Vec<String>,
    #[serde(default)]
    colour: Vec<String>,
    /// This chord's colour level, in place of the recipe's (dB).
    #[serde(default)]
    colour_level: Option<f64>,
    /// The whole chord's level, notes and colour together (dB).
    #[serde(default)]
    level: Option<f64>,
    #[serde(flatten)]
    unknown: Unknown,
}

/// `alternate` (each chord in the order written, round again) or a table of
/// chances: from each chord, how likely each other comes next.
#[derive(Deserialize, Clone, Debug, PartialEq)]
#[serde(untagged)]
pub(crate) enum ChangeDef {
    Word(String),
    Table(BTreeMap<String, BTreeMap<String, f64>>),
}

/// One span for every chord, or one per chord by name.
#[derive(Deserialize, Clone, Debug, PartialEq)]
#[serde(untagged)]
enum HoldDef {
    Every(SpanDef),
    Each(BTreeMap<String, SpanDef>),
}

#[derive(Deserialize, Clone, Debug, PartialEq)]
struct SwellDef {
    #[serde(default, rename = "in")]
    swell_in: Option<SpanDef>,
    #[serde(default)]
    out: Option<SpanDef>,
    /// How much later than the chord each of its notes may begin (s), drawn
    /// per note, so a chord blooms note by note instead of arriving whole.
    #[serde(default)]
    stagger: Option<SpanDef>,
    #[serde(flatten)]
    unknown: Unknown,
}

#[derive(Deserialize, Clone, Debug, PartialEq)]
struct VoiceDef {
    /// 1 to 6: the voices of each note, spread evenly across the detune.
    #[serde(default)]
    voices: Option<u8>,
    /// How far the outermost voices are from the note (cents).
    #[serde(default)]
    detune: Option<SpanDef>,
    /// How far each voice's pitch wanders (cents) ...
    #[serde(default)]
    drift: Option<SpanDef>,
    /// ... and how long one move of it takes (s).
    #[serde(default)]
    drift_over: Option<SpanDef>,
    /// How far each note's level wanders either way (dB) ...
    #[serde(default)]
    wander: Option<SpanDef>,
    /// ... and how long one move of it takes (s).
    #[serde(default)]
    wander_over: Option<SpanDef>,
    /// 0 a soft, nearly pure tone; 1 a bright one.
    #[serde(default)]
    brightness: Option<f64>,
    /// A gentle low-pass on the whole (Hz): warm above it, 12 dB less an
    /// octave higher. None when left out.
    #[serde(default)]
    cutoff: Option<SpanDef>,
    #[serde(flatten)]
    unknown: Unknown,
}

/// One chord: its notes and its colour notes, in hertz.
#[derive(Clone, Debug, PartialEq)]
pub struct Chord {
    name: String,
    notes: Vec<f64>,
    colour: Vec<f64>,
    colour_level_db: f64,
    level_db: f64,
}

impl Chord {
    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn notes(&self) -> &[f64] {
        &self.notes
    }

    /// The notes on top, sounding [`Chord::colour_level_db`] under the chord.
    pub fn colour(&self) -> &[f64] {
        &self.colour
    }

    /// How far under the chord its colour notes sound (dB): its own level,
    /// else the recipe's.
    pub fn colour_level_db(&self) -> f64 {
        self.colour_level_db
    }

    /// The whole chord's level, its colour notes with it (dB); 0 when left
    /// out. The colour level is on top of it.
    pub fn level_db(&self) -> f64 {
        self.level_db
    }
}

/// Notes held from the first sample to the end, never turning with the
/// chords, played by a voice of their own.
#[derive(Clone, Debug, PartialEq)]
pub struct Pedal {
    notes: Vec<f64>,
    level_db: f64,
    voice: Voice,
}

impl Pedal {
    /// Its notes (Hz), at most [`MOST_PEDAL_NOTES`].
    pub fn notes(&self) -> &[f64] {
        &self.notes
    }

    /// Each note against one chord note at full (dB), as a ping's and the
    /// swoosh's `level` are. A chord note at full is one at the top of its
    /// swell with its level wander at its middle, its voices sharing an
    /// amplitude evenly (each 1/voices of it), before the chords' cutoff
    /// and its colour level; a pedal note's voices share that amplitude
    /// times 10^(level/20) the same way, before the pedal's own cutoff. So a
    /// pedal note and a chord note of the same brightness stand `level` dB
    /// apart at their fundamentals, whatever their numbers of voices.
    pub fn level_db(&self) -> f64 {
        self.level_db
    }

    pub fn voice(&self) -> &Voice {
        &self.voice
    }
}

/// How each note sounds. The engine's voice plays it.
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub struct Voice {
    /// 1 to [`MOST_VOICES`].
    pub voices: usize,
    /// The outermost voices this far either side of the note, the others
    /// spread evenly between (cents).
    pub detune_cents: f64,
    /// How far each voice's pitch wanders (cents).
    pub drift_cents: Span,
    /// How long one move of the drift takes (s).
    pub drift_seconds: Span,
    /// How far each note's level wanders either way (dB).
    pub wander_db: f64,
    /// How long one move of the wander takes (s).
    pub wander_seconds: Span,
    /// 0 to 1.
    pub brightness: f64,
    /// The low-pass's corner (Hz), if it has one.
    pub cutoff_hertz: Option<f64>,
}

impl Default for Voice {
    fn default() -> Self {
        Self {
            voices: 2,
            detune_cents: 15.0,
            drift_cents: Span::fixed(3.0),
            drift_seconds: Span {
                low: DEFAULT_DRIFT_SECONDS.0,
                high: DEFAULT_DRIFT_SECONDS.1,
            },
            wander_db: 6.0,
            wander_seconds: Span::fixed(30.0),
            brightness: 0.3,
            cutoff_hertz: None,
        }
    }
}

/// A recipe ready to play: checked, notes in hertz, names resolved.
#[derive(Clone, Debug, PartialEq)]
pub struct Recipe {
    pub(crate) chords: Vec<Chord>,
    pub(crate) start: usize,
    pub(crate) change: Change,
    /// The sections that take turns, when the recipe has them; its chords'
    /// changes are then theirs and `change` is not used.
    pub(crate) sections: Option<Sections>,
    pub(crate) hold: Vec<Span>,
    pub(crate) swell_in: Span,
    pub(crate) swell_out: Span,
    swell_stagger: Span,
    colour_level_db: f64,
    voice: Voice,
    pings: Vec<Pings>,
    swoosh: Option<Swoosh>,
    pedal: Option<Pedal>,
    noises: Vec<Noise>,
    crackles: Vec<Crackle>,
}

/// How one chord follows another.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Change {
    /// The next in the order written, round again.
    InOrder,
    /// For each chord, the chords that may follow and their running share of
    /// the chance (the last is 1).
    Table(Vec<Vec<(usize, f64)>>),
}

impl Change {
    /// Whether nothing but `chord` itself can follow `chord`, of `chords`:
    /// the only chord in order, or a row of chances whose every chord with a
    /// chance above 0 is `chord`. Such a chord, once it arrives, holds.
    pub(crate) fn leads_only_back(&self, chord: usize, chords: usize) -> bool {
        match self {
            Change::InOrder => chords == 1,
            Change::Table(rows) => {
                let mut before = 0.0;
                rows[chord].iter().all(|&(next, running)| {
                    let chance = running - before;
                    before = running;
                    chance <= 0.0 || next == chord
                })
            }
        }
    }
}

impl Recipe {
    pub fn chords(&self) -> &[Chord] {
        &self.chords
    }

    pub fn voice(&self) -> &Voice {
        &self.voice
    }

    /// How each section sounds, by section index, as it plays over the
    /// recipe's [`Voice`]: what the section's `voice:` sets and, for the rest,
    /// the recipe's own. Empty for a recipe without sections.
    pub fn section_voices(&self) -> impl Iterator<Item = &SectionVoice> {
        self.sections
            .iter()
            .flat_map(|sections| sections.list.iter().map(|section| &section.voice))
    }

    /// How much later than its chord each note may begin (s).
    pub fn swell_stagger(&self) -> Span {
        self.swell_stagger
    }

    pub fn colour_level_db(&self) -> f64 {
        self.colour_level_db
    }

    /// Each kind of ping, in the order written.
    pub fn pings(&self) -> &[Pings] {
        &self.pings
    }

    pub fn swoosh(&self) -> Option<&Swoosh> {
        self.swoosh.as_ref()
    }

    pub fn pedal(&self) -> Option<&Pedal> {
        self.pedal.as_ref()
    }

    /// Its steady noises, in the order written.
    pub fn noises(&self) -> &[Noise] {
        &self.noises
    }

    /// Its crackles, in the order written.
    pub fn crackles(&self) -> &[Crackle] {
        &self.crackles
    }

    /// The layers it hands its sound over in, by the keys a scene names them
    /// by, in the voice's order: the chords and their colour always, then
    /// the pedal, the pings and the swoosh when it has them, then each noise
    /// by its name, then each crackle by its name, each in the order
    /// written. At most [`MOST_LAYERS`].
    pub fn layers(&self) -> Vec<&str> {
        let [chords, colour, pedal, pings, swoosh] = BUILT_IN_LAYERS;
        let mut keys = vec![chords, colour];
        if self.pedal.is_some() {
            keys.push(pedal);
        }
        if !self.pings.is_empty() {
            keys.push(pings);
        }
        if self.swoosh.is_some() {
            keys.push(swoosh);
        }
        keys.extend(self.noises.iter().map(Noise::name));
        keys.extend(self.crackles.iter().map(Crackle::name));
        keys
    }
}

/// A colour level as written, checked.
fn colour_level(value: Option<f64>, default: f64, field: &str) -> Result<f64, RecipeError> {
    let level = value.unwrap_or(default);
    if !level.is_finite() || level > 12.0 {
        return Err(RecipeError::new(field, "is a level in dB, at most +12"));
    }
    Ok(level)
}

impl RecipeDef {
    /// Every kind of ping: the recipe's own first, then each section's in
    /// the order written, so a recipe with none of the latter keeps each
    /// kind's place, and with it its seed.
    fn resolve_pings(&self, a4: f64) -> Result<Vec<Pings>, RecipeError> {
        let mut resolved = Vec::new();
        for (at, pings) in self.pings.iter().enumerate() {
            resolved.push(pings.resolve(a4, resolved.len(), None, &format!("pings[{at}]"))?);
        }
        for (section, def) in self.sections.iter().enumerate() {
            for (at, pings) in def.pings.iter().enumerate() {
                let place = format!("sections[{section}].pings[{at}]");
                resolved.push(pings.resolve(a4, resolved.len(), Some(section), &place)?);
            }
        }
        Ok(resolved)
    }

    /// The recipe ready to play, or what is wrong with it.
    pub fn resolve(&self) -> Result<Recipe, RecipeError> {
        let a4 = match &self.tuning {
            Some(text) => note::tuning(text, "tuning")?,
            None => DEFAULT_A4_HERTZ,
        };
        if self.chords.is_empty() {
            return Err(RecipeError::new(
                "chords",
                "a recipe needs at least one chord",
            ));
        }
        let colour_level_db =
            colour_level(self.colour_level, DEFAULT_COLOUR_LEVEL_DB, "colour_level")?;
        let mut chords = Vec::with_capacity(self.chords.len());
        for (index, chord) in self.chords.iter().enumerate() {
            let field = format!("chords[{index}]");
            refuse_unknown(&chord.unknown, &field)?;
            let name = chord.name.trim();
            if name.is_empty() {
                return Err(RecipeError::new(format!("{field}.name"), "is empty"));
            }
            if chords.iter().any(|known: &Chord| known.name == name) {
                return Err(RecipeError::new(
                    format!("{field}.name"),
                    format!("`{name}` is named twice"),
                ));
            }
            if chord.notes.is_empty() {
                return Err(RecipeError::new(
                    format!("{field}.notes"),
                    "a chord needs at least one note",
                ));
            }
            if chord.notes.len() + chord.colour.len() > MOST_NOTES {
                return Err(RecipeError::new(
                    &field,
                    format!(
                        "has {} notes and colour notes; at most {MOST_NOTES}",
                        chord.notes.len() + chord.colour.len()
                    ),
                ));
            }
            let hertz = |list: &[String], part: &str| -> Result<Vec<f64>, RecipeError> {
                list.iter()
                    .enumerate()
                    .map(|(at, text)| note::frequency(text, a4, &format!("{field}.{part}[{at}]")))
                    .collect()
            };
            chords.push(Chord {
                name: name.to_owned(),
                notes: hertz(&chord.notes, "notes")?,
                colour: hertz(&chord.colour, "colour")?,
                colour_level_db: colour_level(
                    chord.colour_level,
                    colour_level_db,
                    &format!("{field}.colour_level"),
                )?,
                level_db: level(
                    chord.level,
                    &format!("{field}.level"),
                    DEFAULT_CHORD_LEVEL_DB,
                )?,
            });
        }
        let index_of = |name: &str, field: &str| -> Result<usize, RecipeError> {
            chords
                .iter()
                .position(|chord| chord.name == name.trim())
                .ok_or_else(|| {
                    RecipeError::new(field, format!("`{name}` is not one of the chords"))
                })
        };

        let voice = self
            .voice
            .as_ref()
            .map_or(Ok(Voice::default()), |voice| voice.resolve("voice"))?;
        let chord_names: Vec<&str> = chords.iter().map(|chord| chord.name.as_str()).collect();
        let (start, change, sections) = if self.sections.is_empty() {
            if self.section_change.is_some() {
                return Err(RecipeError::new(
                    "section_change",
                    "is only for a recipe with `sections`",
                ));
            }
            let start = match &self.start {
                Some(name) => index_of(name, "start")?,
                None => 0,
            };
            let change = resolve_change(self.change.as_ref(), "change", &chord_names, "chords")?;
            (start, change, None)
        } else {
            if self.change.is_some() {
                return Err(RecipeError::new(
                    "change",
                    "is not given with `sections`: each section has its own `change`",
                ));
            }
            let sections = sections::resolve(
                &self.sections,
                self.section_change.as_ref(),
                self.start.as_deref(),
                &chord_names,
                &voice,
            )?;
            (sections.first_chord(), Change::InOrder, Some(sections))
        };

        let hold = match &self.hold {
            None => vec![Span::fixed(DEFAULT_HOLD_SECONDS); chords.len()],
            Some(HoldDef::Every(span)) => {
                vec![positive(span.resolve("hold", "s", 0.0)?, "hold")?; chords.len()]
            }
            Some(HoldDef::Each(each)) => {
                for name in each.keys() {
                    index_of(name, "hold")?;
                }
                chords
                    .iter()
                    .map(|chord| {
                        let field = format!("hold.{}", chord.name);
                        let span = each.get(&chord.name).ok_or_else(|| {
                            RecipeError::new(
                                &field,
                                "every chord needs a hold when holds are given per chord",
                            )
                        })?;
                        positive(span.resolve(&field, "s", 0.0)?, &field)
                    })
                    .collect::<Result<_, _>>()?
            }
        };

        let swell = self.swell.as_ref();
        if let Some(swell) = swell {
            refuse_unknown(&swell.unknown, "swell")?;
        }
        let swell_in = match swell.and_then(|swell| swell.swell_in.as_ref()) {
            Some(span) => span.resolve("swell.in", "s", 0.0)?,
            None => Span::fixed(DEFAULT_SWELL_IN_SECONDS),
        };
        let swell_out = match swell.and_then(|swell| swell.out.as_ref()) {
            Some(span) => span.resolve("swell.out", "s", 0.0)?,
            None => Span::fixed(DEFAULT_SWELL_OUT_SECONDS),
        };
        let swell_stagger = match swell.and_then(|swell| swell.stagger.as_ref()) {
            Some(span) => span.resolve("swell.stagger", "s", 0.0)?,
            None => Span::fixed(0.0),
        };

        let mut noises: Vec<Noise> = Vec::with_capacity(self.noise.len());
        for (index, noise) in self.noise.iter().enumerate() {
            let resolved = noise.resolve(index, &noises)?;
            noises.push(resolved);
        }

        let mut crackles: Vec<Crackle> = Vec::with_capacity(self.crackle.len());
        for (index, crackle) in self.crackle.iter().enumerate() {
            let resolved = crackle.resolve(index, &noises, &crackles)?;
            crackles.push(resolved);
        }

        let recipe = Recipe {
            chords,
            start,
            change,
            sections,
            hold,
            swell_in,
            swell_out,
            swell_stagger,
            colour_level_db,
            voice,
            pings: self.resolve_pings(a4)?,
            swoosh: self.swoosh.as_ref().map(SwooshDef::resolve).transpose()?,
            pedal: self
                .pedal
                .as_ref()
                .map(|pedal| pedal.resolve(a4))
                .transpose()?,
            noises,
            crackles,
        };
        let layers = recipe.layers().len();
        if layers > MOST_LAYERS {
            let (noises, crackles) = (recipe.noises.len(), recipe.crackles.len());
            let built_in = layers - noises - crackles;
            // Named by the family added last, which is the one over the edge.
            let (field, family, count) = if crackles > 0 {
                ("crackle", "crackles", crackles)
            } else {
                ("noise", "noises", noises)
            };
            let others = layers - count;
            return Err(RecipeError::new(
                field,
                format!(
                    "has {count} {family}; with the recipe's {others} other layers at most {} fit \
                     ({MOST_LAYERS} layers in all, {built_in} of them built in)",
                    MOST_LAYERS - others
                ),
            ));
        }
        Ok(recipe)
    }
}

/// How one thing follows another, as written: nothing (in order), `alternate`
/// or a table of chances over `names` (the `kind`, `chords` or `sections`),
/// its mistakes named under `field`.
pub(crate) fn resolve_change(
    def: Option<&ChangeDef>,
    field: &str,
    names: &[&str],
    kind: &str,
) -> Result<Change, RecipeError> {
    match def {
        None => Ok(Change::InOrder),
        Some(ChangeDef::Word(word)) if word.trim() == "alternate" => Ok(Change::InOrder),
        Some(ChangeDef::Word(word)) => Err(RecipeError::new(
            field,
            format!("`{word}` is not `alternate` or a table of chances"),
        )),
        Some(ChangeDef::Table(table)) => {
            let rows = chance_rows(table, field, names, kind)?;
            if let Some(stuck) = rows.iter().position(Vec::is_empty) {
                return Err(RecipeError::new(
                    field,
                    format!("says nothing of what follows `{}`", names[stuck]),
                ));
            }
            Ok(Change::Table(rows))
        }
    }
}

/// A table of chances as one row for each of `names`, each the chords that
/// may follow and their running share of the chance (the last is 1). A name
/// the table does not start from has an empty row.
pub(crate) fn chance_rows(
    table: &BTreeMap<String, BTreeMap<String, f64>>,
    field: &str,
    names: &[&str],
    kind: &str,
) -> Result<Vec<Vec<(usize, f64)>>, RecipeError> {
    let index_of = |name: &str, field: &str| -> Result<usize, RecipeError> {
        names
            .iter()
            .position(|known| *known == name.trim())
            .ok_or_else(|| RecipeError::new(field, format!("`{name}` is not one of the {kind}")))
    };
    let mut rows = vec![Vec::new(); names.len()];
    for (from, targets) in table {
        let from_index = index_of(from, field)?;
        let row_field = format!("{field}.{from}");
        let mut total = 0.0;
        for (to, weight) in targets {
            let to_index = index_of(to, &row_field)?;
            if !weight.is_finite() || *weight < 0.0 {
                return Err(RecipeError::new(
                    format!("{row_field}.{to}"),
                    "a chance is a number from 0 up",
                ));
            }
            total += weight;
            rows[from_index].push((to_index, total));
        }
        if total <= 0.0 {
            return Err(RecipeError::new(
                row_field,
                "no chord can follow: every chance is 0",
            ));
        }
        for (_, running) in &mut rows[from_index] {
            *running /= total;
        }
    }
    Ok(rows)
}

impl PedalDef {
    fn resolve(&self, a4: f64) -> Result<Pedal, RecipeError> {
        refuse_unknown(&self.unknown, "pedal")?;
        if self.notes.is_empty() {
            return Err(RecipeError::new(
                "pedal.notes",
                "a pedal needs at least one note",
            ));
        }
        if self.notes.len() > MOST_PEDAL_NOTES {
            return Err(RecipeError::new(
                "pedal.notes",
                format!("has {} notes; at most {MOST_PEDAL_NOTES}", self.notes.len()),
            ));
        }
        let notes = self
            .notes
            .iter()
            .enumerate()
            .map(|(at, text)| note::frequency(text, a4, &format!("pedal.notes[{at}]")))
            .collect::<Result<_, _>>()?;
        Ok(Pedal {
            notes,
            level_db: level(self.level, "pedal.level", DEFAULT_PEDAL_LEVEL_DB)?,
            voice: self
                .voice
                .as_ref()
                .map_or(Ok(Voice::default()), |voice| voice.resolve("pedal.voice"))?,
        })
    }
}

impl VoiceDef {
    /// The voice, its fields named under `prefix` (`voice`, `pedal.voice`).
    fn resolve(&self, prefix: &str) -> Result<Voice, RecipeError> {
        refuse_unknown(&self.unknown, prefix)?;
        let field = |name: &str| format!("{prefix}.{name}");
        let defaults = Voice::default();
        let voices = match self.voices {
            None => defaults.voices,
            Some(count) if (1..=MOST_VOICES).contains(&(count as usize)) => count as usize,
            Some(_) => {
                return Err(RecipeError::new(
                    field("voices"),
                    format!("is 1 to {MOST_VOICES}"),
                ))
            }
        };
        let fixed = |span: Option<&SpanDef>,
                     field: &str,
                     unit: &str,
                     default: f64|
         -> Result<f64, RecipeError> {
            match span {
                None => Ok(default),
                Some(span) => {
                    let span = span.resolve(field, unit, 0.0)?;
                    if span.low() != span.high() {
                        return Err(RecipeError::new(
                            field,
                            format!("is one value in {unit}, not a range"),
                        ));
                    }
                    Ok(span.low())
                }
            }
        };
        let brightness = brightness(
            self.brightness.unwrap_or(defaults.brightness),
            &field("brightness"),
        )?;
        let cutoff_hertz = self
            .cutoff
            .as_ref()
            .map(|span| cutoff(span, &field("cutoff")))
            .transpose()?;
        let drift_seconds = match &self.drift_over {
            Some(span) => positive(
                span.resolve(&field("drift_over"), "s", 0.0)?,
                &field("drift_over"),
            )?,
            None => defaults.drift_seconds,
        };
        let wander_seconds = match &self.wander_over {
            Some(span) => positive(
                span.resolve(&field("wander_over"), "s", 0.0)?,
                &field("wander_over"),
            )?,
            None => defaults.wander_seconds,
        };
        Ok(Voice {
            voices,
            detune_cents: fixed(
                self.detune.as_ref(),
                &field("detune"),
                "cents",
                defaults.detune_cents,
            )?,
            drift_cents: match &self.drift {
                Some(span) => span.resolve(&field("drift"), "cents", 0.0)?,
                None => defaults.drift_cents,
            },
            drift_seconds,
            wander_db: fixed(
                self.wander.as_ref(),
                &field("wander"),
                "dB",
                defaults.wander_db,
            )?,
            wander_seconds,
            brightness,
            cutoff_hertz,
        })
    }
}

/// A voice's brightness as written, checked: 0 to 1.
pub(crate) fn brightness(value: f64, field: &str) -> Result<f64, RecipeError> {
    if !(0.0..=1.0).contains(&value) {
        return Err(RecipeError::new(field, "runs from 0 to 1"));
    }
    Ok(value)
}

/// A voice's low-pass corner as written, checked: one value, at least 20 Hz.
pub(crate) fn cutoff(def: &SpanDef, field: &str) -> Result<f64, RecipeError> {
    let hertz = one_value(def, field, "Hz")?;
    if hertz < 20.0 {
        return Err(RecipeError::new(field, "is at least 20 Hz"));
    }
    Ok(hertz)
}

/// A span that cannot be zero: a hold or a wander's move of 0 s would never end.
fn positive(span: Span, field: &str) -> Result<Span, RecipeError> {
    if span.low() <= 0.0 {
        return Err(RecipeError::new(field, "must be longer than 0 s"));
    }
    Ok(span)
}

#[cfg(test)]
mod tests {
    use super::*;

    pub(crate) fn recipe(yaml: &str) -> Result<Recipe, RecipeError> {
        serde_yaml::from_str::<RecipeDef>(yaml)
            .expect("parses")
            .resolve()
    }

    const CALM: &str = "
chords:
  - { name: Am7, notes: [A2, E3, G3, C4] }
  - { name: D, notes: [D2, A2, D3, A3, D4], colour: [E4, F4] }
  - { name: C, notes: [G2, C3, G3, C4], colour: [D4, F4] }
start: Am7
change: { Am7: { D: 1 }, D: { C: 1 }, C: { D: 1 } }
hold: { Am7: 12 s, D: 12..14 s, C: 10..12 s }
swell: { in: 0.5..6 s, out: 5..24 s }
voice: { voices: 2, detune: 27 cents, drift: 2..11 cents }
";

    #[test]
    fn calm_resolves_with_its_notes_in_hertz() {
        let calm = recipe(CALM).expect("valid");
        assert_eq!(calm.chords().len(), 3);
        let d = &calm.chords()[1];
        assert_eq!(d.name(), "D");
        assert!((d.notes()[2] - 146.83).abs() < 0.01, "D3 {}", d.notes()[2]);
        assert_eq!(d.colour().len(), 2);
        assert_eq!(calm.start, 0);
        assert_eq!(calm.hold[1].low(), 12.0);
        assert_eq!(calm.voice().detune_cents, 27.0);
        assert_eq!(calm.voice().drift_cents.high(), 11.0);
        assert_eq!(calm.colour_level_db(), -10.0);
    }

    #[test]
    fn mistakes_are_named_by_field() {
        let field = |yaml: &str| recipe(yaml).unwrap_err().field;
        assert_eq!(field("chords: []"), "chords");
        assert_eq!(
            field("chords: [{ name: D, notes: [D3, H3] }]"),
            "chords[0].notes[1]"
        );
        assert_eq!(
            field("chords: [{ name: D, notes: [D3] }]\nstart: E"),
            "start"
        );
        assert_eq!(
            field("chords: [{ name: D, notes: [D3] }, { name: C, notes: [C3] }]\nchange: { D: { C: 1 } }"),
            "change"
        );
        assert_eq!(
            field(
                "chords: [{ name: D, notes: [D3] }, { name: C, notes: [C3] }]\nhold: { D: 12 s }"
            ),
            "hold.C"
        );
        assert_eq!(field("chords: [{ name: D, notes: [D3] }]\nhold: 0"), "hold");
        assert_eq!(
            field("chords: [{ name: D, notes: [D3] }]\nvoice: { cutoff: 10 Hz }"),
            "voice.cutoff"
        );
        assert_eq!(
            field("chords: [{ name: D, notes: [D3] }]\nvoice: { voices: 7 }"),
            "voice.voices"
        );
        assert_eq!(
            field("chords: [{ name: D, notes: [D3, D3, D3, D3, D3, D3, D3], colour: [E4, E4, E4, E4, E4, E4] }]"),
            "chords[0]"
        );
    }

    #[test]
    fn defaults_fill_what_is_left_out() {
        let plain =
            recipe("chords: [{ name: D, notes: [D3] }, { name: C, notes: [C3] }]").expect("valid");
        assert_eq!(plain.change, Change::InOrder);
        assert_eq!(plain.hold[0], Span::fixed(14.0));
        assert_eq!(plain.voice(), &Voice::default());
    }

    /// `pedal: { notes: [E2], level: 9, voice: {...} }`: E2 at 82.41 Hz, 9 dB
    /// over a chord note, one voice not detuned; left out, a pedal's voice
    /// is the default voice and its level 0 dB. No pedal when not given.
    #[test]
    fn a_pedal_is_read_with_its_own_voice() {
        let held = recipe(
            "chords: [{ name: E, notes: [E3, F#3] }]\n\
             pedal: { notes: [E2], level: 9, voice: { voices: 1, detune: 0 cents, \
             drift: 0..0.3 cents, wander: 0.6, wander_over: 8..12 s, brightness: 0 } }",
        )
        .expect("valid");
        let pedal = held.pedal().expect("a pedal");
        assert_eq!(pedal.notes().len(), 1);
        assert!(
            (pedal.notes()[0] - 82.407).abs() < 0.01,
            "{:?}",
            pedal.notes()
        );
        assert_eq!(pedal.level_db(), 9.0);
        assert_eq!(pedal.voice().voices, 1);
        assert_eq!(pedal.voice().detune_cents, 0.0);
        assert_eq!(pedal.voice().drift_cents.high(), 0.3);
        assert_eq!(pedal.voice().wander_db, 0.6);
        assert_eq!(pedal.voice().wander_seconds.low(), 8.0);
        assert_eq!(pedal.voice().brightness, 0.0);
        assert_eq!(
            held.voice(),
            &Voice::default(),
            "the chords' voice is apart"
        );
        let plain = recipe("chords: [{ name: E, notes: [E3] }]\npedal: { notes: [E2, B2] }")
            .expect("valid");
        let pedal = plain.pedal().expect("a pedal");
        assert_eq!((pedal.level_db(), pedal.voice()), (0.0, &Voice::default()));
        assert!(recipe("chords: [{ name: E, notes: [E3] }]")
            .unwrap()
            .pedal()
            .is_none());
    }

    #[test]
    fn a_malformed_pedal_is_refused_by_field() {
        let field = |pedal: &str| {
            recipe(&format!(
                "chords: [{{ name: E, notes: [E3] }}]\npedal: {pedal}"
            ))
            .unwrap_err()
            .field
        };
        assert_eq!(field("{ notes: [] }"), "pedal.notes");
        assert_eq!(field("{ level: 9 }"), "pedal.notes");
        assert_eq!(field("{ notes: [E2, B2, E3, B3, E4] }"), "pedal.notes");
        assert_eq!(field("{ notes: [E2, H2] }"), "pedal.notes[1]");
        assert_eq!(field("{ notes: [E2], level: 13 }"), "pedal.level");
        assert_eq!(
            field("{ notes: [E2], voice: { voices: 7 } }"),
            "pedal.voice.voices"
        );
        assert_eq!(
            field("{ notes: [E2], voice: { brightness: 2 } }"),
            "pedal.voice.brightness"
        );
        assert_eq!(field("{ notes: [E2], note: E2 }"), "pedal.note");
        assert_eq!(
            field("{ notes: [E2], voice: { wobble: 1 } }"),
            "pedal.voice.wobble"
        );
    }

    /// A part given a field it does not have is refused naming it, wherever
    /// it is (the recipe's top level shares its map with the preset's own
    /// fields, so a field it does not know is left to the preset).
    #[test]
    fn a_field_a_part_does_not_have_is_refused_by_name() {
        let field = |yaml: &str| recipe(yaml).unwrap_err().field;
        assert_eq!(
            field("chords: [{ name: D, notes: [D3], colour_levl: -6 }]"),
            "chords[0].colour_levl"
        );
        assert_eq!(
            field("chords: [{ name: D, notes: [D3] }]\nvoice: { cutof: 400 Hz }"),
            "voice.cutof"
        );
        assert_eq!(
            field("chords: [{ name: D, notes: [D3] }]\nswell: { in: 1 s, stager: 2 s }"),
            "swell.stager"
        );
        assert_eq!(
            field(
                "chords: [{ name: D, notes: [D3] }]\npings: [{}, { range: [C5, G5], octave: -24 }]"
            ),
            "pings[1].octave"
        );
        assert!(
            recipe("chords: [{ name: D, notes: [D3] }]\nname: Calm\nreference_spl: 55").is_ok()
        );
        assert_eq!(
            field("chords: [{ name: D, notes: [D3] }]\nnoise: [{ name: hum, band: 150..260 Hz, wander: 2 }]"),
            "noise[0].wander"
        );
    }

    /// The layers in the voice's order: chords, colour, pedal, pings, swoosh,
    /// then the noises by name as written; a recipe without noises has none.
    #[test]
    fn noises_are_layers_after_the_built_in_ones_in_the_order_written() {
        let noisy = recipe(
            "chords: [{ name: E, notes: [E3] }]\n\
             pedal: { notes: [E2] }\npings: [{}]\nswoosh: {}\n\
             noise:\n\
             - { name: hum, band: 150..260 Hz, level: -30 }\n\
             - { name: air, band: 1500..9000 Hz, colour: pink, level: -40 }",
        )
        .expect("valid");
        assert_eq!(
            noisy.layers(),
            ["chords", "colour", "pedal", "pings", "swoosh", "hum", "air"]
        );
        assert_eq!(noisy.noises()[1].name(), "air");
        let plain = recipe("chords: [{ name: E, notes: [E3] }]").expect("valid");
        assert_eq!(plain.layers(), ["chords", "colour"]);
        assert!(plain.noises().is_empty());
    }

    /// Every layer counts towards `MOST_LAYERS` (8): with a pedal, pings and a
    /// swoosh (five layers) three noises fit and a fourth is refused at
    /// `noise`; with only the chords and colour, six fit and a seventh is
    /// refused. A malformed noise is named by its place (`noise[1].band`).
    #[test]
    fn the_layers_in_all_fit_most_layers() {
        let noises = |count: usize| -> String {
            (0..count)
                .map(|index| format!("  - {{ name: n{index}, band: 100..400 Hz }}\n"))
                .collect()
        };
        let full = "chords: [{ name: E, notes: [E3] }]\npedal: { notes: [E2] }\n\
                    pings: [{}]\nswoosh: {}\nnoise:\n";
        assert_eq!(
            recipe(&format!("{full}{}", noises(3)))
                .unwrap()
                .layers()
                .len(),
            MOST_LAYERS
        );
        assert_eq!(
            recipe(&format!("{full}{}", noises(4))).unwrap_err().field,
            "noise"
        );
        let bare = "chords: [{ name: E, notes: [E3] }]\nnoise:\n";
        assert!(recipe(&format!("{bare}{}", noises(6))).is_ok());
        assert_eq!(
            recipe(&format!("{bare}{}", noises(7))).unwrap_err().field,
            "noise"
        );
        assert_eq!(
            recipe(&format!(
                "{bare}  - {{ name: hum, band: 150..260 Hz }}\n  - {{ name: air, band: 9000..1500 Hz }}\n"
            ))
            .unwrap_err()
            .field,
            "noise[1].band"
        );
        assert_eq!(
            recipe(&format!(
                "{bare}  - {{ name: hum, band: 150..260 Hz }}\n  - {{ name: hum, band: 1500..9000 Hz }}\n"
            ))
            .unwrap_err()
            .field,
            "noise[1].name"
        );
        assert_eq!(
            recipe(&format!("{bare}  - {{ name: pings, band: 150..260 Hz }}\n"))
                .unwrap_err()
                .field,
            "noise[0].name"
        );
    }

    /// Crackles are layers after the noises, each by its name, in the order
    /// written; a crackle and a noise may not share a name, and the layers
    /// in all still fit `MOST_LAYERS`: refused at `crackle` when a crackle
    /// is what takes the recipe over it.
    #[test]
    fn crackles_are_layers_after_the_noises_and_count_towards_most_layers() {
        let crackle =
            "  - { name: ticks, rate: 18, level: -40 }\n  - { name: dust, rate: 2, level: -50 }\n";
        let ticking = recipe(&format!(
            "chords: [{{ name: E, notes: [E3] }}]\nswoosh: {{}}\n\
             noise: [{{ name: hum, band: 150..260 Hz }}]\ncrackle:\n{crackle}"
        ))
        .unwrap();
        assert_eq!(
            ticking.layers(),
            ["chords", "colour", "swoosh", "hum", "ticks", "dust"]
        );
        assert_eq!(ticking.crackles().len(), 2);
        assert_eq!(ticking.crackles()[1].peak_hertz(), 1500.0);
        let bare = "chords: [{ name: E, notes: [E3] }]\n";
        assert_eq!(
            recipe(&format!("{bare}crackle:\n{crackle}"))
                .unwrap()
                .layers(),
            ["chords", "colour", "ticks", "dust"]
        );
        let many = |count: usize| -> String {
            (0..count)
                .map(|index| format!("  - {{ name: c{index}, rate: 2, level: -40 }}\n"))
                .collect()
        };
        assert!(recipe(&format!("{bare}crackle:\n{}", many(6))).is_ok());
        assert_eq!(
            recipe(&format!("{bare}crackle:\n{}", many(7)))
                .unwrap_err()
                .field,
            "crackle"
        );
        assert_eq!(
            recipe(&format!(
                "{bare}noise: [{{ name: hum, band: 150..260 Hz }}]\ncrackle:\n{}",
                many(6)
            ))
            .unwrap_err()
            .field,
            "crackle"
        );
        assert_eq!(
            recipe(&format!(
                "{bare}noise: [{{ name: ticks, band: 150..260 Hz }}]\ncrackle:\n{crackle}"
            ))
            .unwrap_err()
            .field,
            "crackle[0].name"
        );
        assert_eq!(
            recipe(&format!(
                "{bare}crackle:\n  - {{ name: x, rate: 0, level: -40 }}\n"
            ))
            .unwrap_err()
            .field,
            "crackle[0].rate"
        );
        assert!(recipe(&format!("{bare}noise: []\n"))
            .unwrap()
            .crackles()
            .is_empty());
    }
}
