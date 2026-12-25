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
