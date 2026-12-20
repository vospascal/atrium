//! The raised and lowered tiles of a map as hills: where each is and how high.
//!
//! A raised tile's amplitude is the mean of the `rise` of the grounds of its
//! six sixths (`ground`): for a plain land tile that is its own kind's rise;
//! for a dike or willow tile it is that of the land beside it, a mix where the
//! two sides differ. It is multiplied by a factor between 0.75 and 1.25 that
//! depends only on the seed and the hex, so a ridge of several tiles is not
//! level, and the same tile is as high whatever the map round it.
//!
//! A tile the map gives a height (`height` lines, `TileMap::heights`) is a hill of that many metres whether it is
//! raised or not, and its kind's `rise` and the seeded factor are not asked: the number is read, not computed, so an
//! edit of a kind changes no height and a tile with no number costs what it did. A height of 0 is no hill, and none on water, which stands at 0 whatever the tile was given.
//!
//! A raised tile of a kind that stands as downs (chalk, slate: `Land::downs`) is no hill of its own: it is part of a
//! down (`downs`), whose height grows with how deep the tile lies in its raised area, and has no random factor.

use std::collections::{BTreeMap, BTreeSet, VecDeque};

use crate::api::TileMap;
use crate::hex::Hex;
use crate::kinds::{rules, Downs, Role, TileKind};
use crate::layout::ground::Grounds;
use crate::layout::height::{Hill, Hills};
use crate::lift::Lift;
use crate::random::cell_unit;

use super::valleys::{self, Valley};

/// Tells the factor of a hill apart from every other use of the seed.
const SALT_HILL: u64 = 0x6869_6c6c_0000_0001;
/// The smallest and the largest factor a hill's amplitude is multiplied by.
const LOWEST_FACTOR: f64 = 0.75;
const HIGHEST_FACTOR: f64 = 1.25;

/// The hills and hollows of `map`, and the valleys cut into its downs.
pub(super) fn build(map: &TileMap, grounds: &Grounds, seed: u64) -> (Hills, Vec<Valley>) {
    let slipped = slipped(map);
    let lowered: Vec<_> = map
        .lifted()
        .filter(|(hex, lift)| *lift == Lift::Lowered && !slipped.contains(hex))
        .map(|(hex, _)| hex)
        .collect();
    let slipped: Vec<Hex> = slipped.into_iter().collect();
    let (downs, valleys) = downs(map, seed);
    (
        Hills::new(&raised(map, grounds, seed), &lowered, &downs).with_slipped(&slipped),
        valleys,
    )
}

/// The lowered tiles of `map` that have slipped: of a kind whose cliff can slip (`Slips`), and either touching the sea
/// or touching one that does, so they are connected to the sea. A lowered tile of such a kind that is not connected to
/// the sea is a hollow as any other. Slipped ground stands metres over the sea and cannot fill (`TileMap::marked`
/// lets the person lower it there and nowhere else beside water).
pub(super) fn slipped(map: &TileMap) -> BTreeSet<Hex> {
    let can_slip = |hex: Hex| {
        map.tile_at(hex)
            .is_some_and(|tile| tile.lift == Some(Lift::Lowered) && tile.kind.slips().is_some())
    };
    let mut slipped = BTreeSet::new();
    let mut waiting: VecDeque<Hex> = map
        .lifted()
        .map(|(hex, _)| hex)
        .filter(|hex| {
            can_slip(*hex)
                && hex
                    .neighbours()
                    .into_iter()
                    .any(|beside| is_sea(map, beside))
        })
        .collect();
    while let Some(hex) = waiting.pop_front() {
        if !slipped.insert(hex) {
            continue;
        }
        waiting.extend(
            hex.neighbours()
                .into_iter()
                .filter(|beside| can_slip(*beside) && !slipped.contains(beside)),
        );
    }
    slipped
}

/// The downs of a kind, if it stands as downs.
fn downs_of(kind: TileKind) -> Option<Downs> {
    match rules(kind).role {
        Role::Ground(land) => land.downs,
        Role::OpenWater(_) | Role::Pool(_) | Role::Line(_) => None,
    }
}

/// Whether the tile at `hex` of `map` is a raised tile of a kind that stands as downs, and its downs if so.
fn down_at(map: &TileMap, hex: Hex) -> Option<Downs> {
    map.tile_at(hex)
        .filter(|tile| tile.lift == Some(Lift::Raised))
        .and_then(|tile| downs_of(tile.kind))
}

/// Whether the tile at `hex` of `map` is the sea.
fn is_sea(map: &TileMap, hex: Hex) -> bool {
    map.kind_at(hex).is_some_and(TileKind::is_sea)
}

/// The hills of `map` and the amplitude of each: the tiles with a height, at that height, and every other raised tile
/// but those of a kind that stands as downs.
pub(super) fn raised(map: &TileMap, grounds: &Grounds, seed: u64) -> Vec<Hill> {
    let measured: BTreeMap<Hex, f64> = map
        .heights()
        .filter(|(hex, _)| {
            down_at(map, *hex).is_none() && map.kind_at(*hex).is_some_and(|kind| !kind.is_water())
        })
        .collect();
    let given = measured
        .iter()
        .filter(|(_, metres)| **metres > 0.0)
        .map(|(hex, amplitude)| Hill {
            hex: *hex,
            amplitude: *amplitude,
        });
    map.lifted()
        .filter(|(hex, lift)| {
            *lift == Lift::Raised && down_at(map, *hex).is_none() && !measured.contains_key(hex)
        })
        .map(|(hex, _)| {
            let rises: Vec<f64> = (0..6)
                .filter_map(|corner| grounds.ground(hex, corner))
                .map(|ground| match rules(ground).role {
                    Role::Ground(land) => land.rise,
                    // The ground of a sixth is land or open water, and a hex that is not
                    // water has land in every sixth.
                    Role::OpenWater(_) | Role::Pool(_) | Role::Line(_) => 0.0,
                })
                .collect();
            let mean = rises.iter().sum::<f64>() / rises.len() as f64;
            let unit = cell_unit(seed, i64::from(hex.q), i64::from(hex.r), SALT_HILL);
            Hill {
                hex,
                amplitude: mean * (LOWEST_FACTOR + (HIGHEST_FACTOR - LOWEST_FACTOR) * unit),
            }
        })
        .chain(given)
        .collect()
}

/// The downs of `map`: every raised tile of a kind that stands as downs, and every valley tile between them
/// (`valleys`), with how high the down stands there over the kind's level, and every place beside one that is the
/// sea or off the map, with the mean of those of its neighbours; and the valleys cut into it.
///
/// A raised tile stands `rise_per_ring` metres for each ring of hexes from it to the nearest tile that is
/// on the map and is neither such a raised tile, a valley nor the sea (`ring`), at most `highest`: so it is no spike,
/// as a hill of the full height on one tile would be, and a down rises over a scarp of rings to its top.
/// The sea and the rim do not count as an edge: at the sea the cliff cuts the down off at its full height
/// (`height/cliff.rs`), and past the rim the land runs on. Nor does a valley: it is cut into the down, which runs on
/// over it at its own height (`height/cuts.rs`), so the brow beside a valley stands as high as the down there. The
/// places beside it in the sea and off the map carry the down on to the shore and to the rim, which a hill's kernel
/// would let fall over the last half tile; their own ground is never the down's, so nothing stands on them.
pub(super) fn downs(map: &TileMap, seed: u64) -> (Vec<Hill>, Vec<Valley>) {
    let members: BTreeMap<Hex, Downs> = map
        .lifted()
        .filter_map(|(hex, _)| down_at(map, hex).map(|downs| (hex, downs)))
        .collect();
    if members.is_empty() {
        return (Vec::new(), Vec::new());
    }
    let valley_tiles: BTreeSet<Hex> = map
        .tiles()
        .map(|(hex, _)| hex)
        .filter(|hex| valleys::is_valley(map, *hex, &members))
        .collect();
    // a valley stands as the down it is cut into
    let standing: BTreeMap<Hex, Downs> = members
        .iter()
        .map(|(hex, downs)| (*hex, *downs))
        .chain(valley_tiles.iter().filter_map(|hex| {
            map.kind_at(*hex)
                .and_then(downs_of)
                .map(|downs| (*hex, downs))
        }))
        .collect();
    let rings = rings(map, &standing);
    let amplitudes: BTreeMap<Hex, f64> = standing
        .iter()
        .map(|(hex, downs)| {
            let amplitude = rings.get(hex).map_or(downs.highest, |ring| {
                (downs.rise_per_ring * f64::from(*ring)).min(downs.highest)
            });
            (*hex, amplitude)
        })
        .collect();
    let valleys = valleys::find(
        map,
        &members,
        &valley_tiles,
        &amplitudes,
        |hex| is_sea(map, hex),
        seed,
    );
    let mut beside: BTreeMap<Hex, (f64, usize)> = BTreeMap::new();
    for (hex, amplitude) in &amplitudes {
        for neighbour in hex.neighbours() {
            if map.tile_at(neighbour).is_none() || is_sea(map, neighbour) {
                let (sum, count) = beside.entry(neighbour).or_insert((0.0, 0));
                *sum += amplitude;
                *count += 1;
            }
        }
    }
    let hills = amplitudes
        .into_iter()
        .chain(
            beside
                .into_iter()
                .map(|(hex, (sum, count))| (hex, sum / count as f64)),
        )
        .map(|(hex, amplitude)| Hill { hex, amplitude })
        .collect();
    (hills, valleys)
}

/// How many rings each tile of the downs `members` (raised tiles and valleys) lies from the nearest tile of `map`
/// that is neither one of them nor the sea: 1 beside such a tile. A tile no such tile can be reached from (a down
/// with only the sea and the rim round it) has none.
fn rings(map: &TileMap, members: &BTreeMap<Hex, Downs>) -> BTreeMap<Hex, u32> {
    let mut rings: BTreeMap<Hex, u32> = BTreeMap::new();
    let mut queue: VecDeque<Hex> = VecDeque::new();
    for hex in members.keys() {
        let at_an_edge = hex.neighbours().into_iter().any(|neighbour| {
            map.tile_at(neighbour).is_some()
                && !members.contains_key(&neighbour)
                && !is_sea(map, neighbour)
        });
        if at_an_edge {
            rings.insert(*hex, 1);
            queue.push_back(*hex);
        }
    }
    while let Some(hex) = queue.pop_front() {
        let ring = rings[&hex];
        for neighbour in hex.neighbours() {
            if members.contains_key(&neighbour) && !rings.contains_key(&neighbour) {
                rings.insert(neighbour, ring + 1);
                queue.push_back(neighbour);
            }
        }
    }
    rings
}
