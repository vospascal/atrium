//! Drifts of heather on a heath: where the ling grows, with dry grass and sand between, as Pascal's
//! `docs/sketches/open-heide-tile.png` and his photographs of Dutch heaths have it.
//!
//! A drift may stand in each cell of a world-fixed grid, an ellipse with its size and its turn from the
//! cell's hash, so what grows does not depend on which cells a map covers. Neighbours overlap and merge into
//! the irregular patches of the photographs. A drift is kept where its middle and its edge are on the heath
//! and off the water; one that reaches off it is tried smaller. All the numbers are by eye.

use crate::drift::Drift;
use crate::kinds::TileKind;
use crate::point::Point;
use crate::random::cell_unit;

use super::grid::{candidate, cells, present, size, width};
use super::nearby::Nearby;
use super::World;

/// The side of a cell of the grid, in metres.
const CELL: f64 = 8.0;
/// The chance a cell has a drift.
const CHANCE: f64 = 0.8;
/// The half length and the half width of a drift, in metres.
const HALF_LENGTH: (f64, f64) = (3.0, 8.0);
const HALF_WIDTH: (f64, f64) = (1.5, 3.5);
/// How far a drift's long way may turn from east to west, either way, in radians: the drifts lie along the
/// slope in Pascal's tile, and a heath's slopes are mostly long ridges here.
const MOST_TURN: f64 = 0.45;
/// A drift is one to this many lobes: the first its own ellipse, each other one smaller, from this share to
/// that of it, its middle out on the first's edge by this share of the way, turned from it by up to this,
/// either way, in radians; so a drift's outline is irregular, as the photographs' patches are.
const MOST_LOBES: f64 = 3.0;
const LOBE_SIZE: (f64, f64) = (0.4, 0.75);
const LOBE_OUT: f64 = 0.8;
const LOBE_TURN: f64 = 0.7;
/// The sizes a drift is tried at, its own first, until it fits on the heath.
const TRIED: [f64; 3] = [1.0, 0.7, 0.45];

/// The salts that make the drifts' values apart from the trees' and the pools' of the same cells.
const SALT_HEATHER: u64 = 0x6865_6174_0001;
const SALT_TURN: u64 = 0x6865_6174_0002;
const SALT_LOBES: u64 = 0x6865_6174_0003;

pub(super) fn build(world: &World, nearby: &Nearby) -> Vec<Drift> {
    if !world
        .regions
        .iter()
        .any(|region| region.ground == TileKind::Heath)
    {
        return Vec::new();
    }
    let seed = world.seed ^ SALT_HEATHER;
    let mut drifts = Vec::new();
    for (across, up) in cells(world.bounds, CELL) {
        if !present(seed, across, up, CHANCE) {
            continue;
        }
        let middle = candidate(seed, across, up, CELL, 1.0);
        if world.surface.ground(middle) != Some(TileKind::Heath) {
            continue;
        }
        let half_length = size(seed, across, up, HALF_LENGTH);
        let half_width = width(seed, across, up, HALF_WIDTH).min(half_length);
        let turn = (cell_unit(seed, across, up, SALT_TURN) - 0.5) * 2.0 * MOST_TURN;
        let first = Drift::new(middle.x, middle.y, half_length, half_width, turn);
        let lobes = 1 + (cell_unit(seed, across, up, SALT_LOBES) * MOST_LOBES) as u64;
        for lobe in 0..lobes {
            let drift = if lobe == 0 {
                first
            } else {
                // the lobe's own numbers, from the cell's hash with the lobe in the salt
                let unit = |which: u64| cell_unit(seed, across, up, SALT_LOBES + 16 * lobe + which);
                let (east, north) = first.edge_point(unit(1) * std::f64::consts::TAU, LOBE_OUT);
                let share = LOBE_SIZE.0 + (LOBE_SIZE.1 - LOBE_SIZE.0) * unit(2);
                let lobe_turn = turn + (unit(3) - 0.5) * 2.0 * LOBE_TURN;
                Drift::new(
                    east,
                    north,
                    half_length * share,
                    half_width * share,
                    lobe_turn,
                )
            };
            if let Some(fitted) = TRIED
                .into_iter()
                .map(|share| drift.scaled(share))
                .find(|tried| fits(world, nearby, tried))
            {
                drifts.push(fitted);
            }
        }
    }
    drifts
}

/// Whether `drift` lies on the heath and off the water: its edge at eight places and halfway out at four.
fn fits(world: &World, nearby: &Nearby, drift: &Drift) -> bool {
    let places = (0..8)
        .map(|step| (step, 1.0))
        .chain((0..8).step_by(2).map(|step| (step, 0.5)));
    for (step, share) in places {
        let (east, north) = drift.edge_point(f64::from(step) * std::f64::consts::FRAC_PI_4, share);
        let point = Point::new(east, north);
        if world.surface.ground(point) != Some(TileKind::Heath) {
            return false;
        }
        let mut in_water = false;
        nearby.lines_near(point, 0.0, |line, distance| {
            in_water |= line.family.is_water() && distance <= line.width / 2.0;
        });
        if in_water {
            return false;
        }
    }
    true
}
