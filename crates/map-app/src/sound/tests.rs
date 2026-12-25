//! The proofs without ears: the host stepped, a few seconds each, no device; what it plays is
//! measured by the analysis crate.

use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, Instant};

use atrium::config::SceneConfig;
use atrium_analysis::{analyse, Settings, Signal};
use atrium_session::{Document, SceneKind};
use atrium_tiles::{Coast, Start, TileMap};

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
    let map = dutch();
    let spot = inland_of_the_beach(&map);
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
        let bed = heard(&around)[0];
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
    let mut around = Surroundings::new(Arc::clone(map), 0, middle(), 0.0, sky);
    around.wave_height = 0.0;
    (around.air, heard(&around))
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
    };
    let sky = sky_of(1, 1, 8.0, "wind_speed=2,gustiness=1.2,rain=6,showery=0");
    let answer = render(&plain("pa"), sky, &request);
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
/// one step, two sounds are all there ever are, and a tick costs well under a frame.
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
        assert!(host.engine().scene().sources.len() <= 2);
    }
    eprintln!(
        "a tick: {:.3} ms (mean after the beds came: {:.3} ms)",
        spent.as_secs_f64(),
        after_the_first_seconds.as_secs_f64() * 1000.0 / 970.0
    );
    assert_eq!(host.engine().history(Document::Scene).undoable.len(), 1);
}

/// Measures the tables of `host.rs`: what has to be added to a bed's dB(A) at each condition. To make them again
/// after a preset changed: the tables are set to 0, and this prints what they should hold.
#[test]
#[ignore = "prints the tables of host.rs; run by hand when a preset changed"]
fn measure_the_offsets() {
    // in a wood, where the lightest rain is heard
    let map = plain("wo");
    let spot = middle();
    // either side of 3 and 7 mm an hour too, where the rain's generator goes over to other drops
    let rates = [
        0.02, 0.05, 0.1, 0.2, 0.3, 0.5, 0.7, 1.0, 1.5, 2.0, 2.5, 2.95, 3.05, 4.0, 5.0, 6.0, 6.95,
        7.05, 8.0, 9.0, 10.0, 20.0,
    ];
    let speeds = [1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0, 8.0, 10.0, 12.0, 15.0];
    let mut cases: Vec<(BedKind, Air)> = Vec::new();
    cases.extend(speeds.map(|speed| (BedKind::Wind, Air::steady(speed, 225.0))));
    cases.extend(rates.map(|rain| {
        let air = Air {
            rain,
            ..Air::steady(0.0, 225.0)
        };
        (BedKind::Rain, air)
    }));
    let measured = |(kind, air): (BedKind, Air)| {
        let mut around = around(&map, spot, 0.0);
        around.air = air;
        around.wave_height = 0.0;
        let of = format!("{kind:?} wind {} rain {}", air.wind_speed, air.rain);
        let Some(bed) = heard(&around).into_iter().find(|bed| bed.kind == kind) else {
            return format!("{of}: not heard");
        };
        let (mut host, first) = played(&around);
        let levels = [
            first.level(),
            measure(&mut host).level(),
            measure(&mut host).level(),
        ];
        let power: f64 = levels.map(|level| 10.0_f64.powf(level / 10.0)).iter().sum();
        let (said, played) = (
            bed.level_db_spl,
            10.0 * (power / levels.len() as f64).log10(),
        );
        format!(
            "{of}: said {said:.1}, played {played:.1}: {:+.1}",
            said - played
        )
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
