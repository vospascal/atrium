//! A layer placed apart from its sound, as a scene file writes it: the
//! scene's layer voices taken in scene order, the colour each layer is drawn
//! in, and every way a scene can ask for what cannot be.

use atrium_core::types::Vec3;

use crate::config::description::turned_layer_color;
use crate::config::scene::SceneConfig;

/// A dry scene with `sounds` (the `sounds:` section's entries, indented two
/// spaces).
fn scene_with(sounds: &str) -> SceneConfig {
    let yaml = format!(
        "\
listener:
  position: [0.0, 0.0, 1.2]
  yaw_degrees: 90
speakers:
  layout: stereo
  render_mode: hrtf
sounds:
{sounds}"
    );
    serde_yaml::from_str(&yaml).unwrap_or_else(|error| panic!("{yaml}\n{error}"))
}

/// A Calm 2 recipe called `id` at (0, 2, 1.2), with `layers` (a flow
/// mapping of its layers by key).
fn recipe(id: &str, layers: &str) -> String {
    format!(
        "  {id}:
    sound:
      preset: sources/recipes/calm-2.yaml
      layers: {layers}
    place: [0.0, 2.0, 1.2]
"
    )
}

/// Why a scene was refused.
fn refusal(scene: SceneConfig) -> String {
    match scene.build() {
        Ok(_) => panic!("the scene was built"),
        Err(error) => error.to_string(),
    }
}

/// The voices are taken lowest first in scene order: `first` places its
/// pings (layer 2) and swoosh (layer 3), so they take voices 0 and 1, and
/// `second` its chords (layer 0), voice 2. Each keeps the offset it was
/// written with, the sound's place plus it being where it is heard. A layer
/// with no colour of its own is drawn in the sound's colour turned to a hue
/// of its own, a quarter turn a layer (slot 0's palette colour `#ff6b35`,
/// four layers: `#ff6b35`, `#64ff35`, `#35c9ff`, `#d035ff`, worked out by
/// hand at `turned_layer_color`'s test); one with a colour, in its own.
#[test]
fn placed_layers_take_the_scenes_voices_lowest_first_in_scene_order() {
    let scene = scene_with(
        &(recipe(
            "first",
            "{ pings: { place: [-2.0, -0.5, 0.0] }, swoosh: { place: [1.2, -2.6, 0.6], \
             color: \"#4fc3f7\" } }",
        ) + &recipe("second", "{ chords: { place: [0.0, 0.0, 1.5] } }")),
    );
    let built = scene.build().expect("it builds").description;
    let voices = |slot: usize| -> Vec<(String, Option<u8>, Option<Vec3>)> {
        built.sources[slot]
            .layers
            .iter()
            .map(|layer| {
                (
                    layer.key.clone(),
                    layer.place.map(|place| place.voice),
                    layer.place.map(|place| place.offset),
                )
            })
            .collect()
    };
    assert_eq!(
        voices(0),
        [
            ("chords".to_string(), None, None),
            ("colour".to_string(), None, None),
            (
                "pings".to_string(),
                Some(0),
                Some(Vec3::new(-2.0, -0.5, 0.0))
            ),
            (
                "swoosh".to_string(),
                Some(1),
                Some(Vec3::new(1.2, -2.6, 0.6))
            ),
        ]
    );
    assert_eq!(
        voices(1)[0],
        (
            "chords".to_string(),
            Some(2),
            Some(Vec3::new(0.0, 0.0, 1.5))
        )
    );
    assert!(voices(1)[1..].iter().all(|(_, voice, _)| voice.is_none()));
    assert!(built.sources.iter().all(|source| source.layers_separable));

    let colors: Vec<&str> = built.sources[0]
        .layers
        .iter()
        .map(|layer| layer.color.as_str())
        .collect();
    assert_eq!(colors, ["#ff6b35", "#64ff35", "#35c9ff", "#4fc3f7"]);
    let own: Vec<bool> = built.sources[0]
        .layers
        .iter()
        .map(|layer| layer.own_color)
        .collect();
    assert_eq!(own, [false, false, false, true]);
    assert_eq!(built.sources[0].color, "#ff6b35");
    assert_eq!(
        turned_layer_color("#ff6b35", 3, 4),
        "#d035ff",
        "what the swoosh would be"
    );
    // Slot 1's palette colour, `#ffc107`, for its first layer.
    assert_eq!(built.sources[1].layers[0].color, "#ffc107");
}

/// Four recipes placing all four of their layers take all sixteen voices;
/// a fifth that places its first layer is refused, naming it.
#[test]
fn a_seventeenth_placed_layer_is_refused_by_name() {
    let every_layer = "{ chords: { place: [0, 0, 1] }, colour: { place: [1, 0, 0] }, \
                       pings: { place: [-1, 0, 0] }, swoosh: { place: [0, -1, 0] } }";
    let mut sounds: String = (1..=4)
        .map(|number| recipe(&format!("pad-{number}"), every_layer))
        .collect();
    let full = scene_with(&sounds)
        .build()
        .expect("sixteen fit")
        .description;
    let mut held: Vec<u8> = full
        .sources
        .iter()
        .flat_map(|source| source.layers.iter().filter_map(|layer| layer.place))
        .map(|place| place.voice)
        .collect();
    held.sort_unstable();
    assert_eq!(held, (0..16).collect::<Vec<u8>>());

    sounds += &recipe("pad-5", "{ chords: { place: [0, 0, 1] } }");
    assert_eq!(
        refusal(scene_with(&sounds)),
        "sound `pad-5` layer `chords` cannot be placed apart: the scene's 16 placed layers \
         are all in use"
    );
}

/// What a scene cannot have is refused with the sound and the layer as the
/// file writes them: a place on a layer of rain v2, whose layers meet in
/// its output filter and cannot be told apart; a colour that is not
/// `#rrggbb`; a layer the sound does not have.
#[test]
fn a_layer_that_cannot_be_as_written_is_refused_by_name() {
    let rain = scene_with(
        "  rain:
    sound:
      preset: sources/weather/synth-rain-v2.yaml
      layers: { drops: { place: [1.0, 0.0, 0.0] } }
    place: [0.0, 4.0, 0.0]
",
    );
    assert_eq!(
        refusal(rain),
        "sound `rain` layer `drops` has a place, but its layers cannot be placed apart yet"
    );
    assert_eq!(
        refusal(scene_with(&recipe("pad", "{ pings: { color: blue } }"))),
        "sound `pad` layer `pings`: colour `blue` is not #rrggbb"
    );
    assert_eq!(
        refusal(scene_with(&recipe(
            "pad",
            "{ bells: { place: [1, 0, 0] } }"
        ))),
        "sound `pad` has no layer `bells`; its layers are chords, colour, pings, swoosh"
    );
}
