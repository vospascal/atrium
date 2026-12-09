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
//! 14 m by 1.2 to 2 m, within reach of open water: a candidate moves to the
//! middle of the nearest trough and the pool lies along it, parallel to the
//! shore, wholly inside its patch and clear of the other long pools. Beyond that
//! reach the kind's pools are round as any other's.

use crate::kinds::{rules, Role, TileKind};
use crate::layout::height::Surface;
use crate::layout::ponds::{circle, long, Pool};
use crate::layout::regions::Region;
use crate::point::smoothstep;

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
/// How many times as long as wide a long pool is at the least.
const LONGEST_RATIO: f64 = 3.5;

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
        let mut laid: Vec<usize> = Vec::new();
        for (across, up) in cells(world.bounds, pool_rules.cell) {
            let roll = roll(world.seed, across, up);
            let most = troughs.map_or(pool_rules.chance, |(troughs, _)| {
                troughs.chance.max(pool_rules.chance)
            });
            if roll >= most {
                continue;
            }
            let point = candidate(world.seed, across, up, pool_rules.cell, 1.0);
            if let Some((troughs, swales)) = troughs {
                if world.surface.has_swales_near(point, swales) {
                    if roll >= troughs.chance {
                        continue;
                    }
                    let Some(trough) = world.surface.trough_near(point, swales) else {
                        continue;
                    };
                    let thin = width(world.seed, across, up, troughs.width);
                    let length =
                        size(world.seed, across, up, troughs.length).max(LONGEST_RATIO * thin);
                    let pool = long(kind, trough.middle, length, thin, trough.along);
                    let clear_of_long = laid.iter().all(|other| {
                        pools[*other].centre.distance(pool.centre)
                            >= pools[*other].radius + pool.radius
                    });
                    if clear_of_long
                        && is_placeable(&pool, kind, world)
                        && is_inside_patch(&pool, kind, world.regions)
                        && is_level(&pool, world.surface)
                    {
                        laid.push(pools.len());
                        pools.push(pool);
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
    }
    pools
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
    let inside = world
        .regions
        .iter()
        .any(|region| region.ground == kind && pool.centre.inside(&region.rings));
    if !inside {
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
