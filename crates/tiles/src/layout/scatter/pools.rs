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
use crate::layout::ponds::{lobed, long, Pool};
use crate::parallel::in_parallel;
use crate::point::{smoothstep, Point};

use super::grid::{candidate, columns, roll, size, turns, width};
use super::nearby::Nearby;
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

/// A pool that may be made, found without the paths: it is made when it is clear of them, and
/// one along a trough also when it is `gap` metres clear of the pools of its kind made before it.
/// The candidates do not change with the ways drawn, so a layout keeps them for the next one.
#[derive(Debug, Clone)]
pub(crate) struct Candidate {
    pool: Pool,
    gap: Option<f64>,
}

/// The pools: of the `candidates` (`candidates`), in their order, those clear of the paths, and
/// along a trough also clear of the pools made before them.
pub(super) fn build(candidates: &[Candidate], nearby: &Nearby) -> Vec<Pool> {
    let mut pools: Vec<Pool> = Vec::new();
    for candidate in candidates {
        let pool = &candidate.pool;
        if !nearby.path_clear_by(pool.centre, PATH_CLEARANCE + pool.radius) {
            continue;
        }
        if let Some(gap) = candidate.gap {
            let clear_of_pools = pools.iter().all(|other| {
                other.source != pool.source
                    || other.centre.distance(pool.centre) >= other.radius + pool.radius + gap
            });
            if !clear_of_pools {
                continue;
            }
        }
        pools.push(pool.clone());
    }
    pools
}

/// Every pool that may be made, in the order they are made, as if there were no path.
pub(super) fn candidates(world: &World, nearby: &Nearby) -> Vec<Candidate> {
    let mut pools: Vec<Candidate> = Vec::new();
    for kind in TileKind::ALL {
        let Some(pool_rules) = rules(kind).pools else {
            continue;
        };
        let swales = match rules(kind).role {
            Role::Ground(land) => land.swales,
            Role::OpenWater(_) | Role::Pool(_) | Role::Line(_) => None,
        };
        let troughs = pool_rules.troughs.zip(swales);
        // Where a kind has no region there is no patch for a pool's middle to be in.
        if !world.regions.iter().any(|region| region.ground == kind) {
            continue;
        }
        // The cells in a patch of the kind within reach of open water, with the roll that orders them.
        // A column of cells at a time, on every core, and the columns joined in their order.
        let columns = columns(world.bounds, pool_rules.cell);
        let found = in_parallel(&columns, |(across, ups)| {
            let mut round: Vec<Candidate> = Vec::new();
            let mut by_a_trough: Vec<(f64, i64, i64)> = Vec::new();
            for up in ups.clone() {
                let across = *across;
                let roll = roll(world.seed, across, up);
                let point = candidate(world.seed, across, up, pool_rules.cell, 1.0);
                if let Some((_, swales)) = troughs {
                    // Only a cell in a patch, or one that is rolled for a round pool, can come
                    // to anything: the nearest shore is looked for after these.
                    let in_patch = is_in_patch(point, kind, nearby);
                    if !in_patch && roll >= pool_rules.chance {
                        continue;
                    }
                    if world.surface.has_swales_near(point, swales) {
                        if in_patch {
                            by_a_trough.push((roll, across, up));
                        }
                        continue;
                    }
                }
                if roll >= pool_rules.chance {
                    continue;
                }
                let radius = size(world.seed, across, up, pool_rules.radius);
                let lobes = pool_rules
                    .lobes
                    .map(|depth| (depth, turns(world.seed, across, up)));
                let pool = lobed(kind, point, radius, lobes, world.warp);
                if !is_placeable(&pool, kind, nearby) {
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
                    round.push(Candidate { pool, gap: None });
                }
            }
            (round, by_a_trough)
        });
        let mut by_a_trough: Vec<(f64, i64, i64)> = Vec::new();
        for (round, along_a_trough) in found {
            pools.extend(round);
            by_a_trough.extend(along_a_trough);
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
                if is_placeable(&pool, kind, nearby)
                    && is_inside_patch(&pool, kind, nearby)
                    && is_level(&pool, world.surface)
                {
                    pools.push(Candidate {
                        pool,
                        gap: Some(troughs.gap),
                    });
                }
            }
        }
    }
    pools
}

/// Whether `point` is in a region of `kind`.
fn is_in_patch(point: Point, kind: TileKind, nearby: &Nearby) -> bool {
    nearby.patches.holding_of(kind, point).next().is_some()
}

/// Whether every point of the outline of `pool` is in the one region of `kind`
/// that its middle is in: wholly inside its patch.
fn is_inside_patch(pool: &Pool, kind: TileKind, nearby: &Nearby) -> bool {
    nearby
        .patches
        .holding_of(kind, pool.centre)
        .next()
        .is_some_and(|held| pool.outline.iter().all(|point| held.holds(*point)))
}

/// Whether the ground under `pool` is level: no point of its outline is more
/// than `LEVEL` higher or lower than its middle.
fn is_level(pool: &Pool, surface: &Surface) -> bool {
    let middle = surface.height_near(pool.centre);
    pool.outline
        .iter()
        .all(|point| (surface.height_near(*point) - middle).abs() <= LEVEL)
}

/// Whether `pool` lies inside a region of `kind`, clear of the lines and the ponds (and the paths
/// are looked at in `build`).
fn is_placeable(pool: &Pool, kind: TileKind, nearby: &Nearby) -> bool {
    if !is_in_patch(pool.centre, kind, nearby) {
        return false;
    }
    let mut clear = true;
    nearby.lines_near(pool.centre, pool.radius, |line, distance| {
        clear &= distance >= line.width / 2.0 + pool.radius;
    });
    nearby
        .ponds
        .near(pool.centre, pool.radius, |_, distance, radius| {
            clear &= distance >= radius + pool.radius;
        });
    clear
}
