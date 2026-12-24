//! The cliff: what a ground with a cliff (`Land::cliff`, chalk's and slate's) does where it meets the sea. The
//! figures are the kind's (`kinds::Cliff`); this is the one profile that reads them.
//!
//! The sea's own pull on the ground is replaced by a profile over the distance `d` from the sea shore, a
//! cap on the down's height: whatever the down stands at, the cliff stands no higher than
//!
//! ```text
//! foot   0 .. foot              rises foot_slope per metre from the water
//! face   foot ..                rises face_slope per metre, up to the down
//! slope  where the face is wall high, if a slope stands over a wall: rises slope per metre from there
//! brow   the corner where the cliff meets the down, rounded over brow metres of height
//! ```
//!
//! so the shore is at exactly 0, as every sea shore, and the cliff's top is as high as the down is there.
//! Chalk (Pascal 2026-12-19, the four chalk sketches): a foot of 4 m at 1 in 10, a face of 75 degrees to the
//! top, a brow of 6 m; 16 m on plain chalk, up to about 100 m on a raised one (`downs.rs`). Slate (the Cornish
//! sketches, `docs/cornwall-coast-figures.md` section 1): no foot, a wall of 75 degrees to 12 m, and over it a
//! slope of head at 45 degrees that rounds over into the top, the slope-over-wall cliff of a hard-rock coast.
//! The profile is convex everywhere above the foot (each part no steeper than the one under it), so the
//! slope over a wall is the lower of the face's line and the slope's line.
//!
//! The brow's rounding is never wider than the down stands over the face's top (the water, or the wall's top),
//! so it never takes the shore under the water nor the wall's top down. Where the shores on two sides of a
//! narrow ground are both near (a headland, a spine between two inlets), the profiles from the two meet in a
//! crest. Two slopes of head meeting are rounded at the crest as the slope is rounded at the top, by the brow:
//! the cap is the smooth minimum of the profiles from two shores facing each other across the point (`crest`).
//! Without it a slate headland too narrow for its down stood as a knife edge of two 45 degree slopes. Two faces
//! meeting stay an edge of bare rock, so chalk is cut as it was.
//!
//! Nothing else is made of the sea: the down's wander runs on to the brow (`land::height` leaves the sea's
//! shore out of the borders that calm it), and the down does not come down to the sea under its scarp as it
//! does to inland water (`downs::Scarps` holds no sea shore), because the cliff cuts the down off.
//!
//! The foot is the kind's own along a straight shore; where the shore's plan widens it in a bay or takes it away
//! at a point (`foot.rs`), the profile is read with the foot of the place (`with_the_foot_here`). The sea's bed
//! below a cliff with a platform is `platform.rs`'s, and a cliff's end beside other land is `land.rs`'s
//! (`up_to_the_land_beside`). Chalk's ledges, where the person lowers chalk at the sea, replace this profile
//! (`ledges.rs`); the fallen blocks at the foot are `blocks.rs`'s. Left for later rounds: the reefs and the platform's
//! channels, stacks, and the face's look (the drawing).

use crate::kinds::{rules, Cliff, Role, TileKind};
use crate::point::{smooth_min, smoothstep, Point};

use super::land::nearest_on;
use super::Surface;

/// How far apart the directions from a point to two shores are for the second to be across from the first and
/// round the crest between them, as the cosine of the angle between them: not at all at 90 degrees (the two sides
/// of a square tip, or of a hex's corner at 60), wholly from 150 (the two sides of a ridge are at 180), and in
/// between by a smoothstep, so a shore coming round a bend into the reckoning does not step the height.
const ACROSS_FROM: f64 = 0.0;
const ACROSS_WHOLE: f64 = -0.866;

/// The height of the foot where the face begins, in metres.
fn foot_height(cliff: Cliff) -> f64 {
    cliff.foot_slope * cliff.foot
}

/// How high the face stands where a slope stands over it: the wall's top, or 0 with no slope over the face.
fn wall_height(cliff: Cliff) -> f64 {
    cliff.slope_over_wall.map_or(0.0, |over| over.wall)
}

/// How far from the shore the face's top is where a slope stands over it, in metres.
fn wall_distance(cliff: Cliff, wall: f64) -> f64 {
    cliff.foot + (wall - foot_height(cliff)) / cliff.face_slope
}

/// The most the cliff stands at `distance` metres from the sea shore, in metres over the water.
pub(crate) fn profile(cliff: Cliff, distance: f64) -> f64 {
    let face = if distance <= cliff.foot {
        cliff.foot_slope * distance.max(0.0)
    } else {
        foot_height(cliff) + cliff.face_slope * (distance - cliff.foot)
    };
    match cliff.slope_over_wall {
        Some(over) => {
            face.min(over.wall + over.slope * (distance - wall_distance(cliff, over.wall)))
        }
        None => face,
    }
}

/// How far from the sea shore the profile reaches `height`, in metres: 0 for no height over the foot's start.
pub(crate) fn distance_to(cliff: Cliff, height: f64) -> f64 {
    match cliff.slope_over_wall {
        Some(over) if height > over.wall => {
            wall_distance(cliff, over.wall) + (height - over.wall) / over.slope
        }
        Some(_) | None => cliff.foot + (height - foot_height(cliff)).max(0.0) / cliff.face_slope,
    }
}

/// `height`, the down's height at `point`, cut by `cliff` where a ground with a cliff meets the sea within
/// reach. Any kind's shore and not only its own, so that where two kinds with a cliff meet, both stand on the
/// same shore at 0 and the two can be blended (`land::DOWNS_BLENDED`); with one kind with a cliff on the map it
/// is that kind's shore.
pub(super) fn capped(surface: &Surface, point: Point, cliff: Cliff, height: f64) -> f64 {
    // farther than this the profile stands over the down and over its brow too, with the widest foot of the map
    let widest = Cliff {
        foot: surface
            .feet
            .as_ref()
            .map_or(cliff.foot, |feet| feet.widest().max(cliff.foot)),
        ..cliff
    };
    let reach = distance_to(widest, height + cliff.brow);
    let sea = |chain: usize| is_a_cliff_shore(surface, chain);
    let distance = surface.chains.index.nearest(point, reach, sea);
    if distance >= reach {
        return height;
    }
    let cliff = with_the_foot_here(surface, point, cliff, distance);
    // the brow's rounding never takes the face's top down: on the shore the profile is 0 (on a wall's top it is
    // the wall's height) and the down is as far over it as the rounding is wide, or the rounding is narrowed
    let round = cliff.brow.min((height - wall_height(cliff)).max(0.0));
    smooth_min(
        height,
        crest(surface, point, cliff, round, distance, &sea),
        round,
    )
}

/// `height` cut by `cliff` where raised rock stands behind a sand beach at the sea (`back_wall.rs`): a cliff on
/// the sand's level, with no foot, its face starting on the border.
pub(super) fn behind_a_beach(surface: &Surface, point: Point, cliff: Cliff, height: f64) -> f64 {
    let Some(walls) = surface.walls.as_ref() else {
        return height;
    };
    let cliff = Cliff {
        foot: 0.0,
        foot_slope: 0.0,
        ..cliff
    };
    let Some((distance, level)) = walls.nearest(point, distance_to(cliff, height + cliff.brow))
    else {
        return height;
    };
    // as at the sea, the rounding never takes the face's top down, nor the border off the sand's level
    let round = cliff
        .brow
        .min((height - level - wall_height(cliff)).max(0.0));
    smooth_min(height, level + profile(cliff, distance), round)
}

/// Whether `chain` is a shore of the sea with a ground with a cliff on its land side.
fn is_a_cliff_shore(surface: &Surface, chain: usize) -> bool {
    surface.chains.borders_sea(chain) && surface.chains.separates_any(chain, has_a_cliff)
}

/// How far `point` is from the nearest shore of the sea that has a ground with a cliff on its land side, or `reach`
/// if none is nearer.
pub(super) fn nearest_sea_shore(surface: &Surface, point: Point, reach: f64) -> f64 {
    surface
        .chains
        .index
        .nearest(point, reach, |chain| is_a_cliff_shore(surface, chain))
}

/// `cliff` with its foot as wide as the shore's plan makes it at `point`, `distance` from the nearest shore of a
/// cliff (`foot.rs`): the foot that puts the face where the feet of the shores round it put it, which is the whole
/// distance on a foot.
pub(super) fn with_the_foot_here(
    surface: &Surface,
    point: Point,
    cliff: Cliff,
    distance: f64,
) -> Cliff {
    surface
        .feet
        .as_ref()
        .and_then(|feet| feet.face_distance(point, distance, cliff.foot))
        .map_or(cliff, |face| Cliff {
            foot: if face <= 0.0 {
                distance
            } else {
                distance - face
            },
            ..cliff
        })
}

/// Whether ground of `kind` ends in a cliff at the sea.
fn has_a_cliff(kind: TileKind) -> bool {
    matches!(rules(kind).role, Role::Ground(land) if land.cliff.is_some())
}

/// The profile at `point`, `distance` from the nearest of the shores `sea` accepts, with the crest rounded where
/// two shores face each other across it (`ACROSS_FROM`, `ACROSS_WHOLE`) and are both near enough for their
/// profiles to come within `round` of the nearest's. Only a slope over a wall has a crest: where two faces meet,
/// without a slope of head over either, they meet in an edge of bare rock (chalk's narrow ridges are knife edges,
/// as the Needles' is), and the rounding is no wider than the slope stands over the wall's top there, so it never
/// takes the wall down.
///
/// The shores are taken by the way they lie from the point (`Ways`), and every two ways are paired, so the
/// rounding depends on no one shore being the nearest. (Taken from the nearest, a shore at a different angle to
/// each of two that were as near stepped the height where the nearest changed; taken as the points nearest along
/// each shore, one such point vanished where a hex's shore bent, and stepped it too.)
fn crest(
    surface: &Surface,
    point: Point,
    cliff: Cliff,
    round: f64,
    distance: f64,
    sea: &dyn Fn(usize) -> bool,
) -> f64 {
    let near = profile(cliff, distance);
    let Some(over) = cliff.slope_over_wall else {
        return near;
    };
    let round = round.min((near - over.wall).max(0.0));
    if round <= 0.0 {
        return near;
    }
    // farther than this a shore's profile stands `round` or more over the nearest's, and rounds nothing
    let across_reach = distance_to(cliff, near + round);
    let mut ways = Ways::new();
    surface.chains.index.within(point, across_reach, |segment| {
        if !sea(segment.owner) {
            return;
        }
        let from = segment.distance(point);
        if from < across_reach && from > 0.0 {
            ways.add(nearest_on(segment.start, segment.end, point) - point, from);
        }
    });
    let mut crest = near;
    for first in 0..WAYS {
        for second in first + 1..WAYS {
            let (first_distance, second_distance) = (ways.nearest[first], ways.nearest[second]);
            if first_distance >= across_reach || second_distance >= across_reach {
                continue;
            }
            let apart = std::f64::consts::TAU * (second - first) as f64 / WAYS as f64;
            let across = smoothstep(ACROSS_FROM, ACROSS_WHOLE, apart.cos());
            if across > 0.0 {
                crest = crest.min(smooth_min(
                    profile(cliff, first_distance),
                    profile(cliff, second_distance),
                    round * across,
                ));
            }
        }
    }
    crest
}

/// In how many ways round a point the shores are told apart for the crest: every 22.5 degrees.
const WAYS: usize = 16;
/// How much farther a shore counts in a way the more it lies off the way's own direction, in metres: nothing on
/// it, this much half way to the next way, and without end at the next way, so a shore passes from one way to the
/// next with no jump. A metre: a shore half way between two ways counts a metre farther in both. By eye.
const OFF_THE_WAY: f64 = 1.0;

/// How far the nearest shore lies in each of `WAYS` directions round a point, east first, anticlockwise.
struct Ways {
    nearest: [f64; WAYS],
}

impl Ways {
    fn new() -> Ways {
        Ways {
            nearest: [f64::INFINITY; WAYS],
        }
    }

    /// Notes a shore `distance` away, the nearest of it lying `way` from the point.
    fn add(&mut self, way: Point, distance: f64) {
        let width = std::f64::consts::TAU / WAYS as f64;
        let turns = way.y.atan2(way.x).rem_euclid(std::f64::consts::TAU) / width;
        let below = turns.floor();
        for (index, off) in [(below, turns - below), (below + 1.0, below + 1.0 - turns)] {
            if off < 1.0 {
                let slot = (index as usize) % WAYS;
                let counted = distance + OFF_THE_WAY * off / (1.0 - off);
                self.nearest[slot] = self.nearest[slot].min(counted);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::kinds::{rules, Role};

    fn cliff_of(kind: TileKind) -> Cliff {
        match rules(kind).role {
            Role::Ground(land) => land.cliff.expect("the kind has a cliff"),
            _ => panic!("{kind:?} is land"),
        }
    }

    #[test]
    fn chalk_s_profile_is_0_on_the_shore_a_gentle_foot_then_the_face_at_its_slope() {
        let chalk = cliff_of(TileKind::Chalk);
        assert_eq!(profile(chalk, 0.0), 0.0);
        assert!((profile(chalk, chalk.foot) - 0.4).abs() < 1e-12);
        assert!((profile(chalk, 2.0) - 0.2).abs() < 1e-12);
        for distance in [5.0, 10.0, 20.0, 30.0] {
            let slope = (profile(chalk, distance + 0.01) - profile(chalk, distance)) / 0.01;
            assert!(
                (slope - chalk.face_slope).abs() < 1e-6,
                "{distance}: {slope}"
            );
        }
        // 75 degrees
        assert!((chalk.face_slope.atan().to_degrees() - 75.0).abs() < 0.01);
        // a 100 m down is reached about 31 m from the water
        let at = distance_to(chalk, 100.0);
        assert!((30.0..31.0).contains(&at), "{at}");
    }

    #[test]
    fn slate_s_profile_is_a_wall_from_the_water_then_the_slope_over_it() {
        let slate = cliff_of(TileKind::Slate);
        let over = slate
            .slope_over_wall
            .expect("slate's cliff is a slope over a wall");
        // no foot: the rock runs into the water
        assert_eq!(profile(slate, 0.0), 0.0);
        let top_of_wall = distance_to(slate, over.wall);
        assert!((profile(slate, top_of_wall) - over.wall).abs() < 1e-9);
        for distance in [0.5, 1.0, top_of_wall - 0.1] {
            let slope = (profile(slate, distance + 0.01) - profile(slate, distance)) / 0.01;
            assert!(
                (slope - slate.face_slope).abs() < 1e-6,
                "{distance}: {slope}"
            );
        }
        for distance in [top_of_wall + 0.1, 20.0, 60.0] {
            let slope = (profile(slate, distance + 0.01) - profile(slate, distance)) / 0.01;
            assert!((slope - over.slope).abs() < 1e-6, "{distance}: {slope}");
        }
        // the inverse is the inverse, below the wall's top and above it
        for height in [3.0, over.wall, 30.0, 100.0] {
            assert!((profile(slate, distance_to(slate, height)) - height).abs() < 1e-9);
        }
    }
}
