//! A sound's layers, mixed by the node: the checks of
//! `docs/sessions-and-layers-plan.md` ("How we know it is right") that need
//! no scene.

use atrium_core::layers::{LayerMix, LayerSetting, MOST_LAYERS};
use atrium_core::source::SoundSource;
use atrium_core::types::Vec3;

use super::SynthNode;
use crate::synth::canopy_wind::CanopyWindSource;
use crate::synth::field_wind::FieldWindSource;
use crate::synth::focus_tone::{FocusToneSettings, FocusToneSource};
use crate::synth::noise_colour::{NoiseColour, NoiseColourSettings, NoiseColourSource};
use crate::synth::rain::RainSource;
use crate::synth::rain_v2::RainSourceV2;
use crate::synth::river::RiverSource;
use crate::synth::soft_wind::SoftWindSource;
use crate::synth::storm_wind::StormWindSource;
use crate::synth::test_support::amplitude_at;
use crate::synth::wave::WaveSource;
use crate::synth::wisp::WispSource;

const SAMPLE_RATE: f32 = 48_000.0;
const SECONDS: f32 = 3.0;
const SEED: u64 = 7;

/// FNV-1a over the bits of every sample.
fn fingerprint(mut next: impl FnMut() -> f32) -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for _ in 0..(SECONDS * SAMPLE_RATE) as usize {
        for byte in next().to_bits().to_le_bytes() {
            hash ^= byte as u64;
            hash = hash.wrapping_mul(0x0100_0000_01b3);
        }
    }
    hash
}

/// A focus tone at 528 Hz: four lines, 528, 264, 132 and 66 Hz.
fn focus_tone() -> FocusToneSource {
    FocusToneSource::new(
        Vec3::ZERO,
        FocusToneSettings {
            pitch_hz: 528.0,
            ..FocusToneSettings::default()
        },
    )
}

/// Each layered generator, made afresh, with its name, how many layers it
/// has, and the fingerprint of its first three seconds taken from the
/// generators before they handed their layers over (the tree of 2026-11-23,
/// commit 28aed92 with its uncommitted work). Orange noise was made with its
/// layers; its fingerprint is of its first three seconds as made
/// (2026-11-23). Rain v2's is of 2026-12-05, when its filters took their
/// 48 kHz poles at every rate: the same filters at 48 kHz, worked out in
/// another order, so the bits moved. The soft wind's is of 2026-12-05, when
/// it took a rumble, a shared gust and a rustle layer (a sixth layer; the
/// sound changed on purpose, see `goldens/soft-wind-only.json`). The
/// river's is of 2026-12-05, when each layer took its own copy of the
/// output filters: the same filters, summed after instead of before, so the
/// bits moved (river-only stays within its golden's tolerance).
pub(super) type Made = Box<dyn Fn() -> Box<dyn SoundSource>>;
pub(super) fn layered() -> Vec<(&'static str, usize, u64, Made)> {
    let place = Vec3::ZERO;
    vec![
        (
            "focus tone",
            4,
            0xe891be7ea8ff28c4,
            Box::new(|| Box::new(focus_tone())),
        ),
        (
            "soft wind",
            6,
            0xc4896a194615459f,
            Box::new(move || Box::new(SoftWindSource::new(place, 1.0, 5.0, SEED))),
        ),
        (
            "field wind",
            5,
            0xd102d0f2ed45bc63,
            Box::new(move || Box::new(FieldWindSource::new(place, 2.0, 10.0, SEED))),
        ),
        (
            "canopy wind",
            5,
            0x321d699ea68fc80a,
            Box::new(move || Box::new(CanopyWindSource::new(place, 2.0, 9.0, SEED))),
        ),
        (
            "storm wind",
            6,
            0x3de7cb984a412b16,
            Box::new(move || Box::new(StormWindSource::new(place, 10.0, 22.0, SEED))),
        ),
        (
            "rain",
            3,
            0x5f50e889d7d15358,
            Box::new(move || Box::new(RainSource::new(place, 0.6, SEED))),
        ),
        (
            "rain v2",
            3,
            0xe44bf03422f97b5d,
            Box::new(move || Box::new(RainSourceV2::new(place, 0.6, SEED))),
        ),
        (
            "river",
            4,
            0x182e9c17c492c090,
            Box::new(move || Box::new(RiverSource::new(place, 0.4, 1.2, SEED))),
        ),
        (
            "waves",
            3,
            0x18435f3038b433b8,
            Box::new(move || Box::new(WaveSource::new(place, 8.0, 0.3, SEED))),
        ),
        (
            "orange noise",
            2,
            0x90c6bd248eae4418,
            Box::new(move || {
                Box::new(NoiseColourSource::new(
                    place,
                    NoiseColourSettings {
                        colour: NoiseColour::Orange,
                        master_gain: 1.0,
                    },
                    SEED,
                ))
            }),
        ),
        (
            "wisp",
            2,
            0x7a6dac8d3718e2c3,
            Box::new(move || Box::new(WispSource::new(place, SEED))),
        ),
    ]
}

/// A node playing `generator` at amplitude 1, its layers set to `settings`
/// from the first sample.
fn node(generator: Box<dyn SoundSource>, settings: &[(usize, LayerSetting)]) -> SynthNode {
    let mut node = SynthNode::new(generator, Vec3::ZERO);
    node.amplitude = 1.0;
    for &(layer, setting) in settings {
        node.set_layer(layer, setting);
    }
    node.settle_layers();
    node
}

fn render(node: &mut SynthNode, seconds: f32) -> Vec<f32> {
    (0..(seconds * SAMPLE_RATE) as usize)
        .map(|_| node.next_sample(SAMPLE_RATE))
        .collect()
}

fn at(level_db: f32) -> LayerSetting {
    LayerSetting {
        level_db,
        ..LayerSetting::UNTOUCHED
    }
}

const MUTED: LayerSetting = LayerSetting {
    level_db: 0.0,
    solo: false,
    mute: true,
};

const SOLO: LayerSetting = LayerSetting {
    level_db: 0.0,
    solo: true,
    mute: false,
};

/// Every layered generator with its layers at 0 dB makes the same bits as
/// before its layers were handed over: by itself, through an untouched mix
/// that is advanced every sample as the node does, and through the node.
#[test]
fn untouched_layers_are_the_generator_as_it_was() {
    for (name, layers, before, made) in layered() {
        let mut generator = made();
        assert_eq!(generator.layer_count(), layers, "{name}");
        let alone = fingerprint(|| generator.next_sample(SAMPLE_RATE));
        assert_eq!(alone, before, "{name}: by itself");

        let mut generator = made();
        let mut mix = LayerMix::untouched();
        let mixed = fingerprint(|| {
            mix.advance(SAMPLE_RATE);
            generator.next_mixed(SAMPLE_RATE, &mut mix)
        });
        assert_eq!(mixed, before, "{name}: through an untouched mix");

        let mut through_node = node(made(), &[]);
        let played = fingerprint(|| through_node.next_sample(SAMPLE_RATE));
        assert_eq!(played, before, "{name}: through the node");
    }
}

/// Every layer of every layered generator is mixed on its own and in a
/// straight line: what one layer adds is the untouched output less the
/// output with that layer muted, and at −6 dB the layer adds 10^(−6/20) of
/// it, whatever the generator does to the sum after (gains, filters).
#[test]
fn each_layer_is_weighed_on_its_own() {
    let weight = 10.0_f64.powf(-6.0 / 20.0);
    let mut worst = f64::NEG_INFINITY;
    for (name, layers, _, made) in layered() {
        let untouched = render(&mut node(made(), &[]), 1.0);
        for layer in 0..layers {
            let without = render(&mut node(made(), &[(layer, MUTED)]), 1.0);
            let lowered = render(&mut node(made(), &[(layer, at(-6.0))]), 1.0);
            let (mut contribution, mut error) = (0.0_f64, 0.0_f64);
            for ((&whole, &rest), &low) in untouched.iter().zip(&without).zip(&lowered) {
                let added = whole as f64 - rest as f64;
                contribution += added * added;
                let expected = rest as f64 + weight * added;
                error += (low as f64 - expected).powi(2);
            }
            if contribution == 0.0 {
                // A layer that is silent in this stretch (no debris below
                // gale force, say) has nothing to weigh.
                assert_eq!(error, 0.0, "{name} layer {layer}");
                continue;
            }
            let error_db = 10.0 * (error / contribution).log10();
            assert!(
                error_db < -60.0,
                "{name} layer {layer}: −6 dB is off by {error_db:.1} dB of the layer"
            );
            worst = worst.max(error_db);
        }
    }
    println!("every layer of every generator at −6 dB: off by at most {worst:.1} dB of the layer");
}

/// −6 dB on the 264 Hz line of a 528 Hz focus tone lowers that line by
/// 6.00 dB, read by a Hann-windowed DFT at each line over one second, and
/// leaves the 528, 132 and 66 Hz lines within 0.01 dB. Returns the changes.
fn line_changes_db() -> [f64; 4] {
    let untouched = render(&mut node(Box::new(focus_tone()), &[]), 2.0);
    let lowered = render(&mut node(Box::new(focus_tone()), &[(1, at(-6.0))]), 2.0);
    let second = SAMPLE_RATE as usize;
    std::array::from_fn(|line| {
        let frequency = 528.0 / (1u32 << line) as f64;
        let before = amplitude_at(&untouched[second..], SAMPLE_RATE, frequency);
        let after = amplitude_at(&lowered[second..], SAMPLE_RATE, frequency);
        20.0 * (after / before).log10()
    })
}

#[test]
fn a_layers_level_lowers_that_layer_alone() {
    let changes = line_changes_db();
    println!("focus tone 528 Hz, −6 dB on 264 Hz: {changes:?}");
    assert!((changes[1] + 6.0).abs() < 0.005, "{changes:?}");
    for line in [0, 2, 3] {
        assert!(changes[line].abs() < 0.01, "{changes:?}");
    }
}

/// The largest step from one sample to the next in `samples`.
fn largest_step(samples: &[f32]) -> f32 {
    samples
        .windows(2)
        .map(|pair| (pair[1] - pair[0]).abs())
        .fold(0.0, f32::max)
}

/// Solo and mute, switched while it plays: a soloed layer is that layer
/// alone, a muted one is gone, and the switch makes no step larger than the
/// signal's own largest step over the same stretch. Returns, for the soft
/// wind's presence layer and the focus tone's 264 Hz line, the largest step
/// in the 50 ms after a mute and after a solo, against the untouched
/// signal's.
#[test]
fn solo_and_mute_are_that_layer_and_do_not_click() {
    // Soloed: the presence layer alone is the output with every other muted.
    let soloed = render(&mut node(made_soft_wind(), &[(3, SOLO)]), 1.0);
    let others_muted: Vec<(usize, LayerSetting)> = [0, 1, 2, 4, 5]
        .iter()
        .map(|&layer| (layer, MUTED))
        .collect();
    let alone = render(&mut node(made_soft_wind(), &others_muted), 1.0);
    assert_eq!(soloed, alone, "a soloed layer is that layer alone");
    // Muted: the output is the untouched one less that layer.
    let all_muted: Vec<(usize, LayerSetting)> = (0..6).map(|layer| (layer, MUTED)).collect();
    assert!(render(&mut node(made_soft_wind(), &all_muted), 1.0)
        .iter()
        .all(|&sample| sample == 0.0));

    for (name, made, layer) in [
        (
            "soft wind presence",
            made_soft_wind as fn() -> Box<dyn SoundSource>,
            3,
        ),
        ("focus tone 264 Hz", || Box::new(focus_tone()), 1),
    ] {
        for (switch, setting) in [("mute", MUTED), ("solo", SOLO)] {
            let half = (0.5 * SAMPLE_RATE) as usize;
            let after = (0.05 * SAMPLE_RATE) as usize;
            let untouched = render(&mut node(made(), &[]), 1.0);
            let mut switched = node(made(), &[]);
            let mut samples = render(&mut switched, 0.5);
            switched.set_layer(layer, setting);
            samples.extend(render(&mut switched, 0.5));
            let own = largest_step(&untouched[half - after..half + after]);
            let at_switch = largest_step(&samples[half - 1..half + after]);
            println!(
                "{name} {switch}: largest step {at_switch:.6} against the signal's own {own:.6}"
            );
            assert!(at_switch <= own, "{name} {switch}: {at_switch} > {own}");
        }
    }
}

fn made_soft_wind() -> Box<dyn SoundSource> {
    Box::new(SoftWindSource::new(Vec3::ZERO, 1.0, 5.0, SEED))
}

/// A binaural beat's two layers are its two voices: muting the right ear
/// silences the right voice and leaves the left as it was.
#[test]
fn a_binaural_beats_layers_are_its_ears() {
    use crate::synth::binaural_beat::{BinauralBeatSettings, BinauralToneSource, Ear};
    let settings = BinauralBeatSettings::default();
    let mut beat = SynthNode::new(
        Box::new(BinauralToneSource::new(Ear::Left, settings)),
        Vec3::ZERO,
    );
    beat.amplitude = 1.0;
    beat.add_second_voice(Box::new(BinauralToneSource::new(Ear::Right, settings)));
    assert_eq!(beat.layer_count(), 2);
    beat.set_layer(1, MUTED);
    beat.settle_layers();
    let mut left = BinauralToneSource::new(Ear::Left, settings);
    for _ in 0..48_000 {
        assert_eq!(beat.next_sample(SAMPLE_RATE), left.next_sample(SAMPLE_RATE));
        assert_eq!(beat.second_voice().unwrap().next_sample(SAMPLE_RATE), 0.0);
    }
    // Soloing the right ear silences the left.
    beat.set_layer(1, SOLO);
    beat.settle_layers();
    assert_eq!(beat.next_sample(SAMPLE_RATE), 0.0);
}

/// The layered generators that hand their layers over one by one
/// (`SoundSource::next_stems`): those whose layers meet in gains only, and
/// the river, which runs a copy of its output filters per layer. Rain v2 is
/// not among them: a filter runs over the sum of its layers.
pub(super) const SEPARABLE: [&str; 10] = [
    "focus tone",
    "soft wind",
    "field wind",
    "canopy wind",
    "storm wind",
    "rain",
    "waves",
    "orange noise",
    "wisp",
    "river",
];

/// Layers silent at a separable generator's default settings over its first
/// five seconds, with the reason: their stems are excused from carrying
/// power, and must not, so the excuse stays true.
pub(super) const SILENT_AT_DEFAULTS: [(&str, usize, &str); 2] = [
    (
        "storm wind",
        5,
        "the structure groans at most about once in 50 s at 10 to 22 m/s with \
         the default structure level of 0.05 (0.05 × (0.01 + 0.6 × storm²) a \
         second above 13 m/s, storm ≤ 0.82), and not in the first 5 s of this seed",
    ),
    (
        "canopy wind",
        4,
        "a branch creaks at most about once in 15 s at 2 to 9 m/s with the default \
     branch level of 0.12 (0.12 × (0.02 + 1.2 × bend²) a second, bend ≤ 0.67), \
     and not in the first 5 s of this seed",
    ),
];

/// The separable generators of [`layered`], each with its layer count.
pub(super) fn separable() -> Vec<(&'static str, usize, Made)> {
    layered()
        .into_iter()
        .filter(|(name, ..)| SEPARABLE.contains(name))
        .map(|(name, layers, _, made)| (name, layers, made))
        .collect()
}

const STEM_SECONDS: f32 = 5.0;

/// Its stems added up in layer order, from 0.
fn added(stems: &[f32; MOST_LAYERS], layers: usize) -> f32 {
    stems[..layers].iter().fold(0.0, |sum, stem| sum + stem)
}

/// Every separable generator's stems, added up in layer order, are
/// `next_mixed` of a second one made alike, over 5 s at 48 kHz, within 1e-6
/// of the signal's peak: untouched, and with its last layer at −6 dB. Not
/// to the bit: `next_mixed` multiplies the sum of the weighed layers by the
/// generator's gains, `(a + b + c)·g`, where the stems are each multiplied
/// first, `a·g + b·g + c·g`, which rounds otherwise. Every stem carries
/// power, but a layer named in [`SILENT_AT_DEFAULTS`]. Prints, per
/// generator, the largest difference against the peak.
#[test]
fn stems_add_up_to_the_mixed_sound() {
    for (name, layers, made) in separable() {
        for last_layer_db in [0.0, -6.0] {
            let (mut stemmed, mut whole) = (made(), made());
            let (mut stem_mix, mut whole_mix) = (LayerMix::untouched(), LayerMix::untouched());
            for mix in [&mut stem_mix, &mut whole_mix] {
                mix.set(layers - 1, at(last_layer_db));
                mix.settle();
            }
            let mut stems = [0.0f32; MOST_LAYERS];
            let mut powers = [0.0f64; MOST_LAYERS];
            let (mut peak, mut largest) = (0.0f32, 0.0f32);
            for _ in 0..(STEM_SECONDS * SAMPLE_RATE) as usize {
                stem_mix.advance(SAMPLE_RATE);
                whole_mix.advance(SAMPLE_RATE);
                assert!(stemmed.next_stems(SAMPLE_RATE, &mut stem_mix, &mut stems));
                let expected = whole.next_mixed(SAMPLE_RATE, &mut whole_mix);
                peak = peak.max(expected.abs());
                largest = largest.max((added(&stems, layers) - expected).abs());
                for (power, stem) in powers.iter_mut().zip(&stems[..layers]) {
                    *power += (*stem as f64).powi(2);
                }
            }
            println!(
                "{name}, last layer at {last_layer_db} dB: stems off the mixed sound by \
                 {largest:e} at most, {:.2e} of its peak {peak:.4}",
                largest / peak
            );
            assert!(peak > 0.0, "{name}: silent");
            assert!(largest <= 1e-6 * peak, "{name}: {largest} against {peak}");
            for (layer, &power) in powers[..layers].iter().enumerate() {
                let excused = SILENT_AT_DEFAULTS
                    .iter()
                    .any(|&(silent, silent_layer, _)| silent == name && silent_layer == layer);
                assert_eq!(power == 0.0, excused, "{name} layer {layer}: power {power}");
            }
        }
    }
}

/// A separable generator played whole for 1 s, then by its stems (a layer
/// placed while it plays): from the switch on, its stems added up are the
/// continued `next_mixed` of a twin within 1e-6 of the twin's peak, so the
/// two paths advance it alike and the switch makes no jump. The first
/// second, both whole, is the same bits. Prints, per generator, the largest
/// difference after the switch.
#[test]
fn switching_to_stems_while_playing_continues_the_sound() {
    let switch = SAMPLE_RATE as usize;
    for (name, layers, made) in separable() {
        let (mut switched, mut whole) = (made(), made());
        let (mut switched_mix, mut whole_mix) = (LayerMix::untouched(), LayerMix::untouched());
        let mut stems = [0.0f32; MOST_LAYERS];
        let (mut peak, mut largest) = (0.0f32, 0.0f32);
        for sample in 0..(STEM_SECONDS * SAMPLE_RATE) as usize {
            switched_mix.advance(SAMPLE_RATE);
            whole_mix.advance(SAMPLE_RATE);
            let expected = whole.next_mixed(SAMPLE_RATE, &mut whole_mix);
            peak = peak.max(expected.abs());
            if sample < switch {
                let played = switched.next_mixed(SAMPLE_RATE, &mut switched_mix);
                assert_eq!(played.to_bits(), expected.to_bits(), "{name}");
            } else {
                assert!(switched.next_stems(SAMPLE_RATE, &mut switched_mix, &mut stems));
                largest = largest.max((added(&stems, layers) - expected).abs());
            }
        }
        println!(
            "{name}: after the switch to stems, off the whole by {largest:e} at most, \
             {:.2e} of its peak {peak:.4}",
            largest / peak
        );
        assert!(largest <= 1e-6 * peak, "{name}: {largest} against {peak}");
    }
}

/// `layers_separable` is true for exactly the generators whose `next_stems`
/// hands their layers over, and false, with `next_stems` writing nothing,
/// for every other: rain v2 (a filter over its sum),
/// thunder (one stream), and a noise colour with one layer. So neither side
/// can be forgotten when a generator is added.
#[test]
fn separable_is_exactly_the_generators_with_stems() {
    let mut others: Vec<(&str, Box<dyn SoundSource>)> = layered()
        .into_iter()
        .map(|(name, _, _, made)| (name, made()))
        .collect();
    others.push((
        "thunder",
        Box::new(crate::synth::thunder::ThunderSource::new(Vec3::ZERO, SEED)),
    ));
    others.push((
        "pink noise",
        Box::new(NoiseColourSource::new(
            Vec3::ZERO,
            NoiseColourSettings {
                colour: NoiseColour::Pink,
                master_gain: 1.0,
            },
            SEED,
        )),
    ));
    for (name, mut generator) in others {
        let expected = SEPARABLE.contains(&name);
        assert_eq!(generator.layers_separable(), expected, "{name}");
        let mut stems = [f32::NAN; MOST_LAYERS];
        let handed = generator.next_stems(SAMPLE_RATE, &mut LayerMix::untouched(), &mut stems);
        assert_eq!(handed, expected, "{name}");
        if !expected {
            assert!(stems.iter().all(|stem| stem.is_nan()), "{name} wrote stems");
        }
    }
    assert!(!SEPARABLE.contains(&"rain v2"));
}
