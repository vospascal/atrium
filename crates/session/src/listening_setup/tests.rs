use super::*;

fn bearing_of(
    setup: &ListeningSetup,
    layout: ChannelMode,
    channel: SpeakerChannel,
) -> SpeakerBearing {
    setup_bearings(setup, setup.speakers(layout))
        .into_iter()
        .find(|bearing| bearing.channel == channel)
        .expect("placed")
}

fn living_room(output_mode: OutputMode) -> ListeningSetup {
    setup_for_speakers("Living room".into(), output_mode, LIVING_ROOM)
}

/// The defaults stand where the standards say, seen from the seat, all at
/// one distance and at ear height.
#[test]
fn the_default_speakers_stand_at_the_standard_angles() {
    for (layout, expected) in [
        (
            ChannelMode::Stereo,
            vec![(SpeakerChannel::Left, -30.0), (SpeakerChannel::Right, 30.0)],
        ),
        (
            ChannelMode::Stereo21,
            vec![(SpeakerChannel::Left, -30.0), (SpeakerChannel::Right, 30.0)],
        ),
        (
            ChannelMode::Quad,
            vec![
                (SpeakerChannel::Left, -45.0),
                (SpeakerChannel::Right, 45.0),
                (SpeakerChannel::LeftSurround, -135.0),
                (SpeakerChannel::RightSurround, 135.0),
            ],
        ),
        (
            ChannelMode::Surround51,
            vec![
                (SpeakerChannel::Left, -30.0),
                (SpeakerChannel::Right, 30.0),
                (SpeakerChannel::Centre, 0.0),
                (SpeakerChannel::LeftSurround, -110.0),
                (SpeakerChannel::RightSurround, 110.0),
            ],
        ),
    ] {
        let setup = living_room(OutputMode::Surround51);
        let speakers = setup.speakers(layout);
        assert_eq!(speakers.len(), SpeakerChannel::of(layout).len());
        setup
            .check_placement(layout, &speakers)
            .expect("the default is playable");
        let distance = bearing_of(&setup, layout, SpeakerChannel::Left).distance;
        for (channel, azimuth) in expected {
            let bearing = bearing_of(&setup, layout, channel);
            assert!(
                (bearing.azimuth_degrees - azimuth).abs() < 0.01,
                "{layout:?} {channel:?}: {bearing:?}"
            );
            assert!(bearing.elevation_degrees.abs() < 0.01);
            assert!((bearing.distance - distance).abs() < 1e-4);
        }
    }
}

/// In a small room the circle shrinks to keep every speaker inside, off
/// the walls.
#[test]
fn a_small_room_brings_the_speakers_in() {
    let small = Room {
        width: 3.0,
        depth: 3.0,
        height: 2.4,
    };
    let setup = setup_for_speakers("Study".into(), OutputMode::Surround51, small);
    setup.check().expect("fits");
    for speaker in setup.speakers(ChannelMode::Surround51) {
        assert!(speaker.position.x.abs() <= 1.5 - WALL_CLEARANCE + 1e-4);
        assert!(speaker.position.y.abs() <= 1.5 - WALL_CLEARANCE + 1e-4);
    }
    let distance = bearing_of(&setup, ChannelMode::Surround51, SpeakerChannel::Left).distance;
    assert!((distance - 0.9).abs() < 1e-4, "{distance}");
}

/// Each layout keeps where it was placed: moving the 5.1 centre leaves the
/// stereo pair where it stood, and switching to stereo and back finds both.
#[test]
fn each_layout_keeps_its_own_placement() {
    let mut setup = living_room(OutputMode::Surround51);
    let mut surround = setup.speakers(ChannelMode::Surround51);
    surround[2].position.x += 0.4;
    setup.placements.push(SpeakerPlacement {
        layout: ChannelMode::Surround51,
        speakers: surround.clone(),
    });
    let stereo_before = setup.speakers(ChannelMode::Stereo);
    setup.output_mode = OutputMode::Stereo;
    assert_eq!(setup.speakers(ChannelMode::Stereo), stereo_before);
    setup.output_mode = OutputMode::Surround51;
    assert_eq!(setup.speakers(ChannelMode::Surround51), surround);
    setup.check().expect("playable");
}

/// A centre 40 cm to the right of the screen's middle, 2.5 m ahead, reads
/// 9.1° right; and that is where the engine is told it stands.
#[test]
fn a_speaker_moved_by_hand_is_where_the_engine_puts_it() {
    let mut setup = living_room(OutputMode::Surround51);
    let seat = setup.seat;
    let mut speakers = setup.speakers(ChannelMode::Surround51);
    let centre = speakers
        .iter_mut()
        .find(|speaker| speaker.channel == SpeakerChannel::Centre)
        .unwrap();
    centre.position = RoomPoint {
        x: seat.x + 0.4,
        y: seat.y + 2.5,
        z: seat.z,
    };
    setup.placements.push(SpeakerPlacement {
        layout: ChannelMode::Surround51,
        speakers,
    });
    let bearing = bearing_of(&setup, ChannelMode::Surround51, SpeakerChannel::Centre);
    assert!((bearing.azimuth_degrees - 9.09).abs() < 0.01, "{bearing:?}");

    let mut config = SceneConfig::empty(atrium::config::SceneKind::Nature);
    setup.apply_to(&mut config, false);
    assert_eq!(config.speakers.layout, "5.1");
    assert_eq!(config.speakers.render_mode, "vbap");
    let c = config.speakers.positions.c.unwrap();
    assert!((c[0] - 0.4).abs() < 1e-5 && (c[1] - 2.5).abs() < 1e-5 && c[2].abs() < 1e-5);
    assert!(config.speakers.positions.l.is_none());
    // The place's files are found from the repository root. Under `cargo test`
    // another test had always moved there first; alone (nextest) it must.
    std::env::set_current_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/../.."))
        .expect("repository root");
    let built = config.build_stepped().expect("builds");
    let listener = built.scene.listener.position;
    let engine_centre = built
        .scene
        .speaker_layout
        .speakers()
        .iter()
        .find(|speaker| speaker.channel == 2)
        .unwrap()
        .position;
    let offset = engine_centre - listener;
    assert!((offset.x - 0.4).abs() < 1e-4 && (offset.y - 2.5).abs() < 1e-4);
}

fn applied(setup: &ListeningSetup, only_stereo: bool) -> (String, String) {
    let mut config = SceneConfig::empty(atrium::config::SceneKind::Nature);
    setup.apply_to(&mut config, only_stereo);
    (config.speakers.layout, config.speakers.render_mode)
}

/// Automatic picks the renderer that suits the layout; a chosen one is used.
#[test]
fn automatic_and_chosen_renderers_reach_the_scene() {
    let expect = |setup: &ListeningSetup, layout: &str, render_mode: &str| {
        assert_eq!(
            applied(setup, false),
            (layout.into(), render_mode.into()),
            "{setup:?}"
        );
    };
    expect(&setup_for_headphones("Ears".into()), "stereo", "hrtf");
    expect(&living_room(OutputMode::Stereo), "stereo", "dbap");
    expect(&living_room(OutputMode::Stereo21), "2.1", "dbap");
    expect(&living_room(OutputMode::Quad), "quad", "vbap");
    expect(&living_room(OutputMode::Surround51), "5.1", "vbap");
    for (renderer, name) in [
        (Renderer::Dbap, "dbap"),
        (Renderer::WorldLocked, "world_locked"),
        (Renderer::Ambisonic, "ambisonics"),
        (Renderer::Vbap, "vbap"),
    ] {
        let mut setup = living_room(OutputMode::Surround51);
        setup.renderer = renderer;
        expect(&setup, "5.1", name);
    }
    let mut own = SceneConfig::empty(atrium::config::SceneKind::Nature);
    own.speakers.layout = "quad".into();
    own.speakers.render_mode = "world_locked".into();
    let before = own.speakers.clone();
    living_room(OutputMode::ScenesOwn).apply_to(&mut own, false);
    assert_eq!(own.speakers.layout, before.layout);
    assert_eq!(own.speakers.render_mode, before.render_mode);
}

/// Which renderer each output mode can take, and why not.
#[test]
fn renderers_each_output_mode_takes() {
    let allowed = |mode: OutputMode| -> Vec<Renderer> {
        Renderer::ALL
            .into_iter()
            .filter(|renderer| renderer_refusal(mode, *renderer).is_none())
            .collect()
    };
    use Renderer::*;
    assert_eq!(allowed(OutputMode::Headphones), [Automatic, Binaural]);
    assert_eq!(
        allowed(OutputMode::Stereo),
        [Automatic, Dbap, WorldLocked, Ambisonic]
    );
    assert_eq!(
        allowed(OutputMode::Stereo21),
        [Automatic, Dbap, WorldLocked, Ambisonic]
    );
    assert_eq!(
        allowed(OutputMode::Quad),
        [Automatic, Dbap, Vbap, WorldLocked, Ambisonic]
    );
    assert_eq!(
        allowed(OutputMode::Surround51),
        [Automatic, Dbap, Vbap, WorldLocked, Ambisonic]
    );
    assert_eq!(allowed(OutputMode::ScenesOwn), [Automatic]);
    assert!(renderer_refusal(OutputMode::Stereo, Vbap)
        .unwrap()
        .contains("three or more"));
    assert!(renderer_refusal(OutputMode::Surround51, Binaural)
        .unwrap()
        .contains("headphones"));
    assert_eq!(automatic_renderer(OutputMode::ScenesOwn), None);
}

/// Sent to a music input, a 5.1 room plays as its own front pair, by its
/// renderer when that can draw two and else by panning by distance.
#[test]
fn narrowed_to_stereo_the_room_plays_its_front_pair() {
    let mut setup = living_room(OutputMode::Surround51);
    let mut speakers = setup.speakers(ChannelMode::Surround51);
    speakers[0].position.x -= 0.5;
    setup.placements.push(SpeakerPlacement {
        layout: ChannelMode::Surround51,
        speakers: speakers.clone(),
    });
    let mut config = SceneConfig::empty(atrium::config::SceneKind::Nature);
    setup.apply_to(&mut config, true);
    assert_eq!(
        (
            config.speakers.layout.as_str(),
            config.speakers.render_mode.as_str()
        ),
        ("stereo", "dbap")
    );
    let left = config.speakers.positions.l.expect("the pair's left");
    assert!((left[0] - (speakers[0].position.x - setup.seat.x)).abs() < 1e-5);
    setup.renderer = Renderer::WorldLocked;
    assert_eq!(
        applied(&setup, true),
        ("stereo".into(), "world_locked".into())
    );
    assert_eq!(
        applied(&setup_for_headphones("Ears".into()), true),
        ("stereo".into(), "hrtf".into())
    );
}

#[test]
fn a_setup_that_cannot_play_says_why() {
    let mut good = living_room(OutputMode::Quad);
    good.placements.push(SpeakerPlacement {
        layout: ChannelMode::Quad,
        speakers: good.speakers(ChannelMode::Quad),
    });
    good.check().expect("fine");
    let mut missing = good.clone();
    missing.placements[0].speakers.pop();
    assert!(missing
        .check()
        .unwrap_err()
        .contains("one right surround speaker"));
    let mut outside = good.clone();
    outside.placements[0].speakers[0].position.x = 10.0;
    assert!(outside.check().unwrap_err().contains("outside"));
    let mut stray = good.clone();
    stray.placements[0].speakers.push(PlacedSpeaker {
        channel: SpeakerChannel::Centre,
        position: RoomPoint {
            x: 0.0,
            y: 2.0,
            z: 1.2,
        },
    });
    assert!(stray.check().unwrap_err().contains("no centre"));
    let mut on_seat = good.clone();
    on_seat.placements[0].speakers[0].position = good.seat;
    assert!(on_seat.check().unwrap_err().contains("on the seat"));
    let mut twice = good.clone();
    twice.placements.push(twice.placements[0].clone());
    assert!(twice.check().unwrap_err().contains("twice"));
    let mut loud = good.clone();
    loud.calibration = Some(500.0);
    assert!(loud.check().unwrap_err().contains("calibration"));
    let mut wrong_renderer = good.clone();
    wrong_renderer.renderer = Renderer::Binaural;
    assert!(wrong_renderer.check().is_err());
    let mut unnamed = good;
    unnamed.name = " ".into();
    assert!(unnamed.check().is_err());
    setup_for_headphones("Ears".into()).check().expect("fine");
}

#[test]
fn channels_follow_the_engines_order() {
    let channels = |layout| -> Vec<u8> {
        SpeakerChannel::of(layout)
            .iter()
            .map(|channel| channel.output_channel())
            .collect()
    };
    assert_eq!(channels(ChannelMode::Surround51), [0, 1, 2, 3, 4, 5]);
    assert_eq!(channels(ChannelMode::Quad), [0, 1, 4, 5]);
    assert_eq!(channels(ChannelMode::Stereo21), [0, 1, 3]);
}
