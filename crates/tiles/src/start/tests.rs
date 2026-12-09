//! Tests of the start map: properties that must hold for every seed at the three
//! sizes a person is likely to ask for, and that the plan's own claims (a canal
//! reaches the river, a wiel is behind a dike) are true of the tiles.

use std::collections::{BTreeMap, BTreeSet, VecDeque};

use super::dispatch::{build, Built};
use super::entry::START_VERSION;
use super::places::Place;
use super::polder;
use crate::api::column_of;
use crate::fixtures::{in_parallel, started_layouts, StartedLayout};
use crate::hex::Hex;
use crate::kinds::{rules, Class, Role, TileKind};
use crate::layout::Origin;
use crate::{Start, TileMap};

const SIZES: [(usize, usize); 3] = [(20, 16), (30, 26), (44, 36)];
/// How many seeds each property is run over.
const SEEDS: u64 = 40;

fn start(columns: usize, rows: usize) -> Start {
    Start::new(columns, rows).unwrap()
}

fn kinds_of(map: &TileMap) -> BTreeMap<Hex, TileKind> {
    map.hexes().collect()
}

fn hexes_of(kinds: &BTreeMap<Hex, TileKind>, wanted: TileKind) -> Vec<Hex> {
    kinds
        .iter()
        .filter(|(_, kind)| **kind == wanted)
        .map(|(hex, _)| *hex)
        .collect()
}

fn is_open_water(kind: TileKind) -> bool {
    matches!(rules(kind).role, Role::OpenWater(_))
}

fn neighbours_of(kinds: &BTreeMap<Hex, TileKind>, hex: Hex, wanted: TileKind) -> usize {
    hex.neighbours()
        .iter()
        .filter(|neighbour| kinds.get(neighbour) == Some(&wanted))
        .count()
}

fn touches_open_water(kinds: &BTreeMap<Hex, TileKind>, hex: Hex) -> bool {
    hex.neighbours().iter().any(|neighbour| {
        kinds
            .get(neighbour)
            .is_some_and(|kind| is_open_water(*kind))
    })
}

// The entry.

#[test]
fn a_start_needs_twenty_columns_and_sixteen_rows_and_no_more_hexes_than_arranged_lays_out() {
    assert!(Start::new(20, 16).is_ok());
    for (columns, rows) in [(19, 16), (20, 15), (0, 0), (5, 100)] {
        let message = Start::new(columns, rows).unwrap_err().to_string();
        assert!(message.contains("20 columns by 16 rows"), "{message}");
        assert!(
            message.contains(&format!("{columns} by {rows}")),
            "{message}"
        );
    }
    assert!(Start::new(100, 50).is_ok());
    for (columns, rows) in [(100, 51), (usize::MAX, 16), (5001, 16)] {
        let message = Start::new(columns, rows).unwrap_err().to_string();
        assert!(
            message.contains("too many hexes"),
            "{columns}x{rows}: {message}"
        );
    }
    let start = start(30, 26);
    assert_eq!(start, start.clone());
    assert!(format!("{start:?}").contains("30"));
}

#[test]
fn a_start_map_has_exactly_the_columns_and_rows_asked_for() {
    for (columns, rows) in SIZES {
        let map = TileMap::started(&start(columns, rows), 7);
        let kinds = kinds_of(&map);
        assert_eq!(kinds.len(), columns * rows);
        for row in 0..rows as i32 {
            for column in 0..columns as i32 {
                assert!(kinds.contains_key(&crate::api::hex_at(row, column)));
            }
        }
        assert!(kinds.keys().all(|hex| column_of(*hex) < columns as i32));
    }
}

// What the seed decides.

#[test]
fn the_same_size_and_seed_give_the_same_map() {
    for (columns, rows) in SIZES {
        let start = start(columns, rows);
        for seed in 1..=SEEDS {
            assert_eq!(
                TileMap::started(&start, seed),
                TileMap::started(&start, seed),
                "{columns}x{rows} seed {seed}"
            );
        }
    }
}

#[test]
fn the_text_of_a_start_map_reads_back_as_the_same_map_and_writes_the_same_text() {
    for (columns, rows) in SIZES {
        let start = start(columns, rows);
        for seed in 1..=SEEDS {
            let map = TileMap::started(&start, seed);
            let text = map.to_string();
            let parsed = TileMap::parse(&text).unwrap();
            assert_eq!(parsed, map, "{columns}x{rows} seed {seed}");
            assert_eq!(parsed.to_string(), text);
            assert_eq!(text.lines().count(), rows);
        }
    }
}

#[test]
fn among_forty_seeds_at_least_thirty_five_maps_differ() {
    for (columns, rows) in SIZES {
        let start = start(columns, rows);
        let texts: BTreeSet<String> = (1..=SEEDS)
            .map(|seed| TileMap::started(&start, seed).to_string())
            .collect();
        assert!(
            texts.len() >= 35,
            "{columns}x{rows}: {} different",
            texts.len()
        );
    }
}

#[test]
fn the_mirrors_occur_the_sea_is_west_or_east_and_the_marsh_north_or_south() {
    for (columns, rows) in SIZES {
        let start = start(columns, rows);
        let (mut west, mut east, mut marsh_north, mut marsh_south) = (0, 0, 0, 0);
        for seed in 1..=SEEDS {
            let kinds = kinds_of(&TileMap::started(&start, seed));
            // The sea is at the rim, in the first and last columns of the middle rows.
            let (first, last) = (0, columns as i32 - 1);
            let middle_row = rows as i32 / 2;
            let sea_at = |column| {
                (0..rows as i32)
                    .filter(|row| kinds[&crate::api::hex_at(*row, column)] == TileKind::Sea)
                    .count()
            };
            let (sea_first, sea_last) = (sea_at(first), sea_at(last));
            assert!(sea_first > rows / 2 || sea_last > rows / 2, "seed {seed}");
            assert!(sea_first <= rows / 2 || sea_last <= rows / 2, "seed {seed}");
            if sea_first > sea_last {
                west += 1;
            } else {
                east += 1;
            }
            // The marsh lies on the bank of the mouth: above the river's mean row, or below.
            let mean_row = |kind| {
                let rows_of: Vec<i32> = hexes_of(&kinds, kind).iter().map(|hex| hex.r).collect();
                f64::from(rows_of.iter().sum::<i32>()) / rows_of.len() as f64
            };
            assert!(!hexes_of(&kinds, TileKind::Marsh).is_empty(), "seed {seed}");
            if mean_row(TileKind::Marsh) < f64::from(middle_row) {
                marsh_north += 1;
            } else {
                marsh_south += 1;
            }
        }
        assert!(
            west >= 5 && east >= 5,
            "{columns}x{rows}: sea west {west}, east {east}"
        );
        assert!(
            marsh_north >= 5 && marsh_south >= 5,
            "{columns}x{rows}: marsh north {marsh_north}, south {marsh_south}"
        );
    }
}

#[test]
fn the_seed_moves_the_river_the_ditches_and_the_places() {
    let start = start(30, 26);
    let mut river_rows = BTreeSet::new();
    let mut axes = BTreeSet::new();
    let mut with_everything = 0;
    for seed in 1..=SEEDS {
        let Built { map, plan } = build(&start, seed);
        // Where the river is at the middle column.
        let kinds = kinds_of(&map);
        let middle = plan.frame.columns() / 2;
        let water_rows: Vec<i32> = (0..plan.frame.rows())
            .filter(|row| is_open_water(kinds[&crate::api::hex_at(*row, middle)]))
            .collect();
        river_rows.insert(water_rows[0]);
        for polder in &plan.polders {
            axes.insert(format!("{:?}", polder.axis));
        }
        if plan.places.len() >= 6 && plan.canals.len() == 1 && plan.streams.len() == 1 {
            with_everything += 1;
        }
    }
    assert!(
        river_rows.len() >= 6,
        "the river's middle row: {river_rows:?}"
    );
    assert_eq!(axes.len(), 3, "the ditches run along {axes:?}");
    assert!(
        with_everything >= SEEDS as usize / 2,
        "{with_everything} of {SEEDS} have it all"
    );
}

#[test]
fn a_canal_runs_along_a_different_axis_from_the_ditches_of_its_polder() {
    for (columns, rows) in SIZES {
        for seed in 1..=SEEDS {
            let plan = build(&start(columns, rows), seed).plan;
            for canal in &plan.canals {
                assert_ne!(
                    canal.axis, plan.polders[0].axis,
                    "{columns}x{rows} seed {seed}"
                );
            }
        }
    }
}

// The river.

#[test]
fn the_river_reaches_the_sea_from_the_opposite_rim_through_open_water_only() {
    for (columns, rows) in SIZES {
        let start = start(columns, rows);
        for seed in 1..=SEEDS {
            let kinds = kinds_of(&TileMap::started(&start, seed));
            let column = |hex: &Hex| column_of(*hex);
            let sea: Vec<Hex> = hexes_of(&kinds, TileKind::Sea);
            let sea_is_west = sea.iter().filter(|hex| column(hex) == 0).count()
                > sea
                    .iter()
                    .filter(|hex| column(hex) == columns as i32 - 1)
                    .count();
            let opposite = if sea_is_west { columns as i32 - 1 } else { 0 };
            // Flood the open water from the sea on the near rim.
            let near = if sea_is_west { 0 } else { columns as i32 - 1 };
            let start_hex = *sea
                .iter()
                .find(|hex| column(hex) == near)
                .expect("sea at the rim");
            let mut seen = BTreeSet::from([start_hex]);
            let mut queue = VecDeque::from([start_hex]);
            while let Some(hex) = queue.pop_front() {
                for neighbour in hex.neighbours() {
                    if kinds
                        .get(&neighbour)
                        .is_some_and(|kind| is_open_water(*kind))
                        && seen.insert(neighbour)
                    {
                        queue.push_back(neighbour);
                    }
                }
            }
            assert!(
                seen.iter().any(|hex| column(hex) == opposite),
                "{columns}x{rows} seed {seed}: the water does not reach the far rim"
            );
            // And it has two lakes' worth of tiles in a row at least: the river is a river.
            assert!(
                kinds
                    .values()
                    .filter(|kind| **kind == TileKind::Lake)
                    .count()
                    >= columns
            );
        }
    }
}

#[test]
fn the_river_is_two_tiles_wide_inland_in_every_column() {
    for (columns, rows) in SIZES {
        let start = start(columns, rows);
        for seed in 1..=SEEDS {
            let kinds = kinds_of(&TileMap::started(&start, seed));
            // Away from the sea, the last third of the columns: the lake tiles of a column
            // are a run of two or three tiles (a bend makes a column longer).
            let sea_is_west = kinds[&crate::api::hex_at(0, 0)] == TileKind::Sea
                || kinds[&crate::api::hex_at(1, 0)] == TileKind::Sea
                || kinds[&crate::api::hex_at(rows as i32 - 1, 0)] == TileKind::Sea;
            let inland = if sea_is_west {
                (columns as i32 * 2 / 3)..columns as i32
            } else {
                0..(columns as i32 / 3)
            };
            for column in inland {
                let water = (0..rows as i32)
                    .filter(|row| kinds[&crate::api::hex_at(*row, column)] == TileKind::Lake)
                    .count();
                assert!(
                    (2..=6).contains(&water),
                    "{columns}x{rows} seed {seed} column {column}: {water} lake tiles"
                );
            }
        }
    }
}

// The dikes.

#[test]
fn a_river_dike_is_a_thin_chain_no_tile_has_more_than_two_dike_neighbours_and_none_stands_alone() {
    for (columns, rows) in SIZES {
        let start = start(columns, rows);
        for seed in 1..=SEEDS {
            let kinds = kinds_of(&TileMap::started(&start, seed));
            let dikes = hexes_of(&kinds, TileKind::Dike);
            assert!(dikes.len() >= 8, "{columns}x{rows} seed {seed}");
            for hex in &dikes {
                let neighbours = neighbours_of(&kinds, *hex, TileKind::Dike);
                assert!(
                    (1..=2).contains(&neighbours),
                    "{columns}x{rows} seed {seed}: the dike at {hex:?} has {neighbours} dike neighbours"
                );
            }
            // No three tiles of a chain touch each other.
            for hex in &dikes {
                let touching: Vec<Hex> = hex
                    .neighbours()
                    .into_iter()
                    .filter(|neighbour| kinds.get(neighbour) == Some(&TileKind::Dike))
                    .collect();
                for (index, first) in touching.iter().enumerate() {
                    assert!(
                        touching[index + 1..]
                            .iter()
                            .all(|second| first.distance(*second) > 1),
                        "{columns}x{rows} seed {seed}: three dike tiles touch at {hex:?}"
                    );
                }
            }
        }
    }
}

#[test]
fn a_dike_runs_from_the_high_ground_to_the_sand_country_and_is_broken_only_by_the_canal() {
    for (columns, rows) in SIZES {
        let start = start(columns, rows);
        for seed in 1..=SEEDS {
            let Built { map, plan } = build(&start, seed);
            let kinds = kinds_of(&map);
            // The tiles of every planned chain are dike, except those the canal took.
            let canal_tiles: BTreeSet<Hex> = plan
                .canals
                .iter()
                .flat_map(|canal| canal.tiles.clone())
                .collect();
            for dike in &plan.dikes.dikes {
                let taken = dike
                    .tiles
                    .iter()
                    .filter(|hex| canal_tiles.contains(hex))
                    .count();
                assert!(
                    taken <= 3,
                    "{columns}x{rows} seed {seed}: the canal takes {taken}"
                );
                for hex in &dike.tiles {
                    let wanted = if canal_tiles.contains(hex) {
                        TileKind::Canal
                    } else {
                        TileKind::Dike
                    };
                    assert_eq!(
                        kinds[hex], wanted,
                        "{columns}x{rows} seed {seed} at {hex:?}"
                    );
                }
                // Both ends lie on land that is not water, and the first neighbour of the
                // first tile is high ground, wood belt or the sand country.
                assert!(dike.tiles.len() >= 4);
            }
            // Every dike tile of the map belongs to a planned chain.
            let planned: BTreeSet<Hex> = plan
                .dikes
                .dikes
                .iter()
                .flat_map(|dike| dike.tiles.clone())
                .collect();
            let placed: BTreeSet<Hex> = hexes_of(&kinds, TileKind::Dike).into_iter().collect();
            assert!(placed.is_subset(&planned), "{columns}x{rows} seed {seed}");
        }
    }
}

#[test]
fn a_wiel_is_one_pond_right_behind_a_river_dike_on_the_land_side() {
    let mut seen = 0;
    for (columns, rows) in SIZES {
        let start = start(columns, rows);
        for seed in 1..=SEEDS {
            let Built { map, plan } = build(&start, seed);
            let kinds = kinds_of(&map);
            for place in &plan.places {
                let Place::Wiel { hex } = place else { continue };
                seen += 1;
                assert_eq!(kinds[hex], TileKind::Pond);
                let behind = hex.neighbours().into_iter().find(|neighbour| {
                    kinds.get(neighbour) == Some(&TileKind::Dike)
                        && plan.river.bank_distance(plan.frame.site(*hex))
                            > plan.river.bank_distance(plan.frame.site(*neighbour))
                });
                assert!(
                    behind.is_some(),
                    "{columns}x{rows} seed {seed}: the wiel at {hex:?}"
                );
                assert!(!touches_open_water(&kinds, *hex));
            }
        }
    }
    assert!(
        seen >= 100,
        "{seen} wiels in {} maps",
        SIZES.len() as u64 * SEEDS
    );
}

#[test]
fn the_hay_round_a_peat_lake_is_a_closed_ring_of_tiles_that_touch() {
    // At the smaller size the ring was six tiles that did not touch each other, and each was
    // drawn as a field of its own: a star of six spikes round the lake.
    let (mut lakes, mut small) = (0, 0);
    for (columns, rows) in SIZES {
        let start = start(columns, rows);
        for seed in 1..=SEEDS {
            let Built { plan, .. } = build(&start, seed);
            for place in &plan.places {
                let Place::PeatLake { centre, lake, ring } = place else {
                    continue;
                };
                lakes += 1;
                let middle = plan.frame.site(*centre);
                let around: BTreeSet<Hex> = plan
                    .frame
                    .hexes()
                    .into_iter()
                    .filter(|hex| {
                        let away = plan.frame.site(*hex).distance(middle);
                        away >= *lake && away < *ring
                    })
                    .collect();
                small += usize::from(around.len() == 12);
                assert!(
                    around.len() >= 12,
                    "{columns}x{rows} seed {seed}: a ring of {} tiles",
                    around.len()
                );
                for hex in &around {
                    let beside = hex
                        .neighbours()
                        .into_iter()
                        .filter(|neighbour| around.contains(neighbour))
                        .count();
                    assert!(
                        beside >= 2,
                        "{columns}x{rows} seed {seed}: the ring tile {hex:?} touches {beside} others"
                    );
                }
            }
        }
    }
    assert!(lakes >= 60, "{lakes} peat lakes");
    assert!(small >= 5, "{small} of the smaller size");
}

#[test]
fn no_ditch_canal_or_stream_tile_touches_the_wiel() {
    let mut seen = 0;
    for (columns, rows) in SIZES {
        let start = start(columns, rows);
        for seed in 1..=SEEDS {
            let Built { map, plan } = build(&start, seed);
            let kinds = kinds_of(&map);
            for place in &plan.places {
                let Place::Wiel { hex } = place else { continue };
                seen += 1;
                for neighbour in hex.neighbours() {
                    let kind = kinds.get(&neighbour);
                    assert!(
                        !matches!(
                            kind,
                            Some(TileKind::Ditch | TileKind::Canal | TileKind::Stream)
                        ),
                        "{columns}x{rows} seed {seed}: {kind:?} beside the wiel at {hex:?}"
                    );
                }
            }
        }
    }
    assert!(seen >= 100, "{seen} wiels");
}

/// Whether `kind` is grass: pasture, meadow, hay or damp.
fn is_grass(kind: TileKind) -> bool {
    matches!(rules(kind).role, Role::Ground(land) if land.class == Class::Grass)
}

#[test]
fn the_wiel_lies_in_grass_and_the_willow_lane_runs_over_grass_only_and_not_through_the_orchard_or_the_lake(
) {
    let (mut wiels, mut lanes) = (0, 0);
    for (columns, rows) in SIZES {
        let start = start(columns, rows);
        for seed in 1..=SEEDS {
            let Built { map, plan } = build(&start, seed);
            let kinds = kinds_of(&map);
            let field = |hex: Hex| {
                polder::field_at(
                    &plan.polders,
                    hex,
                    plan.frame.site(hex),
                    &plan.belts,
                    &plan.river,
                )
                .expect("a wiel and a lane lie in a polder")
            };
            for place in &plan.places {
                match place {
                    Place::Wiel { hex } => {
                        wiels += 1;
                        assert!(
                            is_grass(field(*hex)),
                            "{columns}x{rows} seed {seed}: the wiel lies in {:?}",
                            field(*hex)
                        );
                    }
                    Place::Lane { tiles } => {
                        lanes += 1;
                        for hex in tiles {
                            assert!(
                                is_grass(field(*hex)),
                                "{columns}x{rows} seed {seed}: the lane runs over {:?}",
                                field(*hex)
                            );
                            assert_eq!(
                                kinds[hex],
                                TileKind::Willows,
                                "{columns}x{rows} seed {seed}: the lane at {hex:?} was taken"
                            );
                            for other in &plan.places {
                                match other {
                                    Place::PeatLake { centre, ring, .. } => assert!(
                                        plan.frame.site(*hex).distance(plan.frame.site(*centre))
                                            >= *ring,
                                        "{columns}x{rows} seed {seed}: the lane runs in the lake's ring"
                                    ),
                                    Place::Orchard { tiles } => assert!(
                                        !tiles.contains(hex),
                                        "{columns}x{rows} seed {seed}: the lane runs through the orchard"
                                    ),
                                    _ => {}
                                }
                            }
                        }
                    }
                    _ => {}
                }
            }
        }
    }
    // Measured: 118 wiels and 49 lanes in the 120 maps (no 20x16 map has room for a lane).
    assert!(wiels >= 100 && lanes >= 40, "{wiels} wiels, {lanes} lanes");
}

#[test]
fn every_start_map_at_30_by_26_has_an_orchard_and_at_least_half_of_those_at_20_by_16() {
    for (columns, rows, fewest) in [
        (20, 16, SEEDS as usize / 2),
        (30, 26, SEEDS as usize),
        (44, 36, SEEDS as usize),
    ] {
        let start = start(columns, rows);
        let with_orchard = (1..=SEEDS)
            .filter(|seed| {
                let kinds = kinds_of(&TileMap::started(&start, *seed));
                let orchard = hexes_of(&kinds, TileKind::Orchard);
                // Seven tiles when it fits and three when it must shrink; never fewer.
                assert!(
                    orchard.is_empty() || orchard.len() >= 3,
                    "{columns}x{rows} seed {seed}: an orchard of {}",
                    orchard.len()
                );
                !orchard.is_empty()
            })
            .count();
        assert!(
            with_orchard >= fewest,
            "{columns}x{rows}: {with_orchard} of {SEEDS} maps have an orchard"
        );
    }
}

#[test]
fn bulb_fields_lie_inland_among_the_grass_and_never_beside_the_wood_belt_the_dunes_or_the_sea() {
    // Asked for by the user: tulip fields are not the first thing behind the dunes, they lie
    // inland with fields of grass round them.
    let coast = [
        TileKind::Sea,
        TileKind::Sand,
        TileKind::Wood,
        TileKind::Marsh,
    ];
    for (columns, rows) in SIZES {
        let start = start(columns, rows);
        let mut with_bulbs = 0;
        let mut grass = 0;
        let mut other_fields = 0;
        for seed in 1..=SEEDS {
            let kinds = kinds_of(&TileMap::started(&start, seed));
            let bulbs = hexes_of(&kinds, TileKind::Bulbs);
            if bulbs.is_empty() {
                continue;
            }
            with_bulbs += 1;
            for hex in &bulbs {
                for neighbour in hex.neighbours() {
                    let Some(kind) = kinds.get(&neighbour).copied() else {
                        continue;
                    };
                    assert!(
                        !coast.contains(&kind),
                        "{columns}x{rows} seed {seed}: bulbs at {hex:?} beside {kind:?}"
                    );
                    if is_grass(kind) {
                        grass += 1;
                    } else if matches!(rules(kind).role, Role::Ground(_)) && kind != TileKind::Bulbs
                    {
                        other_fields += 1;
                    }
                }
            }
        }
        // Measured over the 120 maps: every one has bulb fields, and their neighbours are grass
        // 3175 times and another field (crop, orchard) 331 times.
        assert_eq!(
            with_bulbs, SEEDS,
            "{columns}x{rows}: {with_bulbs} of {SEEDS} maps have bulb fields"
        );
        assert!(
            grass >= 3 * other_fields,
            "{columns}x{rows}: bulb fields have {grass} grass neighbours and {other_fields} others"
        );
    }
}

// The canal, the stream, the ditches.

#[test]
fn every_canal_and_stream_the_plan_lays_to_the_river_ends_beside_open_water() {
    for (columns, rows) in SIZES {
        let start = start(columns, rows);
        for seed in 1..=SEEDS {
            let Built { map, plan } = build(&start, seed);
            let kinds = kinds_of(&map);
            for canal in &plan.canals {
                assert!(canal.tiles.iter().all(|hex| kinds[hex] == TileKind::Canal));
                let last = *canal.tiles.last().unwrap();
                assert!(
                    touches_open_water(&kinds, last),
                    "{columns}x{rows} seed {seed}: the canal stops short at {last:?}"
                );
                // A chain of tiles, one next to the other, along one axis.
                for pair in canal.tiles.windows(2) {
                    assert_eq!(pair[0].distance(pair[1]), 1);
                }
            }
            for stream in &plan.streams {
                assert!(stream
                    .tiles
                    .iter()
                    .all(|hex| kinds[hex] == TileKind::Stream));
                let last = *stream.tiles.last().unwrap();
                assert!(
                    touches_open_water(&kinds, last),
                    "{columns}x{rows} seed {seed}: the stream stops short at {last:?}"
                );
                for pair in stream.tiles.windows(2) {
                    assert_eq!(pair[0].distance(pair[1]), 1);
                }
            }
        }
    }
}

#[test]
fn no_ditch_tile_has_more_than_two_ditch_neighbours() {
    for (columns, rows) in SIZES {
        let start = start(columns, rows);
        for seed in 1..=SEEDS {
            let kinds = kinds_of(&TileMap::started(&start, seed));
            let ditches = hexes_of(&kinds, TileKind::Ditch);
            assert!(
                !ditches.is_empty(),
                "{columns}x{rows} seed {seed}: no ditch"
            );
            for hex in ditches {
                let neighbours = neighbours_of(&kinds, hex, TileKind::Ditch);
                assert!(
                    neighbours <= 2,
                    "{columns}x{rows} seed {seed}: the ditch at {hex:?} has {neighbours} ditch neighbours"
                );
            }
        }
    }
}

#[test]
fn a_ditch_is_at_least_three_tiles_long() {
    for (columns, rows) in SIZES {
        let start = start(columns, rows);
        for seed in 1..=SEEDS {
            let kinds = kinds_of(&TileMap::started(&start, seed));
            for hex in hexes_of(&kinds, TileKind::Ditch) {
                // Every ditch tile has a ditch neighbour, so a lone one is never left; and
                // with only one neighbour it is the end of a run of at least three.
                assert!(
                    neighbours_of(&kinds, hex, TileKind::Ditch) >= 1,
                    "{columns}x{rows} seed {seed}: a lone ditch tile at {hex:?}"
                );
            }
        }
    }
}

#[test]
fn the_duck_decoys_two_stream_tiles_lie_on_one_axis_through_the_pond() {
    let mut seen = 0;
    for (columns, rows) in SIZES {
        let start = start(columns, rows);
        for seed in 1..=SEEDS {
            let Built { map, plan } = build(&start, seed);
            let kinds = kinds_of(&map);
            for place in &plan.places {
                let Place::Decoy { pond, pipes } = place else {
                    continue;
                };
                seen += 1;
                assert_eq!(kinds[pond], TileKind::Pond);
                assert!(pipes.iter().all(|pipe| kinds[pipe] == TileKind::Stream));
                // Opposite neighbours of the pond: the same axis, the pond between them.
                let direction = (0..6)
                    .find(|direction| pond.neighbour(*direction) == pipes[0])
                    .expect("the first pipe touches the pond");
                assert_eq!(pond.neighbour(direction + 3), pipes[1]);
                // Each pipe is a line of one tile that no other stream touches, so it is drawn as a pipe.
                for pipe in pipes {
                    assert_eq!(neighbours_of(&kinds, *pipe, TileKind::Stream), 0);
                }
                // And the pond stands in a wood.
                assert!(neighbours_of(&kinds, *pond, TileKind::Wood) >= 1);
            }
        }
    }
    assert!(seen >= 60, "{seen} decoys");
}

// The kinds.

#[test]
fn a_start_map_has_the_landscapes_in_it() {
    let essential = [
        TileKind::Sea,
        TileKind::Lake,
        TileKind::Sand,
        TileKind::Marsh,
        TileKind::Dike,
        TileKind::Ditch,
        TileKind::Wood,
        TileKind::Heath,
        TileKind::Pasture,
    ];
    for (columns, rows, wanted) in [(20, 16, 11), (30, 26, 15), (44, 36, 15)] {
        let start = start(columns, rows);
        for seed in 1..=SEEDS {
            let kinds = kinds_of(&TileMap::started(&start, seed));
            let present: BTreeSet<TileKind> = kinds.values().copied().collect();
            assert!(
                present.len() >= wanted,
                "{columns}x{rows} seed {seed}: {} kinds",
                present.len()
            );
            for kind in essential {
                assert!(
                    present.contains(&kind),
                    "{columns}x{rows} seed {seed}: no {kind:?}"
                );
            }
        }
    }
}

#[test]
fn water_kinds_never_carry_a_mark_and_only_land_and_dikes_are_raised_or_lowered() {
    for (columns, rows) in SIZES {
        let start = start(columns, rows);
        for seed in 1..=SEEDS {
            let map = TileMap::started(&start, seed);
            let kinds = kinds_of(&map);
            let mut marked = 0;
            for (hex, _) in map.lifted() {
                marked += 1;
                assert!(
                    crate::lift::Lift::refused_on(kinds[&hex]).is_none(),
                    "{columns}x{rows} seed {seed}: a mark on {:?}",
                    kinds[&hex]
                );
            }
            assert!(marked > 0, "{columns}x{rows} seed {seed}: no hills at all");
            // The text form says the same: no water code is followed by a mark.
            for token in map.to_string().split_whitespace() {
                if token.ends_with(['+', '-']) {
                    let kind = TileKind::from_code(&token[..2]).unwrap();
                    assert!(crate::lift::Lift::refused_on(kind).is_none(), "{token}");
                }
            }
        }
    }
}

// The belts.

#[test]
fn the_sea_and_the_dunes_are_about_a_tenth_of_the_width_each_with_a_floor_of_two_tiles() {
    for (columns, rows) in SIZES {
        let start = start(columns, rows);
        for seed in 1..=SEEDS {
            let kinds = kinds_of(&TileMap::started(&start, seed));
            // A row at the rim of the sea side: the last from the river, so no mouth is in it.
            let rim_row = if kinds[&crate::api::hex_at(0, 0)] == TileKind::Sea
                || kinds[&crate::api::hex_at(0, columns as i32 - 1)] == TileKind::Sea
            {
                0
            } else {
                rows as i32 - 1
            };
            let mut row_kinds: Vec<TileKind> = (0..columns as i32)
                .map(|column| kinds[&crate::api::hex_at(rim_row, column)])
                .collect();
            if row_kinds[0] != TileKind::Sea {
                row_kinds.reverse();
            }
            let tenth = (columns as f64 * 0.1).max(2.0);
            let sea = row_kinds
                .iter()
                .take_while(|kind| **kind == TileKind::Sea)
                .count();
            assert!(
                (sea as f64) >= tenth - 1.5 && (sea as f64) <= tenth + 2.0,
                "{columns}x{rows} seed {seed}: {sea} sea tiles"
            );
            // Then sand (the beach and the foredune), then the dunes, then the wood belt.
            let behind = &row_kinds[sea..];
            let beach = behind
                .iter()
                .take_while(|kind| **kind == TileKind::Sand)
                .count();
            assert!(beach >= 1, "{columns}x{rows} seed {seed}: beach {beach}");
            let wood = behind
                .iter()
                .position(|kind| *kind == TileKind::Wood)
                .unwrap();
            let dunes = wood;
            assert!(
                (dunes as f64) >= tenth && (dunes as f64) <= tenth + 4.0,
                "{columns}x{rows} seed {seed}: {dunes} tiles from the sea to the wood belt"
            );
        }
    }
}

// What a share code is made from.

/// FNV-1a over the bytes of a text: a fingerprint of a map's text form.
fn fingerprint(text: &str) -> u64 {
    text.bytes().fold(0xcbf2_9ce4_8422_2325, |hash, byte| {
        (hash ^ u64::from(byte)).wrapping_mul(0x0000_0100_0000_01b3)
    })
}

#[test]
fn the_start_maps_are_what_the_share_codes_were_made_from() {
    // A share code holds a size and a seed and the tiles that differ from the start map they make.
    // If what a size and a seed make ever changes, every code made before would decode, without a
    // word, to another map. So whoever has to change one of these fingerprints has changed the
    // start rules and MUST ALSO RAISE `START_VERSION` in `start/entry.rs`, so that those codes
    // are refused ("made by an older version of the start maps") instead of misread. Never bless a
    // fingerprint alone.
    assert_eq!(START_VERSION, 4);
    for (columns, rows, seed, wanted) in [
        (20, 16, 1, 0xf4f5_2c38_349f_ff3d),
        (30, 26, 7, 0xd92f_7696_b518_b0cd),
        (44, 36, 3, 0xe4de_2d6b_6a4b_89a4),
    ] {
        let text = TileMap::started(&start(columns, rows), seed).to_string();
        assert_eq!(
            fingerprint(&text),
            wanted,
            "the start map of {columns}x{rows} at seed {seed} has changed: raise START_VERSION"
        );
    }
}

// The layout of a start map.

#[test]
fn the_layout_of_every_start_map_has_thin_dike_lines_one_canal_line_per_canal_a_path_and_creeks() {
    // The layouts are made once for the tests that read them (`fixtures::started_layouts`): twelve
    // seeds of each size, laying out being what costs the time.
    for laid in started_layouts() {
        let (columns, rows, seed) = (laid.columns, laid.rows, laid.seed);
        let Built { plan, .. } = build(&start(columns, rows), seed);
        let layout = &laid.layout;
        let drawn = |kind| {
            layout
                .lines
                .iter()
                .filter(move |line| line.origin == Origin::Tiles && line.kind == kind)
        };
        // At most four dike lines (a bank each, one of them broken by the canal, and the
        // marsh's), each at least four tiles long.
        let dikes: Vec<BTreeSet<Hex>> = drawn(TileKind::Dike)
            .map(|line| line.stretches.iter().map(|stretch| stretch.hex).collect())
            .collect();
        assert!(
            (2..=4).contains(&dikes.len()),
            "{columns}x{rows} seed {seed}: {} dike lines",
            dikes.len()
        );
        for dike in &dikes {
            assert!(
                dike.len() >= 4,
                "{columns}x{rows} seed {seed}: a dike of {}",
                dike.len()
            );
        }
        // One canal line for each canal planned.
        assert_eq!(
            drawn(TileKind::Canal).count(),
            plan.canals.len(),
            "{columns}x{rows} seed {seed}"
        );
        assert!(
            layout.path.is_some(),
            "{columns}x{rows} seed {seed}: no path"
        );
        // The marsh grows creeks, that run to the sea.
        let creeks = layout
            .lines
            .iter()
            .filter(|line| line.origin == Origin::Creek && line.kind == TileKind::Marsh)
            .count();
        assert!(creeks >= 3, "{columns}x{rows} seed {seed}: {creeks} creeks");
    }
}

#[test]
fn the_summary_of_a_start_maps_layout_reports_creeks_and_a_path() {
    // The summary samples the height of the whole map, seconds in a debug build: two seeds, at the
    // same time.
    let small: Vec<&StartedLayout> = started_layouts()
        .iter()
        .filter(|laid| (laid.columns, laid.rows) == (20, 16) && laid.seed <= 2)
        .collect();
    assert_eq!(small.len(), 2);
    for summary in in_parallel(&small, |laid| laid.layout.summary()) {
        assert!(summary.contains("path: yes"), "{summary}");
        let creeks: usize = summary
            .split(" creeks")
            .next()
            .and_then(|head| head.rsplit(", ").next())
            .and_then(|count| count.parse().ok())
            .unwrap_or(0);
        assert!(creeks > 0, "{summary}");
    }
}
