//! Tests of the layout as a whole: the maps are small and drawn by hand, so
//! what the layout should make of them is known before it runs. One file per
//! concern; this one holds what they share.

mod awkward;
mod axes;
mod back_wall;
mod bars;
mod beach;
mod blocks;
mod borders;
mod brow;
mod cliff_ends;
mod cliffs;
mod creeks;
mod depth;
mod dunes;
mod feet;
mod grown;
mod height;
mod hills;
mod joins;
mod kept;
mod laid_out;
mod ledges;
mod lines;
mod low_water;
mod mouth;
mod path;
mod pocket;
mod reefs;
mod regions;
mod scatter;
mod shores;
mod split;
mod swales;
mod tide_reaches;
mod trees_by_water;
mod valleys;
mod ways;
mod willows;

use std::collections::BTreeMap;

use super::*;
use crate::api::Tile;
use crate::hex::{door_point, Hex};
use crate::layout::warp::Warp;
use crate::View;

/// A map of the given hexes, with every hex round them (pasture) so that none
/// of them is on the rim, and where the given hexes are in the map. A map is
/// moved to its corner, so a hex written as (0, 0) is not at (0, 0) in it:
/// the second value is the given hexes where they ended up, in the order given.
pub(super) fn surrounded(special: &[(Hex, TileKind)]) -> (TileMap, Vec<Hex>) {
    let mut hexes: BTreeMap<Hex, TileKind> = BTreeMap::new();
    for (hex, _) in special {
        for neighbour in hex.neighbours() {
            hexes.insert(neighbour, TileKind::Pasture);
        }
    }
    for (hex, kind) in special {
        hexes.insert(*hex, *kind);
    }
    // The move `TileMap::from_tiles` makes: to row 0, then to column 0.
    let first_row = hexes.keys().map(|hex| hex.r).min().unwrap();
    let column_of = |hex: &Hex| hex.q + (hex.r - first_row - ((hex.r - first_row) & 1)) / 2;
    let first_column = hexes.keys().map(column_of).min().unwrap();
    let moved = |hex: &Hex| Hex::new(hex.q - first_column, hex.r - first_row);
    let placed = special.iter().map(|(hex, _)| moved(hex)).collect();
    let tiles = hexes
        .into_iter()
        .map(|(hex, kind)| (hex, Tile::plain(kind)))
        .collect();
    (TileMap::from_tiles(tiles), placed)
}

/// The hexes of `map` of one kind, in map order.
fn hexes_of(map: &TileMap, wanted: TileKind) -> Vec<Hex> {
    map.hexes()
        .filter(|(_, kind)| *kind == wanted)
        .map(|(hex, _)| hex)
        .collect()
}

/// The warp that `Layout::new` builds for `map` and `seed`: held still along
/// the rim, the straight lines and the laid-out borders.
fn warp_of(map: &TileMap, seed: u64) -> Warp {
    let links = links::Links::new(map, seed);
    let grounds = ground::Grounds::new(map, &links);
    let mut held = crate::layout::lines::Plan::new(&grounds, &links).held_segments();
    let patches = crate::layout::patches::Patches::new(&grounds);
    held.extend(chains::Plan::new(&grounds, &patches, &links).held_segments());
    Warp::new(map, seed, &held)
}

/// The point where the door of `hex` in `direction` is, before any warp.
fn door(hex: Hex, direction: usize) -> Point {
    door_point(hex.door_key(direction))
}

/// A mixed map of the older kinds, for the tests that need some of everything.
fn mixed(seed: u64) -> TileMap {
    TileMap::arranged(
        &crate::Picks::new(&[
            (TileKind::Lake, 4),
            (TileKind::Wood, 5),
            (TileKind::Pasture, 6),
            (TileKind::Heath, 2),
            (TileKind::Crop, 2),
        ]),
        seed,
    )
    .unwrap()
}

/// A map with every kind of the vocabulary in it, for the tests that must hold on all of them.
pub(super) fn every_kind(seed: u64) -> TileMap {
    let picks: Vec<(TileKind, usize)> = TileKind::ALL
        .into_iter()
        .map(|kind| (kind, 2 + (seed as usize + kind as usize) % 3))
        .collect();
    TileMap::arranged(&crate::Picks::new(&picks), seed).unwrap()
}

/// The area inside rings that are counter-clockwise round the region and
/// clockwise round its holes.
fn ring_area(ring: &[Point]) -> f64 {
    let twice: f64 = (0..ring.len())
        .map(|index| {
            let next = (index + 1) % ring.len();
            ring[index].x * ring[next].y - ring[next].x * ring[index].y
        })
        .sum();
    twice / 2.0
}

fn region_area(region: &Region) -> f64 {
    region.rings.iter().map(|ring| ring_area(ring)).sum()
}
