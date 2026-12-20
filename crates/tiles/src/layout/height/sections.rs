//! What is laid over the ground, each as a cross-section across the line or
//! the border it belongs to, in the order they are laid: the sea dike, ponds,
//! water lines, raised lines. Each takes the height so far and gives the
//! height with itself laid on.
//!
//! The water lines are laid everywhere, open water included: a line that runs
//! into a lake runs on under its water for a few metres, and cutting it off
//! at the shore would leave a step in the bed where it ends.

use crate::kinds::{rules, Channel, Ridge, Role, TileKind};
use crate::meet::Embankment;
use crate::point::{smoothstep, Point};

use super::arrivals::excess_over;
use super::{Pond, Surface};

/// A bank is at least this wide, in metres, however low the ground it rises to.
const SHORTEST_BANK: f64 = 0.5;
/// How far outside its edge a pond reaches into the ground, in metres.
const POND_SHORE: f64 = 2.0;
/// How far a bed may be from 0 and still be dug into by the water that goes on past the end of a
/// line, in metres: a sea dike's foot is a skirt of a few centimetres on the water side.
const DIKE_SKIRT: f64 = 0.3;
/// A pond's outline is at most this far outside its nominal radius, in metres:
/// the most the warp moves a point.
const POND_WANDER: f64 = 6.0;

/// What a sea dike adds: its rise, over the chain and a flat crest, then down its slope.
fn rise_at(bank: Embankment, distance: f64) -> f64 {
    let slope = bank.rise * bank.slope_run;
    if distance <= bank.flat {
        bank.rise
    } else if distance < bank.flat + slope {
        bank.rise * (1.0 - (distance - bank.flat) / slope)
    } else {
        0.0
    }
}

/// The height at `point` with the sea dikes laid on `bare`, the height of `ground` there: on the land side and the
/// water side alike, each adds its rise.
///
/// Where a land with a dike meets a cliff at the sea, the dike's end lies on the cliff's ground, and there it ends
/// against the rising chalk or slate as a bank built up to a cliff does: up to the height of the dike's own land
/// (its level) it adds its rise, as on any ground, and above it it fills only what lies under its crest, so the
/// face and the scarp stand out of the bank unchanged. On the border with the dike's land, where the scarp comes
/// down to that land's level, the two agree. Before, the bank was laid on top of the scarp and the foot, as on
/// flat ground: a bank 3 m high stood over the chalk's foot and leaned the face out past its slope.
pub(super) fn embankment(surface: &Surface, point: Point, ground: TileKind, bare: f64) -> f64 {
    let chains = &surface.chains;
    if chains.embankment_reach == 0.0 {
        return bare;
    }
    let has_cliff = matches!(rules(ground).role, Role::Ground(land) if land.cliff.is_some());
    let mut raised = bare;
    chains
        .index
        .near(point, chains.embankment_reach, |segment| {
            let Some(bank) = chains.embankments[segment.owner] else {
                return;
            };
            let rise = rise_at(bank, segment.distance(point));
            let laid = if has_cliff {
                let land_level = dike_land_level(chains.grounds[segment.owner]);
                if bare <= land_level {
                    bare + rise
                } else {
                    bare.max(land_level + rise)
                }
            } else {
                bare + rise
            };
            raised = raised.max(laid);
        });
    raised
}

/// The level of the land a sea dike stands on, of the two grounds of its chain: the one that is not open water.
fn dike_land_level(grounds: (TileKind, TileKind)) -> f64 {
    [grounds.0, grounds.1]
        .into_iter()
        .find_map(|kind| match rules(kind).role {
            Role::Ground(land) => Some(land.level),
            Role::OpenWater(_) | Role::Pool(_) | Role::Line(_) => None,
        })
        .unwrap_or(0.0)
}

/// How far `point` is from the middle of `pond` to its edge, along the ray from
/// the middle through it: 0 at the middle, 1 at the edge. The warp pushes the
/// outline about, so the edge is as far as the outline is in that direction,
/// and the middle is the deepest point whatever the shape.
fn towards_edge(pond: &Pond, point: Point) -> f64 {
    let along = point - pond.centre;
    let distance = along.length();
    if distance < 1e-9 {
        return 0.0;
    }
    let direction = along * (1.0 / distance);
    let cross = |first: Point, second: Point| first.x * second.y - first.y * second.x;
    let mut reach = f64::INFINITY;
    for (index, start) in pond.outline.iter().enumerate() {
        let end = pond.outline[(index + 1) % pond.outline.len()];
        let edge = end - *start;
        let slope = cross(direction, edge);
        if slope.abs() < 1e-12 {
            continue;
        }
        let from_middle = *start - pond.centre;
        let along_ray = cross(from_middle, edge) / slope;
        let along_edge = cross(from_middle, direction) / slope;
        if along_ray > 0.0 && (0.0..=1.0).contains(&along_edge) {
            reach = reach.min(along_ray);
        }
    }
    (distance / reach).min(1.0)
}

/// Ponds: a parabola inside, deepest in the middle, and a short blend from the
/// water's level up to the ground outside.
pub(super) fn ponds(surface: &Surface, point: Point, ground: f64) -> f64 {
    let mut height = ground;
    for pond in &surface.ponds {
        if point.distance(pond.centre) > pond.radius + POND_WANDER + POND_SHORE {
            continue;
        }
        if point.inside(std::slice::from_ref(&pond.outline)) {
            let across = towards_edge(pond, point);
            height = -pond.depth * (1.0 - across * across);
        } else {
            let from_edge = point.distance_to_line(&pond.outline, true);
            if from_edge < POND_SHORE {
                height *= smoothstep(0.0, POND_SHORE, from_edge);
            }
        }
    }
    height
}

/// How high the water line `channel` of half-width `half` leaves `ground` at distance `across`.
fn trough(channel: Channel, half: f64, ground: f64, across: f64) -> f64 {
    if across <= half {
        let fraction = across / half;
        return -channel.depth * (1.0 - fraction * fraction);
    }
    let run = (ground * channel.bank_run).max(SHORTEST_BANK);
    ground * smoothstep(half, half + run, across)
}

/// Water lines, tile lines and creeks: a trough with banks. Where two overlap the lower wins.
///
/// Where the bed is under water already (a lake, the sea, a pond) the trough and the bed are
/// mixed smoothly and not by the lower of the two, and a line that runs into open water goes on
/// into it as a strip that fades over a stretch, where its end alone would stop it bluntly
/// (`arrivals`).
pub(super) fn water_lines(
    surface: &Surface,
    point: Point,
    ground: f64,
    in_open_water: bool,
) -> f64 {
    let lines = &surface.water_lines;
    let Some(reach) = lines
        .distinct
        .iter()
        .map(|(half, channel)| half + (ground * channel.bank_run).max(SHORTEST_BANK))
        .reduce(f64::max)
    else {
        return ground;
    };
    let under_water = ground < 0.0;
    let mut height = ground;
    // How deep the water of the lines is here, the deepest of them: a segment may be visited more
    // than once, so it is the deepest and never a sum or a blend that is taken over the segments.
    let mut line_depth = 0.0_f64;
    lines.index.near(point, reach, |segment| {
        let (half, channel) = lines.sections[segment.owner];
        let across = segment.distance(point);
        if under_water {
            // Only the water of the line counts: its bank is ground, which a bed has none of.
            if across < half {
                let fraction = across / half;
                line_depth = line_depth.max(channel.depth * (1.0 - fraction * fraction));
            }
        } else {
            height = height.min(trough(channel, half, ground, across));
        }
    });
    // How much deeper than the bed the water is: the line's trough, and the water that goes on past
    // the end of a line into open water, each as what it is deeper than the bed, the deepest of them.
    let bed = (-ground).max(0.0);
    let mut excess = excess_over(bed, line_depth);
    // A sea dike's crest that stands over the water is dug into by the end of a line as it
    // always was and not by the strip, which fades out as the ground rises from the bed.
    let over_a_bed = 1.0 - smoothstep(0.0, DIKE_SKIRT, ground.max(0.0));
    if in_open_water {
        for arrival in surface
            .arrivals
            .iter()
            .filter(|arrival| arrival.in_open_water)
        {
            let Some((profile, kept)) = arrival.beyond(point) else {
                continue;
            };
            // No deeper than the line's bank would let it be from the land: the water that goes on
            // past the end of a line is not a cliff at a shore it comes to.
            let from_land =
                surface
                    .chains
                    .shore_index()
                    .nearest(point, arrival.reach_from_land(), |chain| {
                        surface.chains.is_land_shore(chain)
                    });
            let profile = (profile * over_a_bed).min(arrival.allowed_from_land(from_land));
            excess = excess.max(kept * excess_over(bed, profile));
        }
    }
    if excess > 0.0 {
        // On a dike's skirt, ground over 0, the strip digs down from the ground as it fades and not
        // from 0: from 0, where it starts it stood the ground down a skirt's height at once, a step of
        // 0.3 m at a dike's foot where a channel comes through it to the sea.
        let above = ground.max(0.0) * (1.0 - over_a_bed);
        height = height.min(above - (bed + excess));
    }
    height
}

/// How high the raised line `ridge` of half-width `half` stands over `ground` at distance `across`.
fn crest(ridge: Ridge, half: f64, ground: f64, across: f64) -> f64 {
    let slope = ridge.slope_width();
    if across <= half {
        ground + ridge.rise
    } else if across < half + slope {
        ground + ridge.rise * (1.0 - (across - half) / slope)
    } else {
        ground
    }
}

/// Raised lines: a flat crest and slopes down. Where one meets higher ground the higher wins.
pub(super) fn raised_lines(surface: &Surface, point: Point, ground: f64) -> f64 {
    let lines = &surface.raised_lines;
    let Some(reach) = lines
        .distinct
        .iter()
        .map(|(half, ridge)| half + ridge.slope_width())
        .reduce(f64::max)
    else {
        return ground;
    };
    let mut height = ground;
    lines.index.near(point, reach, |segment| {
        let (half, ridge) = lines.sections[segment.owner];
        height = height.max(crest(ridge, half, ground, segment.distance(point)));
    });
    height
}
