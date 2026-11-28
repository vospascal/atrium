//! The scene's layer voices: a recipe's pings given a place of their own,
//! the table of who holds which voice, and what is heard from where.

use atrium_core::commands::Command;
use atrium_core::layer_place::{lowest_free_layer_voice, LayerPlace, LayerVoiceOwner};
use atrium_core::layers::LayerSetting;
use atrium_core::source::SoundSource;
use atrium_core::types::Vec3;

use crate::audio::silence_node::SilenceNode;
use crate::audio::synth_node::SynthNode;
use crate::config::SceneConfig;
use crate::engine::edit::SceneEdit;
use crate::engine::scene::AudioScene;

const SAMPLE_RATE: f32 = 48_000.0;
const BLOCK: usize = 512;
/// Calm's layers: chords, colour, pings, swoosh.
const COLOUR: u8 = 1;
const PINGS: u8 = 2;
/// Where a recipe swapped in is put (anywhere will do).
const RIGHT: Vec3 = Vec3 {
    x: 2.0,
    y: 0.0,
    z: 1.2,
};
/// The scene's sound is 2 m to the listener's right (the listener faces +Y,
/// yaw 90°, so +X is to the right); this takes a layer from it to 2 m to
/// the listener's left.
const TO_THE_LEFT: Vec3 = Vec3 {
    x: -4.0,
    y: 0.0,
    z: 0.0,
};

/// Calm as a point to the right of the listener, on headphones, in the dry
/// space (no environment: the direct sound alone, so each ear hears where
/// the sound is and nothing of the room).
const SCENE: &str = "\
kind: listening
listener:
  position: [0.0, 0.0, 1.2]
  yaw_degrees: 90
speakers:
  layout: stereo
  render_mode: hrtf
sounds:
  pad:
    sound:
      preset: sources/recipes/calm.yaml
      level: 60
    place: [2.0, 0.0, 1.2]
    shape:
      ambient: false
";

fn scene() -> AudioScene {
    let config: SceneConfig = serde_yaml::from_str(SCENE).expect("parses");
    let mut scene = config.build().expect("builds").scene;
    scene.sample_rate = SAMPLE_RATE;
    scene.init_pipelines();
    scene
}

fn send(scene: &mut AudioScene, commands: &[Command]) {
    let (mut producer, mut consumer) = rtrb::RingBuffer::new(commands.len().max(1));
    for &command in commands {
        producer.push(command).expect("room");
    }
    scene.process_commands(&mut consumer);
}

fn place(layer: u8, voice: u8, offset: Vec3) -> Command {
    Command::layer_place(0, layer, Some(LayerPlace { voice, offset }))
}

fn render(scene: &mut AudioScene, blocks: usize) -> Vec<f32> {
    let channels = scene.speaker_layout.total_channels();
    let mut output = vec![0.0; BLOCK * channels];
    let mut rendered = Vec::with_capacity(blocks * output.len());
    for _ in 0..blocks {
        scene.render(&mut output, channels);
        rendered.extend_from_slice(&output);
    }
    rendered
}

fn owner(layer: u8) -> LayerVoiceOwner {
    LayerVoiceOwner { source: 0, layer }
}

/// Placing takes the voice the command names; moving keeps it and moves
/// the layer alone; a second layer takes another, and the lowest free one
/// is then the gap below it. A layer moved to another voice gives up the
/// first. Taken back, a layer keeps its voice through the block it fades
/// out in (10 ms, within one 512-frame block) and frees it after. A voice
/// the scene does not have, a layer the sound does not have, or a sound
/// whose layers cannot be told apart are passed over.
#[test]
fn the_table_follows_placing_moving_and_taking_back() {
    let mut scene = scene();
    assert!(scene.layer_voices_in_use().is_empty());
    send(&mut scene, &[place(PINGS, 3, TO_THE_LEFT)]);
    assert_eq!(scene.layer_voices_in_use(), [(3, owner(PINGS))]);

    let moved = Vec3::new(-4.0, 1.0, 0.0);
    send(&mut scene, &[place(PINGS, 3, moved)]);
    assert_eq!(scene.layer_voices_in_use(), [(3, owner(PINGS))]);
    // Two metres to the listener's right, wherever the scene put the room.
    let sound = scene.sources[0].position();
    assert_eq!(sound - scene.listener.position, Vec3::new(2.0, 0.0, 0.0));
    let voice = scene.sources[0].layer_voice(PINGS as usize).unwrap();
    assert_eq!(voice.position(), sound + moved);

    send(&mut scene, &[place(COLOUR, 0, Vec3::new(0.0, 1.0, 0.0))]);
    let in_use = scene.layer_voices_in_use();
    assert_eq!(in_use, [(0, owner(COLOUR)), (3, owner(PINGS))]);
    assert_eq!(
        lowest_free_layer_voice(in_use.iter().map(|(voice, _)| *voice)),
        Some(1)
    );
    send(&mut scene, &[place(PINGS, 5, moved)]);
    assert_eq!(
        scene.layer_voices_in_use(),
        [(0, owner(COLOUR)), (5, owner(PINGS))]
    );

    send(
        &mut scene,
        &[
            place(PINGS, 16, moved),
            place(7, 6, moved),
            Command::layer_place(
                1,
                0,
                Some(LayerPlace {
                    voice: 7,
                    offset: moved,
                }),
            ),
        ],
    );
    assert_eq!(
        scene.layer_voices_in_use(),
        [(0, owner(COLOUR)), (5, owner(PINGS))]
    );

    render(&mut scene, 2);
    send(&mut scene, &[Command::layer_place(0, PINGS, None)]);
    assert_eq!(scene.sources[0].layer_place(PINGS as usize), None);
    assert_eq!(scene.layer_voices_in_use().len(), 2, "still fading out");
    render(&mut scene, 1);
    assert_eq!(scene.layer_voices_in_use().len(), 2, "heard fading out");
    render(&mut scene, 1);
    assert_eq!(scene.layer_voices_in_use(), [(0, owner(COLOUR))]);
}

/// A sound removed from its slot frees the voices its layers held; one
/// swapped in with a layer already placed takes its voice.
#[test]
fn a_sound_swapped_out_frees_its_voices_and_one_swapped_in_takes_its_own() {
    let mut scene = scene();
    send(
        &mut scene,
        &[place(PINGS, 3, TO_THE_LEFT), place(COLOUR, 4, TO_THE_LEFT)],
    );
    render(&mut scene, 1);
    let (mut edits, edits_in) = rtrb::RingBuffer::new(2);
    scene.scene_edits = Some(edits_in);
    let pushed = edits.push(SceneEdit::RemoveSource {
        slot: 0,
        filler: Box::new(SilenceNode),
    });
    assert!(pushed.is_ok(), "room");
    render(&mut scene, 1);
    assert!(scene.layer_voices_in_use().is_empty());

    let recipe = serde_yaml::from_str::<atrium_recipe::RecipeDef>(
        "chords: [{ name: D, notes: [D3] }]\npings: [{}]\n",
    )
    .expect("parses")
    .resolve()
    .expect("valid");
    let mut node = SynthNode::new(
        Box::new(crate::synth::recipe::RecipeSource::new(
            RIGHT, &recipe, 1.0, 1,
        )),
        RIGHT,
    );
    node.set_layer_place(
        PINGS as usize,
        Some(LayerPlace {
            voice: 9,
            offset: TO_THE_LEFT,
        }),
    );
    let pushed = edits.push(SceneEdit::AddSource {
        slot: 0,
        source: Box::new(node),
        bands: [0.0; crate::audio::spectral_profile::BARK_BANDS],
        amplitude: 0.0,
    });
    assert!(pushed.is_ok(), "room");
    render(&mut scene, 1);
    assert_eq!(scene.layer_voices_in_use(), [(9, owner(PINGS))]);
}

/// `ResetScene` puts back the layer places the scene was built with: a
/// layer built placed returns to its voice and offset (moved live, it comes
/// back; it never left its voice, so it does not fade), and one placed live
/// goes back to its sound, freeing its voice once faded. (A scene file
/// cannot place a layer yet; the build's own step is taken by hand here.)
#[test]
fn reset_puts_back_the_places_the_scene_was_built_with() {
    let mut scene = scene();
    let built = LayerPlace {
        voice: 2,
        offset: TO_THE_LEFT,
    };
    scene.sources[0].set_layer_place(PINGS as usize, Some(built));
    scene.keep_built_layer_places();
    assert_eq!(scene.layer_voices_in_use(), [(2, owner(PINGS))]);

    send(
        &mut scene,
        &[
            place(PINGS, 2, Vec3::new(0.0, 3.0, 0.0)),
            place(COLOUR, 7, Vec3::new(0.0, -3.0, 0.0)),
        ],
    );
    render(&mut scene, 2);
    send(&mut scene, &[Command::ResetScene]);
    assert_eq!(scene.sources[0].layer_place(PINGS as usize), Some(built));
    assert_eq!(scene.sources[0].layer_place(COLOUR as usize), None);
    render(&mut scene, 2);
    assert_eq!(scene.layer_voices_in_use(), [(2, owner(PINGS))]);
}

/// Energy of each ear, and the lag (samples) at which the right ear best
/// matches the left: positive when the right ear hears it later.
fn ears(stereo: &[f32]) -> (f64, f64, i32) {
    let left: Vec<f64> = stereo.iter().step_by(2).map(|&s| s as f64).collect();
    let right: Vec<f64> = stereo
        .iter()
        .skip(1)
        .step_by(2)
        .map(|&s| s as f64)
        .collect();
    let energy = |channel: &[f64]| channel.iter().map(|s| s * s).sum::<f64>();
    const MOST_LAG: i32 = 64;
    let correlation = |lag: i32| {
        let mut sum = 0.0;
        for index in MOST_LAG as usize..left.len() - MOST_LAG as usize {
            sum += left[index] * right[(index as i32 + lag) as usize];
        }
        sum
    };
    let lag = (-MOST_LAG..=MOST_LAG)
        .max_by(|&a, &b| correlation(a).total_cmp(&correlation(b)))
        .unwrap();
    (energy(&left), energy(&right), lag)
}

/// The pings placed 2 m to the listener's left while the sound stays 2 m
/// to the right, 40 s of Calm on headphones (time for a handful of pings:
/// the lower every 5-12 s, the higher every 9-20 s), the first second left
/// out. Heard alone (soloed), the pings are louder in the left ear and
/// reach it first; the rest of the sound (the pings muted) is louder in the
/// right ear and reaches it first; and the two renders add up to the render
/// of the whole sound.
///
/// By hand: a source at 90° reaches the near ear first. For sound this low
/// (ka < 1 below 625 Hz, a = 8.75 cm) the spherical head's interaural delay
/// is Kuhn's low-frequency limit, 3a/c · sin θ = 3 · 0.0875/343 = 0.765 ms,
/// 37 samples at 48 kHz (Woodworth's 0.656 ms holds above ka = 1); a real
/// head measured into the HRTF is a little larger, so the lag must lie
/// within 30 to 46 samples, on the near side. The head shadows the far ear:
/// by Brown and Duda's spherical head, about 1 dB at 300 Hz and 3 dB at
/// 625 Hz (ka = 1), more where the pinna adds. The pings (262-784 Hz, with
/// their octaves) must be at least 2 dB louder at the near ear, the rest
/// (chords under their 400 Hz cutoff, colour notes up to 784 Hz) at least
/// 1 dB. Measured on 2026-11-28: the pings 4.4 dB and 37 samples, the rest
/// 2.5 dB and 40 samples.
#[test]
fn a_placed_layer_is_heard_from_its_place() {
    let rendered = |setting: LayerSetting| {
        let mut scene = scene();
        send(
            &mut scene,
            &[
                place(PINGS, 0, TO_THE_LEFT),
                Command::SetSourceLayer {
                    index: 0,
                    layer: PINGS,
                    setting,
                },
            ],
        );
        let blocks = (40.0 * SAMPLE_RATE) as usize / BLOCK;
        let stereo = render(&mut scene, blocks);
        stereo[2 * SAMPLE_RATE as usize..].to_vec()
    };
    let pings = rendered(LayerSetting {
        solo: true,
        ..LayerSetting::UNTOUCHED
    });
    let rest = rendered(LayerSetting {
        mute: true,
        ..LayerSetting::UNTOUCHED
    });
    let whole = rendered(LayerSetting::UNTOUCHED);
    // The two are the whole, split: the voice at the sound's place plays the
    // same samples with the pings muted as with them placed away, and the
    // pings' voice the same soloed as not, so the render of all of it is
    // their sum, to rounding.
    let peak = whole
        .iter()
        .fold(0.0f32, |peak, sample| peak.max(sample.abs()));
    let largest = whole
        .iter()
        .zip(pings.iter().zip(&rest))
        .map(|(whole, (pings, rest))| (whole - pings - rest).abs())
        .fold(0.0f32, f32::max);
    assert!(largest < 1e-5 * peak, "{largest} against a peak of {peak}");
    let (left, right, lag) = ears(&pings);
    let pings_db = 10.0 * (left / right).log10();
    let (left, right, rest_lag) = ears(&rest);
    let rest_db = 10.0 * (right / left).log10();
    assert!(pings_db > 2.0, "the pings {pings_db} dB louder on the left");
    assert!(
        (30..=46).contains(&lag),
        "the pings reach the right ear {lag} samples later"
    );
    assert!(rest_db > 1.0, "the rest {rest_db} dB louder on the right");
    assert!(
        (-46..=-30).contains(&rest_lag),
        "the rest reaches the left ear {} samples later",
        -rest_lag
    );
}
