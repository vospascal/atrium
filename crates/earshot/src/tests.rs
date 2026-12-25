//! What must hold over many maps. No device: `Earshot` is all there is.

use std::time::Instant;

use atrium_tiles::{Coast, Place, Start, TileKind, TileMap};

use crate::shore;
use crate::{Air, Bed, BedKind, Earshot, Listener, Sea};

const SIZES: [(usize, usize); 4] = [(20, 16), (30, 26), (44, 36), (100, 100)];
const SEEDS: u64 = 40;
/// The big maps are fewer: they are slow to make and hold the same coasts.
const BIG_SEEDS: u64 = 8;

pub(crate) const CALM: Air = Air {
    wind_speed: 0.0,
    wind_from_degrees: 0.0,
    wind_now: 0.0,
    rain: 0.0,
};
pub(crate) const METRE_SEA: Sea = Sea {
    significant_wave_height: 1.0,
};
const STORM_SEA: Sea = Sea {
    significant_wave_height: 3.0,
};

pub(crate) fn start_maps() -> impl Iterator<Item = (String, TileMap)> {
    Coast::ALL.into_iter().flat_map(|coast| {
        SIZES.into_iter().flat_map(move |(columns, rows)| {
            let seeds = if columns > 44 { BIG_SEEDS } else { SEEDS };
            (1..=seeds).map(move |seed| {
                let start = Start::new(columns, rows).unwrap().with_coast(coast);
                (
                    format!("{} {columns}x{rows} seed {seed}", coast.name()),
                    TileMap::started(&start, seed),
                )
            })
        })
    })
}

pub(crate) fn at(east: f64, north: f64) -> Listener {
    Listener {
        east,
        north,
        height: 1.7,
    }
}

pub(crate) fn bed(beds: &[Bed], kind: BedKind) -> Option<Bed> {
    beds.iter().copied().find(|bed| bed.kind == kind)
}

fn surf(earshot: &Earshot, listener: Listener, air: Air, sea: Sea) -> Option<Bed> {
    bed(&earshot.heard(listener, air, sea), BedKind::Surf)
}

pub(crate) fn wind(speed: f64, from: f64) -> Air {
    Air::steady(speed, from)
}

pub(crate) fn angle_between(first: f64, second: f64) -> f64 {
    ((first - second + 540.0).rem_euclid(360.0) - 180.0).abs()
}

/// A straight coast running north and south, the sea to the west: `sea` columns of sea and
/// `land` of `kind`, `rows` long.
fn straight_coast(sea: usize, land: usize, rows: usize) -> TileMap {
    let line: Vec<&str> = std::iter::repeat_n("se", sea)
        .chain(std::iter::repeat_n("pa", land))
        .collect();
    let line = line.join(" ");
    TileMap::parse(&vec![line; rows].join("\n")).unwrap()
}

fn plain(code: &str) -> TileMap {
    let line = [code; 12].join(" ");
    TileMap::parse(&vec![line; 12].join("\n")).unwrap()
}

/// A listener `metres` east of the waterline, half way down the coast of `straight_coast`.
fn inland_of(sea: usize, rows: usize, metres: f64) -> Listener {
    let (east, north) = Place::new(rows as i32 / 2, sea as i32).centre();
    at(east - 29.44 / 2.0 + metres, north)
}

/// A beach listener is the centre of a sand tile beside the shore that has the shore to one side:
/// on a spit or at a corner the sea is on two sides, and the surf rightly comes from between.
#[test]
fn a_listener_on_a_beach_hears_the_surf_from_the_side_of_the_nearest_shore() {
    let (mut beaches, mut off, mut worst) = (0, 0, 0.0f64);
    for (name, map) in start_maps() {
        let places: Vec<(Place, TileKind)> = map.places().collect();
        let shore = shore::find(&places);
        let earshot = Earshot::new(&map);
        for (place, _) in places.iter().filter(|(_, kind)| *kind == TileKind::Sand) {
            let (east, north) = place.centre();
            let nearest = shore
                .iter()
                .map(|segment| segment.distance(east, north))
                .fold(f64::INFINITY, f64::min);
            if nearest > 25.0 {
                continue;
            }
            // The directions to the shore about as near, one unit vector for each edge.
            let (mut sum_east, mut sum_north, mut edges) = (0.0, 0.0, 0.0);
            let (mut toward_east, mut toward_north) = (0.0, 0.0);
            for segment in &shore {
                let distance = segment.distance(east, north);
                let middle = segment.middle();
                let (away_east, away_north) = (middle.0 - east, middle.1 - north);
                let length = away_east.hypot(away_north);
                if distance <= 2.0 * nearest + 20.0 {
                    sum_east += away_east / length;
                    sum_north += away_north / length;
                    edges += 1.0;
                }
                if distance <= nearest + 15.0 {
                    toward_east += away_east / (length * length);
                    toward_north += away_north / (length * length);
                }
            }
            if f64::hypot(sum_east, sum_north) < 0.7 * edges {
                continue;
            }
            beaches += 1;
            let heard = surf(&earshot, at(east, north), CALM, METRE_SEA)
                .unwrap_or_else(|| panic!("{name}: no surf at {place:?}"));
            let toward = toward_east.atan2(toward_north).to_degrees();
            let apart = angle_between(heard.bearing_degrees, toward);
            worst = worst.max(apart);
            if apart > 30.0 {
                off += 1;
            }
        }
    }
    println!("{beaches} beach listeners, {off} more than 30 degrees off, worst {worst:.0}");
    assert!(beaches > 1000, "only {beaches} beach listeners");
    // A coast that turns close by gives the other stretch a say.
    assert!(off * 100 <= beaches, "{off} of {beaches}");
    assert!(worst <= 60.0, "{worst}");
}

#[test]
fn on_a_straight_coast_the_surf_comes_from_the_sea_and_is_half_round_at_the_water() {
    let earshot = Earshot::new(&straight_coast(3, 20, 60));
    for metres in [3.0, 30.0, 300.0] {
        let heard = surf(&earshot, inland_of(3, 60, metres), CALM, METRE_SEA).unwrap();
        assert!(
            angle_between(heard.bearing_degrees, 270.0) <= 10.0,
            "{heard:?}"
        );
    }
    // 20 m in, past the zigzag of the hex edges.
    let near = surf(&earshot, inland_of(3, 60, 20.0), CALM, METRE_SEA).unwrap();
    assert!((100.0..=200.0).contains(&near.width_degrees), "{near:?}");
}

#[test]
fn walking_inland_the_surf_falls_as_a_line_near_and_as_more_far_off_and_narrows() {
    let (sea, rows) = (3, 60);
    let earshot = Earshot::new(&straight_coast(sea, 200, rows));
    let heard =
        |metres: f64| surf(&earshot, inland_of(sea, rows, metres), CALM, STORM_SEA).expect("surf");
    let mut before = heard(20.0);
    for metres in [
        30.0, 40.0, 80.0, 160.0, 320.0, 640.0, 1280.0, 2560.0, 4000.0,
    ] {
        let now = heard(metres);
        assert!(
            now.level_db_spl <= before.level_db_spl,
            "rises at {metres} m: {} after {}",
            now.level_db_spl,
            before.level_db_spl
        );
        assert!(
            now.width_degrees <= before.width_degrees,
            "widens at {metres} m"
        );
        before = now;
    }
    let near = heard(30.0).level_db_spl - heard(60.0).level_db_spl;
    assert!((2.5..4.0).contains(&near), "near, {near} dB a doubling");
    let far = heard(2000.0).level_db_spl - heard(4000.0).level_db_spl;
    assert!(far > 6.0, "far, {far} dB a doubling");
}

#[test]
fn a_metre_sea_is_not_heard_five_kilometres_inland_and_a_storm_sea_reaches_further() {
    let (sea, rows) = (3, 60);
    let earshot = Earshot::new(&straight_coast(sea, 260, rows));
    let reach = |sea_state: Sea| {
        (1..=150)
            .map(|step| step as f64 * 50.0)
            .take_while(|metres| {
                surf(&earshot, inland_of(sea, rows, *metres), CALM, sea_state).is_some()
            })
            .last()
            .unwrap_or(0.0)
    };
    let (metre, storm) = (reach(METRE_SEA), reach(STORM_SEA));
    println!(
        "surf reaches {metre} m for 1 m waves and {storm} m for 3 m, no wind, 1.5 km of coast"
    );
    assert!(metre > 1000.0 && metre < 5000.0, "{metre}");
    assert!(storm > metre, "{storm} {metre}");
}

#[test]
fn inner_waters_and_a_calm_sea_give_no_surf() {
    for code in ["la", "di", "st", "cn", "po"] {
        let line = format!("{code} {code} {code} sa sa pa");
        let map = TileMap::parse(&vec![line; 8].join("\n")).unwrap();
        let (east, north) = Place::new(3, 3).centre();
        assert_eq!(
            surf(&Earshot::new(&map), at(east, north), CALM, STORM_SEA),
            None,
            "{code}"
        );
    }
    let earshot = Earshot::new(&straight_coast(3, 3, 8));
    let calm = Sea {
        significant_wave_height: 0.0,
    };
    assert_eq!(surf(&earshot, inland_of(3, 8, 10.0), CALM, calm), None);
}

#[test]
fn a_sea_enclosed_by_land_gives_no_surf() {
    let map = TileMap::parse("pa pa pa pa\n pa se se pa\npa pa pa pa\n").unwrap();
    let earshot = Earshot::new(&map);
    assert_eq!(surf(&earshot, at(0.0, 0.0), CALM, STORM_SEA), None);
}

#[test]
fn downwind_of_the_shore_is_louder_than_upwind() {
    let (sea, rows) = (3, 60);
    let earshot = Earshot::new(&straight_coast(sea, 60, rows));
    let listener = inland_of(sea, rows, 1000.0);
    // Wind from the west blows the surf towards the listener.
    let downwind = surf(&earshot, listener, wind(8.0, 270.0), METRE_SEA).unwrap();
    let upwind = surf(&earshot, listener, wind(8.0, 90.0), METRE_SEA).unwrap();
    assert!(downwind.level_db_spl > upwind.level_db_spl + 5.0);
}

#[test]
fn the_wind_in_the_grass_rises_with_its_speed_and_is_silent_on_sand_and_in_a_calm() {
    let listener = |map: &TileMap| {
        let (east, north) = Place::new(6, 6).centre();
        bed(
            &Earshot::new(map).heard(at(east, north), wind(6.0, 225.0), METRE_SEA),
            BedKind::Wind,
        )
    };
    let pasture = listener(&plain("pa")).unwrap();
    assert_eq!(listener(&plain("sa")), None);
    // the wood's own bed has it
    assert_eq!(listener(&plain("wo")), None);
    assert_eq!(
        (pasture.width_degrees, pasture.bearing_degrees),
        (360.0, 225.0)
    );

    let earshot = Earshot::new(&plain("pa"));
    let (east, north) = Place::new(6, 6).centre();
    let level = |speed: f64| {
        bed(
            &earshot.heard(at(east, north), wind(speed, 0.0), METRE_SEA),
            BedKind::Wind,
        )
        .map(|bed| bed.level_db_spl)
    };
    assert_eq!(level(0.0), None);
    assert_eq!(level(0.5), None);
    assert!(level(2.0) < level(6.0));
    assert!(level(6.0) < level(12.0));
}

#[test]
fn the_wind_of_the_moment_moves_the_level_and_a_lull_does_not_end_it() {
    let earshot = Earshot::new(&plain("pa"));
    let (east, north) = Place::new(6, 6).centre();
    let level = |wind_now: f64| {
        let air = Air {
            wind_now,
            ..wind(6.0, 225.0)
        };
        bed(
            &earshot.heard(at(east, north), air, METRE_SEA),
            BedKind::Wind,
        )
        .expect("the wind is heard")
        .level_db_spl
    };
    let steady = bed(
        &earshot.heard(at(east, north), wind(6.0, 225.0), METRE_SEA),
        BedKind::Wind,
    );
    assert_eq!(steady.unwrap().level_db_spl, level(6.0));
    assert!(level(0.7) < level(3.0) && level(3.0) < level(6.0) && level(6.0) < level(9.0));
}

/// The measured lines (`rain.rs`): what a tenfold of the rate adds, and trees over open ground.
#[test]
fn the_rain_rises_with_its_rate_by_the_law_and_is_louder_among_trees() {
    let (east, north) = Place::new(6, 6).centre();
    let level = |code: &str, rain: f64| {
        let air = Air { rain, ..CALM };
        bed(
            &Earshot::new(&plain(code)).heard(at(east, north), air, METRE_SEA),
            BedKind::Rain,
        )
        .map(|bed| {
            assert_eq!((bed.width_degrees, bed.distance_metres), (360.0, 0.0));
            bed.level_db_spl
        })
    };
    for code in ["pa", "wo", "sa", "la"] {
        assert_eq!(level(code, 0.0), None, "{code}: a dry sky");
        let mut before = 0.0;
        for step in 0..=60 {
            let now = level(code, 0.2 * 1.1f64.powi(step)).expect("rain is heard");
            assert!(now > before && (before == 0.0 || now - before < 0.6));
            before = now;
        }
    }
    let near = |found: Option<f64>, wanted: f64| {
        let found = found.expect("rain is heard");
        assert!((found - wanted).abs() < 0.05, "{found}, not {wanted}");
    };
    near(level("pa", 1.0), 32.6);
    near(level("pa", 10.0), 45.4);
    near(level("wo", 1.0), 45.4);
    near(level("wo", 10.0), 53.77);
    // a rate that is no number is no rain
    assert_eq!(level("pa", f64::NAN), None);
}

#[test]
fn every_bed_on_every_start_map_is_in_range_loudest_first() {
    for (name, map) in start_maps() {
        let earshot = Earshot::new(&map);
        let places: Vec<Place> = map.places().map(|(place, _)| place).collect();
        for place in places.iter().step_by(1 + places.len() / 40) {
            let (east, north) = place.centre();
            let air = Air {
                rain: 40.0,
                ..wind(14.0, 250.0)
            };
            let beds = earshot.heard(at(east, north), air, STORM_SEA);
            assert!(
                beds.windows(2)
                    .all(|pair| pair[0].level_db_spl >= pair[1].level_db_spl),
                "{name}"
            );
            for bed in beds {
                let what = format!("{name} {place:?}: {bed:?}");
                assert!((17.0..=95.0).contains(&bed.level_db_spl), "{what}");
                if bed.kind == BedKind::Surf && bed.distance_metres >= 30.0 {
                    assert!(bed.level_db_spl <= 85.0, "{what}");
                }
                assert!((0.0..360.0).contains(&bed.bearing_degrees), "{what}");
                assert!((10.0..=360.0).contains(&bed.width_degrees), "{what}");
                assert!(bed.distance_metres >= 0.0, "{what}");
            }
        }
    }
}

#[test]
fn hearing_a_big_map_takes_under_two_milliseconds() {
    for coast in Coast::ALL {
        let start = Start::new(100, 100).unwrap().with_coast(coast);
        let map = TileMap::started(&start, 1);
        let reading = Instant::now();
        let earshot = Earshot::new(&map);
        let reading = reading.elapsed();
        let (east, north) = Place::new(50, 40).centre();
        // the quickest of many: what else the machine does is not the call's
        let each = (0..20)
            .map(|_| {
                let began = Instant::now();
                earshot.heard(at(east, north), wind(8.0, 250.0), METRE_SEA);
                began.elapsed()
            })
            .min()
            .unwrap();
        println!(
            "{}: {reading:?} to read the map, {each:?} a call",
            coast.name()
        );
        assert!(each.as_micros() < 2000, "{each:?}");
    }
}
