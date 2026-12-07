//! An entity and its parts, as plain data.
//!
//! The parts answer one question each, and an editor shows them in this
//! order: what is it ([`Sound`]), how does it fill the air ([`Shape`]), where
//! is it ([`Place`]), when does it sound ([`When`]), does it travel ([`Moves`]). A part left out of a scene
//! file means "nothing special": the preset's own shape, standing still.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::EntityId;

/// One sound in a scene.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Entity {
    /// The name a list shows. Without one, the id is shown.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// UI color as `#rrggbb`. Without one, the engine picks from its palette.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub color: Option<String>,
    /// The family it belongs to in a list, such as "Weather" or "Creatures".
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub group: Option<String>,
    pub sound: Sound,
    #[serde(default, skip_serializing_if = "Shape::is_the_presets_own")]
    pub shape: Shape,
    pub place: Place,
    #[serde(default, skip_serializing_if = "When::is_the_presets_own")]
    pub when: When,
    /// What it does as the place's conditions change, in place of the
    /// preset's: the robin falls silent as the rain comes, the wind blows
    /// harder as the wind rises. Left out, the preset's own links hold; an
    /// empty list cuts them all.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub follows: Option<Vec<Follow>>,
    #[serde(default, skip_serializing_if = "Moves::is_still")]
    pub moves: Moves,
}

/// What an entity sounds like: where its definition comes from, and what
/// this entity changes about it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Sound {
    /// A file that defines the sound, such as `sources/creatures/frog.yaml`: a
    /// recording or a generator, with its level and shape.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub preset: Option<String>,
    /// A recording to play, such as `assets/frog.mp3`. With a preset it
    /// replaces the preset's recording; without one it is the whole
    /// definition.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub audio: Option<String>,
    /// Level in dB SPL at 1 m, in place of the preset's.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub level: Option<f32>,
    /// How its layers are mixed, by the layer's key (`body`, `right`,
    /// `octave-1`), for each layer set otherwise than as the generator makes
    /// it. A layer left out is as made; a sound of one stream has none.
    ///
    /// ```yaml
    /// layers:
    ///   right: { mute: true }
    ///   presence: { level: -6 }
    /// ```
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub layers: BTreeMap<String, Layer>,
}

/// How one layer of a sound is mixed, where it is heard and how it is drawn,
/// where it differs from the layer as the generator makes it.
///
/// ```yaml
/// layers:
///   pings: { place: [-2.0, -0.5, 0.0], color: "#4fc3f7" }
/// ```
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Layer {
    /// dB against the layer as made; 0 leaves it as made.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub level: f32,
    /// Heard alone, with any other soloed layer of the sound.
    #[serde(default, skip_serializing_if = "is_false")]
    pub solo: bool,
    /// Not heard, unless soloed.
    #[serde(default, skip_serializing_if = "is_false")]
    pub mute: bool,
    /// Where it is heard when placed apart from its sound: an offset in
    /// metres from the sound's `place`, along the same axes (x east, y
    /// north, z up). Moving the sound moves it too. Left out, it sounds
    /// where its sound is. Only a sound whose layers can be told apart can
    /// place one; the engine refuses it on any other.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub place: Option<Place>,
    /// UI colour as `#rrggbb`. Left out, a shade of its sound's colour.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub color: Option<String>,
}

impl Layer {
    /// Whether it leaves the layer as made, so a file need not mention it.
    pub fn is_as_made(&self) -> bool {
        *self == Self::default()
    }

    /// Whether it is mixed as made: its level, solo and mute untouched,
    /// whatever its place and colour.
    pub fn is_mixed_as_made(&self) -> bool {
        self.level == 0.0 && !self.solo && !self.mute
    }
}

fn is_zero(value: &f32) -> bool {
    *value == 0.0
}

fn is_false(value: &bool) -> bool {
    !*value
}

/// How an entity fills the air, where it differs from its preset.
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Shape {
    /// How wide its sound goes out, in degrees, in place of the preset's:
    /// 360 is all round, 180 a half circle, 60 a narrow beam. The width is
    /// where the level is halfway between the front and the back.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub width: Option<f32>,
    /// How much is heard straight behind it, in dB below the front: 0 as
    /// loud, −12 duller and softer, −60 or lower nothing. In place of the
    /// preset's. It only matters when the width is less than all round.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub behind: Option<f32>,
    /// How wide it sounds, from 0 (a point) to 1 (all around), in place of
    /// the preset's size.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub size: Option<f32>,
    /// Which way it faces, as a compass bearing in degrees: 0 is north (+y),
    /// 90 is east (+x), the way scene files give directions. It matters for
    /// a sound whose width is less than all round. Left out, the
    /// sound faces the way the engine would turn it by itself.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub facing: Option<f32>,
    /// Whether it is heard everywhere, as the air of the place, in place of
    /// what its preset makes it: `true` for rain or a recorded forest that
    /// should surround the listener, `false` to put a wind at a point. An
    /// ambient sound has no distance, direction, beam or echo; its level is
    /// what is heard wherever the listener stands.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ambient: Option<bool>,
    /// The arc of directions an ambient sound arrives from, in degrees,
    /// centred on the side its place lies on: 90 for a shore or a tree line
    /// on one side, 360 (or left out) all round. From 10 to 360. A point
    /// ignores it, as an ambient sound ignores `width`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub arc: Option<f32>,
}

impl Shape {
    fn is_the_presets_own(&self) -> bool {
        *self == Self::default()
    }
}

/// When an entity sounds, where it differs from its preset.
///
/// A preset with takes utters one, rests, and utters another. These change
/// how long it rests and which take it is likely to choose. The same holds for
/// anything with takes: a bird, a bell, lines of a story, a tone.
///
/// ```yaml
/// when:
///   gap: [20, 45]
///   chance: { "Call 2": 3 }
/// ```
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct When {
    /// Shortest and longest rest between two takes (s), in place of the
    /// preset's. `[0, 0]` is no rest at all: it sounds all the time. On a
    /// preset that plays all the time, a longer gap makes it come and go.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub gap: Option<[f32; 2]>,
    /// How often a take is chosen next to the others, by the take's name, in
    /// place of the preset's chance. A take with chance 3 is chosen three
    /// times as often as one with chance 1, and one with 0 never.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub chance: BTreeMap<String, f32>,
    /// How many times one take is uttered running, fewest and most, before
    /// another is chosen, in place of the preset's: `[1, 1]` a new take every
    /// time, `[2, 5]` holding on to one for a while.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bout: Option<[u32; 2]>,
}

impl When {
    fn is_the_presets_own(&self) -> bool {
        *self == Self::default()
    }
}

/// A setting tied to one of the place's conditions.
///
/// ```yaml
/// follows:
///   - { condition: rain, setting: activity, from: 1, to: 0 }
///   - { condition: wind, setting: max_speed, from: 3, to: 14 }
/// ```
///
/// When the condition is 0 the setting is `from`, when it is 1 the setting is
/// `to`, and in between it moves in a straight line. With `over: [low, high]`
/// the change happens only while the condition goes from `low` to `high`:
/// birds that stop as soon as it really rains say
/// `{ condition: rain, setting: activity, from: 1, to: 0, over: [0.05, 0.35] }`. The names are the
/// engine's: a condition such as `wind`, `rain`, `storm` or `daylight`, and a
/// setting such as `activity` (how often it sounds), `level` (dB up or down),
/// or a generator's own setting such as `intensity`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Follow {
    pub condition: String,
    pub setting: String,
    pub from: f32,
    pub to: f32,
    /// The part of the condition, from 0 to 1, over which the setting moves
    /// from `from` to `to`. Left out, the whole of it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub over: Option<[f32; 2]>,
}

/// Where an entity is, in metres. Written `[x, y, z]` in a scene file, in the
/// scene's own coordinates: the same ones the listener is placed in.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(from = "[f32; 3]", into = "[f32; 3]")]
pub struct Place {
    pub x: f32,
    pub y: f32,
    /// Height.
    pub z: f32,
}

impl From<[f32; 3]> for Place {
    fn from([x, y, z]: [f32; 3]) -> Self {
        Self { x, y, z }
    }
}

impl From<Place> for [f32; 3] {
    fn from(place: Place) -> Self {
        [place.x, place.y, place.z]
    }
}

/// Whether an entity travels, and how.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(try_from = "MovesInFile", into = "MovesInFile")]
pub enum Moves {
    /// It stays where it was placed.
    #[default]
    Still,
    /// It circles its place.
    Orbit {
        /// Metres from its place.
        radius: f32,
        /// Radians per second; one turn takes 2π / speed seconds.
        speed: f32,
    },
    /// It hops between the perches of features: it sings on one, after a
    /// while flies to another, and sings there. Only a sound that rests
    /// between takes can do it. The plan decides where and when, from its
    /// seed, ahead of time.
    ///
    /// ```yaml
    /// moves: { perches: { among: [oak, ash, west-hedge], stay: [20, 60], speed: 8 } }
    /// ```
    Perches {
        /// The features it perches on, by their ids in the scene's
        /// `features:`. It starts on the spot nearest its `place`.
        among: Vec<EntityId>,
        /// Shortest and longest time it stays on one perch (s), from when
        /// it lands. The flight itself starts once the utterance it is in
        /// has ended, after a short take-off pause.
        stay: [f32; 2],
        /// How fast it flies between perches (m/s, along its path).
        speed: f32,
    },
}

impl Moves {
    /// How long a bird stays on a perch when its file says nothing: from 20
    /// to 60 s, a first value by ear, not measured.
    pub const DEFAULT_STAY: [f32; 2] = [20.0, 60.0];

    /// How fast a bird flies between perches when its file says nothing
    /// (m/s). Short hops between perches are slower than migration cruising,
    /// which Bruderer & Boldt (2001, Ibis 143: 178–204) measured by radar at
    /// roughly 10–15 m/s for passerines. 8 m/s is a first value, not
    /// measured.
    pub const DEFAULT_SPEED: f32 = 8.0;

    fn is_still(&self) -> bool {
        *self == Self::Still
    }
}

/// `moves:` as written: one key per way of moving, of which at most one is
/// present. No key at all is standing still.
///
/// A plain struct instead of a tagged enum keeps the file free of YAML tags,
/// and a new way of moving is one more optional key.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct MovesInFile {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    orbit: Option<OrbitInFile>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    perches: Option<PerchesInFile>,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct OrbitInFile {
    radius: f32,
    speed: f32,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct PerchesInFile {
    among: Vec<EntityId>,
    #[serde(default = "default_stay", skip_serializing_if = "is_default_stay")]
    stay: [f32; 2],
    #[serde(default = "default_speed", skip_serializing_if = "is_default_speed")]
    speed: f32,
}

fn default_stay() -> [f32; 2] {
    Moves::DEFAULT_STAY
}

fn is_default_stay(stay: &[f32; 2]) -> bool {
    *stay == Moves::DEFAULT_STAY
}

fn default_speed() -> f32 {
    Moves::DEFAULT_SPEED
}

fn is_default_speed(speed: &f32) -> bool {
    *speed == Moves::DEFAULT_SPEED
}

impl TryFrom<MovesInFile> for Moves {
    type Error = String;

    fn try_from(written: MovesInFile) -> Result<Self, Self::Error> {
        match (written.orbit, written.perches) {
            (None, None) => Ok(Self::Still),
            (Some(OrbitInFile { radius, speed }), None) => Ok(Self::Orbit { radius, speed }),
            (None, Some(PerchesInFile { among, stay, speed })) => {
                Ok(Self::Perches { among, stay, speed })
            }
            (Some(_), Some(_)) => {
                Err("`moves` takes one way of moving, `orbit` or `perches`, not both".to_string())
            }
        }
    }
}

impl From<Moves> for MovesInFile {
    fn from(moves: Moves) -> Self {
        match moves {
            Moves::Still => Self {
                orbit: None,
                perches: None,
            },
            Moves::Orbit { radius, speed } => Self {
                orbit: Some(OrbitInFile { radius, speed }),
                perches: None,
            },
            Moves::Perches { among, stay, speed } => Self {
                orbit: None,
                perches: Some(PerchesInFile { among, stay, speed }),
            },
        }
    }
}
