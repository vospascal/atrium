//! The proofs without ears: the host stepped, a few seconds each, no device; what it plays is
//! measured by the analysis crate.

mod speakers;

use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, Instant};

use atrium_analysis::{analyse, Settings, Signal};
use atrium_earshot::{BedKind, VoiceKind};
use atrium_session::{Command, Document};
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
    let weather = Running::from(Moment::start_of(1), Pins::plain());
    let mut around = Surroundings::new(
        Arc::clone(map),
        0,
        at,
        facing,
        &Sky::at_the_start(weather, None),
        &Creatures::default(),
    );
    around.air = Air::steady(0.0, 225.0);
    around.wave_height = 1.0;
    around
}

fn with_wind(mut around: Surroundings, speed: f64) -> Surroundings {
    around.air = Air::steady(speed, 225.0);
    around
}

fn surf(around: &Surroundings) -> Option<Bed> {
    heard(around)
        .0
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
                Air::steady(0.0, 0.0),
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

/// The beds have come and settled.
fn settle(host: &mut Host, around: &Surroundings, pause: Duration) {
    let seconds = TICK.as_secs_f64();
    for _ in 0..(SETTLE_SECONDS / seconds).round() as usize {
        host.tick(around, seconds);
        host.engine().advance(seconds);
        std::thread::sleep(pause);
    }
}

fn measure(host: &mut Host) -> Ears {
    measured_of(&host.engine().advance(MEASURED_SECONDS))
}

/// The level of full scale in the map's scene.
fn full_scale_db_spl() -> f64 {
    host::scene(&assets()).normalization.full_scale_db_spl()
}

fn measured_of(samples: &[f32]) -> Ears {
    let full_scale = full_scale_db_spl();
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
    let mut host =
        Host::stepped(&assets(), Output::Headphones, RENDER_SEED).expect("a stepped host");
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
        .0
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
fn the_rain_is_all_round_and_plays_at_the_level_of_its_rate() {
    let map = plain("pa");
    for rain in [0.3, 1.0, 3.0, 12.0] {
        let mut around = around(&map, middle(), 0.0);
        around.wave_height = 0.0;
        around.air.rain = rain;
        let bed = heard(&around).0[0];
        assert_eq!(bed.kind, BedKind::Rain);
        let (_, ears) = played(&around);
        eprintln!(
            "{rain} mm an hour: earshot {:.1} dB(A), ears {ears:?}",
            bed.level_db_spl
        );
        assert!((ears.left - ears.right).abs() < 1.5, "{rain}: {ears:?}");
        assert!((ears.level() - bed.level_db_spl).abs() < 2.0, "{rain}");
    }
}

fn plain(code: &str) -> Arc<TileMap> {
    Arc::new(TileMap::parse(&vec![[code; 12].join(" "); 12].join("\n")).unwrap())
}

/// The middle of a `plain` map.
fn middle() -> (f64, f64) {
    atrium_tiles::Place::new(6, 6).centre()
}

fn sky_of(seed: u64, day: u32, hour: f64, pins: &str) -> Sky {
    let pins = if pins.is_empty() {
        Pins::default()
    } else {
        Pins::parse(pins).unwrap()
    };
    Sky::at_the_start(Running::from(Moment { seed, day, hour }, pins), None)
}

fn heard_under(map: &Arc<TileMap>, sky: &Sky) -> (Air, Vec<Bed>) {
    let mut around = Surroundings::new(
        Arc::clone(map),
        0,
        middle(),
        0.0,
        sky,
        &Creatures::default(),
    );
    around.wave_height = 0.0;
    (around.air, heard(&around).0)
}

fn level_of(beds: &[Bed], kind: BedKind) -> Option<f64> {
    beds.iter()
        .find(|bed| bed.kind == kind)
        .map(|bed| bed.level_db_spl)
}

/// Many days at the window's middle clock, told as the window tells them: no rain is heard from a dry sky, what is
/// heard is the law's level of the rain that falls there, and what the engine is told never jumps.
#[test]
fn over_many_days_the_rain_is_heard_as_it_falls_and_never_jumps() {
    let map = plain("pa");
    let (mut wet, mut dry) = (0, 0);
    // the largest steps in a tick, in dB: as it comes and goes, and while it is there
    let (mut fading, mut there) = (0.0_f64, 0.0_f64);
    for seed in 0..12 {
        for day in 1..5 {
            let mut sky = sky_of(seed, day, 0.0, "");
            let mut plan = plan::Plan::default();
            let mut told: Option<f64> = None;
            let mut heard_for = 0;
            // a minute of the day a tick
            for _ in 0..24 * 60 {
                let (air, beds) = heard_under(&map, &sky);
                let level = level_of(&beds, BedKind::Rain);
                if sky.weather().now().rain() == 0.0 {
                    dry += 1;
                    assert_eq!((air.rain, level), (0.0, None), "seed {seed}, day {day}");
                }
                heard_for = if level.is_some() { heard_for + 1 } else { 0 };
                if let Some(level) = level {
                    wet += 1;
                    assert!((level - (32.6 + 12.8 * air.rain.log10())).abs() < 1e-6);
                } else {
                    assert!(air.rain < 0.11, "{} mm an hour is not heard", air.rain);
                }
                for change in plan.step(&beds, TICK.as_secs_f64()) {
                    match change {
                        plan::Change::Add {
                            kind: BedKind::Rain,
                            level,
                            ..
                        } => {
                            // a thunderstorm's burst of 50 mm an hour is 54 dB(A) within the minute, and a bed
                            // begins `FADE_DECIBELS` under its level: far under the wind that blows with it
                            assert!(level < 20.0, "it comes from under hearing, not at {level}");
                            told = Some(level);
                        }
                        plan::Change::Level(BedKind::Rain, level) => {
                            let before = told.expect("a level after it came");
                            let step = (level - before).abs();
                            if heard_for > 11 {
                                there = there.max(step);
                            } else {
                                fading = fading.max(step);
                            }
                            told = Some(level);
                        }
                        plan::Change::Remove(BedKind::Rain) => {
                            assert!(told.expect("it was there") < 25.0);
                            told = None;
                        }
                        _ => {}
                    }
                }
                sky.pass(TICK.as_secs_f64(), 1.0 / 60.0, middle(), None);
            }
        }
    }
    eprintln!("{wet} minutes with rain heard, {dry} dry, a tick at most {fading:.1} dB as it comes and goes, {there:.1} dB while it is there");
    assert!(wet > 1_000 && dry > 10_000, "{wet} {dry}");
    // 4 dB of the fade and a tick's share of the way to a shower that came on within the minute
    assert!(fading < 9.0 && there < 5.0, "{fading} {there}");
}

/// How far the wind's level goes up and down in two minutes at an hour, in dB.
fn swing(map: &Arc<TileMap>, mut sky: Sky) -> f64 {
    let (mut least, mut most) = (f64::MAX, f64::MIN);
    for _ in 0..1200 {
        let (_, beds) = heard_under(map, &sky);
        let level = level_of(&beds, BedKind::Wind).expect("the wind is heard");
        (least, most) = (least.min(level), most.max(level));
        sky.pass(TICK.as_secs_f64(), 0.0, middle(), None);
    }
    most - least
}

/// The gusts are the weather's: none in an even wind, more the gustier it says it is.
#[test]
fn the_wind_gusts_as_the_weather_says() {
    let map = plain("pa");
    let swings = ["1", "1.3", "1.6", "2"].map(|gustiness| {
        let pins = format!("wind_speed=8,gustiness={gustiness},rain=0");
        swing(&map, sky_of(3, 1, 12.0, &pins))
    });
    eprintln!("up and down by {swings:.1?} dB at a gustiness of 1, 1.3, 1.6 and 2");
    assert!(swings[0] < 1e-6);
    assert!(swings.windows(2).all(|pair| pair[1] > pair[0] + 0.5));
}

/// A shower's cold air blows ahead of it: before its rain reaches the listener the wind is up.
#[test]
fn the_gust_ahead_of_a_shower_is_heard_before_its_rain() {
    let map = plain("pa");
    let mut sky = sky_of(3, 1, 12.0, "wind_speed=8,gustiness=1,rain=5,showery=1");
    let (mut blown, mut showers, mut ahead) = (0.0_f64, 0, 0);
    let mut rained = true;
    // four hours of it, a second a step
    for _ in 0..4 * 3600 {
        let (air, _) = heard_under(&map, &sky);
        blown = blown.max(air.wind_now - air.wind_speed);
        if air.rain > 0.0 && !rained {
            showers += 1;
            ahead += u32::from(blown > 0.5);
        }
        rained = air.rain > 0.0;
        if rained {
            blown = 0.0;
        }
        sky.pass(1.0, 0.0, middle(), None);
    }
    eprintln!("{showers} showers, {ahead} with a gust ahead");
    assert!(showers >= 3 && 2 * ahead > showers, "{showers} {ahead}");
}

/// A day that goes by in a render: what is measured of the file is what was said, hour by hour.
#[test]
fn a_day_going_by_is_played_as_it_was_said() {
    let folder = std::env::temp_dir().join(format!("atrium-map-sound-{}", std::process::id()));
    let request = RenderRequest {
        wav: folder.join("hours.wav"),
        seconds: 24.0,
        hours: 4,
        at: middle(),
        facing_degrees: 0.0,
        wave_height: Some(0.0),
        only: None,
        output: Output::Headphones,
    };
    let sky = sky_of(1, 1, 8.0, "wind_speed=2,gustiness=1.2,rain=6,showery=0");
    let answer = render(&plain("pa"), sky, &Creatures::default(), &request);
    std::fs::remove_dir_all(&folder).unwrap();
    let answer = answer.unwrap();
    let hours = answer["by_hour"].as_array().unwrap();
    assert_eq!(hours.len(), 5, "{answer:#}");
    for hour in hours {
        let level = |key: &str| hour[key].as_f64().unwrap();
        assert_eq!(hour["there"]["rain_mm_h"], 6.0);
        assert!(
            (level("measured_db_a") - level("said_together_db_a")).abs() < 2.0,
            "{hour:#}"
        );
    }
}

#[test]
fn a_calm_inland_place_holds_no_sound_at_all() {
    let map = plain("pa");
    let mut host = Host::stepped(&assets(), Output::Headphones, RENDER_SEED).unwrap();
    let mut around = around(&map, (100.0, -100.0), 0.0);
    around.wave_height = 0.0;
    settle(&mut host, &around, Duration::ZERO);
    assert!(host.beds().is_empty());
    assert!(host.engine().scene().sources.is_empty());
    let silence = host.engine().advance(1.0);
    assert!(silence.iter().all(|sample| *sample == 0.0));
}

/// A walk of a thousand ticks along the shore with the wind blowing: the engine's history stays
/// one step, never more than the engine's sixteen sources are there, and a tick costs well under a frame.
#[test]
fn a_thousand_ticks_of_a_walk_do_not_pile_up() {
    let map = dutch();
    let (east, north) = inland_of_the_beach(&map);
    let mut host = Host::stepped(&assets(), Output::Headphones, RENDER_SEED).unwrap();
    let mut spent = Duration::ZERO;
    let mut after_the_first_seconds = Duration::ZERO;
    for tick in 0..1_000 {
        let along = f64::from(tick) * 0.14;
        let mut around = with_wind(
            around(&map, (east, north + along), f64::from(tick) % 360.0),
            6.0,
        );
        around.air.rain = 2.0;
        let began = Instant::now();
        host.tick(&around, 0.1);
        let took = began.elapsed();
        spent += took;
        if tick >= 30 {
            after_the_first_seconds += took;
        }
        // enough for the audio thread to take what was sent
        host.engine().advance(0.02);
        assert!(host.engine().scene().sources.len() <= 16);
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
        BedKind::Wind => (plain("pa"), middle()),
        // in a wood, where the lightest rain is heard
        BedKind::Rain => (plain("wo"), middle()),
        BedKind::Surf => unreachable!("measured on the Dutch map"),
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
/// prints there. `cargo test --release -p atrium-map measure_the_offsets -- --ignored --nocapture`
#[test]
#[ignore = "prints the tables of host.rs; run by hand when a preset changed"]
fn measure_the_offsets() {
    // the seed does not change what a preset's wind does, so one long run and not several
    const SECONDS: f64 = 120.0;
    let speeds = [2.0, 3.0, 4.0, 5.0, 6.0, 7.0, 8.0, 10.0, 12.0];
    // either side of 3 and 7 mm an hour too, where the rain's generator goes over to other drops
    let rates = [
        0.02, 0.05, 0.1, 0.2, 0.3, 0.5, 0.7, 1.0, 1.5, 2.0, 2.5, 2.95, 3.05, 4.0, 5.0, 6.0, 6.95,
        7.05, 8.0, 9.0, 10.0, 20.0,
    ];
    let mut cases: Vec<(BedKind, Air)> = Vec::new();
    for kind in [BedKind::Wind, BedKind::Wood, BedKind::Reeds] {
        cases.extend(speeds.map(|speed| (kind, Air::steady(speed, 225.0))));
    }
    cases.extend(rates.map(|rain| {
        let air = Air {
            rain,
            ..Air::steady(0.0, 225.0)
        };
        (BedKind::Rain, air)
    }));
    cases.push((BedKind::Stream, Air::steady(0.0, 225.0)));
    let measured = |(kind, air): (BedKind, Air)| {
        let (map, spot) = only(kind);
        // before the listener, as the surf was measured: behind the head it is 2 dB less
        let mut around = around(&map, spot, 180.0);
        around.air = air;
        around.wave_height = 0.0;
        let mut host = Host::stepped(&assets(), Output::Headphones, RENDER_SEED).unwrap();
        settle(&mut host, &around, PAUSE);
        let [bed] = host.beds() else {
            panic!("{kind:?} in {air:?}: {:?}", host.beds());
        };
        let played = measured_of(&host.engine().advance(SECONDS)).level();
        let (wind, rain) =
            atrium::plan::conditions_of_weather(air.wind_speed as f32, air.rain as f32);
        let condition = if kind == BedKind::Rain { rain } else { wind };
        let wanted = f64::from(host::offset(kind, condition)) + bed.level_db_spl - played;
        format!("{kind:?} ({condition:.3}, {wanted:.1})")
    };
    for some in cases.chunks(8) {
        std::thread::scope(|scope| {
            let running: Vec<_> = some
                .iter()
                .map(|case| scope.spawn(|| measured(*case)))
                .collect();
            for line in running {
                println!("{}", line.join().unwrap());
            }
        });
    }
}

/// The gusts of the wood and the reeds are the weather's too: what plays them blows evenly, and it is as much louder
/// in a gust as is said.
#[test]
fn the_wood_and_the_reeds_gust_with_the_weather_and_not_by_themselves() {
    for kind in [BedKind::Wood, BedKind::Reeds] {
        let (map, spot) = only(kind);
        let mut levels = Vec::new();
        for wind_now in [4.0, 6.0, 10.0] {
            let mut around = with_wind(around(&map, spot, 180.0), 6.0);
            around.wave_height = 0.0;
            around.air.wind_now = wind_now;
            let mut host = Host::stepped(&assets(), Output::Headphones, RENDER_SEED).unwrap();
            settle(&mut host, &around, PAUSE);
            let said = host.beds()[0].level_db_spl;
            let seconds: Vec<f64> = (0..20)
                .map(|_| measured_of(&host.engine().advance(1.0)).level())
                .collect();
            let least = seconds.iter().copied().fold(f64::MAX, f64::min);
            let most = seconds.iter().copied().fold(f64::MIN, f64::max);
            let mean = seconds.iter().sum::<f64>() / seconds.len() as f64;
            eprintln!("{kind:?}, {wind_now} m/s now: said {said:.1}, played {mean:.1}, from second to second {least:.1} to {most:.1}");
            assert!(
                most - least < 3.0,
                "{kind:?} gusts by itself: {seconds:.1?}"
            );
            levels.push((said, mean));
        }
        for pair in levels.windows(2) {
            let (said, played) = (pair[1].0 - pair[0].0, pair[1].1 - pair[0].1);
            assert!(
                said > 3.0 && (said - played).abs() < 1.0,
                "{kind:?}: {levels:?}"
            );
        }
    }
}

/// The singer of `kind` that lives on the one tile of its ground in the middle of a field.
fn singer_of(map: &TileMap, kind: VoiceKind) -> Caller {
    let (east, north) = Place::new(12, 12).centre();
    let listener = atrium_earshot::Listener {
        east,
        north,
        height: 1.7,
    };
    let sun = if kind == VoiceKind::Cricket {
        -10.0
    } else {
        50.0
    };
    let (air, mut held) = (Air::steady(0.0, 0.0), HeldVoices::default());
    Earshot::new(map)
        .voices(listener, air, sun, &[], &[], &mut held)
        .into_iter()
        .map(|voice| voice.caller)
        .find(|caller| caller.kind == kind)
        .expect("its ground is there")
}

/// Every rest of what plays now is taken away, so that a call can be measured at any moment.
fn without_rests(host: &Host) {
    for source in host.engine().scene().sources {
        host.engine()
            .execute(Command::SoundGap {
                sound: source.id,
                shortest: 0.0,
                longest: 0.0,
            })
            .unwrap();
    }
}

/// The level of the stretches that sound, both ears together: the quarters of a second within 15 dB of the loudest.
fn while_it_sounds(samples: &[f32]) -> f64 {
    let quarters: Vec<f64> = samples
        .chunks_exact(SAMPLE_RATE as usize / 4 * 2)
        .map(|quarter| power(measured_of(quarter).level()))
        .collect();
    let least = quarters.iter().copied().fold(0.0, f64::max) / power(15.0);
    let sounding = quarters.iter().filter(|quarter| **quarter >= least);
    let count = sounding.clone().count() as f64;
    10.0 * (sounding.sum::<f64>() / count).log10()
}

/// A gull circles over a listener on silent sand who looks north: its call comes from the side it is on, second by
/// second, as loud as is said.
#[test]
fn a_gulls_call_comes_from_where_it_flies() {
    let map = plain("sa");
    let (east, north) = middle();
    let bird = format!("herring-gull at={east},{north} up=25 radius=40");
    let creatures = Creatures {
        birds: vec![Bird::parse(&bird).unwrap()],
        ..Creatures::default()
    };
    let mut sky = sky_of(1, 1, 12.0, "wind_speed=1,gustiness=1,rain=0");
    let mut host = Host::stepped(&assets(), Output::Headphones, RENDER_SEED).unwrap();
    let mut rows = Vec::new();
    for second in 0..32 {
        let mut samples = Vec::new();
        let mut said = None;
        for tick in 0..10 {
            let mut around =
                Surroundings::new(Arc::clone(&map), 0, middle(), 0.0, &sky, &creatures);
            around.wave_height = 0.0;
            host.tick(&around, 0.1);
            if tick == 5 {
                said = host.voices().first().copied();
            }
            samples.extend(host.engine().advance(0.1));
            sky.pass(0.1, 0.0, middle(), None);
        }
        if second == 0 {
            without_rests(&host);
        }
        let Some(said) = said else { continue };
        let ears = measured_of(&samples);
        // the recording has pauses of its own
        if second > 1 && ears.level() > said.level_db_spl - 10.0 {
            rows.push((said, ears));
        }
    }
    println!("| bearing | said dB(A) | left, right dB(A) | right less left |");
    let (mut to_a_side, mut right_side) = (0, 0);
    for (said, ears) in &rows {
        let difference = ears.right - ears.left;
        println!(
            "| {:.0} | {:.1} | {:.1}, {:.1} | {difference:+.1} |",
            said.bearing_degrees, said.level_db_spl, ears.left, ears.right
        );
        let side = said.bearing_degrees.to_radians().sin();
        if side.abs() > 0.5 {
            to_a_side += 1;
            right_side += usize::from(difference * side.signum() > 2.0);
        }
    }
    assert!(to_a_side >= 8, "{to_a_side} of {}", rows.len());
    assert_eq!(right_side, to_a_side, "every call from the side it is on");
    let easts = rows.iter().filter(|(said, _)| said.bearing_degrees < 180.0);
    assert!((1..rows.len()).contains(&easts.count()), "both sides");
}

/// Each voice alone, in the open, at three distances: what is played falls as is said, but for the engine's air:
/// its one shelf takes up to 0.04 dB a metre more at 4 to 6 kHz than ISO 9613-1 does; and those whose kind has no spread
/// between one and another are as loud, within what the ears add to 2 kHz from ahead.
#[test]
fn a_voice_is_played_at_the_level_that_is_said() {
    let cases = [
        (VoiceKind::Gull, "sa", "sa"),
        (VoiceKind::Blackbird, "sa", "wo"),
        (VoiceKind::Robin, "sa", "wo"),
        (VoiceKind::BlueTit, "sa", "wo"),
        // a tree beside a field, as a dunnock has it
        (VoiceKind::Dunnock, "pa", "wo"),
        (VoiceKind::Frog, "sa", "po"),
        (VoiceKind::Cricket, "sa", "he"),
    ];
    let measured = |(kind, ground, code): (VoiceKind, &str, &str)| {
        let map = field_with((25, 25), ground, code, |row, column| {
            (row, column) == (12, 12)
        });
        let home = Place::new(12, 12).centre();
        let (home, creatures) = if kind == VoiceKind::Gull {
            let gull = Creature {
                species: "herring-gull",
                name: 1,
                east: home.0,
                north: home.1,
                height: 25.0,
            };
            let creatures = Creatures {
                animals: vec![gull],
                ..Creatures::default()
            };
            (home, creatures)
        } else {
            let singer = singer_of(&map, kind);
            ((singer.east, singer.north), Creatures::default())
        };
        [10.0, 40.0, 120.0].map(|metres| {
            let hour = if kind == VoiceKind::Cricket {
                0.0
            } else {
                12.0
            };
            let sky = sky_of(1, 1, hour, "wind_speed=0,gustiness=1,rain=0");
            let at = (home.0, home.1 - metres);
            let around = Surroundings::new(Arc::clone(&map), 0, at, 0.0, &sky, &creatures);
            let mut around = Surroundings {
                wave_height: 0.0,
                ..around
            };
            around.air = Air::steady(0.0, 0.0);
            let mut host = Host::stepped(&assets(), Output::Headphones, RENDER_SEED).unwrap();
            host.play_only(Some(Kind::Voice(kind)));
            settle(&mut host, &around, Duration::ZERO);
            without_rests(&host);
            let said = host.voices().first().copied()?;
            host.engine().advance(1.0);
            let played = while_it_sounds(&host.engine().advance(20.0));
            Some((metres, said.level_db_spl, played))
        })
    };
    let all: Vec<_> = std::thread::scope(|scope| {
        let running: Vec<_> = cases
            .into_iter()
            .map(|case| scope.spawn(move || (case.0, measured(case))))
            .collect();
        running.into_iter().map(|one| one.join().unwrap()).collect()
    });
    for (kind, rows) in &all {
        let name = Kind::Voice(*kind).name();
        let rows: Vec<(f64, f64, f64)> = rows.iter().flatten().copied().collect();
        println!("{name}: {rows:.1?} (metres, said, played)");
        assert!(rows.len() >= 2, "{name}: {rows:?}");
        for pair in rows.windows(2) {
            let (said, played) = (pair[0].1 - pair[1].1, pair[0].2 - pair[1].2);
            let high = !matches!(
                kind,
                VoiceKind::Gull | VoiceKind::Blackbird | VoiceKind::Frog
            );
            let shelf = if high {
                0.04 * (pair[1].0 - pair[0].0)
            } else {
                0.0
            };
            let more = played - said;
            assert!((-2.5..2.5 + shelf).contains(&more), "{name}: {rows:?}");
        }
        if matches!(kind, VoiceKind::Gull | VoiceKind::Frog | VoiceKind::Cricket) {
            assert!((rows[0].1 - rows[0].2).abs() < 5.0, "{name}: {rows:?}");
        }
    }
}

/// A songbird sings as loud as its kind, over many of them: the presets draw how loud each one is, as birds differ. The
/// level said is that of the place without a listener; the ears add up to some 5 dB of their own to a call of 2 to
/// 4 kHz from ahead (on two speakers a robin and a blackbird are within 2 dB of the gull), so no closer than that.
#[test]
fn songbirds_are_as_loud_as_their_kind_on_the_mean() {
    let map = field_with((25, 25), "pa", "wo", |row, column| {
        (row, column) == (12, 12)
    });
    let sky = sky_of(1, 1, 12.0, "wind_speed=0,gustiness=1,rain=0");
    let kinds = [
        VoiceKind::Blackbird,
        VoiceKind::Robin,
        VoiceKind::BlueTit,
        VoiceKind::Dunnock,
    ];
    let over = |kind: VoiceKind, seed: u64| {
        let singer = singer_of(&map, kind);
        let at = (singer.east, singer.north - 10.0);
        let mut around =
            Surroundings::new(Arc::clone(&map), 0, at, 0.0, &sky, &Creatures::default());
        around.air = Air::steady(0.0, 0.0);
        let mut host = Host::stepped(&assets(), Output::Headphones, seed).unwrap();
        host.play_only(Some(Kind::Voice(kind)));
        settle(&mut host, &around, Duration::ZERO);
        without_rests(&host);
        let said = host.voices()[0].level_db_spl;
        host.engine().advance(1.0);
        while_it_sounds(&host.engine().advance(10.0)) - said
    };
    std::thread::scope(|scope| {
        for kind in kinds {
            let over = &over;
            scope.spawn(move || {
                let all: Vec<f64> = (0..12).map(|seed| over(kind, seed)).collect();
                let mean = all.iter().sum::<f64>() / all.len() as f64;
                let name = Kind::Voice(kind).name();
                println!("{name}: {mean:+.1} dB on the mean: {all:.1?}");
                assert!(mean.abs() < 6.0, "{name}: {mean:+.1} dB");
            });
        }
    });
}

/// What the wind's shadow takes is taken from the voice from its first call on: a frog the wind blows away from is as
/// much softer than one it blows from as is said.
#[test]
fn a_voice_against_the_wind_is_played_softer_from_the_start() {
    let map = field_with((25, 25), "sa", "po", |row, column| {
        (row, column) == (12, 12)
    });
    let frog = singer_of(&map, VoiceKind::Frog);
    let sky = sky_of(1, 1, 12.0, "wind_speed=0,gustiness=1,rain=0");
    let at = (frog.east, frog.north - 80.0);
    let of_wind_from = |degrees: f64| {
        let mut around =
            Surroundings::new(Arc::clone(&map), 0, at, 0.0, &sky, &Creatures::default());
        around.wave_height = 0.0;
        around.air = Air::steady(6.0, degrees);
        let mut host = Host::stepped(&assets(), Output::Headphones, RENDER_SEED).unwrap();
        host.play_only(Some(Kind::Voice(VoiceKind::Frog)));
        settle(&mut host, &around, Duration::ZERO);
        without_rests(&host);
        let said = host.voices().first().map(|voice| voice.level_db_spl);
        host.engine().advance(1.0);
        said.map(|said| (said, while_it_sounds(&host.engine().advance(10.0))))
    };
    let (from_it, to_it) = (of_wind_from(0.0).unwrap(), of_wind_from(180.0).unwrap());
    println!("with the wind {from_it:.1?}, against it {to_it:.1?} (said, played)");
    assert!(from_it.0 - to_it.0 > 3.0);
    assert!((from_it.0 - to_it.0 - (from_it.1 - to_it.1)).abs() < 0.5);
}

/// A gull is over a place for 20 to 45 s, so the shortest visit has to have a call in it, in every world.
#[test]
fn a_gull_that_stays_the_shortest_visit_is_heard_in_it() {
    let creatures = Creatures {
        animals: vec![Creature {
            species: "herring-gull",
            name: 1,
            east: middle().0,
            north: middle().1 + 20.0,
            height: 25.0,
        }],
        ..Creatures::default()
    };
    let map = plain("sa");
    let sky = sky_of(1, 1, 12.0, "wind_speed=0,gustiness=1,rain=0");
    let mut around = Surroundings::new(Arc::clone(&map), 0, middle(), 0.0, &sky, &creatures);
    around.wave_height = 0.0;
    around.air = Air::steady(0.0, 0.0);
    let calls = |seed: u64| {
        let mut host = Host::stepped(&assets(), Output::Headphones, seed).unwrap();
        host.tick(&around, 0.1);
        (0..20).position(|_| measured_of(&host.engine().advance(1.0)).level() > 25.0)
    };
    let first: Vec<Option<usize>> = std::thread::scope(|scope| {
        let running: Vec<_> = (0..12)
            .map(|seed| {
                scope.spawn({
                    let calls = &calls;
                    move || calls(seed)
                })
            })
            .collect();
        running.into_iter().map(|one| one.join().unwrap()).collect()
    });
    println!("the second of the first call, by world: {first:?}");
    assert!(first.iter().all(Option::is_some));
}
