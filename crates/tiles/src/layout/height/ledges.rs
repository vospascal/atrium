//! Slipped ground: a chalk coast that steps down to the sea in grassy ledges, a landslip coast (Folkestone Warren,
//! Cow Gap: `docs/chalk-coast-figures.md` section 10, `docs/coast-look-references.md` section 5; Pascal 2026-12-19, the
//! ledges sketch `docs/sketches/chalk-ledges-wide.png`).
//!
//! The person asks for it by lowering chalk at the sea (`TileMap::marked`). The lowered tiles of a kind whose cliff can
//! slip (`kinds::Slips`) that are connected to the sea are slipped ground (`layout/lifts.rs`, `slipped`): they take no
//! hollow, and the cliff's one profile over the distance `d` from the sea's shore is replaced by
//!
//! ```text
//! foot       0 ..          the kind's own foot, as it is today (`cliff::with_the_foot_here`)
//! sea cliff  .. 8 m        the kind's face slope
//! steps      x = d - top   a tread rising 1 in 20, then a riser of 5 to 8 m, steps times
//! high cliff               rising on at the riser's slope (less by the wobble, below) to the down
//! ```
//!
//! and the ground is the lower of that and what the ground stands at with no hollow (`cut`): the ledges are a cap on the
//! down, as the cliff is. The steps vary: the start of each riser and each riser's height come from a smooth noise of
//! the seed in world metres, with its own salt for each step, so no two neighbouring steps are alike and a riser's
//! line runs along the shore in arcs and not in a ruler's line. A riser eases in over its first quarter, rises at its
//! steepest (`steepest`, less than `Slips::riser_slope` by what the wobble adds) over its middle half and eases out over its
//! last quarter (`ramp`), so it rounds over at the top and out at the bottom and is steep enough to show as bare chalk
//! over half of its run.
//!
//! Where slipped ground meets ground that is not (the high cliff behind it, plain or raised chalk, a stretch of cliff
//! beside it) it joins it by a scarp of `Slips::join_slope` and no steeper, not by a wall: the slip's flank. The
//! staircase is that of the point's own distance from the shore, on the slipped ground and off it, and off it the cap
//! is no lower than the scarp, which rises from the sea cliff's height at the slipped ground's edge (`cut`: the
//! higher of the two, so nowhere steeper than the steeper of them). So the treads run on a few metres past the edge
//! and end against one scarp, the higher treads a little farther than the lower. A tile counts as the disc round its
//! centre that holds the hex (`RADIUS`) and the cusps between two discs are rounded (`away`): the edge of the slipped
//! ground is one rounded line and not the hexes' zigzag. A cap carried out from each tile's own edge (`min over the
//! tiles of cap + slope * distance`) was tried first: it stood a rib up between every two tiles and cut ground that
//! reaches into the slipped ground into a block of as many faces as it has slipped neighbours.
//!
//! What it reads, for `prints.rs`: the slipped tiles' centres and how far they carry (`reach`), and the sea's shore
//! within `REACH` of the point; both are noted, so an edit moves the ledges only near it.
//!
//! Things that look wrong and are right:
//!
//! - The staircase is capped by the down's height at the point (the cut is a `smooth_min` with it), so on plain chalk of 16 m
//!   the second riser is cut short or missing: the ledges climb only as far as the land does.
//! - Behind a painted strip the ledges stop and the ground rises at the riser's slope to the down, whatever the down: the undercliff
//!   is as wide as it is painted, and the high cliff stands over it.

use crate::hex::RADIUS;
use crate::kinds::{rules, Cliff, Role, Slips, TileKind};
use crate::point::{smooth_min, Point};
use crate::random::value_noise;

use super::cliff;
use super::prints::REACH;
use super::Surface;

/// Tells the wobble of a riser's start apart from every other use of the seed; the step's number is added.
const SALT_START: u64 = 0x6c65_6467_6500_0000;
/// Tells the height of a riser apart; the step's number is added.
const SALT_HEIGHT: u64 = 0x6c65_6467_6568_0000;
/// The most the gradient of the noise (`value_noise`: values from -1 to 1, a smoothstep between whole cells) is, in
/// wavelengths: 3 along an axis (a step of 2 over a cell, at most 1.5 times steeper at the middle), 4.25 on a diagonal.
const NOISE_GRADIENT: f64 = 4.25;
/// How far the high cliff takes to reach its slope from the last tread, in metres: it rounds over the tread's end
/// as a riser's smoothstep does. By eye.
const HIGH_CLIFF_EASE: f64 = 3.0;

/// How far the ledges' cap is carried out from a slipped tile, in metres from its disc's edge: as far as the
/// highest ground of any kind that slips is cut by the slope (`Slips::join_slope`). The ground there is a down of
/// its kind's level and its highest raised tile and its wander.
fn carried() -> f64 {
    TileKind::ALL
        .into_iter()
        .filter_map(|kind| match (rules(kind).role, kind.slips()) {
            (Role::Ground(land), Some(slips)) => {
                let highest =
                    land.level + land.downs.map_or(0.0, |downs| downs.highest) + land.roughness;
                Some(highest / slips.join_slope)
            }
            _ => None,
        })
        .fold(0.0, f64::max)
}

/// How far from the centre of a slipped tile its cap is felt, in metres: its disc and the slope carried from it.
pub(super) fn reach() -> f64 {
    RADIUS + carried()
}

/// The steepest a riser or the high cliff is built, metres up for each metre across: `Slips::riser_slope`, less
/// the slope the wobble adds where it moves a riser's line (the position's gradient scales the riser's slope) and
/// the height's change along it (added to it), at the noise's steepest, so the ground built is nowhere steeper
/// than the figure.
fn steepest(slips: Slips) -> f64 {
    let position = slips.wobble * NOISE_GRADIENT / slips.wavelength;
    let height =
        0.5 * (slips.riser_height.1 - slips.riser_height.0) * NOISE_GRADIENT / slips.wavelength;
    (slips.riser_slope - height) / (1.0 + position)
}

/// How much of a riser's run it eases in over and eases out over, each: a quarter, by eye.
const RAMP_EASE: f64 = 0.25;

/// How far across a riser of `height` runs, in metres, when it rises at `steepest` over its middle and at less
/// as it eases in and out (`ramp`), over a tread rising `tread_slope`.
fn run_of(height: f64, steepest: f64, tread_slope: f64) -> f64 {
    height / ((steepest - tread_slope) * (1.0 - RAMP_EASE))
}

/// 0 at the riser's foot, 1 at its top, `along` from 0 to 1 over its run: the share of its height risen. Its slope
/// grows to its steepest over the first `RAMP_EASE` of the run, stays there and falls to 0 over the last.
fn ramp(along: f64) -> f64 {
    let steepest = 1.0 / (1.0 - RAMP_EASE);
    let along = along.clamp(0.0, 1.0);
    if along < RAMP_EASE {
        steepest * along * along / (2.0 * RAMP_EASE)
    } else if along <= 1.0 - RAMP_EASE {
        steepest * (0.5 * RAMP_EASE + along - RAMP_EASE)
    } else {
        1.0 - steepest * (1.0 - along) * (1.0 - along) / (2.0 * RAMP_EASE)
    }
}

/// The cap of the ledges at `at`, a place `distance` from the nearest shore of the sea, as a height over the water:
/// the sea cliff's height at `slips.sea_cliff` and under, and over it the steps and the high cliff.
fn staircase(surface: &Surface, at: Point, cliff: Cliff, slips: Slips, distance: f64) -> f64 {
    let top = cliff::distance_to(cliff, slips.sea_cliff);
    if distance <= top {
        return slips.sea_cliff;
    }
    let along = distance - top;
    let steepest = steepest(slips);
    let wave = |salt: u64| {
        value_noise(
            surface.seed,
            at.x / slips.wavelength,
            at.y / slips.wavelength,
            salt,
        )
    };
    let mean_height = 0.5 * (slips.riser_height.0 + slips.riser_height.1);
    // where the riser of step `step` starts, in metres from the sea cliff's top: the steps are `step_spacing` apart
    // from the riser's start to the next's, and the first tread is what is left of a spacing after a mean riser
    let mean_run = run_of(mean_height, steepest, slips.tread_slope);
    let starts = |step: u32| {
        f64::from(step + 1) * slips.step_spacing - mean_run
            + slips.wobble * wave(SALT_START + u64::from(step))
    };
    let mut rise = slips.tread_slope * along;
    for step in 0..slips.steps {
        let share = 0.5 * (wave(SALT_HEIGHT + u64::from(step)) + 1.0);
        let height = slips.riser_height.0 + (slips.riser_height.1 - slips.riser_height.0) * share;
        let run = run_of(height, steepest, slips.tread_slope);
        let start = starts(step);
        rise += height * ramp((along - start) / run);
    }
    // the high cliff: eased in over `HIGH_CLIFF_EASE`, then at the steepest slope on
    let into = along - starts(slips.steps);
    let high = steepest - slips.tread_slope;
    if into > HIGH_CLIFF_EASE {
        rise += high * (into - 0.5 * HIGH_CLIFF_EASE);
    } else if into > 0.0 {
        rise += 0.5 * high * into * into / HIGH_CLIFF_EASE;
    }
    slips.sea_cliff + rise
}

/// The cap of the ledges at `at`, if the sea's shore lies within `reach` of it.
fn cap_at(surface: &Surface, at: Point, cliff: Cliff, slips: Slips, reach: f64) -> Option<f64> {
    let distance = cliff::nearest_sea_shore(surface, at, reach);
    if distance >= reach {
        return None;
    }
    let here = cliff::with_the_foot_here(surface, at, cliff, distance);
    Some(staircase(surface, at, here, slips, distance))
}

/// Over how many metres the edge of the slipped ground is rounded where two tiles' discs meet (`away`): a third of a
/// tile's radius, by eye, so the edge has no cusp between two discs and the scarp over it no rib.
const EDGE_ROUND: f64 = RADIUS / 3.0;

/// How far outside the slipped ground `point` is, in metres: 0 on it. The slipped ground is the discs of its tiles
/// (`RADIUS`, the disc that holds the hex) with the cusps between them rounded; the tiles are taken in the map's
/// order, and one farther than `EDGE_ROUND` past the nearest changes nothing.
fn away(tiles: &[Point], point: Point) -> f64 {
    let mut nearest = f64::INFINITY;
    for centre in tiles {
        let distance = point.distance(*centre);
        nearest = if nearest.is_finite() {
            smooth_min(nearest, distance, EDGE_ROUND)
        } else {
            distance
        };
    }
    (nearest - RADIUS).max(0.0)
}

/// `height`, what the ground at `point` stands at with no hollow (the down cut by its cliff, with the hills laid on),
/// cut by the ledges where it lies on or near slipped ground: the lower of it and the cap. The cap is the staircase of
/// the point's own distance from the shore, and off the slipped ground no lower than a scarp that rises at
/// `Slips::join_slope` from the sea cliff's height at the slipped ground's edge. Rounded over the cliff's brow where
/// the two cross.
pub(super) fn cut(surface: &Surface, point: Point, cliff: Cliff, slips: Slips, height: f64) -> f64 {
    let tiles = surface.hills.slipped();
    if tiles.is_empty() {
        return height;
    }
    let round = cliff.brow;
    let scarp = slips.sea_cliff + slips.join_slope * away(tiles, point);
    // the cap is never lower than the scarp, so past where the scarp stands over the ground nothing is cut
    if scarp >= height + round {
        return height;
    }
    match cap_at(surface, point, cliff, slips, REACH) {
        Some(steps) => smooth_min(height, steps.max(scarp), round),
        None => height,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn chalk() -> (Cliff, Slips) {
        match rules(TileKind::Chalk).role {
            Role::Ground(land) => {
                let cliff = land.cliff.expect("chalk has a cliff");
                (cliff, *cliff.slips.expect("chalk's cliff slips"))
            }
            _ => panic!("chalk is land"),
        }
    }

    #[test]
    fn only_chalk_slips() {
        for kind in TileKind::ALL {
            assert_eq!(kind.slips().is_some(), kind == TileKind::Chalk, "{kind:?}");
        }
    }

    #[test]
    fn the_cap_is_carried_out_as_far_as_the_highest_down_and_within_what_the_surface_reads() {
        // a raised area of chalk at its highest (105 m with its wander) is reached from a tile's disc by the slope
        let reach = reach();
        let join = TileKind::Chalk.slips().expect("chalk slips").join_slope;
        assert!((reach - (RADIUS + 105.0 / join)).abs() < 0.5, "{reach}");
        // the sea's shore is looked for within what remains of `REACH`, so a point and the shore it reads are never
        // farther apart than the surface's prints say
        assert!(carried() < REACH);
    }

    #[test]
    fn the_wobble_leaves_the_figures_riser_slope_as_the_steepest_there_can_be() {
        let (_, slips) = chalk();
        let built = steepest(slips);
        assert!(built < slips.riser_slope && built > 1.0, "{built}");
        let position = slips.wobble * NOISE_GRADIENT / slips.wavelength;
        let height =
            0.5 * (slips.riser_height.1 - slips.riser_height.0) * NOISE_GRADIENT / slips.wavelength;
        assert!((built * (1.0 + position) + height - slips.riser_slope).abs() < 1e-9);
    }

    #[test]
    fn a_riser_is_a_ramp_from_0_to_1_that_is_steepest_over_its_middle_half() {
        assert_eq!(ramp(0.0), 0.0);
        assert!((ramp(1.0) - 1.0).abs() < 1e-12);
        assert!((ramp(0.5) - 0.5).abs() < 1e-12);
        let mut steepest = 0.0_f64;
        let mut previous = 0.0;
        for step in 1..=1000 {
            let along = f64::from(step) / 1000.0;
            steepest = steepest.max((ramp(along) - previous) * 1000.0);
            assert!(ramp(along) >= previous);
            previous = ramp(along);
        }
        assert!(
            (steepest - 1.0 / (1.0 - RAMP_EASE)).abs() < 1e-3,
            "{steepest}"
        );
    }

    #[test]
    fn a_riser_start_moves_a_few_metres_and_the_treads_stay_between_18_and_30_metres() {
        let (_, slips) = chalk();
        let steepest = steepest(slips);
        let lowest_run = run_of(slips.riser_height.0, steepest, slips.tread_slope);
        let highest_run = run_of(slips.riser_height.1, steepest, slips.tread_slope);
        // a tread is a spacing, less the riser's run before it, give or take both wobbles
        let widest = slips.step_spacing + 2.0 * slips.wobble - lowest_run;
        let narrowest = slips.step_spacing - 2.0 * slips.wobble - highest_run;
        assert!(widest <= 30.0 && narrowest >= 18.0, "{narrowest} {widest}");
    }
}
