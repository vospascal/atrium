//! Trees, by the rules of the kind each region is: a wood is thick, an orchard
//! stands in rows, a bog has a few stunted ones.
//!
//! A candidate is kept when it is inside a region of a kind that has trees,
//! clear of the path, the lines and every pool, and its crown does not reach
//! over water. How deep it stands inside its patch, the distance to the nearest
//! chain of its ground and not the rim, decides whether it is scrub, plain or in
//! the core, and whether the kind has trees there at all (a heath's grow only
//! round its edge).
//!
//! A wood on a creek's shore (`height/tidal.rs`: a shore of the sea sheltered from the open sea, as a ria's creeks
//! are) comes down to the high-water line: the row of its trees along the shore stands at the lip of the bank and
//! their crowns hang over the water, as the oaks along the creeks of the Helford and the Fal do, with no scrub and
//! no alders at its edge (alders do not stand in salt water). Near the creek it is a low wood of oak (`species.rs`,
//! `Species::of_a_creek_wood`). On an open coast the waves and the salt wind keep a wood back, and up a river, in
//! fresh water, a wood has its alders.

use std::ops::RangeInclusive;

use crate::kinds::{rules, TileKind, TreeRules};
use crate::layout::index::Discs;
use crate::layout::ponds::Pool;
use crate::parallel::in_parallel;
use crate::point::{smoothstep, Point};

use super::grid::{candidate, columns, present, size};
use super::nearby::Nearby;
use super::water::Water;
use super::World;

/// How far a tree keeps from the path, water and pools, beyond the edge of it, in metres.
const CLEARANCE: f64 = 2.5;
/// How far past the edge of water a crown stays, in metres: the trunk stands
/// this and the crown's radius from the edge, so no crown reaches over water.
const CROWN_CLEARANCE: f64 = 1.0;
/// How far a tree keeps from a line the path may walk along (a dike, a lane),
/// beyond the edge of it, in metres.
const WALKABLE_CLEARANCE: f64 = 1.0;

/// How much of a tree's height a scrub tree has: its crown is half, and it is a
/// bush beside a tree.
const SCRUB_HEIGHT: f64 = 0.4;

/// How far a trunk of a wood stands from a creek's shore at the least, in metres: its foot on the bank over the
/// high-water line, its crown free to hang over the water. By eye: the oaks of a Cornish creek root at the top of
/// the bank, the tide coming to their feet.
const TRUNK_CLEARANCE_AT_THE_TIDE: f64 = 1.0;
/// How far from a creek's shore a wood is the low oak wood of its banks, in metres, fading out over its last
/// half: the wooded sides of the valley the creek runs in. By eye, four hexes.
const CREEK_WOOD: f64 = 120.0;
/// How tall the trees of a wood are at a creek's shore, as a share of the wood's: the oaks of the creeks' banks are
/// old coppice, kept low and bent by the wind off the water. By eye.
const CREEK_WOOD_HEIGHT: f64 = 0.65;

/// Where in its patch a tree stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum TreeClass {
    /// Near the edge of the patch, in a kind that has scrub there: half a crown.
    Scrub,
    Plain,
    /// Deep in the patch, in a kind that has a core: a larger crown.
    Core,
    /// In the row along a planted line.
    Row,
}

#[derive(Debug)]
pub(crate) struct Tree {
    pub(crate) point: Point,
    pub(crate) radius: f64,
    /// How tall it stands above the ground at its foot, in metres.
    pub(crate) height: f64,
    pub(crate) class: TreeClass,
    /// The kind of land it grows in, which says what tree it is (`StandingTree`'s growth).
    pub(crate) kind: TileKind,
    /// How far it is in the oak wood of a creek's banks, from 0 to 1: all of it by a creek's shore, none from
    /// `CREEK_WOOD` metres off one on, and none for a tree that is not a wood's.
    pub(crate) by_the_tide: f64,
}

pub(super) fn build(world: &World, nearby: &Nearby, pools: &[Pool], water: &Water) -> Vec<Tree> {
    let wet = Discs::new(
        world.bounds,
        world
            .ponds
            .iter()
            .chain(pools)
            .map(|pool| (pool.centre, pool.radius)),
    );
    // A column of the cells of a kind is a job, on every core. The jobs are in the order the
    // trees come out in, kind by kind and column by column, and so are their results.
    let mut jobs: Vec<(TileKind, TreeRules, (i64, RangeInclusive<i64>))> = Vec::new();
    for kind in TileKind::ALL {
        let Some(tree_rules) = rules(kind).trees else {
            continue;
        };
        if !world.regions.iter().any(|region| region.ground == kind) {
            continue;
        }
        for (across, ups) in columns(world.bounds, tree_rules.cell) {
            jobs.push((kind, tree_rules, (across, ups)));
        }
    }
    in_parallel(&jobs, |(kind, tree_rules, column)| {
        grow(world, nearby, &wet, water, *kind, *tree_rules, column)
    })
    .into_iter()
    .flatten()
    .collect()
}

/// The trees of one kind in its regions, in one column of its cells.
fn grow(
    world: &World,
    nearby: &Nearby,
    wet: &Discs,
    water: &Water,
    kind: TileKind,
    tree_rules: TreeRules,
    (across, ups): &(i64, RangeInclusive<i64>),
) -> Vec<Tree> {
    let mut trees = Vec::new();
    for up in ups.clone() {
        let across = *across;
        if !present(world.seed, across, up, tree_rules.chance) {
            continue;
        }
        let point = candidate(world.seed, across, up, tree_rules.cell, tree_rules.jitter);
        // The height comes from the same cell value as the crown: big is tall.
        let crown = size(world.seed, across, up, tree_rules.radius);
        let tall = size(world.seed, across, up, tree_rules.height);
        if world.surface.ground(point) != Some(kind) {
            continue;
        }
        // a wood near a creek's shore: how far from it, and how far in the creek's oak wood
        let from_the_tide = if hangs_over_the_tide(kind) {
            world
                .surface
                .distance_to_a_wood_s_sheltered_shore(point, CREEK_WOOD)
        } else {
            CREEK_WOOD
        };
        let point = to_the_lip(world, point, from_the_tide, crown, tree_rules.cell);
        if world.surface.ground(point) != Some(kind) || is_cleared(point, nearby, wet) {
            continue;
        }
        let depth = world.surface.depth(point, kind);
        if tree_rules.fringe.is_some_and(|fringe| depth > fringe) {
            continue;
        }
        let by_the_tide = 1.0 - smoothstep(0.5 * CREEK_WOOD, CREEK_WOOD, from_the_tide);
        let tall = tall * (1.0 - (1.0 - CREEK_WOOD_HEIGHT) * by_the_tide);
        // on a creek's shore the wood's edge is its trees, not scrub: the row along it, drawn to its lip
        let at_the_tide = from_the_tide < TRUNK_CLEARANCE_AT_THE_TIDE + tree_rules.cell;
        let (class, radius, height) = if depth < tree_rules.scrub && !at_the_tide {
            (TreeClass::Scrub, crown / 2.0, tall * SCRUB_HEIGHT)
        } else if let Some(core) = tree_rules.core.filter(|core| depth >= core.from) {
            (TreeClass::Core, crown * core.scale, tall * core.scale)
        } else {
            (TreeClass::Plain, crown, tall)
        };
        let tidal_clearance = if hangs_over_the_tide(kind) {
            TRUNK_CLEARANCE_AT_THE_TIDE
        } else {
            radius + CROWN_CLEARANCE
        };
        if water.comes_within_past_the_tide(point, radius + CROWN_CLEARANCE, tidal_clearance) {
            continue;
        }
        trees.push(Tree {
            point,
            radius,
            height,
            class,
            kind,
            by_the_tide,
        });
    }
    trees
}

/// Where a wood's tree at `point`, `from_the_tide` metres from a creek's shore, stands: a tree of the row of cells
/// along the shore is drawn to the lip of the bank, between `TRUNK_CLEARANCE_AT_THE_TIDE` from the high-water line
/// and half its `crown`'s radius further in, as far in that span as it was in its cell, so its crown hangs over the
/// water by at least half its radius less a metre; any other stands where it is.
fn to_the_lip(world: &World, point: Point, from_the_tide: f64, crown: f64, cell: f64) -> Point {
    let in_the_row = from_the_tide - TRUNK_CLEARANCE_AT_THE_TIDE;
    if !(0.0..cell).contains(&in_the_row) {
        return point;
    }
    let to = TRUNK_CLEARANCE_AT_THE_TIDE + in_the_row / cell * 0.5 * crown;
    // down the way the distance to the shore falls, from how it changes half a metre to each side: twice, as
    // the way bends where the shore does
    const STEP: f64 = 0.5;
    let far = |at: Point| {
        world
            .surface
            .distance_to_a_wood_s_sheltered_shore(at, 2.0 * cell)
    };
    let (mut at, mut from) = (point, from_the_tide);
    for _ in 0..2 {
        let away = Point::new(
            far(at + Point::new(STEP, 0.0)) - far(at - Point::new(STEP, 0.0)),
            far(at + Point::new(0.0, STEP)) - far(at - Point::new(0.0, STEP)),
        );
        let length = away.length();
        if length < 1e-9 {
            break;
        }
        at = at - away * ((from - to) / length);
        from = far(at);
    }
    at
}

/// Whether the trees of `kind` come down to a creek's shore and hang over the water: a wood's. A carr is alder, a
/// wood of fresh water; the trees of an orchard, a heath and a bog keep back from any water.
pub(crate) fn hangs_over_the_tide(kind: TileKind) -> bool {
    kind == TileKind::Wood
}

/// Whether `point` is on something a tree may not grow on or beside: the path, a line, or one of
/// the `wet` discs of the ponds and the pools.
fn is_cleared(point: Point, nearby: &Nearby, wet: &Discs) -> bool {
    if nearby.path_within(point, CLEARANCE) {
        return true;
    }
    let mut near_line = false;
    nearby.lines_near(
        point,
        CLEARANCE.max(WALKABLE_CLEARANCE),
        |line, distance| {
            let clearance = if line.family.is_walkable() {
                WALKABLE_CLEARANCE
            } else {
                CLEARANCE
            };
            near_line |= distance <= line.width / 2.0 + clearance;
        },
    );
    if near_line {
        return true;
    }
    let mut near_pool = false;
    wet.near(point, CLEARANCE, |_, distance, radius| {
        near_pool |= distance <= radius + CLEARANCE;
    });
    near_pool
}
