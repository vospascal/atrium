//! What must hold of the wood, the reeds and the water near the listener. No device.

use std::collections::HashMap;

use atrium_tiles::{Coast, Place, Start, TileKind, TileMap};

use crate::tests::{angle_between, at, bed, start_maps, wind, CALM, METRE_SEA};
use crate::wood::trees;
use crate::{Air, Bed, BedKind, Earshot, Held, Listener, Sea};

const NO_SEA: Sea = Sea {
    significant_wave_height: 0.0,
};
const BREEZE: f64 = 5.0;

/// `size` by `size` tiles of `ground` with `code` where `holds` says so, by row and column from the middle.
fn field_with(size: i32, ground: &str, code: &str, holds: impl Fn(i32, i32) -> bool) -> TileMap {
    let rows: Vec<String> = (0..size)
        .map(|row| {
            (0..size)
                .map(|column| {
                    if holds(row - size / 2, column - size / 2) {
                        code
                    } else {
                        ground
                    }
                })
                .collect::<Vec<_>>()
                .join(" ")
        })
        .collect();
    TileMap::parse(&rows.join("\n")).unwrap()
}

/// One stand of 5 by 5 tiles in the middle of a field of sand, which is silent, and its middle: every other row
/// lies half a tile to the east, so it is not that of the middle tile.
fn one(code: &str) -> (Earshot, (f64, f64)) {
    let map = field_with(61, "sa", code, |row, column| {
        row.abs() <= 2 && column.abs() <= 2
    });
    let (east, north) = Place::new(30, 30).centre();
    (Earshot::new(&map), (east + 29.44 / 2.0 * 2.0 / 5.0, north))
}

fn from_side(middle: (f64, f64), bearing: f64, metres: f64) -> Listener {
    let (east, north) = bearing.to_radians().sin_cos();
    at(middle.0 + east * metres, middle.1 + north * metres)
}

#[test]
fn a_stand_is_heard_from_where_it_is_from_every_side() {
    for (code, kind) in [("wo", BedKind::Wood), ("ma", BedKind::Reeds)] {
        let (earshot, middle) = one(code);
        for side in (0..360).step_by(15) {
            let side = f64::from(side);
            for metres in [160.0, 220.0] {
                let beds = earshot.heard(from_side(middle, side, metres), wind(8.0, 90.0), NO_SEA);
                let heard = bed(&beds, kind).unwrap_or_else(|| panic!("{code} {side} {metres}"));
                let toward = (side + 180.0) % 360.0;
                assert!(
                    angle_between(heard.bearing_degrees, toward) < 10.0,
                    "{code} from {side} at {metres}: {heard:?}"
                );
                // 147 m by 128 m seen from there, by its nearest and its farthest side
                let seen = |half: f64, away: f64| 2.0 * (half / away).atan().to_degrees();
                assert!(
                    heard.width_degrees > 0.7 * seen(64.0, metres)
                        && heard.width_degrees < 1.2 * seen(98.0, metres - 64.0),
                    "{code} from {side} at {metres}: {heard:?}"
                );
            }
        }
    }
}

#[test]
fn inside_a_wood_it_is_all_round_and_the_level_is_the_measured_one_at_the_edge() {
    let wood = Earshot::new(&field_with(41, "wo", "wo", |_, _| true));
    let (east, north) = Place::new(20, 20).centre();
    let inside = bed(
        &wood.heard(at(east, north), wind(5.1, 0.0), NO_SEA),
        BedKind::Wood,
    )
    .unwrap();
    assert_eq!((inside.width_degrees, inside.distance_metres), (360.0, 0.0));

    // Bolin's sites 1 and 3: a wood 155 m wide and hundreds deep, and one 120 m wide and 30 deep.
    let rows = |deep: i32, half: i32| {
        Earshot::new(&field_with(41, "sa", "wo", move |row, column| {
            (0..deep).contains(&row) && column.abs() <= half
        }))
    };
    let (east, north) = Place::new(20, 20).centre();
    let edge = north + 17.0;
    for (site, wood, metres, measured) in [
        ("3, microphone 1", rows(12, 2), 10.0, 56.8 - 0.5),
        ("3, microphone 2", rows(12, 2), 0.0, 59.5 - 0.5),
        ("1", rows(1, 2), 29.0, 55.2 - 0.3),
    ] {
        let beds = wood.heard(at(east, edge + metres), wind(5.0, 180.0), NO_SEA);
        let level = bed(&beds, BedKind::Wood).unwrap().level_db_spl;
        println!("site {site}: {level:.1} dB(A) said, {measured:.1} measured (brought to 5 m/s)");
        assert!((level - measured).abs() < 3.5, "{site}: {level} {measured}");
    }
    assert!(
        inside.level_db_spl > 59.0 && inside.level_db_spl < 65.0,
        "{inside:?}"
    );
}

#[test]
fn the_level_falls_with_the_distance_and_rises_with_the_wind() {
    for (code, kind) in [("wo", BedKind::Wood), ("ma", BedKind::Reeds)] {
        let (earshot, middle) = one(code);
        // downwind, so no shadow is in it
        let level = |metres: f64, speed: f64| {
            bed(
                &earshot.heard(from_side(middle, 270.0, metres), wind(speed, 90.0), NO_SEA),
                kind,
            )
            .map(|bed| bed.level_db_spl)
        };
        let mut before = level(75.0, 8.0).unwrap();
        for metres in [90.0, 120.0, 160.0, 200.0, 260.0] {
            let now = level(metres, 8.0).unwrap();
            assert!(now < before, "{code}: {now} at {metres} m after {before}");
            before = now;
        }
        // far enough to be a point: 6 dB a doubling, and the air's and the ground's part on top
        let doubling = level(150.0, 16.0).unwrap() - level(300.0, 16.0).unwrap();
        assert!((6.0..12.0).contains(&doubling), "{code}: {doubling}");
        assert_eq!(level(100.0, 0.5), None);
        assert!(level(100.0, 3.0) < level(100.0, 6.0) && level(100.0, 6.0) < level(100.0, 12.0));
    }
}

/// The distance to the nearest tile of a kind that `wanted` accepts.
fn to_nearest(
    tiles: &HashMap<Place, TileKind>,
    listener: Listener,
    wanted: impl Fn(TileKind) -> bool,
) -> f64 {
    tiles
        .iter()
        .filter(|(_, kind)| wanted(**kind))
        .map(|(place, _)| {
            let (east, north) = place.centre();
            (east - listener.east).hypot(north - listener.north)
        })
        .fold(f64::INFINITY, f64::min)
}

/// Over the start maps of every coast, in winds from still to a gale: a bed comes from something there, no wood is
/// heard from a kilometre off, one wood or reed bed and one water at a time.
#[test]
fn on_every_start_map_what_is_heard_is_there_and_near() {
    let mut farthest: HashMap<BedKind, f64> = HashMap::new();
    let mut heard: HashMap<BedKind, usize> = HashMap::new();
    for (name, map) in start_maps() {
        let earshot = Earshot::new(&map);
        let tiles: HashMap<Place, TileKind> = map.places().collect();
        let places: Vec<Place> = map.places().map(|(place, _)| place).collect();
        for (index, place) in places.iter().step_by(1 + places.len() / 25).enumerate() {
            let (east, north) = place.centre();
            let listener = at(east + 5.0, north - 4.0);
            let air = Air {
                rain: [0.0, 2.0, 12.0][index % 3],
                ..wind([0.0, 3.0, 8.0, 16.0][index % 4], 225.0)
            };
            let beds = earshot.heard(listener, air, METRE_SEA);
            let near: Vec<&Bed> = beds
                .iter()
                .filter(|bed| !matches!(bed.kind, BedKind::Surf | BedKind::Wind | BedKind::Rain))
                .collect();
            assert!(beds.len() <= 6 && near.len() <= 2, "{name}: {beds:?}");
            for bed in near {
                let to = match bed.kind {
                    BedKind::Wood => to_nearest(&tiles, listener, |kind| trees(kind).is_some()),
                    BedKind::Reeds => to_nearest(&tiles, listener, |kind| kind == TileKind::Marsh),
                    _ => to_nearest(&tiles, listener, |kind| kind == TileKind::Stream),
                };
                assert!(bed.distance_metres + 16.0 >= to, "{name}: {bed:?}, {to}");
                *heard.entry(bed.kind).or_default() += 1;
                let far = farthest.entry(bed.kind).or_default();
                *far = far.max(bed.distance_metres);
            }
        }
    }
    println!("heard {heard:?}, farthest {farthest:?}");
    assert!(farthest.values().all(|metres| *metres < 1000.0));
    for kind in [BedKind::Wood, BedKind::Stream] {
        assert!(
            heard.get(&kind).is_some_and(|count| *count > 20),
            "{heard:?}"
        );
    }
}

/// The sea's shore, grass, a wood, reeds and a stream round the listener, in the rain: all six there can be at once.
#[test]
fn with_all_there_can_be_the_beds_are_one_of_each_and_at_most_six() {
    // from the west: the sea and its beach, grass with a stream through it, reeds to the north and a wood to the south
    let text = |row: i32, column: i32| match (row, column) {
        (_, ..=-5) => "se",
        (_, -4) => "sa",
        (2, _) => "st",
        (..=-3, 4..) => "ma",
        (6.., _) => "wo",
        _ => "pa",
    };
    let rows: Vec<String> = (-20..=20)
        .map(|row| {
            (-20..=20)
                .map(|column| text(row, column))
                .collect::<Vec<_>>()
                .join(" ")
        })
        .collect();
    let earshot = Earshot::new(&TileMap::parse(&rows.join("\n")).unwrap());
    // ten metres north of the stream
    let (east, north) = Place::new(22, 20).centre();
    let north = north + 10.0;
    let kinds = |rain: f64, waves: f64, wind_speed: f64| {
        let air = Air {
            rain,
            ..wind(wind_speed, 225.0)
        };
        let sea = Sea {
            significant_wave_height: waves,
        };
        let beds = earshot.heard(at(east, north), air, sea);
        println!("rain {rain}, waves {waves}, wind {wind_speed}: {beds:.0?}");
        beds.iter().map(|bed| bed.kind).collect::<Vec<_>>()
    };
    let all = kinds(1.0, 0.3, 2.5);
    for kind in [
        BedKind::Surf,
        BedKind::Wind,
        BedKind::Rain,
        BedKind::Wood,
        BedKind::Stream,
    ] {
        assert!(all.contains(&kind), "{kind:?} of {all:?}");
    }
    assert_eq!(all.len(), 5, "one of the wood and the reeds: {all:?}");
    // a cloudburst covers the stream, and a dry sky gives it back
    assert!(!kinds(40.0, 0.3, 2.5).contains(&BedKind::Stream));
    assert!(kinds(0.0, 0.3, 2.5).contains(&BedKind::Stream));
}

/// A gust is heard in the wood and in the reeds as in the open, by each one's own law, and takes nothing away and
/// brings nothing: what is heard is chosen in the mean wind.
#[test]
fn a_gust_moves_the_plants_and_never_what_is_heard() {
    for (code, kind, per_decade) in [
        ("wo", BedKind::Wood, 30.0),
        ("ma", BedKind::Reeds, 22.6),
        ("pa", BedKind::Wind, 22.6),
    ] {
        let earshot = Earshot::new(&field_with(41, code, code, |_, _| true));
        let (east, north) = Place::new(20, 20).centre();
        let level = |wind_now: f64| {
            let air = Air {
                wind_now,
                ..wind(6.0, 225.0)
            };
            bed(&earshot.heard(at(east, north), air, NO_SEA), kind)
                .expect("it is heard")
                .level_db_spl
        };
        let gust = level(9.0) - level(6.0);
        let lull = level(6.0) - level(3.0);
        assert!((gust - per_decade * 1.5f64.log10()).abs() < 1e-9, "{code}");
        assert!((lull - per_decade * 2.0f64.log10()).abs() < 1e-9, "{code}");
    }
    // a stream that the wind in the grass nearly covers
    let (earshot, middle) = stream_in("pa", "st");
    let mut held = Held::default();
    let mut heard = Vec::new();
    for tick in 0..600 {
        let air = Air {
            wind_now: 5.0 * (1.0 + 0.6 * (f64::from(tick) / 12.0).sin()),
            ..wind(5.0, 90.0)
        };
        let beds = earshot.follow(at(middle.0, middle.1 + 30.0), air, NO_SEA, &mut held);
        heard.push(bed(&beds, BedKind::Stream).is_some());
    }
    assert!(heard.windows(2).all(|pair| pair[0] == pair[1]));
}

/// The start maps have few reed marshes, at the heads of the Cornish creeks; the Dutch and the chalk marshes are
/// salt. In each the reeds are heard, or a wood beside them that is louder.
#[test]
fn in_the_reed_marshes_of_the_start_maps_reeds_or_a_louder_wood_are_heard() {
    let (mut reeds, mut woods) = (0, 0);
    for (name, map) in start_maps() {
        let earshot = Earshot::new(&map);
        for (place, _) in map.places().filter(|(_, kind)| *kind == TileKind::Marsh) {
            let (east, north) = place.centre();
            let in_reeds = earshot
                .nearest(east, north)
                .iter()
                .any(|near| near.kind == BedKind::Reeds && near.distance_metres == 0.0);
            if !in_reeds {
                continue;
            }
            assert!(name.starts_with("cornish"), "{name}");
            let beds = earshot.heard(at(east, north), wind(BREEZE, 225.0), NO_SEA);
            match (bed(&beds, BedKind::Reeds), bed(&beds, BedKind::Wood)) {
                (Some(_), None) => reeds += 1,
                (None, Some(_)) => woods += 1,
                other => panic!("{name} {place:?}: {other:?}"),
            }
        }
    }
    println!("in a reed marsh: reeds heard on {reeds} tiles, a louder wood on {woods}");
    assert!(reeds + woods > 20);
}

/// Ten ticks a second at a walker's 1.4 m/s.
fn walk(
    earshot: &Earshot,
    from: (f64, f64),
    to: (f64, f64),
    kinds: &[BedKind],
    speed: f64,
) -> Vec<Option<Bed>> {
    let length = (to.0 - from.0).hypot(to.1 - from.1);
    let ticks = (length / 0.14) as usize;
    let mut held = Held::default();
    (0..=ticks)
        .map(|tick| {
            let share = tick as f64 / ticks as f64;
            let listener = at(
                from.0 + (to.0 - from.0) * share,
                from.1 + (to.1 - from.1) * share,
            );
            earshot
                .follow(listener, wind(speed, 225.0), NO_SEA, &mut held)
                .into_iter()
                .find(|bed| kinds.contains(&bed.kind))
        })
        .collect()
}

/// How often a walk's bed comes, goes or changes for another, and the most its level and bearing change in a tick
/// while it stays.
fn changes(walked: &[Option<Bed>]) -> (usize, f64, f64) {
    let (mut turns, mut level, mut bearing) = (0, 0.0f64, 0.0f64);
    for pair in walked.windows(2) {
        match (pair[0], pair[1]) {
            (Some(before), Some(now)) if before.kind == now.kind => {
                level = level.max((now.level_db_spl - before.level_db_spl).abs());
                if now.width_degrees < 300.0 && before.width_degrees < 300.0 {
                    bearing =
                        bearing.max(angle_between(now.bearing_degrees, before.bearing_degrees));
                }
            }
            (None, None) => {}
            _ => turns += 1,
        }
    }
    (turns, level, bearing)
}

#[test]
fn a_walk_past_a_woods_corner_flickers_nowhere() {
    let map = field_with(61, "pa", "wo", |row, column| {
        row.abs() <= 2 && column.abs() <= 2
    });
    let earshot = Earshot::new(&map);
    let middle = Place::new(30, 30).centre();
    // past the south-east corner, 15 m from it, from far off to far off
    let corner = (middle.0 + 90.0, middle.1 - 80.0);
    let walked = walk(
        &earshot,
        (corner.0 - 500.0, corner.1),
        (corner.0, corner.1 + 500.0),
        &[BedKind::Wood],
        BREEZE,
    );
    let (turns, level, bearing) = changes(&walked);
    println!(
        "past a corner: comes and goes {turns} times, a tick {level:.2} dB, {bearing:.1} degrees"
    );
    assert!(turns <= 2 && walked.iter().any(Option::is_some));
    assert!(level < 1.0 && bearing < 3.0, "{level} {bearing}");
}

#[test]
fn between_two_woods_the_walker_hears_one_and_then_the_other() {
    let map = field_with(61, "pa", "wo", |row, column| {
        row.abs() <= 1 && (column + 6).abs() <= 1 || row.abs() <= 1 && (column - 6).abs() <= 1
    });
    let earshot = Earshot::new(&map);
    let middle = Place::new(30, 30).centre();
    let mut held = Held::default();
    let (mut switches, mut before) = (0, None);
    // to and fro over the middle, ten times
    for tick in 0..2000 {
        let east = middle.0 + 12.0 * (f64::from(tick) / 30.0).sin();
        let beds = earshot.follow(at(east, middle.1), wind(BREEZE, 0.0), NO_SEA, &mut held);
        let west = bed(&beds, BedKind::Wood).map(|bed| bed.bearing_degrees > 180.0);
        if before.is_some() && west != before {
            switches += 1;
        }
        before = west;
    }
    assert_eq!(switches, 0, "the one that was heard is held");
    // and a walk from one to the other changes once
    let from = (middle.0 - 120.0, middle.1);
    let walked = walk(
        &earshot,
        from,
        (middle.0 + 120.0, middle.1),
        &[BedKind::Wood],
        BREEZE,
    );
    let sides: Vec<bool> = walked
        .iter()
        .flatten()
        .map(|bed| bed.bearing_degrees > 180.0)
        .collect();
    assert_eq!(
        sides.windows(2).filter(|pair| pair[0] != pair[1]).count(),
        1
    );
}

/// A stream from the west rim to the east rim along the middle row of a field, which is straight.
fn stream_in(ground: &str, code: &str) -> (Earshot, (f64, f64)) {
    let map = field_with(41, ground, code, |row, _| row == 0);
    (Earshot::new(&map), Place::new(20, 20).centre())
}

#[test]
fn a_stream_is_a_line_with_the_measured_level_and_still_water_is_silent() {
    let (earshot, middle) = stream_in("pa", "st");
    let level = |metres: f64| {
        let beds = earshot.heard(at(middle.0, middle.1 + metres), CALM, NO_SEA);
        bed(&beds, BedKind::Stream).unwrap()
    };
    let near = level(20.0);
    assert!((near.level_db_spl - 36.0).abs() < 1.5, "{near:?}");
    assert!(angle_between(near.bearing_degrees, 180.0) < 3.0, "{near:?}");
    assert!((90.0..180.0).contains(&near.width_degrees), "{near:?}");
    let doubling = level(40.0).level_db_spl - level(80.0).level_db_spl;
    assert!((2.5..4.5).contains(&doubling), "{doubling}");
    // a breeze in the grass covers it a little way off
    let in_the_wind = |metres: f64| {
        let beds = earshot.heard(at(middle.0, middle.1 + metres), wind(BREEZE, 90.0), NO_SEA);
        bed(&beds, BedKind::Stream)
    };
    assert!(in_the_wind(10.0).is_some() && in_the_wind(150.0).is_none());
    for still in ["di", "cn", "la", "po"] {
        let (earshot, middle) = stream_in("pa", still);
        assert!(
            earshot
                .heard(at(middle.0, middle.1 + 5.0), CALM, NO_SEA)
                .is_empty(),
            "{still}"
        );
    }
}

#[test]
fn one_tile_of_stream_beside_a_pond_is_a_decoys_pipe_and_silent() {
    let map = TileMap::parse("pa pa pa pa pa\npa st po st pa\npa pa pa pa pa\n").unwrap();
    let (east, north) = Place::new(1, 1).centre();
    assert!(Earshot::new(&map)
        .heard(at(east, north), CALM, NO_SEA)
        .is_empty());
}

#[test]
fn a_marsh_by_the_sea_has_no_reeds_and_is_heard_as_grass() {
    let map = TileMap::parse(&["se se ma ma ma pa pa"; 9].join("\n")).unwrap();
    let (east, north) = Place::new(4, 3).centre();
    let beds = Earshot::new(&map).heard(at(east, north), wind(BREEZE, 0.0), NO_SEA);
    assert_eq!(
        beds.iter().map(|bed| bed.kind).collect::<Vec<_>>(),
        [BedKind::Wind]
    );
}

#[test]
fn the_nearest_of_each_is_said_whether_it_is_heard_or_not() {
    let (earshot, middle) = one("wo");
    let nearest = earshot.nearest(middle.0 + 300.0, middle.1);
    assert_eq!(nearest.len(), 1);
    assert_eq!(nearest[0].kind, BedKind::Wood);
    assert!(
        angle_between(nearest[0].bearing_degrees, 270.0) < 10.0,
        "{nearest:?}"
    );
    assert!(
        (205.0..245.0).contains(&nearest[0].distance_metres),
        "{nearest:?}"
    );
    let inside = earshot.nearest(middle.0, middle.1)[0];
    assert_eq!(inside.distance_metres, 0.0);
}
/// A walk across three start maps of each coast: what is heard near stays for half a second at least once it has
/// come, and stays away for as long once it has gone.
#[test]
fn no_wood_reed_bed_or_stream_flickers_on_a_walk_over_a_start_map() {
    const TICKS: usize = 2000;
    let cross = |coast: Coast| {
        let (mut runs, mut shortest) = (0, usize::MAX);
        for seed in 1..=3 {
            let start = Start::new(30, 26).unwrap().with_coast(coast);
            let earshot = Earshot::new(&TileMap::started(&start, seed));
            let from = Place::new(20, 2).centre();
            let to = Place::new(5, 27).centre();
            let mut held = Held::default();
            let mut heard = [Vec::new(), Vec::new()];
            for tick in 0..TICKS {
                let share = tick as f64 / TICKS as f64;
                let listener = at(
                    from.0 + (to.0 - from.0) * share,
                    from.1 + (to.1 - from.1) * share,
                );
                earshot.follow(listener, wind(BREEZE, 225.0), METRE_SEA, &mut held);
                heard[0].push(held.plants);
                heard[1].push(held.water);
            }
            for line in heard {
                // the stays with another before and after them
                let stays: Vec<usize> = line.chunk_by(|a, b| a == b).map(<[_]>::len).collect();
                for stay in stays.iter().skip(1).rev().skip(1) {
                    runs += 1;
                    shortest = shortest.min(*stay);
                }
            }
        }
        (runs, shortest)
    };
    std::thread::scope(|scope| {
        let walks: Vec<_> = Coast::ALL
            .into_iter()
            .map(|coast| (coast, scope.spawn(move || cross(coast))))
            .collect();
        for (coast, walk) in walks {
            let (runs, shortest) = walk.join().unwrap();
            println!(
                "{}: {runs} stays, the shortest {shortest} ticks",
                coast.name()
            );
            assert!(runs > 0 && shortest >= 5, "{}: {shortest}", coast.name());
        }
    });
}
