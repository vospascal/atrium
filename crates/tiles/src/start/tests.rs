//! Tests of the start maps of the rock coasts (chalk and Cornish): what must hold for every seed
//! at the sizes a person is likely to ask for. The Dutch start has its own (`dutch/tests.rs`).

use std::collections::{BTreeMap, BTreeSet, VecDeque};

use crate::api::{column_of, Tile};
use crate::hex::Hex;
use crate::kinds::{rules, Class, Role, TileKind};
use crate::lift::Lift;
use crate::{Coast, Layout, Start, TileMap};

const SIZES: [(usize, usize); 5] = [(20, 16), (30, 26), (44, 36), (70, 70), (100, 100)];
/// How many seeds each property is run over.
const SEEDS: u64 = 40;
const ROCK_COASTS: [Coast; 2] = [Coast::Chalk, Coast::Cornish];

/// Every start map of a coast at every size and seed of the tests, with what it is called in a
/// failure.
fn maps(coast: Coast) -> Vec<(String, BTreeMap<Hex, Tile>)> {
    SIZES
        .iter()
        .flat_map(|(columns, rows)| (1..=SEEDS).map(move |seed| (*columns, *rows, seed)))
        .map(|(columns, rows, seed)| {
            let start = Start::new(columns, rows).unwrap().with_coast(coast);
            (
                format!("{} {columns}x{rows} seed {seed}", coast.name()),
                TileMap::started(&start, seed).tiles().collect(),
            )
        })
        .collect()
}

fn is_farmed(kind: TileKind) -> bool {
    matches!(rules(kind).role, Role::Ground(land) if matches!(land.class, Class::Grass | Class::Arable))
}

fn beside(tiles: &BTreeMap<Hex, Tile>, hex: Hex, wanted: TileKind) -> bool {
    hex.neighbours().into_iter().any(|neighbour| {
        tiles
            .get(&neighbour)
            .is_some_and(|tile| tile.kind == wanted)
    })
}

/// The tiles of `wanted` in groups that hang together.
fn groups(tiles: &BTreeMap<Hex, Tile>, wanted: TileKind) -> Vec<BTreeSet<Hex>> {
    let mut left: BTreeSet<Hex> = tiles
        .iter()
        .filter(|(_, tile)| tile.kind == wanted)
        .map(|(hex, _)| *hex)
        .collect();
    let mut groups = Vec::new();
    while let Some(first) = left.pop_first() {
        let mut group = BTreeSet::from([first]);
        let mut queue = VecDeque::from([first]);
        while let Some(hex) = queue.pop_front() {
            for neighbour in hex.neighbours() {
                if left.remove(&neighbour) {
                    group.insert(neighbour);
                    queue.push_back(neighbour);
                }
            }
        }
        groups.push(group);
    }
    groups
}

fn count(tiles: &BTreeMap<Hex, Tile>, wanted: impl Fn(&Tile) -> bool) -> usize {
    tiles.values().filter(|tile| wanted(tile)).count()
}

#[test]
fn a_start_map_of_a_rock_coast_has_every_tile_of_its_size_and_is_the_same_every_time() {
    for coast in ROCK_COASTS {
        for (columns, rows) in SIZES {
            let start = Start::new(columns, rows).unwrap().with_coast(coast);
            let map = TileMap::started(&start, 3);
            assert_eq!(map.tiles().count(), columns * rows);
            assert_eq!(map, TileMap::started(&start, 3));
            assert_ne!(map, TileMap::started(&start, 4));
            assert_ne!(
                map,
                TileMap::started(&Start::new(columns, rows).unwrap(), 3),
                "the {} coast is not the Dutch one",
                coast.name()
            );
        }
    }
}

#[test]
fn no_grass_and_no_crop_lies_beside_the_sea_on_a_rock_coast_so_it_has_no_sea_dike() {
    // The sea beside grass or a crop is a sea dike (`meet.rs`): the haven's and the creek's banks
    // are marsh and wood, the open coast is rock or a beach.
    for coast in ROCK_COASTS {
        for (name, tiles) in maps(coast) {
            for (hex, tile) in &tiles {
                assert!(
                    !(is_farmed(tile.kind) && beside(&tiles, *hex, TileKind::Sea)),
                    "{name}: {:?} beside the sea at row {} column {}",
                    tile.kind,
                    hex.r,
                    column_of(*hex)
                );
            }
        }
    }
}

#[test]
fn the_sea_of_a_rock_coast_is_one_water_and_every_stream_runs_from_the_rim_into_it() {
    for coast in ROCK_COASTS {
        for (name, tiles) in maps(coast) {
            assert_eq!(groups(&tiles, TileKind::Sea).len(), 1, "{name}: the sea");
            let streams = groups(&tiles, TileKind::Stream);
            assert!(!streams.is_empty(), "{name}: no stream");
            for stream in streams {
                let at_the_sea = stream.iter().any(|hex| beside(&tiles, *hex, TileKind::Sea));
                let at_the_rim = stream.iter().any(|hex| {
                    hex.neighbours()
                        .iter()
                        .any(|next| !tiles.contains_key(next))
                });
                assert!(at_the_sea, "{name}: a stream that does not reach the sea");
                assert!(at_the_rim, "{name}: a stream that begins in the map");
                assert!(
                    stream.len() >= 3,
                    "{name}: a stream of {} tiles",
                    stream.len()
                );
            }
        }
    }
}

#[test]
fn a_chalk_coast_has_a_cliff_a_slip_at_the_sea_a_haven_with_a_marsh_and_farmland_behind() {
    for (name, tiles) in maps(Coast::Chalk) {
        let chalk_at_the_sea = |lift: Option<Lift>| {
            tiles
                .iter()
                .filter(|(hex, tile)| {
                    tile.kind == TileKind::Chalk
                        && tile.lift == lift
                        && beside(&tiles, **hex, TileKind::Sea)
                })
                .count()
        };
        assert!(
            chalk_at_the_sea(Some(Lift::Raised)) >= 3,
            "{name}: no high cliff"
        );
        assert!(
            chalk_at_the_sea(Some(Lift::Lowered)) >= 2,
            "{name}: no slip"
        );
        // a dry valley's mouth or the bay's head: plain chalk at the sea
        assert!(chalk_at_the_sea(None) >= 1, "{name}: no valley's mouth");
        // slipped ground is the sea's: every lowered tile hangs together with one at the sea
        let lowered: BTreeSet<Hex> = tiles
            .iter()
            .filter(|(_, tile)| tile.kind == TileKind::Chalk && tile.lift == Some(Lift::Lowered))
            .map(|(hex, _)| *hex)
            .collect();
        for hex in &lowered {
            let near_the_sea = beside(&tiles, *hex, TileKind::Sea)
                || hex
                    .neighbours()
                    .iter()
                    .any(|next| lowered.contains(next) && beside(&tiles, *next, TileKind::Sea));
            assert!(near_the_sea, "{name}: lowered chalk two tiles from the sea");
        }
        assert!(
            count(&tiles, |tile| tile.kind == TileKind::Marsh) >= 2,
            "{name}: no marsh"
        );
        let behind_the_downs = count(&tiles, |tile| {
            !matches!(tile.kind, TileKind::Chalk | TileKind::Sea | TileKind::Marsh)
        });
        assert!(
            behind_the_downs * 8 >= tiles.len(),
            "{name}: under an eighth of it lies behind the downs"
        );
        let chalk = count(&tiles, |tile| tile.kind == TileKind::Chalk);
        assert!(
            chalk * 5 >= tiles.len(),
            "{name}: under a fifth of it is chalk"
        );
    }
}

#[test]
fn a_cornish_coast_has_a_slate_cliff_a_cove_with_a_beach_a_wooded_creek_and_heath() {
    for (name, tiles) in maps(Coast::Cornish) {
        let slate_at_the_sea = tiles
            .iter()
            .filter(|(hex, tile)| {
                tile.kind == TileKind::Slate && beside(&tiles, **hex, TileKind::Sea)
            })
            .count();
        assert!(
            slate_at_the_sea >= 6,
            "{name}: {slate_at_the_sea} tiles of cliff"
        );
        // a pocket beach: sand at the sea, each beach held between slate
        let beaches = groups(&tiles, TileKind::Sand);
        assert!(!beaches.is_empty(), "{name}: no beach");
        for beach in beaches {
            assert!(
                beach.iter().any(|hex| beside(&tiles, *hex, TileKind::Sea)),
                "{name}: sand that is not at the sea"
            );
            assert!(
                beach
                    .iter()
                    .any(|hex| beside(&tiles, *hex, TileKind::Slate)),
                "{name}: a beach with no shoulder of slate"
            );
            assert!(
                beach.len() <= 12,
                "{name}: a beach of {} tiles",
                beach.len()
            );
        }
        // the creek: the sea with a wood on its bank, and a marsh at its head
        let wooded_bank = tiles
            .iter()
            .filter(|(hex, tile)| {
                tile.kind == TileKind::Wood && beside(&tiles, **hex, TileKind::Sea)
            })
            .count();
        assert!(
            wooded_bank >= 4,
            "{name}: {wooded_bank} tiles of wooded bank"
        );
        assert!(
            count(&tiles, |tile| tile.kind == TileKind::Marsh) >= 2,
            "{name}: no marsh"
        );
        assert!(
            count(&tiles, |tile| tile.kind == TileKind::Heath) >= 4,
            "{name}: no heath"
        );
        // the headland: raised slate with the sea on three sides or more
        let headland = tiles.iter().any(|(hex, tile)| {
            tile.kind == TileKind::Slate
                && tile.lift == Some(Lift::Raised)
                && hex
                    .neighbours()
                    .iter()
                    .filter(|next| {
                        tiles
                            .get(next)
                            .is_some_and(|tile| tile.kind == TileKind::Sea)
                    })
                    .count()
                    >= 3
        });
        assert!(headland, "{name}: no headland");
    }
}

#[test]
fn the_start_map_of_a_rock_coast_is_laid_out() {
    for coast in ROCK_COASTS {
        for seed in 1..=2 {
            let start = Start::new(30, 26).unwrap().with_coast(coast);
            let map = TileMap::started(&start, seed);
            let _ = Layout::new(&map, seed);
        }
    }
}

#[test]
fn the_start_maps_of_the_rock_coasts_are_what_the_share_codes_were_made_from() {
    // As the Dutch start's (`dutch/tests.rs`): a share code holds a coast, a size and a seed, so
    // whoever sees one of these snapshots change has changed what that coast's rules make and
    // MUST RAISE its `VERSION` (`start/chalk/mod.rs`, `start/cornish/mod.rs`). Never accept a
    // changed snapshot under the version it had.
    for coast in ROCK_COASTS {
        for (columns, rows, seed) in [(20, 16, 1), (30, 26, 7)] {
            let start = Start::new(columns, rows).unwrap().with_coast(coast);
            insta::assert_snapshot!(
                format!(
                    "{}_version_{}_{columns}x{rows}_seed_{seed}",
                    coast.name(),
                    coast.version()
                ),
                TileMap::started(&start, seed).to_string()
            );
        }
    }
}
