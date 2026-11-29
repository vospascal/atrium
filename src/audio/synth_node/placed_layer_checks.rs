//! A recipe's layers placed apart, on the node: with nothing placed it plays
//! exactly as before; placed, its voices add up to the sound whole, the
//! placed layer sits at the sound's position plus its offset, and what the
//! scene sets on the sound (mute, a layer's level) reaches it.

use atrium_core::layer_place::LayerPlace;
use atrium_core::layers::LayerSetting;
use atrium_core::source::{EmitterKind, SoundSource};
use atrium_core::types::Vec3;
use atrium_recipe::{Recipe, RecipeDef};

use super::SynthNode;
use crate::synth::recipe::RecipeSource;

const SAMPLE_RATE: f32 = 48_000.0;
const BLOCK: usize = 512;
/// Ten seconds of blocks.
const BLOCKS: usize = (10.0 * SAMPLE_RATE) as usize / BLOCK;
/// The recipe's layers: chords, colour, pings, swoosh.
const PINGS: usize = 2;
const WHERE: Vec3 = Vec3 {
    x: 0.0,
    y: 2.0,
    z: 1.2,
};

/// A chord with colour, a ping about every second and a swoosh every
/// second: all four layers sound within ten seconds.
fn recipe() -> Recipe {
    serde_yaml::from_str::<RecipeDef>(
        "chords: [{ name: D, notes: [D3, A3], colour: [E4] }]\nhold: 100 s\n\
         pings: [{ every: 1 s }]\nswoosh: { every: 1 s, rise: 0.3 s, fall: 0.3 s }\n",
    )
    .expect("parses")
    .resolve()
    .expect("valid")
}

/// A recipe node as the scene builder makes one: calibrated, metered.
fn node() -> SynthNode {
    let mut node = SynthNode::new(
        Box::new(RecipeSource::new(Vec3::ZERO, &recipe(), 1.0, 5)),
        WHERE,
    );
    node.amplitude = 0.3;
    node.unit_amplitude = 0.003;
    node.meter_signal(0.05);
    node
}

fn pings_at(offset: Vec3) -> Option<LayerPlace> {
    Some(LayerPlace { voice: 4, offset })
}

/// One block as the scene renders it: begun, then its own voice's samples
/// and its pings' voice's, each `BLOCK` long (silence for a voice it does
/// not have).
fn render_block(node: &mut SynthNode) -> (Vec<f32>, Vec<f32>) {
    render_block_of(node, PINGS)
}

/// One block as [`render_block`] renders it, with layer `layer`'s voice in
/// place of the pings'.
fn render_block_of(node: &mut SynthNode, layer: usize) -> (Vec<f32>, Vec<f32>) {
    node.begin_block(BLOCK, SAMPLE_RATE);
    let own = (0..BLOCK).map(|_| node.next_sample(SAMPLE_RATE)).collect();
    let placed = match node.layer_voice(layer) {
        Some(voice) => (0..BLOCK).map(|_| voice.next_sample(SAMPLE_RATE)).collect(),
        None => vec![0.0; BLOCK],
    };
    (own, placed)
}

/// With no layer placed, a node asked to begin its blocks plays the same
/// bits as one never asked, over 10 s: it makes nothing ahead, and has no
/// voice for a layer. So does one whose generator cannot tell its layers
/// apart, even when asked to place one.
#[test]
fn with_nothing_placed_it_plays_the_same_bits() {
    let mut untouched = node();
    let mut begun = node();
    assert!(begun.layers_separable());
    for _ in 0..BLOCKS {
        let (own, pings) = render_block(&mut begun);
        assert!(pings.iter().all(|&sample| sample == 0.0));
        for sample in own {
            assert_eq!(
                sample.to_bits(),
                untouched.next_sample(SAMPLE_RATE).to_bits()
            );
        }
    }
    assert_eq!(
        begun.signal().unwrap().relative_rms.to_bits(),
        untouched.signal().unwrap().relative_rms.to_bits()
    );

    use crate::synth::river::RiverSource;
    let river = || {
        SynthNode::new(
            Box::new(RiverSource::new(Vec3::ZERO, 0.8, 0.8, 3)),
            Vec3::ZERO,
        )
    };
    let (mut untouched, mut asked) = (river(), river());
    assert!(!asked.layers_separable());
    asked.set_layer_place(0, pings_at(Vec3::new(1.0, 0.0, 0.0)));
    assert_eq!(asked.layer_place(0), None);
    for _ in 0..20 {
        asked.begin_block(BLOCK, SAMPLE_RATE);
        assert!(asked.layer_voice(0).is_none());
        for _ in 0..BLOCK {
            assert_eq!(
                asked.next_sample(SAMPLE_RATE).to_bits(),
                untouched.next_sample(SAMPLE_RATE).to_bits()
            );
        }
    }
}

/// The pings placed before the first block: the own voice and the pings'
/// voice added up are the unplaced node's samples within 1e-6 over 10 s
/// (the same stems times the same gain, rounded in another order: some
/// 1e-8 at these levels). The pings' voice carries the pings (power), and
/// the own voice none of them.
#[test]
fn placed_its_voices_add_up_to_the_sound_whole() {
    let mut whole = node();
    let mut placed = node();
    placed.set_layer_place(PINGS, pings_at(Vec3::new(-4.0, 0.0, 0.0)));
    placed.settle_layers();
    let mut largest: f32 = 0.0;
    let mut pings_power = 0.0f64;
    for _ in 0..BLOCKS {
        let (own, pings) = render_block(&mut placed);
        for (own, pings) in own.iter().zip(&pings) {
            let expected = whole.next_sample(SAMPLE_RATE);
            largest = largest.max((own + pings - expected).abs());
            pings_power += (*pings as f64).powi(2);
        }
    }
    assert!(largest < 1e-6, "{largest}");
    assert!(pings_power > 0.0);
    // The meter hears the whole sound, as unplaced: the same reading
    // within rounding.
    let (heard, expected) = (
        placed.signal().unwrap().relative_rms,
        whole.signal().unwrap().relative_rms,
    );
    assert!(
        (heard - expected).abs() < 1e-5 * expected,
        "{heard} {expected}"
    );
}

/// Placed while it plays, then taken back: through both cross-fades the
/// voices still add up to the whole within 1e-6, because a layer's two
/// shares always add up to 1. The cross-fade is 10 ms, 480 samples: placed
/// at block 100, the pings' voice is silent before; taken back at block
/// 300, it has faded out within that block (480 < 512) and is silent, and
/// has no voice, from the next.
#[test]
fn placing_and_taking_back_cross_fades_without_a_gap() {
    let mut whole = node();
    let mut placed = node();
    let mut largest: f32 = 0.0;
    for block in 0..BLOCKS {
        if block == 100 {
            placed.set_layer_place(PINGS, pings_at(Vec3::new(-4.0, 0.0, 0.0)));
        }
        if block == 300 {
            placed.set_layer_place(PINGS, None);
        }
        let (own, pings) = render_block(&mut placed);
        if !(100..=300).contains(&block) {
            assert!(pings.iter().all(|&sample| sample == 0.0), "block {block}");
        }
        if block > 300 {
            assert!(placed.layer_voice(PINGS).is_none());
        }
        for (own, pings) in own.iter().zip(&pings) {
            let expected = whole.next_sample(SAMPLE_RATE);
            largest = largest.max((own + pings - expected).abs());
        }
    }
    assert!(largest < 1e-6, "{largest}");
}

/// The pings' voice sits at the sound's position plus its offset; moved,
/// the sound takes it along; a new offset moves it alone. It is a point
/// although the recipe is ambient, and takes the sound's reference
/// distance, spread, directivity and facing, later edits included.
#[test]
fn the_placed_layer_sits_at_its_offset_from_the_sound() {
    let mut node = node();
    node.ref_dist = 2.5;
    let offset = Vec3::new(-4.0, 1.0, 0.0);
    node.set_layer_place(PINGS, pings_at(offset));
    assert_eq!(node.layer_place(PINGS), pings_at(offset));
    assert_eq!(node.emitter_kind(), EmitterKind::Field);
    let voice = node.layer_voice(PINGS).expect("placed");
    assert_eq!(voice.position(), WHERE + offset);
    assert_eq!(voice.emitter_kind(), EmitterKind::Object);
    assert_eq!(voice.ref_distance(), 2.5);
    assert!(voice.is_active());

    let moved = Vec3::new(3.0, -1.0, 1.5);
    node.set_position(moved);
    assert_eq!(node.layer_voice(PINGS).unwrap().position(), moved + offset);

    let further = Vec3::new(0.0, 5.0, 0.0);
    node.set_layer_place(PINGS, pings_at(further));
    assert_eq!(node.position(), moved, "the sound stays");
    assert_eq!(node.layer_voice(PINGS).unwrap().position(), moved + further);

    node.set_spread(0.4);
    node.set_facing(std::f32::consts::FRAC_PI_2);
    node.set_directivity(atrium_core::directivity::DirectivityPattern::cardioid());
    let voice = node.layer_voice(PINGS).unwrap();
    assert_eq!(voice.spread(), 0.4);
    assert!((voice.orientation() - Vec3::new(0.0, 1.0, 0.0)).length() < 1e-6);
    assert!(matches!(
        voice.directivity(),
        atrium_core::directivity::DirectivityPattern::Polar { alpha } if alpha == 0.5
    ));
    // Another layer, not placed, has no voice.
    assert!(node.layer_voice(0).is_none());
}

/// Muting the sound mutes its placed layer: the mute fade (10 ms) is applied
/// when the block is made, so after it both voices are silent, and the
/// placed voice says it is muted.
#[test]
fn a_muted_sound_mutes_its_placed_layer() {
    let mut node = node();
    node.set_layer_place(PINGS, pings_at(Vec3::new(-4.0, 0.0, 0.0)));
    node.settle_layers();
    for _ in 0..50 {
        render_block(&mut node);
    }
    node.set_muted(true);
    assert!(node.layer_voice(PINGS).unwrap().is_muted());
    render_block(&mut node);
    for _ in 0..200 {
        let (own, pings) = render_block(&mut node);
        assert!(own.iter().chain(&pings).all(|&sample| sample == 0.0));
    }
}

/// A placed layer's level, mute and solo still work through `set_layer`,
/// at its place: −12 dB makes its voice 10^(−12/20) = 0.251189 of the same
/// node's at 0 dB, sample by sample (within 1e-6 of each sample's size);
/// muted, its voice is silent and the own voice unchanged; soloed, the own
/// voice is silent and its voice unchanged.
#[test]
fn a_placed_layers_level_mute_and_solo_still_work() {
    let placed = || {
        let mut node = node();
        node.set_layer_place(PINGS, pings_at(Vec3::new(-4.0, 0.0, 0.0)));
        node
    };
    let setting = |level_db: f32, solo: bool, mute: bool| LayerSetting {
        level_db,
        solo,
        mute,
    };
    for (changed, check) in [
        (setting(-12.0, false, false), "level"),
        (setting(0.0, false, true), "mute"),
        (setting(0.0, true, false), "solo"),
    ] {
        let mut reference = placed();
        let mut node = placed();
        node.set_layer(PINGS, changed);
        reference.settle_layers();
        node.settle_layers();
        for _ in 0..BLOCKS / 2 {
            let (reference_own, reference_pings) = render_block(&mut reference);
            let (own, pings) = render_block(&mut node);
            for frame in 0..BLOCK {
                let (expected_own, expected_pings) = match check {
                    "level" => (
                        reference_own[frame],
                        reference_pings[frame] * 10.0_f32.powf(-12.0 / 20.0),
                    ),
                    "mute" => (reference_own[frame], 0.0),
                    _ => (0.0, reference_pings[frame]),
                };
                let tolerance = 1e-6 * expected_pings.abs().max(1e-3);
                assert!(
                    (pings[frame] - expected_pings).abs() <= tolerance,
                    "{check}: {} against {expected_pings}",
                    pings[frame]
                );
                assert!(
                    (own[frame] - expected_own).abs() <= 1e-9,
                    "{check}: own {} against {expected_own}",
                    own[frame]
                );
            }
        }
    }
}

/// A block larger than the buffers (8192 frames) is not made ahead: the own
/// voice plays the sound whole, the same bits as the unplaced node, and the
/// pings' voice is silent; nothing is read out of bounds.
#[test]
fn a_block_too_large_plays_the_sound_whole() {
    let mut whole = node();
    let mut placed = node();
    placed.set_layer_place(PINGS, pings_at(Vec3::new(-4.0, 0.0, 0.0)));
    placed.settle_layers();
    let frames = crate::pipeline::LARGEST_EXPECTED_CALLBACK_FRAMES + 1;
    placed.begin_block(frames, SAMPLE_RATE);
    for _ in 0..frames {
        assert_eq!(
            placed.next_sample(SAMPLE_RATE).to_bits(),
            whole.next_sample(SAMPLE_RATE).to_bits()
        );
    }
    let voice = placed.layer_voice(PINGS).expect("still placed");
    assert!((0..frames).all(|_| voice.next_sample(SAMPLE_RATE) == 0.0));
}

/// Every generator that hands its layers over (`layer_checks::SEPARABLE`),
/// its last layer placed before the first block (its last that sounds at its
/// defaults, `layer_checks::SILENT_AT_DEFAULTS`: the canopy wind's leaf
/// contacts rather than its branches, the storm wind's debris rather than
/// its structure): over 3 s the own voice and
/// the layer's voice added up are the unplaced node's samples within 1e-6
/// of the sound's peak (the same stems times the same gains, rounded in
/// another order), and the layer's voice carries the layer (power). Prints,
/// per generator, the largest difference against the peak.
#[test]
fn every_separable_generators_placed_layer_adds_up_to_the_sound_whole() {
    let blocks = (3.0 * SAMPLE_RATE) as usize / BLOCK;
    for (name, layers, made) in super::layer_checks::separable() {
        let node = |generator| {
            let mut node = SynthNode::new(generator, WHERE);
            node.amplitude = 1.0;
            node
        };
        let (mut whole, mut placed) = (node(made()), node(made()));
        let last = (0..layers)
            .rev()
            .find(|&layer| {
                !super::layer_checks::SILENT_AT_DEFAULTS
                    .iter()
                    .any(|&(silent, silent_layer, _)| silent == name && silent_layer == layer)
            })
            .expect("a layer that sounds");
        assert!(placed.layers_separable(), "{name}");
        placed.set_layer_place(last, pings_at(Vec3::new(-4.0, 0.0, 0.0)));
        placed.settle_layers();
        let (mut largest, mut peak) = (0.0f32, 0.0f32);
        let mut placed_power = 0.0f64;
        for _ in 0..blocks {
            let (own, layer) = render_block_of(&mut placed, last);
            for (own, layer) in own.iter().zip(&layer) {
                let expected = whole.next_sample(SAMPLE_RATE);
                peak = peak.max(expected.abs());
                largest = largest.max((own + layer - expected).abs());
                placed_power += (*layer as f64).powi(2);
            }
        }
        println!(
            "{name}, layer {last} placed: voices off the whole by {largest:e} at most, \
             {:.2e} of its peak {peak:.4}",
            largest / peak
        );
        assert!(largest <= 1e-6 * peak, "{name}: {largest} against {peak}");
        assert!(placed_power > 0.0, "{name}: its placed layer is silent");
    }
}

/// A generator of one steady layer (0.5) that gains a second (0.25) after a
/// second, as a focus tone gains a line when its pitch changes.
struct Growing {
    samples: usize,
}

impl Growing {
    fn layers(&mut self) -> ([f32; 2], usize) {
        self.samples += 1;
        let count = if self.samples > SAMPLE_RATE as usize {
            2
        } else {
            1
        };
        ([0.5, 0.25], count)
    }
}

impl SoundSource for Growing {
    fn next_sample(&mut self, sample_rate: f32) -> f32 {
        self.next_mixed(sample_rate, &mut atrium_core::layers::LayerMix::untouched())
    }

    fn layer_count(&self) -> usize {
        if self.samples > SAMPLE_RATE as usize {
            2
        } else {
            1
        }
    }

    fn next_mixed(&mut self, _sample_rate: f32, mix: &mut atrium_core::layers::LayerMix) -> f32 {
        let (layers, count) = self.layers();
        mix.sum(0, &layers[..count])
    }

    fn layers_separable(&self) -> bool {
        true
    }

    fn next_stems(
        &mut self,
        _sample_rate: f32,
        mix: &mut atrium_core::layers::LayerMix,
        stems: &mut [f32; atrium_core::layers::MOST_LAYERS],
    ) -> bool {
        let (layers, count) = self.layers();
        mix.weigh(0, &layers[..count], &mut stems[..count]);
        true
    }

    fn position(&self) -> Vec3 {
        Vec3::ZERO
    }

    fn tick(&mut self, _dt: f32) {}
}

/// A layer the generator gains while another is placed is heard: with the
/// first layer (0.5) placed, the second (0.25), which begins after a
/// second, sounds from the sound's own voice. At the node's amplitude of
/// 0.5 that is 0.125 from its own voice and 0.25 from the placed one.
#[test]
fn a_layer_gained_while_another_is_placed_is_heard() {
    let mut node = SynthNode::new(Box::new(Growing { samples: 0 }), WHERE);
    node.set_layer_place(0, pings_at(Vec3::ZERO));
    let blocks = (2.0 * SAMPLE_RATE) as usize / BLOCK;
    let mut last = (Vec::new(), Vec::new());
    for _ in 0..blocks {
        last = render_block_of(&mut node, 0);
    }
    let (own, placed) = last;
    assert!(
        own.iter().all(|&sample| (sample - 0.125).abs() < 1e-6),
        "{:?}",
        &own[..4]
    );
    assert!(
        placed.iter().all(|&sample| (sample - 0.25).abs() < 1e-6),
        "{:?}",
        &placed[..4]
    );
}

/// A recipe's pedal placed apart, as any layer: a chord with colour over a
/// pedal on E2 (layers chords, colour, pedal). Placed before the first
/// block, the own voice and the pedal's voice added up are the unplaced
/// node's samples within 1e-6 over 10 s; the pedal's voice carries E2 and
/// the own voice next to none of it (more than 60 dB under).
#[test]
fn a_recipes_pedal_placed_apart_is_a_voice_of_its_own() {
    const PEDAL: usize = 2;
    let pedalled = || {
        let recipe = serde_yaml::from_str::<RecipeDef>(
            "chords: [{ name: D, notes: [D3, A3], colour: [E4] }]\nhold: 100 s\n\
             pedal: { notes: [E2], level: 9 }\n",
        )
        .expect("parses")
        .resolve()
        .expect("valid");
        let mut node = SynthNode::new(
            Box::new(RecipeSource::new(Vec3::ZERO, &recipe, 1.0, 5)),
            WHERE,
        );
        node.amplitude = 0.3;
        node.unit_amplitude = 0.003;
        node
    };
    let mut whole = pedalled();
    let mut placed = pedalled();
    placed.set_layer_place(PEDAL, pings_at(Vec3::new(-4.0, 0.0, 0.0)));
    placed.settle_layers();
    let mut largest: f32 = 0.0;
    let (mut own_voice, mut pedal_voice) = (Vec::new(), Vec::new());
    for _ in 0..BLOCKS {
        let (own, pedal) = render_block_of(&mut placed, PEDAL);
        for (own, pedal) in own.iter().zip(&pedal) {
            let expected = whole.next_sample(SAMPLE_RATE);
            largest = largest.max((own + pedal - expected).abs());
        }
        own_voice.extend(own);
        pedal_voice.extend(pedal);
    }
    assert!(largest < 1e-6, "{largest}");
    let steady = |samples: &[f32]| {
        crate::synth::test_support::amplitude_at(
            &samples[(5.0 * SAMPLE_RATE) as usize..],
            SAMPLE_RATE,
            82.407,
        )
    };
    let (in_own, in_pedal) = (steady(&own_voice), steady(&pedal_voice));
    assert!(in_own < 0.001 * in_pedal, "{in_own} {in_pedal}");
}

/// Each of a recipe's noise layers placed apart, as any layer: a chord with
/// colour over a pedal, then a hum and an air (layers chords, colour, pedal,
/// hum, air). Each noise placed alone before the first block: the own voice
/// and the noise's voice added up are the unplaced node's samples within
/// 1e-6 over 10 s, and the noise's voice carries power.
#[test]
fn a_recipes_noise_layers_placed_apart_are_voices_of_their_own() {
    let noisy = || {
        let recipe = serde_yaml::from_str::<RecipeDef>(
            "chords: [{ name: D, notes: [D3, A3], colour: [E4] }]\nhold: 100 s\n\
             pedal: { notes: [E2], level: 9 }\n\
             noise: [{ name: hum, band: 150..260 Hz, level: -10 }, \
             { name: air, band: 1500..9000 Hz, colour: pink, level: -20 }]\n",
        )
        .expect("parses")
        .resolve()
        .expect("valid");
        assert_eq!(recipe.layers(), ["chords", "colour", "pedal", "hum", "air"]);
        let mut node = SynthNode::new(
            Box::new(RecipeSource::new(Vec3::ZERO, &recipe, 1.0, 5)),
            WHERE,
        );
        node.amplitude = 0.3;
        node.unit_amplitude = 0.003;
        node
    };
    for layer in [3, 4] {
        let mut whole = noisy();
        let mut placed = noisy();
        placed.set_layer_place(layer, pings_at(Vec3::new(-4.0, 0.0, 0.0)));
        placed.settle_layers();
        let mut largest: f32 = 0.0;
        let mut noise_power = 0.0f64;
        for _ in 0..BLOCKS {
            let (own, noise) = render_block_of(&mut placed, layer);
            for (own, noise) in own.iter().zip(&noise) {
                let expected = whole.next_sample(SAMPLE_RATE);
                largest = largest.max((own + noise - expected).abs());
                noise_power += (*noise as f64).powi(2);
            }
        }
        assert!(largest < 1e-6, "layer {layer}: {largest}");
        assert!(noise_power > 0.0, "layer {layer}: its voice is silent");
    }
}
