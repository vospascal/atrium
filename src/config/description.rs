//! What a control surface needs to show a scene.
//!
//! Every value is the one the engine builds from, so a UI never re-derives
//! positions or colors from the YAML (and never disagrees with what is
//! heard). It holds only what a consumer reads today; grow it when a consumer
//! needs more, not before.

use std::path::Path;

use atrium_core::directivity::DirectivityPattern;
use atrium_core::layer_place::LayerPlace;
use atrium_core::layers::LayerSetting;
use atrium_core::source::EmitterKind;
use atrium_core::telemetry::MAX_SOURCES;
use atrium_core::types::Vec3;

use super::built_source::source_color;
use super::parse::arr_to_vec3;
use super::scene::SceneConfig;
use super::source::display_name;

/// The built scene as a UI sees it.
#[derive(Debug, Clone, PartialEq)]
pub struct SceneDescription {
    /// What the scene is, which decides what a UI shows of it.
    pub kind: super::scene::SceneKind,
    /// The environment file it plays in; `None` for the dry space.
    pub space: Option<String>,
    /// Environment floor size along x (m).
    pub width: f32,
    /// Environment floor size along y (m).
    pub depth: f32,
    /// The air at load time: temperature (°C) and relative humidity (%).
    pub temperature_c: f32,
    pub humidity_pct: f32,
    /// Listener position at load time.
    pub listener: Vec3,
    /// The scene's sources, each with the slot it plays from.
    pub sources: Vec<SourceDescription>,
    /// The room's loudspeakers, wherever the scene puts them, whether or not
    /// the output in use plays through them.
    pub speakers: Vec<SpeakerDescription>,
    /// The scene's features (trees, hedges, ponds, fields), in file order,
    /// in the world's frame: the one `sources` and `speakers` positions are in.
    pub features: Vec<FeatureDescription>,
}

/// One feature of the scene as a UI draws it.
#[derive(Debug, Clone, PartialEq)]
pub struct FeatureDescription {
    /// What the feature is known by in the scene file.
    pub id: String,
    /// The name a list shows: its own, else its id.
    pub name: String,
    pub kind: atrium_world::FeatureKind,
    /// A tree's, bush's or rock's one point, a hedge's, fence's or stream's
    /// line, a pond's, reeds', field's or wood's outline, in the world's
    /// frame (m), at ground level.
    pub points: Vec<Vec3>,
    /// A tree's or bush's crown radius, a rock's radius, a hedge's, fence's
    /// or stream's width (m); 0 for an area.
    pub size: f32,
    /// Its top above the ground (m); 0 where it has none.
    pub height: f32,
    /// A number that follows from its id alone (`EntityId::stable_seed`),
    /// the same every run: a UI draws every tree differently, and the same
    /// each time, from it.
    pub seed: u64,
    /// What a pond's shore or a stream's banks are made of, its stretches
    /// taking these in turn; empty for every other kind.
    pub edge: Vec<atrium_world::Edge>,
    /// What grows on a field; `None` for every other kind.
    pub cover: Option<atrium_world::Cover>,
    /// How a fence is built; `None` for every other kind.
    pub style: Option<atrium_world::FenceStyle>,
    /// Metres along a fence's line where a gate stands; empty for every
    /// other kind.
    pub gates: Vec<f32>,
    /// What shape a tree grows in; `None` for every other kind.
    pub form: Option<atrium_world::TreeForm>,
}

impl FeatureDescription {
    /// Every feature of `features`, in the world whose origin of scene
    /// coordinates (the listener's spot) is `spawn`.
    pub(super) fn all(features: &atrium_world::Features, spawn: Vec3) -> Vec<Self> {
        features
            .iter()
            .map(|(id, feature)| Self {
                id: id.to_string(),
                name: feature.name().unwrap_or(id.as_str()).to_string(),
                kind: feature.kind(),
                points: feature
                    .points()
                    .iter()
                    .map(|point| spawn + Vec3::new(point[0], point[1], 0.0))
                    .collect(),
                size: feature.size(),
                height: feature.height(),
                seed: id.stable_seed(),
                edge: feature.edge().to_vec(),
                cover: feature.cover(),
                style: feature.style(),
                gates: feature.gates().to_vec(),
                form: feature.form(),
            })
            .collect()
    }
}

/// One loudspeaker of the room.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SpeakerDescription {
    /// The output channel it plays: what telemetry's peaks are counted by.
    pub channel: u16,
    /// Where it stands in the world (m).
    pub position: Vec3,
}

/// One source as built.
#[derive(Debug, Clone, PartialEq)]
pub struct SourceDescription {
    /// What the sound is known by in the scene file. It stays the same when
    /// sounds around it are added or removed; its slot does not.
    pub id: String,
    /// The engine voice it plays from: the index commands and telemetry use.
    pub slot: u16,
    /// How wide it goes out (degrees; 360 is all round).
    pub width: f32,
    /// How much is heard straight behind it (dB below the front).
    pub behind: f32,
    /// What it can utter, in the order telemetry counts its takes. Empty
    /// for a generator, which has no recordings.
    pub takes: Vec<TakeDescription>,
    /// Shortest and longest rest between two takes (s). `None` for a sound
    /// that plays all the time, round and round.
    pub gap: Option<[f32; 2]>,
    /// How many times running one take is uttered, fewest and most, before
    /// another is chosen. `[1, 1]` for a sound that changes every time.
    pub bout: [u32; 2],
    /// How it follows the place's conditions, as its file names them.
    pub follows: Vec<atrium_world::Follow>,
    pub name: String,
    /// The family it belongs to in a list, when the scene gives it one.
    pub group: Option<String>,
    /// UI color as `#rrggbb`.
    pub color: String,
    /// Position at load time.
    pub position: Vec3,
    /// Calibrated level at `reference_distance` (dB SPL).
    pub spl: f32,
    /// Distance at which `spl` applies (m).
    pub reference_distance: f32,
    /// Whether this is a localized sound or an environmental field.
    pub emitter_kind: EmitterKind,
    /// Outer half-angle in radians for a cone, or the half-gain angle for a polar pattern.
    /// Absent for sources that render without a directional beam.
    pub beam_half_angle: Option<f32>,
    /// How wide it sounds, from 0 (a point) to 1 (all around).
    pub size: f32,
    /// The arc it arrives from when ambient, in degrees, centred on the side
    /// its place lies on: 360 all round.
    pub arc: f32,
    /// The node's initial forward vector in world coordinates.
    pub facing: Vec3,
    /// Its layers, in the order the generator hands them over, each as it
    /// is mixed; none for a sound that is one stream.
    pub layers: Vec<LayerDescription>,
    /// Whether its layers can be told apart, so that each can be given a
    /// place of its own (`SoundSource::layers_separable`).
    pub layers_separable: bool,
}

/// One layer of a sound: the key a scene file names it by, the name a UI
/// shows, how it is mixed, where it is heard and how it is drawn.
#[derive(Debug, Clone, PartialEq)]
pub struct LayerDescription {
    pub key: String,
    pub name: String,
    pub setting: LayerSetting,
    /// The layer voice it sounds from and its offset from the sound (m),
    /// when it is placed apart; `None` while it sounds where its sound is.
    pub place: Option<LayerPlace>,
    /// UI colour as `#rrggbb`: its own, else its sound's turned to a hue of
    /// its own ([`turned_layer_color`]).
    pub color: String,
    /// Whether `color` is the layer's own, as the scene gives it, and not
    /// its sound's turned: a UI marks which it is, and a default can equal
    /// a colour that could have been chosen (the first layer's is its
    /// sound's colour).
    pub own_color: bool,
}

/// The colour layer `index` of a sound's `count` layers is drawn in when the
/// scene gives it none: the sound's colour `sound_color` (`#rrggbb`) turned
/// round the colour wheel, so that each layer has a hue of its own and the
/// layers are told apart on light paper and dark. The first is the sound's
/// colour itself.
///
/// The colour is taken to hue, saturation and lightness (HSL): with each
/// channel c / 255 and M, m the largest and smallest of the three,
/// L = (M + m) / 2, S = (M − m) / (1 − |2L − 1|), and the hue H (degrees)
/// 60 · ((g − b) / (M − m) mod 6) when red is largest,
/// 60 · ((b − r) / (M − m) + 2) when green is, and
/// 60 · ((r − g) / (M − m) + 4) when blue is. Layer `index` turns the hue
/// by 360° · index / count and keeps S and L. Back:
/// C = (1 − |2L − 1|) · S, X = C · (1 − |(H / 60) mod 2 − 1|), m = L − C / 2,
/// and (C, X, 0), (X, C, 0), (0, C, X), (0, X, C), (X, 0, C), (C, 0, X) for
/// the six sixty-degree sectors of H from 0°, each plus m, times 255,
/// rounded.
///
/// A grey (red, green and blue equal) has no hue to turn: its lightness is
/// turned instead, L + index / count wrapped into 0..1, so its layers are
/// evenly spaced greys (black and three layers: black, `#555555`,
/// `#aaaaaa`). A sound colour that is not `#rrggbb` is given back as it is.
pub fn turned_layer_color(sound_color: &str, index: usize, count: usize) -> String {
    let Some(channels) = color_channels(sound_color) else {
        return sound_color.to_owned();
    };
    let turn = if count > 1 {
        (index % count) as f32 / count as f32
    } else {
        0.0
    };
    if turn == 0.0 {
        return sound_color.to_owned();
    }
    let [red, green, blue] = channels.map(|channel| channel / 255.0);
    let largest = red.max(green).max(blue);
    let smallest = red.min(green).min(blue);
    let lightness = (largest + smallest) / 2.0;
    let spread = largest - smallest;
    if spread == 0.0 {
        let grey = ((lightness + turn).fract() * 255.0).round() as u8;
        return format!("#{grey:02x}{grey:02x}{grey:02x}");
    }
    let saturation = spread / (1.0 - (2.0 * lightness - 1.0).abs());
    let sector = if largest == red {
        ((green - blue) / spread).rem_euclid(6.0)
    } else if largest == green {
        (blue - red) / spread + 2.0
    } else {
        (red - green) / spread + 4.0
    };
    let hue = (sector * 60.0 + 360.0 * turn).rem_euclid(360.0);
    let chroma = (1.0 - (2.0 * lightness - 1.0).abs()) * saturation;
    let second = chroma * (1.0 - ((hue / 60.0).rem_euclid(2.0) - 1.0).abs());
    let floor = lightness - chroma / 2.0;
    let [red, green, blue] = match (hue / 60.0) as u8 {
        0 => [chroma, second, 0.0],
        1 => [second, chroma, 0.0],
        2 => [0.0, chroma, second],
        3 => [0.0, second, chroma],
        4 => [second, 0.0, chroma],
        _ => [chroma, 0.0, second],
    }
    .map(|channel| ((channel + floor) * 255.0).round().clamp(0.0, 255.0) as u8);
    format!("#{red:02x}{green:02x}{blue:02x}")
}

/// Whether `color` is written `#rrggbb`, as every colour in a scene file is.
pub fn is_color_code(color: &str) -> bool {
    color_channels(color).is_some()
}

fn color_channels(color: &str) -> Option<[f32; 3]> {
    let digits = color.strip_prefix('#')?;
    if digits.len() != 6 || !digits.chars().all(|digit| digit.is_ascii_hexdigit()) {
        return None;
    }
    let channel = |at: usize| {
        u8::from_str_radix(&digits[at..at + 2], 16)
            .ok()
            .map(f32::from)
    };
    Some([channel(0)?, channel(2)?, channel(4)?])
}

/// One take of a sound: its name, and how often it is chosen next to the
/// others.
#[derive(Debug, Clone, PartialEq)]
pub struct TakeDescription {
    pub name: String,
    pub chance: f32,
}

pub(super) fn beam_half_angle(kind: EmitterKind, pattern: DirectivityPattern) -> Option<f32> {
    if kind == EmitterKind::Field {
        return None;
    }
    match pattern {
        DirectivityPattern::Cone {
            outer, outer_gain, ..
        } if outer_gain < 1.0 => Some(outer),
        DirectivityPattern::Beam { half_width, .. } if half_width < std::f32::consts::PI - 1e-4 => {
            Some(half_width)
        }
        DirectivityPattern::Polar { alpha } if alpha < 1.0 => {
            Some(((0.5 - alpha) / (1.0 - alpha)).clamp(-1.0, 1.0).acos())
        }
        _ => None,
    }
}

/// A scene as a chooser shows it, read from the scene file alone: no audio
/// is decoded and no referenced file is opened.
#[derive(Debug, Clone, PartialEq)]
pub struct SceneSummary {
    pub title: String,
    pub kind: super::scene::SceneKind,
    /// In slot order, as they will play.
    pub sounds: Vec<SoundSummary>,
}

/// One sound in a scene summary.
#[derive(Debug, Clone, PartialEq)]
pub struct SoundSummary {
    pub name: String,
    /// UI color as `#rrggbb`, the same one the built scene reports.
    pub color: String,
    /// Where the sound starts, relative to the listener (m). Scene positions
    /// are all offset by the same spawn point, so this holds in the world too.
    pub offset_from_listener: Vec3,
}

impl SceneConfig {
    /// The summary of this scene, loaded from `path`.
    pub fn summary(&self, path: &str) -> SceneSummary {
        let listener = arr_to_vec3(self.listener.position);
        SceneSummary {
            title: self.title.clone().unwrap_or_else(|| title_from_path(path)),
            kind: self.kind,
            sounds: self
                .sounds
                .iter()
                .take(MAX_SOURCES)
                .enumerate()
                .map(|(slot, (id, entity))| SoundSummary {
                    name: display_name(id, entity),
                    color: source_color(entity, slot),
                    offset_from_listener: arr_to_vec3(entity.place.into()) - listener,
                })
                .collect(),
        }
    }
}

/// `scenes/river-bend.yaml` → "River Bend".
pub(super) fn title_from_path(path: &str) -> String {
    let stem = Path::new(path)
        .file_stem()
        .and_then(|stem| stem.to_str())
        .unwrap_or(path);
    stem.split(['-', '_'])
        .filter(|word| !word.is_empty())
        .map(|word| {
            let mut letters = word.chars();
            letters
                .next()
                .map(|first| first.to_uppercase().chain(letters).collect())
                .unwrap_or_default()
        })
        .collect::<Vec<String>>()
        .join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn beam_shape_comes_from_the_rendered_pattern() {
        use std::f32::consts::FRAC_PI_2;
        let cone = DirectivityPattern::Cone {
            inner: 0.3,
            outer: 0.7,
            outer_gain: 0.15,
        };
        assert_eq!(beam_half_angle(EmitterKind::Object, cone), Some(0.7));
        assert_eq!(
            beam_half_angle(EmitterKind::Object, DirectivityPattern::OMNI),
            None
        );
        assert_eq!(beam_half_angle(EmitterKind::Field, cone), None);
        assert_eq!(
            beam_half_angle(EmitterKind::Object, DirectivityPattern::cardioid()),
            Some(FRAC_PI_2)
        );
    }

    /// Each layer turns the sound's hue by 360° · index / count and keeps its
    /// saturation and lightness. `#ff6b35` is r = 1, g = 107/255 = 0.41961,
    /// b = 53/255 = 0.20784: L = (1 + 0.20784) / 2 = 0.60392, S = 0.79216 /
    /// (1 − 0.20784) = 1, H = 60 · (0.41961 − 0.20784) / 0.79216 = 16.04°.
    /// So C = 0.79216 and m = 0.20784 for every layer, and four layers are a
    /// quarter turn apart:
    /// - 106.04°: X = C · (1 − |1.7673 − 1|) = 0.18433, (X, C, 0) + m =
    ///   (0.39217, 1, 0.20784) → 100, 255, 53 = `#64ff35`;
    /// - 196.04°: X = C · (1 − |1.2673 − 1|) = 0.58042, (0, X, C) + m =
    ///   (0.20784, 0.78826, 1) → 53, 201, 255 = `#35c9ff`;
    /// - 286.04°: X = C · (1 − |0.7673 − 1|) = 0.60782, (X, 0, C) + m =
    ///   (0.81566, 0.20784, 1) → 208, 53, 255 = `#d035ff`.
    ///
    /// `#336699` (H = 210°, S = 0.5, L = 0.4: C = 0.4, m = 0.2) in three:
    /// 330° gives (C, 0, X) + m with X = 0.4 · (1 − |1.5 − 1|) = 0.2, so
    /// 0.6, 0.2, 0.4 → `#993366`; 90° gives (X, C, 0) + m, X = 0.2, so 0.4,
    /// 0.6, 0.2 → `#669933`. Black in three has no hue: its lightness turns,
    /// 0, 1/3, 2/3 → 0, 85, 170.
    #[test]
    fn each_layer_turns_its_sounds_colour_to_a_hue_of_its_own() {
        let pad: Vec<String> = (0..4)
            .map(|index| turned_layer_color("#ff6b35", index, 4))
            .collect();
        assert_eq!(pad, ["#ff6b35", "#64ff35", "#35c9ff", "#d035ff"]);
        let blue: Vec<String> = (0..3)
            .map(|index| turned_layer_color("#336699", index, 3))
            .collect();
        assert_eq!(blue, ["#336699", "#993366", "#669933"]);
        let greys: Vec<String> = (0..3)
            .map(|index| turned_layer_color("#000000", index, 3))
            .collect();
        assert_eq!(greys, ["#000000", "#555555", "#aaaaaa"]);
        assert_eq!(
            turned_layer_color("#ffffff", 0, 2),
            "#ffffff",
            "the first layer is the sound's colour, even white"
        );
        assert_eq!(turned_layer_color("#ffffff", 1, 2), "#808080");
        assert_eq!(
            turned_layer_color("#336699", 0, 1),
            "#336699",
            "one layer: the sound's"
        );
        assert_eq!(
            turned_layer_color("red", 1, 2),
            "red",
            "not #rrggbb: as it is"
        );
        assert!(is_color_code("#4fC3f7"));
        for refused in ["4fc3f7", "#4fc3f", "#4fc3f7a", "#4fc3g7", "", "blue"] {
            assert!(!is_color_code(refused), "{refused}");
        }
    }

    #[test]
    fn titles_come_from_the_file_name_when_the_scene_has_none() {
        assert_eq!(title_from_path("scenes/river-bend.yaml"), "River Bend");
        assert_eq!(
            title_from_path("nature_headphones.yaml"),
            "Nature Headphones"
        );
    }

    /// The summary is read without building, so it must still point each
    /// sound the way the built scene places it, and color it the same.
    #[test]
    fn summary_agrees_with_the_built_scene() {
        let path = "scenes/nature.yaml";
        let config = SceneConfig::load(path).expect("scene should load");
        let summary = config.summary(path);
        let built = config.build().expect("scene should build").description;

        assert_eq!(summary.title, "Nature");
        assert_eq!(summary.sounds.len(), built.sources.len());
        for (sound, source) in summary.sounds.iter().zip(&built.sources) {
            assert_eq!(sound.name, source.name);
            assert_eq!(sound.color, source.color);
            let built_offset = source.position - built.listener;
            assert!(
                (sound.offset_from_listener - built_offset).length() < 1e-4,
                "{} points elsewhere than it plays",
                sound.name
            );
        }
    }
}
