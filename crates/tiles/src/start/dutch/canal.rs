//! The canal: one straight line of tiles along a hex axis, from the north rim
//! down through the large polder, through the river dike, to the river. It is
//! the only break in the dike (the canal tile takes the dike tile's place), so a
//! candidate is only taken if it leaves every piece of the dike a dike. The
//! seed shuffles the candidates (a starting column, and which of the two axes
//! that lead toward the river) and the first that fits is laid; a map where
//! none fits has no canal.

use crate::hex::Hex;
use crate::kinds::TileKind;

use super::super::axis::Axis;
use super::super::canvas::Canvas;
use super::super::frame::{Frame, Side};
use super::super::noise::Dice;
use super::belts::Belts;
use super::dikes::Dikes;
use super::places::{LakeSize, Place, Placer};
use super::river::River;

const SALT_CANAL: u64 = 0x43414E4C;

/// The fewest tiles of a canal.
const MIN_TILES: usize = 6;
/// How far the canal keeps from the wood belt and from the sand country, in tile units.
const CLEARANCE: f64 = 0.8;

/// A canal and the axis it runs along.
#[derive(Clone, Debug)]
pub(super) struct Canal {
    pub(super) tiles: Vec<Hex>,
    pub(super) axis: Axis,
}

/// The canal, and the peat lake that still fits beside it: the lake is the one
/// place that can leave no room for a canal, so the canals that are possible are
/// tried in the seed's order and the first that leaves room for the biggest lake
/// is the one laid, and failing the biggest, the first that leaves room for a
/// smaller one (the lake is the same, its ring of hay land is smaller); if none,
/// the first canal alone, or the lake alone when there is no canal.
pub(super) fn plan(
    frame: &Frame,
    belts: &Belts,
    river: &River,
    dikes: &Dikes,
    placer: &mut Placer,
    seed: u64,
) -> (Option<Canal>, Option<Place>) {
    let candidates = candidates(frame, belts, river, dikes, seed);
    for canal in &candidates {
        for size in [LakeSize::Biggest, LakeSize::Any] {
            let mut trial = placer.clone();
            trial.keep_clear(&canal.tiles, 0.0);
            if let Some(lake) = trial.peat_lake(size) {
                *placer = trial;
                return (Some(canal.clone()), Some(lake));
            }
        }
    }
    match candidates.into_iter().next() {
        Some(canal) => {
            placer.keep_clear(&canal.tiles, 0.0);
            (Some(canal), None)
        }
        None => (None, placer.peat_lake(LakeSize::Any)),
    }
}

/// Every canal that fits, in the seed's order, those that run from the rim first.
fn candidates(frame: &Frame, belts: &Belts, river: &River, dikes: &Dikes, seed: u64) -> Vec<Canal> {
    let side = Side::North;
    let row = frame.rim_row(side);
    let mut starts: Vec<(i32, usize)> = (0..frame.columns())
        .flat_map(|column| {
            frame
                .toward_river(side)
                .map(|direction| (column, direction))
        })
        .collect();
    Dice::new(seed, SALT_CANAL).shuffle(&mut starts);
    let mut canals: Vec<(bool, Canal)> = starts
        .into_iter()
        .filter_map(|(column, direction)| {
            let start = frame.cell(column, row);
            let tiles = walk(frame, belts, river, start, direction)?;
            dikes.survives(&tiles).then(|| {
                (
                    tiles[0] == start,
                    Canal {
                        tiles,
                        axis: Axis::of_direction(direction),
                    },
                )
            })
        })
        .collect();
    // A stable sort: the seed's order stands among those that start at the rim.
    canals.sort_by_key(|(from_rim, _)| !from_rim);
    canals.into_iter().map(|(_, canal)| canal).collect()
}

/// The tiles from `start` in `direction` to the last one before the river, and
/// of those the end that lies in the polder: a canal that would leave it (into
/// the wood belt, or the sand country) begins where it comes in. `None` if the
/// way does not reach the river or what is left is too short.
fn walk(
    frame: &Frame,
    belts: &Belts,
    river: &River,
    start: Hex,
    direction: usize,
) -> Option<Vec<Hex>> {
    let mut tiles = vec![start];
    loop {
        let last = *tiles.last().expect("the canal has its start");
        let next = last.neighbour(direction);
        if !frame.contains(next) {
            return None;
        }
        if river.is_water(frame.site(next)) {
            break;
        }
        tiles.push(next);
    }
    let in_polder = |hex: &Hex| {
        let site = frame.site(*hex);
        site.x >= belts.wood_end + CLEARANCE && site.x <= belts.sand_start - CLEARANCE
    };
    let from = tiles
        .iter()
        .rposition(|hex| !in_polder(hex))
        .map_or(0, |index| index + 1);
    let kept = tiles.split_off(from);
    (kept.len() >= MIN_TILES).then_some(kept)
}

pub(super) fn paint(canvas: &mut Canvas, canals: &[Canal]) {
    for hex in canals.iter().flat_map(|canal| &canal.tiles) {
        canvas.claim(*hex, TileKind::Canal);
    }
}
