//! Trees, by the rules of the kind each region is: a wood is thick, an orchard
//! stands in rows, a bog has a few stunted ones.
//!
//! A candidate is kept when it is inside a region of a kind that has trees,
//! clear of the path, the lines and every pool, and its crown does not reach
//! over water. How deep it stands inside its patch, the distance to the nearest
//! chain of its ground and not the rim, decides whether it is scrub, plain or in
//! the core, and whether the kind has trees there at all (a heath's grow only
//! round its edge).

use std::ops::RangeInclusive;

use crate::kinds::{rules, TileKind, TreeRules};
use crate::layout::index::Discs;
use crate::layout::ponds::Pool;
use crate::parallel::in_parallel;
use crate::point::Point;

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
        if world.surface.ground(point) != Some(kind) || is_cleared(point, nearby, wet) {
            continue;
        }
        let depth = world.surface.depth(point, kind);
        if tree_rules.fringe.is_some_and(|fringe| depth > fringe) {
            continue;
        }
        let (class, radius, height) = if depth < tree_rules.scrub {
            (TreeClass::Scrub, crown / 2.0, tall * SCRUB_HEIGHT)
        } else if let Some(core) = tree_rules.core.filter(|core| depth >= core.from) {
            (TreeClass::Core, crown * core.scale, tall * core.scale)
        } else {
            (TreeClass::Plain, crown, tall)
        };
        if water.comes_within(point, radius + CROWN_CLEARANCE) {
            continue;
        }
        trees.push(Tree {
            point,
            radius,
            height,
            class,
            kind,
        });
    }
    trees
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
