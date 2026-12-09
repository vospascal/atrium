//! Pools by the rules of the kind: the pools of a bog, the puddles of a damp
//! meadow. Each is a warped circle like a pond's, inside a region of its kind.
//!
//! A kind whose pools have a `middle` (a bog) has them in the middle of its
//! patch: the chance of a cell having one is scaled by a smoothstep of how deep
//! the candidate is inside the patch, from nothing at the edge to the full
//! chance at `middle` metres, and a pool lies wholly inside the patch with a
//! metre of ground round it. A damp meadow's puddles lie anywhere.
//!
//! A pool lies level: one that would lie where the ground is not (the height at
//! a point of its outline is more than `LEVEL` from the height at its middle)
//! is not placed.
//!
//! A kind whose ground has swales (a river foreland) has long thin pools, 6 to
//! 14 m by 1.2 to 2 m, within reach of open water, and they are not rolled for:
//! every cell of the patch within reach has a candidate, which moves to the middle
//! of the nearest trough, and the candidates are taken in the order of their cells'
//! hashes. A pool is laid when it lies along its trough, wholly inside its patch,
//! level, where the trough does not bend more than `MOST_TURN` over its length, clear of the path, the lines and the ponds, and `gap` metres clear of
//! every pool laid before it, so the pools of a trough lie a pool and a gap apart
//! (it is the gap, and not a chance, that says how many: a candidate that fails
//! one of these is replaced by the next cell's, which snaps to the same trough).
//! Beyond that reach the kind's pools are round as any other's.

use crate::kinds::{rules, Role, TileKind};
use crate::layout::height::Surface;
use crate::layout::ponds::{circle, long, Pool};
use crate::layout::regions::Region;
use crate::point::{smoothstep, Point};

use super::grid::{candidate, cells, roll, size, width};
use super::World;

/// How far a pool keeps from the path, beyond its own radius, in metres.
const PATH_CLEARANCE: f64 = 2.5;
/// How much ground a pool keeps between its edge and the edge of its patch, in
/// metres, when its kind has pools in the middle of a patch.
const EDGE_GROUND: f64 = 1.0;
/// How much the ground may differ between a pool's middle and any point of its
/// outline, in metres: a pool is level.
const LEVEL: f64 = 0.3;
/// How many times as long as wide a long pool is at the least. The irregularity of its outline
/// widens it by at most 0.4 of its width, so a pool never measures less than three times as long
/// as wide (4.5 / 1.4 = 3.2).
const LONGEST_RATIO: f64 = 4.5;

/// How far, in degrees, the chord of a trough may turn from the way it runs at its middle: a trough
/// that bends more than this where the pool would lie (across a bay, round a spit) has no pool.
const MOST_TURN: f64 = 15.0;

pub(super) fn build(world: &World) -> Vec<Pool> {
    let mut pools: Vec<Pool> = Vec::new();
    for kind in TileKind::ALL {
        let Some(pool_rules) = rules(kind).pools else {
            continue;
        };
        let swales = match rules(kind).role {
            Role::Ground(land) => land.swales,
            Role::OpenWater(_) | Role::Pool(_) | Role::Line(_) => None,
        };
        let troughs = pool_rules.troughs.zip(swales);
        // The cells in a patch of the kind within reach of open water, with the roll that orders them.
        let mut by_a_trough: Vec<(f64, i64, i64)> = Vec::new();
        for (across, up) in cells(world.bounds, pool_rules.cell) {
            let roll = roll(world.seed, across, up);
            let point = candidate(world.seed, across, up, pool_rules.cell, 1.0);
            if let Some((_, swales)) = troughs {
                if world.surface.has_swales_near(point, swales) {
                    if is_in_patch(point, kind, world.regions) {
                        by_a_trough.push((roll, across, up));
                    }
                    continue;
                }
            }
            if roll >= pool_rules.chance {
                continue;
            }
            let radius = size(world.seed, across, up, pool_rules.radius);
            let pool = circle(kind, point, radius, world.warp);
            if !is_placeable(&pool, kind, world) {
                continue;
            }
            if let Some(middle) = pool_rules.middle {
                let depth = world.surface.depth(pool.centre, kind);
                let chance = pool_rules.chance * smoothstep(0.0, middle, depth);
                if roll >= chance || depth < pool.radius + EDGE_GROUND {
                    continue;
                }
            }
            if is_level(&pool, world.surface) {
                pools.push(pool);
            }
        }
        if let Some((troughs, swales)) = troughs {
            by_a_trough.sort_by(|first, second| first.0.total_cmp(&second.0));
            for (_, across, up) in by_a_trough {
                let point = candidate(world.seed, across, up, pool_rules.cell, 1.0);
                let Some(trough) = world.surface.trough_near(point, swales) else {
                    continue;
                };
                let turn = trough.along.x * trough.tangent.x + trough.along.y * trough.tangent.y;
                if turn.abs() < MOST_TURN.to_radians().cos() {
                    continue;
                }
                let thin = width(world.seed, across, up, troughs.width);
                let length = size(world.seed, across, up, troughs.length).max(LONGEST_RATIO * thin);
                let pool = long(kind, trough.middle, length, thin, trough.along, world.warp);
                let clear_of_pools = pools.iter().all(|other| {
                    other.source != kind
                        || other.centre.distance(pool.centre)
                            >= other.radius + pool.radius + troughs.gap
                });
                if clear_of_pools
                    && is_placeable(&pool, kind, world)
                    && is_inside_patch(&pool, kind, world.regions)
                    && is_level(&pool, world.surface)
                {
                    pools.push(pool);
                }
            }
        }
    }
    pools
}

/// Whether `point` is in a region of `kind`.
fn is_in_patch(point: Point, kind: TileKind, regions: &[Region]) -> bool {
    regions
        .iter()
        .any(|region| region.ground == kind && point.inside(&region.rings))
}

/// Whether every point of the outline of `pool` is in the one region of `kind`
/// that its middle is in: wholly inside its patch.
fn is_inside_patch(pool: &Pool, kind: TileKind, regions: &[Region]) -> bool {
    regions
        .iter()
        .find(|region| region.ground == kind && pool.centre.inside(&region.rings))
        .is_some_and(|region| pool.outline.iter().all(|point| point.inside(&region.rings)))
}

/// Whether the ground under `pool` is level: no point of its outline is more
/// than `LEVEL` higher or lower than its middle.
fn is_level(pool: &Pool, surface: &Surface) -> bool {
    let middle = surface.height_near(pool.centre);
    pool.outline
        .iter()
        .all(|point| (surface.height_near(*point) - middle).abs() <= LEVEL)
}

/// Whether `pool` lies inside a region of `kind`, clear of the path, the lines and the ponds.
fn is_placeable(pool: &Pool, kind: TileKind, world: &World) -> bool {
    if !is_in_patch(pool.centre, kind, world.regions) {
        return false;
    }
    let clear_of = |distance: f64, wanted: f64| distance >= wanted;
    let path_clear = world.path.is_none_or(|path| {
        clear_of(
            pool.centre.distance_to_line(&path.line, false),
            PATH_CLEARANCE + pool.radius,
        )
    });
    let lines_clear = world.lines.iter().all(|line| {
        clear_of(
            pool.centre.distance_to_line(&line.points, line.closed),
            line.width / 2.0 + pool.radius,
        )
    });
    let ponds_clear = world
        .ponds
        .iter()
        .all(|pond| clear_of(pool.centre.distance(pond.centre), pond.radius + pool.radius));
    path_clear && lines_clear && ponds_clear
}
