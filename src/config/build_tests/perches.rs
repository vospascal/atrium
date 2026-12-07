//! Birds that hop between the perches of a scene's features: the spots they
//! start on, the arcs they fly on the audio thread, what they are refused,
//! and what a UI is told of the features.

use atrium_core::flight::Flight;
use atrium_core::types::Vec3;
use atrium_world::{EntityId, FeatureKind, Moves};

use crate::config::scene::SceneConfig;
use crate::plan::Scheduled;

const RATE: u32 = 48_000;
const BLOCK_FRAMES: usize = 512;

fn meadow(seed: u64) -> SceneConfig {
    let mut scene = SceneConfig::load("scenes/meadow-birds.yaml").expect("scene loads");
    scene.seed = Some(seed);
    scene
}

fn id(text: &str) -> EntityId {
    EntityId::new(text).expect("usable")
}

/// Every spot of the features `bird` perches among, in the world (the
/// scene's spawn is where its coordinates start).
fn spots_of(scene: &SceneConfig, bird: &str, spawn: Vec3) -> Vec<Vec3> {
    let entity = scene.sounds.get(&id(bird)).expect("the bird");
    let Moves::Perches { among, .. } = &entity.moves else {
        panic!("`{bird}` does not perch");
    };
    among
        .iter()
        .flat_map(|feature_id| {
            scene
                .features
                .get(feature_id)
                .expect("a feature the scene has")
                .perches(feature_id.stable_seed())
        })
        .map(|spot| spawn + Vec3::new(spot.x, spot.y, spot.z))
        .collect()
}

/// A perching bird's position on the audio thread follows its arc and lands
/// exactly on a spot of the features it perches among. Driven as the audio
/// callback drives a scene, block by block, from the plan's own hand-over;
/// the flights the plan hands over are noted on the way, and each block's
/// position is held to what they say.
#[test]
fn a_perching_birds_position_follows_its_arc_and_lands_on_a_spot() {
    let scene = meadow(5);
    let built = scene.clone().build_stepped().expect("scene builds");
    let spawn = Vec3::new(30.0, 30.0, 0.0);
    let (mut audio, planner) = (built.scene, built.planner);
    let mut handed_over = audio.plan_in.take().expect("the scene reads a ring");
    let channels = audio.speaker_layout.total_channels();
    audio.prepare_for_output(RATE as f32, channels);

    let birds: Vec<(&str, usize)> = vec![
        ("blackbird", 1),
        ("robin", 2),
        ("dunnock", 3),
        ("blue-tit", 4),
    ];
    let starts: Vec<Vec3> = birds
        .iter()
        .map(|(_, slot)| audio.sources[*slot].position())
        .collect();
    let spots: Vec<Vec<Vec3>> = birds
        .iter()
        .map(|(bird, _)| spots_of(&scene, bird, spawn))
        .collect();
    for (start, spots) in starts.iter().zip(&spots) {
        assert!(
            spots.iter().any(|spot| spot == start),
            "a bird starts on a spot: {start:?}"
        );
    }

    let mut flights: Vec<Vec<Flight>> = vec![Vec::new(); birds.len()];
    let mut buffer = vec![0.0f32; BLOCK_FRAMES * channels];
    let blocks = 240 * RATE as usize / BLOCK_FRAMES;
    let mut seen_in_the_air = vec![0; birds.len()];
    let mut landed = vec![0; birds.len()];
    for _ in 0..blocks {
        let now = audio.clock.samples();
        planner.hand_over(audio.clock.seconds_at(now + BLOCK_FRAMES as u64));
        // What `render` does with the ring, by hand, so the flights can be noted.
        while let Ok(scheduled) = handed_over.pop() {
            match scheduled {
                Scheduled::Utter { slot, utterance } => {
                    audio.sources[slot as usize].schedule(utterance)
                }
                Scheduled::Fly { slot, flight } => {
                    audio.sources[slot as usize].schedule_flight(flight);
                    if let Some(index) = birds.iter().position(|(_, own)| *own == slot as usize) {
                        flights[index].push(flight);
                    }
                }
                Scheduled::Cancel { slot } => audio.sources[slot as usize].cancel(),
                Scheduled::Set { .. } | Scheduled::Air { .. } => {}
            }
        }
        audio.render(&mut buffer, channels);

        let frame = crate::engine::telemetry::compute_telemetry(
            &audio.sources,
            &audio.listener,
            &audio.distance_model,
        );
        for (index, (bird, slot)) in birds.iter().enumerate() {
            let position = audio.sources[*slot].position();
            // Where the flights put it at the start of the block.
            let expected = flights[index]
                .iter()
                .rfind(|flight| flight.at_sample <= now)
                .map_or(starts[index], |flight| flight.position_at(now));
            assert!(
                position.distance_to(expected) < 1e-3,
                "{bird} at sample {now}: {position:?}, the flights say {expected:?}"
            );
            let reported = frame.sources[*slot];
            assert_eq!(
                (reported.x, reported.y, reported.z),
                (position.x, position.y, position.z),
                "telemetry carries the bird's position"
            );
            let on_a_spot = spots[index]
                .iter()
                .any(|spot| spot.distance_to(position) < 1e-3);
            if on_a_spot {
                landed[index] += 1;
            } else {
                seen_in_the_air[index] += 1;
                let last = flights[index]
                    .iter()
                    .rfind(|flight| flight.at_sample <= now)
                    .expect("in the air only on a flight");
                let (from, to) = (last.path.from, last.path.to);
                assert!(
                    position.z <= from.z.max(to.z) + 3.0 + 1e-3,
                    "{bird} climbed too high: {position:?}"
                );
            }
        }
    }
    for (index, (bird, _)) in birds.iter().enumerate() {
        assert!(
            flights[index].len() >= 3,
            "{bird} flew {} times in 4 minutes",
            flights[index].len()
        );
        assert!(
            seen_in_the_air[index] > 0,
            "{bird} was never seen in the air"
        );
        assert!(
            landed[index] > seen_in_the_air[index],
            "{bird} perches more than it flies"
        );
        for flight in &flights[index] {
            assert!(
                spots[index].contains(&flight.path.to),
                "{bird} flew to a spot of its features"
            );
            assert_ne!(flight.path.from, flight.path.to);
        }
    }
}

/// The scene's features reach a UI in the frame its sources are in: the
/// scene's coordinates, offset by where the listener stands in the world.
#[test]
fn the_description_carries_the_features_in_the_worlds_frame() {
    let scene = meadow(1);
    let built = scene.clone().build_stepped().expect("scene builds");
    let features = &built.description.features;
    let ids: Vec<&str> = features.iter().map(|feature| feature.id.as_str()).collect();
    assert_eq!(ids.len(), scene.features.len());
    assert_eq!(ids[0], "clearing", "file order");

    let oak = features
        .iter()
        .find(|feature| feature.id == "oak")
        .expect("the oak");
    assert_eq!(oak.kind, FeatureKind::Tree);
    assert_eq!(oak.name, "Oak");
    assert_eq!(oak.points, vec![Vec3::new(30.0 + 9.0, 30.0 + 11.0, 0.0)]);
    assert_eq!((oak.size, oak.height), (5.5, 14.0));
    assert_eq!(oak.seed, id("oak").stable_seed());

    let blackbird = built
        .description
        .sources
        .iter()
        .find(|source| source.id == "blackbird")
        .expect("the blackbird");
    let tree_top = Vec3::new(oak.points[0].x, oak.points[0].y, oak.height);
    assert!(
        blackbird.position.distance_to(tree_top) < 25.0,
        "sources and features are in one frame"
    );

    let kinds: Vec<FeatureKind> = features.iter().map(|feature| feature.kind).collect();
    for kind in [
        FeatureKind::Tree,
        FeatureKind::Bush,
        FeatureKind::Rock,
        FeatureKind::Hedge,
        FeatureKind::Fence,
        FeatureKind::Stream,
        FeatureKind::Path,
        FeatureKind::Pond,
        FeatureKind::Reeds,
        FeatureKind::Field,
        FeatureKind::Wood,
    ] {
        assert!(kinds.contains(&kind), "the meadow has a {kind}");
    }
    let hedge = features
        .iter()
        .find(|feature| feature.id == "west-hedge")
        .expect("the hedge");
    assert_eq!(hedge.points.len(), 3);
    assert_eq!(hedge.points[0], Vec3::new(30.0 - 14.0, 30.0 - 4.0, 0.0));
    let pond = features
        .iter()
        .find(|feature| feature.id == "pond")
        .expect("the pond");
    assert_eq!((pond.size, pond.height), (0.0, 0.0), "an area has neither");
}

fn scene_with(features: &str, sound: &str) -> SceneConfig {
    let yaml = format!(
        "\
listener:
  position: [0.0, 0.0, 1.2]
  yaw_degrees: 90
speakers:
  layout: stereo
  render_mode: hrtf
features:
{features}
sounds:
{sound}"
    );
    serde_yaml::from_str(&yaml).unwrap_or_else(|error| panic!("{yaml}\n{error}"))
}

const FEATURES: &str = "  oak: { kind: tree, at: [4.0, 6.0], crown: 5.0, height: 12.0 }
  pond: { kind: pond, area: [[3.0, -12.0], [8.0, -12.0], [8.0, -8.0]] }
";

fn bird(preset: &str, moves: &str) -> String {
    format!(
        "  robin:
    sound: {{ preset: {preset} }}
    place: [4.0, 6.0, 7.0]
    moves: {moves}
"
    )
}

fn refusal(scene: SceneConfig) -> String {
    match scene.build_stepped() {
        Ok(_) => panic!("the scene was built"),
        Err(error) => error.to_string(),
    }
}

/// What a scene asks for that cannot be is refused naming the sound.
#[test]
fn what_cannot_perch_is_refused_naming_the_sound() {
    const ROBIN: &str = "sources/creatures/birds/robin.yaml";
    for (preset, moves, wanted) in [
        (ROBIN, "{ perches: { among: [] } }", "names no feature"),
        (
            ROBIN,
            "{ perches: { among: [elm] } }",
            "`elm`, which is not among",
        ),
        (
            ROBIN,
            "{ perches: { among: [pond] } }",
            "a pond and cannot be perched on",
        ),
        (
            ROBIN,
            "{ perches: { among: [oak], stay: [30, 10] } }",
            "perches.stay",
        ),
        (
            ROBIN,
            "{ perches: { among: [oak], speed: 0 } }",
            "perches.speed",
        ),
        (
            "sources/weather/wind/soft-wind.yaml",
            "{ perches: { among: [oak] } }",
            "a generator cannot perch",
        ),
    ] {
        let message = refusal(scene_with(FEATURES, &bird(preset, moves)));
        assert!(
            message.contains("sound `robin`") && message.contains(wanted),
            "{message}"
        );
    }
}

/// A recording that loops has no rests to hop in, so it cannot perch.
#[test]
fn a_looping_recording_cannot_perch() {
    let looping = "  river:
    sound: { audio: assets/running_water.ogg }
    place: [4.0, 6.0, 1.0]
    moves: { perches: { among: [oak] } }
";
    let message = refusal(scene_with(FEATURES, looping));
    assert!(
        message.contains("sound `river`") && message.contains("loops cannot perch"),
        "{message}"
    );
}
