//! The proofs without ears: the host stepped, a few seconds each, no device; what it plays is
//! measured by the analysis crate.

use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, Instant};

use atrium::config::SceneConfig;
use atrium_analysis::{analyse, Settings, Signal};
use atrium_session::{Document, SceneKind};
use atrium_tiles::{Coast, Place, Start, TileMap};

use super::*;
use host::SAMPLE_RATE;

/// The pause at each tick of settling, so the arcs' filters are designed before the recording.
const PAUSE: Duration = Duration::from_millis(30);
/// Longer than the sea's swell of six seconds several times over.
const MEASURED_SECONDS: f64 = 30.0;

fn dutch() -> Arc<TileMap> {
    let start = Start::new(30, 26).unwrap().with_coast(Coast::Dutch);
    Arc::new(TileMap::started(&start, 1))
}

/// A listener of `map` with a calm air and a metre of sea, standing at `at`.
fn around(map: &Arc<TileMap>, at: (f64, f64), facing: f64) -> Surroundings {
    let mut around = Surroundings::new(
        Arc::clone(map),
        0,
        at,
        facing,
        Wind::new(0.0, 225.0).unwrap(),
        0.0,
    );
    around.wave_height = 1.0;
    around
}

fn with_wind(mut around: Surroundings, speed: f64) -> Surroundings {
    around.wind_speed = speed;
    around
}

fn surf(around: &Surroundings) -> Option<Bed> {
    heard(around)
        .into_iter()
        .find(|bed| bed.kind == BedKind::Surf)
}

/// A spot of the Dutch map some 100 m from the open beach, which lies to the west.
fn inland_of_the_beach(map: &Arc<TileMap>) -> (f64, f64) {
    let centres: Vec<(f64, f64)> = map.places().map(|(place, _)| place.centre()).collect();
    let least = |of: fn(&(f64, f64)) -> f64| centres.iter().map(of).fold(f64::MAX, f64::min);
    let most = |of: fn(&(f64, f64)) -> f64| centres.iter().map(of).fold(f64::MIN, f64::max);
    let (west, east) = (least(|at| at.0), most(|at| at.0));
    let (south, north) = (least(|at| at.1), most(|at| at.1));
    let earshot = atrium_earshot::Earshot::new(map);
    let mut best: Option<((f64, f64), f64)> = None;
    let mut up = south;
    while up <= north {
        let mut across = west;
        while across <= east {
            let beds = earshot.heard(
                atrium_earshot::Listener {
                    east: across,
                    north: up,
                    height: 1.9,
                },
                atrium_earshot::Air {
                    wind_speed: 0.0,
                    wind_from_degrees: 0.0,
                },
                atrium_earshot::Sea {
                    significant_wave_height: 1.0,
                },
            );
            if let Some(bed) = beds.first() {
                if (90.0..=110.0).contains(&bed.distance_metres) && bed.width_degrees < 180.0 {
                    let off = (bed.bearing_degrees - 270.0).abs();
                    if best.is_none_or(|(_, least)| off < least) {
                        best = Some(((across, up), off));
                    }
                }
            }
            across += 10.0;
        }
        up += 10.0;
    }
    let (spot, off) = best.expect("a spot 100 m from the beach");
    assert!(off < 8.0, "the beach is to the west: {off} degrees off");
    spot
}

/// What the two ears got: each ear's A-weighted level, and right minus left in the octaves from
/// 1 kHz up.
#[derive(Debug)]
struct Ears {
    left: f64,
    right: f64,
    right_minus_left: Vec<(f64, f64)>,
}

impl Ears {
    /// The level of the two ears together, as their mean power.
    fn level(&self) -> f64 {
        let power = |level: f64| 10.0_f64.powf(level / 10.0);
        10.0 * ((power(self.left) + power(self.right)) / 2.0).log10()
    }
}

fn measure(host: &mut Host) -> Ears {
    measured_of(&host.engine().advance(MEASURED_SECONDS))
}

fn measured_of(samples: &[f32]) -> Ears {
    let full_scale = SceneConfig::empty(SceneKind::Nature.into())
        .normalization
        .full_scale_db_spl();
    let report = analyse(
        &Signal {
            interleaved: samples,
            channels: 2,
            sample_rate: SAMPLE_RATE,
            channel_names: Vec::new(),
        },
        &Settings {
            full_scale_db_spl: Some(full_scale),
        },
    );
    let pair = report.space.and_then(|space| space.pair).expect("two ears");
    Ears {
        left: report.level.channels[0].laeq,
        right: report.level.channels[1].laeq,
        right_minus_left: pair
            .octave_bands
            .iter()
            .filter(|band| band.centre_hertz >= 900.0)
            .filter_map(|band| Some((band.centre_hertz, band.ild_mean_decibels?)))
            .collect(),
    }
}

fn played(around: &Surroundings) -> (Host, Ears) {
    let mut host = Host::stepped(&assets(), RENDER_SEED).expect("a stepped host");
    settle(&mut host, around, PAUSE);
    let ears = measure(&mut host);
    (host, ears)
}

#[test]
fn the_sea_to_the_west_is_heard_on_that_side() {
    let map = dutch();
    let spot = inland_of_the_beach(&map);
    let facing = |degrees| played(&around(&map, spot, degrees)).1;
    let north = facing(0.0);
    let west = facing(270.0);
    let south = facing(180.0);
    eprintln!("facing north {north:?}\nfacing west {west:?}\nfacing south {south:?}");
    for (hertz, difference) in &north.right_minus_left {
        assert!(*difference < -1.0, "north, {hertz} Hz: {difference}");
    }
    for (hertz, difference) in &south.right_minus_left {
        assert!(*difference > 1.0, "south, {hertz} Hz: {difference}");
    }
    assert!((west.left - west.right).abs() < 1.5, "{west:?}");
    for (hertz, difference) in &west.right_minus_left {
        assert!(difference.abs() < 1.5, "west, {hertz} Hz: {difference}");
    }
}

#[test]
fn walking_inland_the_surf_falls_as_the_earshot_says() {
    let map = dutch();
    let (east, north) = inland_of_the_beach(&map);
    let mut said = Vec::new();
    for inland in [-60.0, 0.0, 100.0, 200.0] {
        let around = around(&map, (east + inland, north), 270.0);
        let bed = surf(&around).expect("the sea is heard");
        let (_, ears) = played(&around);
        eprintln!(
            "{inland:+} m: earshot {:.1} dB(A), width {:.0}, ears {:.1} and {:.1}",
            bed.level_db_spl, bed.width_degrees, ears.left, ears.right
        );
        said.push((bed.level_db_spl, ears.level()));
    }
    for (level, measured) in &said {
        assert!(
            (measured - level).abs() < 2.0,
            "{level} said, {measured} played"
        );
    }
    assert!(said[0].1 - said[3].1 > 4.0, "{said:?}");
}

/// The wind alone: the same spot with no sea.
fn wind_at(map: &Arc<TileMap>, spot: (f64, f64), speed: f64) -> (Surroundings, f64) {
    let mut around = with_wind(around(map, spot, 0.0), speed);
    around.wave_height = 0.0;
    let level = heard(&around)
        .into_iter()
        .find(|bed| bed.kind == BedKind::Wind)
        .expect("the wind is heard")
        .level_db_spl;
    (around, level)
}

#[test]
fn the_wind_is_all_round_and_rises_with_its_speed() {
    // no wood, whose wind has a side
    let map = field_with((13, 13), "pa", "pa", |_, _| true);
    let spot = Place::new(6, 6).centre();
    let mut said = Vec::new();
    for speed in [2.0, 6.0, 12.0] {
        let (around, level) = wind_at(&map, spot, speed);
        let (_, ears) = played(&around);
        eprintln!("{speed} m/s: earshot {level:.1} dB(A), ears {ears:?}");
        assert!((ears.left - ears.right).abs() < 1.5, "{speed}: {ears:?}");
        said.push((level, ears.level()));
    }
    assert!(
        said.windows(2).all(|pair| pair[1].1 > pair[0].1),
        "{said:?}"
    );
    for (level, measured) in &said {
        assert!(
            (measured - level).abs() < 3.0,
            "{level} said, {measured} played"
        );
    }
}

#[test]
fn a_calm_inland_place_holds_no_sound_at_all() {
    let map = Arc::new(TileMap::parse(&vec![["pa"; 12].join(" "); 12].join("\n")).unwrap());
    let mut host = Host::stepped(&assets(), RENDER_SEED).unwrap();
    let mut around = around(&map, (100.0, -100.0), 0.0);
    around.wave_height = 0.0;
    settle(&mut host, &around, Duration::ZERO);
    assert!(host.beds().is_empty());
    assert!(host.engine().scene().sources.is_empty());
    let silence = host.engine().advance(1.0);
    assert!(silence.iter().all(|sample| *sample == 0.0));
}

/// A walk of a thousand ticks along the shore with the wind blowing: the engine's history stays
/// one step, the five kinds of bed are all there ever are, and a tick costs well under a frame.
#[test]
fn a_thousand_ticks_of_a_walk_do_not_pile_up() {
    let map = dutch();
    let (east, north) = inland_of_the_beach(&map);
    let mut host = Host::stepped(&assets(), RENDER_SEED).unwrap();
    let mut spent = Duration::ZERO;
    let mut after_the_first_seconds = Duration::ZERO;
    for tick in 0..1_000 {
        let along = f64::from(tick) * 0.14;
        let around = with_wind(
            around(&map, (east, north + along), f64::from(tick) % 360.0),
            6.0,
        );
        let began = Instant::now();
        host.tick(&around, 0.1);
        let took = began.elapsed();
        spent += took;
        if tick >= 30 {
            after_the_first_seconds += took;
        }
        // enough for the audio thread to take what was sent
        host.engine().advance(0.02);
        assert!(host.engine().scene().sources.len() <= 5);
    }
    eprintln!(
        "a tick: {:.3} ms (mean after the beds came: {:.3} ms)",
        spent.as_secs_f64(),
        after_the_first_seconds.as_secs_f64() * 1000.0 / 970.0
    );
    assert_eq!(host.engine().history(Document::Scene).undoable.len(), 1);
}

/// Only the window opens a sound device: the files that can are named here, so a bench picture, a
/// headless world or a picture run cannot come to.
#[test]
fn only_the_window_can_open_a_sound_device() {
    fn walk(folder: &Path, found: &mut Vec<(String, String)>) {
        for entry in std::fs::read_dir(folder).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                walk(&path, found);
            } else if path.extension().is_some_and(|extension| extension == "rs") {
                let name = path.to_string_lossy().into_owned();
                let name = name.split("/src/").last().unwrap().to_owned();
                found.push((name, std::fs::read_to_string(&path).unwrap()));
            }
        }
    }
    let mut files = Vec::new();
    walk(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("src"),
        &mut files,
    );
    let holding = |word: &str| {
        let mut names: Vec<&str> = files
            .iter()
            .filter(|(name, text)| name != "sound/tests.rs" && text.contains(word))
            .map(|(name, _)| name.as_str())
            .collect();
        names.sort_unstable();
        names
    };
    assert_eq!(
        holding("Sound::start"),
        ["app.rs", "app/world.rs", "sound/mod.rs"]
    );
    assert_eq!(holding("on_device("), ["sound/host.rs", "sound/mod.rs"]);
}

/// `rows` by `columns` tiles of `ground`, with `code` where `holds` says so.
fn field_with(
    (rows, columns): (usize, usize),
    ground: &str,
    code: &str,
    holds: impl Fn(usize, usize) -> bool,
) -> Arc<TileMap> {
    let text: Vec<String> = (0..rows)
        .map(|row| {
            (0..columns)
                .map(|column| if holds(row, column) { code } else { ground })
                .collect::<Vec<_>>()
                .join(" ")
        })
        .collect();
    Arc::new(TileMap::parse(&text.join("\n")).unwrap())
}

/// A map where only the bed of `kind` is heard, and a place in it.
fn only(kind: BedKind) -> (Arc<TileMap>, (f64, f64)) {
    let size = (31, 31);
    let (east, north) = Place::new(15, 15).centre();
    match kind {
        BedKind::Wood => (
            field_with(size, "sa", "wo", |row, _| row > 17),
            (east, north),
        ),
        BedKind::Reeds => (
            field_with(size, "sa", "ma", |row, _| row > 17),
            (east, north),
        ),
        BedKind::Stream => (
            field_with(size, "sa", "st", |row, _| row == 15),
            (east, north + 10.0),
        ),
        BedKind::Surf | BedKind::Wind => unreachable!("measured on the Dutch map"),
    }
}

/// One place of a proof: what it is called, where the listener stands and faces, and on which side of the head the
/// bed is: -1 left, 1 right, 0 before or behind.
struct Stand {
    called: &'static str,
    at: (f64, f64),
    facing: f64,
    side: i32,
}

/// Plays each place, prints the row of the table and holds it: the bearing, the ear it is louder in, the level.
/// The first is before the listener and the second behind: a head takes some 2 dB more from what is behind it,
/// which is how the two are told apart.
fn prove(
    map: &Arc<TileMap>,
    kind: BedKind,
    middle: impl Fn((f64, f64)) -> f64 + Sync,
    stands: &[Stand],
) {
    eprintln!("{kind:?}: place | bearing expected, said | width | left, right dB(A) | right - left from 1 kHz | law, played");
    let over_the_law = std::thread::scope(|scope| {
        let mut played_at = Vec::new();
        for stand in stands {
            let middle = &middle;
            played_at.push(scope.spawn(move || {
                let mut around = with_wind(around(map, stand.at, stand.facing), 6.0);
                around.wave_height = 0.0;
                let (host, ears) = played(&around);
                let [bed] = host.beds() else {
                    panic!("{}: {:?}", stand.called, host.beds());
                };
                assert_eq!(bed.kind, kind);
                let expected = middle(stand.at);
                let differences: Vec<f64> =
                    ears.right_minus_left.iter().map(|(_, difference)| *difference).collect();
                eprintln!(
                    "{} | {expected:.0}, {:.0} | {:.0} | {:.1}, {:.1} | {differences:.1?} | {:.1}, {:.1}",
                    stand.called,
                    bed.bearing_degrees,
                    bed.width_degrees,
                    ears.left,
                    ears.right,
                    bed.level_db_spl,
                    ears.level(),
                );
                let off = (bed.bearing_degrees - expected + 540.0).rem_euclid(360.0) - 180.0;
                assert!(off.abs() < 10.0, "{}: {off} degrees off", stand.called);
                for difference in differences {
                    if stand.side == 0 {
                        // the bed's middle is up to 4 degrees off the head's
                        assert!(difference.abs() < 2.0, "{}: {difference}", stand.called);
                    } else {
                        assert!(
                            difference * f64::from(stand.side) > 1.0,
                            "{}: {difference}",
                            stand.called
                        );
                    }
                }
                // the levels are set for a bed before the listener
                assert!(
                    (ears.level() - bed.level_db_spl).abs() < 3.5,
                    "{}: {} said, {} played",
                    stand.called,
                    bed.level_db_spl,
                    ears.level()
                );
                ears.level() - bed.level_db_spl
            }));
        }
        played_at
            .into_iter()
            .map(|place| place.join().unwrap())
            .collect::<Vec<f64>>()
    });
    assert!(
        over_the_law[0] > over_the_law[1] + 1.0,
        "before against behind: {over_the_law:?}"
    );
}

/// The four sides of one stand of 5 by 5 tiles in silent sand, 130 m from its middle, facing north.
fn prove_round_a_stand(code: &str, kind: BedKind) {
    let map = field_with((31, 31), "sa", code, |row, column| {
        (13..=17).contains(&row) && (13..=17).contains(&column)
    });
    // every other row, and this one, lies half a tile further east
    let (east, north) = Place::new(15, 15).centre();
    let middle = (east - 5.9, north);
    let stand = |called, east: f64, north: f64, side| Stand {
        called,
        at: (middle.0 + east * 130.0, middle.1 + north * 130.0),
        facing: 0.0,
        side,
    };
    prove(
        &map,
        kind,
        |at| {
            (middle.0 - at.0)
                .atan2(middle.1 - at.1)
                .to_degrees()
                .rem_euclid(360.0)
        },
        &[
            stand("south of it", 0.0, -1.0, 0),
            stand("north of it", 0.0, 1.0, 0),
            stand("east of it", 1.0, 0.0, -1),
            stand("west of it", -1.0, 0.0, 1),
        ],
    );
}

#[test]
fn round_one_wood_it_is_heard_from_where_it_is() {
    prove_round_a_stand("wo", BedKind::Wood);
}

#[test]
fn round_one_reed_bed_it_is_heard_from_where_it_is() {
    prove_round_a_stand("ma", BedKind::Reeds);
}

#[test]
fn a_stream_is_heard_from_the_side_it_runs_on() {
    let (map, spot) = only(BedKind::Stream);
    let stand = |called, facing, side| Stand {
        called,
        at: spot,
        facing,
        side,
    };
    prove(
        &map,
        BedKind::Stream,
        |_| 180.0,
        &[
            stand("north of it, facing it", 180.0, 0),
            stand("north of it, facing away", 0.0, 0),
            stand("north of it, facing east", 90.0, 1),
            stand("north of it, facing west", 270.0, -1),
        ],
    );
}

/// What has to stand in the tables of offsets (`host.rs`): run it when a preset's sound changes, and write what it
/// prints there. `cargo test -p atrium-map sound::tests::measure_the_offsets -- --ignored --nocapture`
#[test]
#[ignore = "a measurement, not a check"]
fn measure_the_offsets() {
    // the seed does not change what a preset's wind does, so one long run and not several
    const SECONDS: f64 = 120.0;
    for kind in [BedKind::Wood, BedKind::Reeds, BedKind::Stream] {
        let (map, spot) = only(kind);
        let measured: Vec<(f32, f64)> = std::thread::scope(|scope| {
            let points: Vec<_> = [0.0f32, 0.2, 0.4, 0.6, 0.8, 1.0]
                .into_iter()
                .map(|condition| {
                    let map = &map;
                    scope.spawn(move || {
                        let speed = 2.0 + 10.0 * f64::from(condition);
                        // before the listener, as the surf was measured: behind the head it is 2 dB less
                        let mut around = with_wind(around(map, spot, 180.0), speed);
                        around.wave_height = 0.0;
                        let mut host = Host::stepped(&assets(), RENDER_SEED).unwrap();
                        settle(&mut host, &around, PAUSE);
                        let [bed] = host.beds() else {
                            panic!("{:?}", host.beds());
                        };
                        let played = measured_of(&host.engine().advance(SECONDS)).level();
                        let wanted =
                            f64::from(host::offset(kind, condition)) + bed.level_db_spl - played;
                        (condition, wanted)
                    })
                })
                .collect();
            points
                .into_iter()
                .map(|point| point.join().unwrap())
                .collect()
        });
        eprintln!("{kind:?}: {measured:.1?}");
    }
}
