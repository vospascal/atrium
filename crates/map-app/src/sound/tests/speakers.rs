//! The 5.1: which speaker plays what, and that it is as loud as the headphones. The tables are the README's.

use super::*;

const NAMES: [&str; 6] = ["L", "R", "C", "LFE", "Ls", "Rs"];
const LFE: usize = 3;
/// The channels with a place, and where each speaker stands, in degrees clockwise from the front.
const ROUND: [(usize, f64); 5] = [(0, -30.0), (1, 30.0), (2, 0.0), (4, -110.0), (5, 110.0)];

fn stepped(output: Output) -> Host {
    Host::stepped(&assets(), output, RENDER_SEED).unwrap()
}

/// The A-weighted level of each channel.
fn channels_of(samples: &[f32], output: Output) -> Vec<f64> {
    let report = analyse(
        &Signal {
            interleaved: samples,
            channels: output.channels(),
            sample_rate: SAMPLE_RATE,
            channel_names: Vec::new(),
        },
        &Settings {
            full_scale_db_spl: Some(full_scale_db_spl()),
        },
    );
    report.level.channels.iter().map(|one| one.laeq).collect()
}

/// The channels of `seconds` of `around` on `output`, once its beds have settled.
fn played_on(output: Output, around: &Surroundings, seconds: f64) -> Vec<f64> {
    let mut host = stepped(output);
    // only the ears' arcs are designed beside the render
    let pause = match output {
        Output::Headphones => PAUSE,
        Output::Surround51 => Duration::ZERO,
    };
    settle(&mut host, around, pause);
    channels_of(&host.engine().advance(seconds), output)
}

fn there(output: Output, channels: &[f64]) -> f64 {
    output.level_there(channels.iter().copied()).unwrap()
}

fn said(channels: &[f64]) -> String {
    let levels: Vec<String> = channels.iter().map(|one| format!("{one:.1}")).collect();
    levels.join(" | ")
}

/// Runs `one` for each of `cases` side by side, in their order.
fn side_by_side<Case: Sync, Answer: Send>(
    cases: &[Case],
    one: impl Fn(&Case) -> Answer + Sync,
) -> Vec<Answer> {
    std::thread::scope(|scope| {
        let running: Vec<_> = cases.iter().map(|case| scope.spawn(|| one(case))).collect();
        running
            .into_iter()
            .map(|answer| answer.join().unwrap())
            .collect()
    })
}

/// The degrees between two directions, 0 to 180.
fn apart(one: f64, other: f64) -> f64 {
    ((other - one + 180.0).rem_euclid(360.0) - 180.0).abs()
}

/// The sea lies to the west and the walker turns right round: it is in the speakers on its side, as loud whichever way
/// they face.
#[test]
fn the_sea_is_in_the_speakers_on_its_side() {
    let map = dutch();
    let spot = inland_of_the_beach(&map);
    let sea = surf(&around(&map, spot, 0.0)).unwrap();
    println!(
        "the sea: bearing {:.0}, width {:.0}",
        sea.bearing_degrees, sea.width_degrees
    );
    let facings: Vec<f64> = (0..8).map(|eighth| f64::from(eighth) * 45.0).collect();
    let rows = side_by_side(&facings, |facing| {
        let around = around(&map, spot, *facing);
        let ears = played_on(Output::Headphones, &around, MEASURED_SECONDS);
        (
            ears,
            played_on(Output::Surround51, &around, MEASURED_SECONDS),
        )
    });
    println!("| facing | sea from the front | L | R | C | LFE | Ls | Rs | all speakers | left ear | right ear | ears |");
    let mut all = Vec::new();
    for (facing, (ears, speakers)) in facings.iter().zip(&rows) {
        let from_the_front = (sea.bearing_degrees - facing + 180.0).rem_euclid(360.0) - 180.0;
        let (on_speakers, at_ears) = (
            there(Output::Surround51, speakers),
            there(Output::Headphones, ears),
        );
        println!(
            "| {facing} | {from_the_front:.0} | {} | {on_speakers:.1} | {} | {at_ears:.1} |",
            said(speakers),
            said(ears)
        );
        all.push(on_speakers);
        // each speaker on its side is louder than the one across the room
        let across = from_the_front.to_radians().sin();
        if across.abs() > 0.5 {
            for (left, right) in [(0, 1), (4, 5)] {
                let right_over_left = speakers[right] - speakers[left];
                assert!(
                    right_over_left * across.signum() > 3.0,
                    "{facing}: {speakers:?}"
                );
            }
        }
        let front = [0, 1, 2].map(|one| speakers[one]);
        if from_the_front.abs() < 10.0 {
            assert!(front
                .iter()
                .all(|one| *one > speakers[4] && *one > speakers[5]));
        }
        if from_the_front.abs() > 170.0 {
            assert!(front
                .iter()
                .all(|one| *one < speakers[4] && *one < speakers[5]));
        }
    }
    let (north, west) = (&rows[0].1, &rows[6].1);
    for quiet in [1, 2, 5] {
        assert!(
            north[0] > north[quiet] && north[4] > north[quiet],
            "{north:?}"
        );
    }
    assert!(
        west[..3].iter().all(|one| *one > west[4] && *one > west[5]),
        "{west:?}"
    );
    let (least, most) = (
        all.iter().copied().fold(f64::MAX, f64::min),
        all.iter().copied().fold(f64::MIN, f64::max),
    );
    assert!(most - least < 0.5, "turning makes it no louder: {all:?}");
}

#[test]
fn the_wind_and_the_rain_are_in_all_five() {
    let map = plain("pa");
    let mut wind = with_wind(around(&map, middle(), 0.0), 6.0);
    wind.wave_height = 0.0;
    let mut rain = around(&map, middle(), 0.0);
    rain.wave_height = 0.0;
    rain.air.rain = 5.0;
    let rows = side_by_side(&[("wind", wind), ("rain", rain)], |(name, around)| {
        (
            *name,
            played_on(Output::Surround51, around, MEASURED_SECONDS),
        )
    });
    for (name, channels) in rows {
        println!("| {name} | {} |", said(&channels));
        let main = ROUND.map(|(channel, _)| channels[channel]);
        let (least, most) = (
            main.into_iter().fold(f64::MAX, f64::min),
            main.into_iter().fold(f64::MIN, f64::max),
        );
        assert!(most - least < 1.0, "{name}: {main:?}");
        assert!(channels[LFE] < least, "{name}: only what is under 120 Hz");
    }
}

/// A gull flies round the listener, once: the loudest speaker is the one nearest to its bearing, and each has its turn.
#[test]
fn a_gull_goes_round_all_five_speakers() {
    let map = plain("sa");
    let (east, north) = middle();
    let sky = sky_of(1, 1, 12.0, "wind_speed=0,gustiness=1,rain=0");
    let facing = 60.0;
    let mut host = stepped(Output::Surround51);
    let mut loudest_in_turn = Vec::new();
    println!("| gull from the front | L | R | C | LFE | Ls | Rs |");
    for second in 0..36 {
        let from_the_front = f64::from(second) * 10.0;
        let mut samples = Vec::new();
        for tick in 0..10 {
            let (sine, cosine) =
                f64::to_radians(facing + from_the_front + f64::from(tick) - 4.5).sin_cos();
            let creatures = Creatures {
                animals: vec![Creature {
                    species: "herring-gull",
                    name: 1,
                    east: east + 40.0 * sine,
                    north: north + 40.0 * cosine,
                    height: 25.0,
                }],
                ..Creatures::default()
            };
            let mut around =
                Surroundings::new(Arc::clone(&map), 0, (east, north), facing, &sky, &creatures);
            around.wave_height = 0.0;
            host.tick(&around, 0.1);
            samples.extend(host.engine().advance(0.1));
        }
        if second == 0 {
            without_rests(&host);
            continue;
        }
        let channels = channels_of(&samples, Output::Surround51);
        let mut near = ROUND.map(|(channel, bearing)| (apart(bearing, from_the_front), channel));
        near.sort_by(|one, other| one.0.total_cmp(&other.0));
        let loudest = ROUND
            .into_iter()
            .map(|(channel, _)| channel)
            .max_by(|one, other| channels[*one].total_cmp(&channels[*other]))
            .unwrap();
        // the recording has pauses of its own
        if channels[loudest] < 20.0 {
            continue;
        }
        println!("| {from_the_front} | {} |", said(&channels));
        let halfway = near[1].0 - near[0].0 < 20.0;
        assert!(
            loudest == near[0].1 || (halfway && loudest == near[1].1),
            "{from_the_front}: {} is loudest: {channels:?}",
            NAMES[loudest]
        );
        if loudest_in_turn.last() != Some(&loudest) {
            loudest_in_turn.push(loudest);
        }
    }
    let names: Vec<&str> = loudest_in_turn.iter().map(|one| NAMES[*one]).collect();
    println!("in turn: {names:?}");
    assert!(ROUND
        .iter()
        .all(|(channel, _)| loudest_in_turn.contains(channel)));
}

/// What a file's six channels are: a wood before each speaker is loudest in the channel of its name.
#[test]
fn the_six_channels_of_a_file_are_in_the_order_it_says() {
    let map = field_with((31, 31), "sa", "wo", |row, column| {
        (13..=17).contains(&row) && (13..=17).contains(&column)
    });
    let (east, north) = Place::new(15, 15).centre();
    let folder = std::env::temp_dir().join(format!("atrium-map-order-{}", std::process::id()));
    let sky = sky_of(1, 1, 12.0, "wind_speed=6,gustiness=1,rain=0");
    let answers = side_by_side(&ROUND, |(channel, bearing)| {
        // the wood is to the north
        let request = RenderRequest {
            wav: folder.join(format!("{}.wav", NAMES[*channel])),
            seconds: 3.0,
            hours: 0,
            at: (east - 5.9, north - 130.0),
            facing_degrees: -bearing,
            wave_height: Some(0.0),
            only: Some(Kind::Bed(BedKind::Wood)),
            output: Output::Surround51,
        };
        render(&map, sky.clone(), &Creatures::default(), &request).unwrap()
    });
    std::fs::remove_dir_all(&folder).unwrap();
    for ((channel, _), answer) in ROUND.into_iter().zip(answers) {
        assert_eq!(answer["output"], "5.1");
        assert_eq!(answer["capture"]["channels"], json!(NAMES));
        let levels = levels_measured(&answer["capture"]);
        println!("{}: {}", NAMES[channel], said(&levels));
        let loudest = (0..6).max_by(|one, other| levels[*one].total_cmp(&levels[*other]));
        assert_eq!(loudest, Some(channel), "{levels:?}");
    }
}

/// Each bed before the listener and behind them, on both outputs: the speakers together are as loud as the ears.
#[test]
fn the_speakers_are_as_loud_as_the_headphones() {
    let mut cases = Vec::new();
    let sea = dutch();
    let beach = inland_of_the_beach(&sea);
    cases.push((
        "surf",
        around(&sea, beach, 270.0),
        around(&sea, beach, 90.0),
    ));
    for (name, kind, bearing) in [
        ("wood", BedKind::Wood, 180.0),
        ("reeds", BedKind::Reeds, 180.0),
        ("stream", BedKind::Stream, 180.0),
        ("wind", BedKind::Wind, 0.0),
        ("rain", BedKind::Rain, 0.0),
    ] {
        let (map, spot) = only(kind);
        let facing = |degrees: f64| {
            let speed = if kind == BedKind::Rain { 0.0 } else { 6.0 };
            let mut around = with_wind(around(&map, spot, degrees), speed);
            around.wave_height = 0.0;
            around.air.rain = if kind == BedKind::Rain { 5.0 } else { 0.0 };
            around
        };
        cases.push((name, facing(bearing), facing(bearing + 180.0)));
    }
    let rows = side_by_side(&cases, |(name, before, behind)| {
        let levels = [before, behind].map(|around| {
            [Output::Headphones, Output::Surround51]
                .map(|output| there(output, &played_on(output, around, MEASURED_SECONDS)))
        });
        (*name, heard(before).0[0].level_db_spl, levels)
    });
    println!("| bed | said | before: ears | speakers | behind: ears | speakers |");
    for (name, law, [before, behind]) in &rows {
        println!(
            "| {name} | {law:.1} | {:.1} | {:.1} | {:.1} | {:.1} |",
            before[0], before[1], behind[0], behind[1]
        );
        assert!((before[1] - before[0]).abs() < 1.5, "{name}: {before:?}");
        assert!(
            (before[1] - behind[1]).abs() < 0.5,
            "{name}: {before:?} {behind:?}"
        );
    }
}

/// A call 40 m off, before the listener and behind: the speakers give it the level of the place, the ears add theirs from
/// ahead. The same calls in both, as the seed is.
#[test]
fn a_call_is_as_loud_on_the_speakers_as_on_the_headphones() {
    let map = field_with((25, 25), "sa", "wo", |row, column| {
        (row, column) == (12, 12)
    });
    let home = Place::new(12, 12).centre();
    let gull = Creatures {
        animals: vec![Creature {
            species: "herring-gull",
            name: 1,
            east: home.0,
            north: home.1,
            height: 25.0,
        }],
        ..Creatures::default()
    };
    let sky = sky_of(1, 1, 12.0, "wind_speed=0,gustiness=1,rain=0");
    let mut cases = Vec::new();
    for kind in [
        VoiceKind::Gull,
        VoiceKind::Blackbird,
        VoiceKind::Robin,
        VoiceKind::BlueTit,
    ] {
        for facing in [0.0, 180.0] {
            for output in [Output::Headphones, Output::Surround51] {
                cases.push((kind, facing, output));
            }
        }
    }
    let levels = side_by_side(&cases, |(kind, facing, output)| {
        let (home, creatures) = if *kind == VoiceKind::Gull {
            (home, gull.clone())
        } else {
            let singer = singer_of(&map, *kind);
            ((singer.east, singer.north), Creatures::default())
        };
        let at = (home.0, home.1 - 40.0);
        let mut around = Surroundings::new(Arc::clone(&map), 0, at, *facing, &sky, &creatures);
        around.wave_height = 0.0;
        around.air = Air::steady(0.0, 0.0);
        let mut host = stepped(*output);
        host.play_only(Some(Kind::Voice(*kind)));
        settle(&mut host, &around, Duration::ZERO);
        without_rests(&host);
        host.engine().advance(1.0);
        there(*output, &channels_of(&host.engine().advance(20.0), *output))
    });
    println!("| call | before: ears | speakers | behind: ears | speakers |");
    for (case, row) in cases.chunks(4).zip(levels.chunks(4)) {
        let name = Kind::Voice(case[0].0).name();
        println!("| {name} | {} |", said(row));
        assert!((row[1] - row[3]).abs() < 0.1, "{name}: {row:?}");
        assert!((row[0] - row[1]).abs() < 2.0, "{name}: {row:?}");
    }
}

/// The loudest there is: a thunderstorm's burst in the strongest wind of a gale, with its gusts and the sea it raises, where
/// the surf of the map is loudest. Nothing reaches the soft clip.
#[test]
fn a_burst_in_a_gale_does_not_clip() {
    let map = dutch();
    let wind = Wind::new(20.7, 270.0).unwrap();
    let gale = Air {
        wind_now: 1.6 * wind.speed(),
        rain: 60.0,
        ..Air::steady(wind.speed(), 270.0)
    };
    let earshot = Earshot::new(&map);
    let sea = atrium_earshot::Sea {
        significant_wave_height: wave_height(&map, wind),
    };
    let surf_at = |(east, north): (f64, f64)| {
        let listener = atrium_earshot::Listener {
            east,
            north,
            height: 1.9,
        };
        level_of(&earshot.heard(listener, gale, sea), BedKind::Surf).unwrap_or(0.0)
    };
    let loudest = map
        .places()
        .filter(|(_, kind)| !kind.is_water())
        .map(|(place, _)| place.centre())
        .max_by(|one, other| surf_at(*one).total_cmp(&surf_at(*other)))
        .unwrap();
    let mut worst = around(&map, loudest, 270.0);
    worst.air = gale;
    worst.wave_height = sea.significant_wave_height;
    println!(
        "at {loudest:.0?}, waves of {:.1} m: {:.1?}",
        worst.wave_height,
        heard(&worst).0
    );
    for output in [Output::Headphones, Output::Surround51] {
        let mut host = stepped(output);
        settle(&mut host, &worst, PAUSE);
        let samples = host.engine().advance(MEASURED_SECONDS);
        let peaks: Vec<f32> = (0..output.channels())
            .map(|channel| {
                samples
                    .iter()
                    .skip(channel)
                    .step_by(output.channels())
                    .fold(0.0, |most: f32, one| most.max(one.abs()))
            })
            .collect();
        println!("{}: peaks {peaks:.3?}", output.name());
        assert!(peaks.iter().all(|peak| *peak < 0.9), "{peaks:?}");
    }
}

/// On the speakers the engine's listener keeps its seat however the walker goes and turns, and a call that stays where it
/// is on the map goes round the seat with the walker's turning.
#[test]
fn the_seat_never_moves() {
    let map = plain("sa");
    let (east, north) = middle();
    let sky = sky_of(1, 1, 12.0, "wind_speed=0,gustiness=1,rain=0");
    let creatures = Creatures {
        animals: vec![Creature {
            species: "herring-gull",
            name: 1,
            east,
            north: north + 60.0,
            height: 25.0,
        }],
        ..Creatures::default()
    };
    let mut host = stepped(Output::Surround51);
    let seat = host.engine().scene().listener;
    for (metres, facing, right, ahead) in [
        (0.0, 0.0, 0.0, 60.0),
        (20.0, 0.0, 0.0, 40.0),
        (20.0, 90.0, -40.0, 0.0),
    ] {
        let mut around = Surroundings::new(
            Arc::clone(&map),
            0,
            (east, north + metres),
            facing,
            &sky,
            &creatures,
        );
        around.wave_height = 0.0;
        for _ in 0..2 {
            host.tick(&around, 0.1);
            host.engine().advance(0.1);
        }
        let scene = host.engine().scene();
        assert_eq!(scene.listener, seat);
        let gull = scene.sources[0].position;
        assert!((gull.x - seat.x - right).abs() < 0.1, "{gull:?} {seat:?}");
        assert!((gull.y - seat.y - ahead).abs() < 0.1, "{gull:?} {seat:?}");
    }
}
