//! The river dikes. A dike is a *chain* of tiles, one per bank, that follows the
//! line which lies a fixed way back from the river bank: from the high ground of
//! the dunes (north bank, where it is the marsh's dike) or of the wood belt
//! (south bank) to where the sand country begins, which has no dikes. The line
//! is traced as the hexes it passes through, then thinned so that no three tiles
//! of the chain touch each other. A band of tiles at a distance from the river,
//! as the first trial made it, came out as fragments (see the README).
//!
//! Between the dike and the river lies the foreland, wet: damp meadow and
//! pasture, and on the north bank of the mouth the salt marsh. It is found by
//! flooding from the water up to the chain, not by a distance, so that it is
//! exactly the land on the river's side of the dike.

use std::collections::{BTreeSet, VecDeque};

use crate::hex::Hex;
use crate::kinds::{rules, Role, TileKind};

use super::super::canvas::Canvas;
use super::super::frame::{Frame, Side, Site};
use super::super::noise::field;
use super::belts::Belts;
use super::marsh::Marsh;
use super::river::River;

const SALT_FORELAND: u64 = 0x464F5245;

/// How far back from the bank the line of a dike lies inland, in tile units.
pub(super) const SETBACK: f64 = 2.0;
/// The flood that finds the foreland reaches this much past the line, so that
/// a chain tile that wanders off the line is still a wall.
pub(super) const REACH: f64 = 0.55;
/// The step along the river at which the line is traced, in tile units: well
/// under a hex, so that every hex the line passes through is found.
const STEP: f64 = 0.2;
/// The shortest dike worth laying: a shorter one is not a dike.
pub(super) const MIN_TILES: usize = 4;
/// How far the line keeps from the rim, in tile units.
const RIM: f64 = 1.0;

#[derive(Clone, Debug)]
pub(super) struct Dike {
    pub(super) side: Side,
    pub(super) tiles: Vec<Hex>,
    x_from: f64,
    x_to: f64,
}

#[derive(Clone, Debug)]
pub(super) struct Dikes {
    seed: u64,
    marsh: Marsh,
    pub(super) dikes: Vec<Dike>,
}

/// The line of a dike as a distance from the bank at `x`.
fn line_distance(side: Side, marsh: &Marsh, x: f64) -> f64 {
    SETBACK
        + match side {
            Side::North => marsh.setback_at(x),
            Side::South => 0.0,
        }
}

pub(super) fn plan(frame: &Frame, belts: &Belts, river: &River, marsh: &Marsh, seed: u64) -> Dikes {
    let mut dikes = Vec::new();
    for side in Side::BOTH {
        let x_from = match side {
            Side::North => belts.mean_coast() + 2.0,
            Side::South => belts.wood_end,
        };
        let x_to = belts.sand_start;
        let tiles = trace(frame, belts, river, marsh, side, x_from, x_to);
        if tiles.len() >= MIN_TILES {
            dikes.push(Dike {
                side,
                tiles,
                x_from,
                x_to,
            });
        }
    }
    Dikes {
        seed,
        marsh: marsh.clone(),
        dikes,
    }
}

/// The hexes the line passes through, as one chain with no three tiles touching.
fn trace(
    frame: &Frame,
    belts: &Belts,
    river: &River,
    marsh: &Marsh,
    side: Side,
    x_from: f64,
    x_to: f64,
) -> Vec<Hex> {
    let (nearest, farthest) = (RIM, frame.extent_y() - RIM);
    let mut runs: Vec<Vec<Hex>> = vec![Vec::new()];
    let steps = ((x_to - x_from) / STEP).ceil() as usize;
    for step in 0..=steps {
        let x = x_from + step as f64 * STEP;
        let y = river
            .offset_y(side, x, line_distance(side, marsh, x))
            .clamp(nearest, farthest);
        // The north dike starts on the foredune, not on the beach in front of it.
        if side == Side::North && x < belts.coast(y) + 1.6 {
            continue;
        }
        let hex = frame.hex_at(Site::new(x, y));
        if !frame.contains(hex) {
            runs.push(Vec::new());
            continue;
        }
        let run = runs.last_mut().expect("there is always a run");
        match run.last() {
            Some(last) if *last == hex => {}
            Some(last) if last.distance(hex) > 1 => runs.push(vec![hex]),
            _ => run.push(hex),
        }
    }
    let longest = runs.into_iter().max_by_key(Vec::len).unwrap_or_default();
    thin(longest)
}

/// Takes out the middle tile of any three that touch each other, until none do:
/// the chain still runs from end to end, one tile at a time.
fn thin(path: Vec<Hex>) -> Vec<Hex> {
    let mut chain: Vec<Hex> = Vec::with_capacity(path.len());
    for hex in path {
        while chain.len() >= 2 && chain[chain.len() - 2].distance(hex) == 1 {
            chain.pop();
        }
        chain.push(hex);
    }
    chain
}

impl Dikes {
    /// Whether a canal laid over these tiles leaves every dike in whole pieces:
    /// it takes at most three tiles from a dike and every piece left is a dike.
    pub(super) fn survives(&self, canal: &[Hex]) -> bool {
        self.dikes.iter().all(|dike| {
            let broken = |hex: &Hex| canal.contains(hex);
            if dike.tiles.iter().filter(|hex| broken(hex)).count() > 3 {
                return false;
            }
            dike.tiles
                .split(broken)
                .all(|piece| piece.is_empty() || piece.len() >= MIN_TILES)
        })
    }

    pub(super) fn paint(&self, canvas: &mut Canvas) {
        for dike in &self.dikes {
            for hex in &dike.tiles {
                canvas.claim(*hex, TileKind::Dike);
            }
        }
    }

    /// Paints the foreland of every dike: the land between the dike and the river.
    /// Run it after the dike, the canal and the other chains are on the canvas,
    /// which are the walls the flood stops at.
    pub(super) fn paint_forelands(&self, canvas: &mut Canvas, river: &River) {
        let frame = *canvas.frame();
        for dike in &self.dikes {
            let mut seen: BTreeSet<Hex> = BTreeSet::new();
            let mut queue: VecDeque<Hex> = VecDeque::new();
            for hex in frame.hexes() {
                if river.is_water(frame.site(hex)) && seen.insert(hex) {
                    queue.push_back(hex);
                }
            }
            while let Some(hex) = queue.pop_front() {
                for neighbour in hex.neighbours() {
                    if !frame.contains(neighbour) || seen.contains(&neighbour) {
                        continue;
                    }
                    let is_land = canvas.kind(neighbour).is_some_and(|kind| {
                        matches!(rules(kind).role, Role::Ground(_) | Role::Pool(_))
                    });
                    if !is_land || canvas.is_claimed(neighbour) {
                        continue;
                    }
                    let site = frame.site(neighbour);
                    let reach = line_distance(dike.side, &self.marsh, site.x) + REACH;
                    let inside = site.x >= dike.x_from - 0.5
                        && site.x <= dike.x_to + 0.5
                        && river.side_of(site) == dike.side
                        && river.bank_distance(site) < reach;
                    if !inside {
                        continue;
                    }
                    seen.insert(neighbour);
                    queue.push_back(neighbour);
                    if dike.side == Side::North && self.marsh.covers(site.x) {
                        Marsh::paint(canvas, neighbour);
                    } else if field(self.seed, SALT_FORELAND, 4.0, site) > 0.5 {
                        canvas.claim(neighbour, TileKind::Damp);
                    } else {
                        canvas.claim(neighbour, TileKind::Pasture);
                    }
                }
            }
        }
    }
}
