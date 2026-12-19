//! The ground field: a land ground's level, its relief, and the pull of the
//! borders near it.
//!
//! Every chain that has the ground on one side and lies within reach draws the
//! height to its own: `edge` is the height on that chain, 0 at open water and
//! the mean of the two levels between two lands. How far the pull reaches
//! grows with how far the level is from the edge. The pulls are averaged with
//! weights that grow without bound towards a chain, so on a chain the height
//! is exactly its edge, from both sides, and the average has no corners where
//! two chains meet. The relief, a wander of the ground about its level made
//! of world-fixed noise, dies away to nothing on every border, so it never
//! breaks that. Hills and hollows are laid on last (`hills::shape`).
//!
//! Two kinds of ground have more than a level and a wander, if their kind says
//! so: sand by the sea stands as the foredune's profile (`foredune`), which
//! takes the place of the sea's pull and is what the other borders then pull
//! from; and wet ground by open water has swales (`swales`), part of the wander.

use crate::kinds::{rules, Land, Role, TileKind};
use crate::point::{smoothstep, Point};
use crate::random::value_noise;

use super::{foredune, hills, slufter, swales, Surface};

/// The farthest a border pulls the height, in metres.
const LONGEST_REACH: f64 = 14.0;
/// The nearest a border pulls it, in metres.
const SHORTEST_REACH: f64 = 3.0;
/// How many metres of reach a metre of height to pull over gives.
const REACH_PER_METRE: f64 = 4.0;
/// Tells the noise of the relief apart from every other use of the seed.
const SALT_RELIEF: u64 = 0x6865_6967_6874_0001;

pub(super) fn height(surface: &Surface, point: Point, ground: TileKind, land: Land) -> f64 {
    // Where the sea's foredune reaches, the sand stands at its profile and not
    // at its level, and the sea's own pull is already in it.
    let dune = if land.foredune {
        foredune::at(surface, point, ground, land.level)
    } else {
        None
    };
    let level = dune.map_or(land.level, |dune| dune.level);
    // a marsh a zwin drains is a slufter, its floor the sea's sand about high water
    let slufter = slufter::draining(surface, point, ground);
    let level = slufter.map_or(level, |zwin| slufter::level(point, zwin));
    // The distance to each chain of this ground that is within reach.
    let mut near: Vec<(usize, f64)> = Vec::new();
    surface.chains.index.near(point, LONGEST_REACH, |segment| {
        if !surface.chains.separates(segment.owner, ground) {
            return;
        }
        let distance = segment.distance(point);
        match near.iter_mut().find(|(owner, _)| *owner == segment.owner) {
            Some((_, nearest)) => *nearest = nearest.min(distance),
            None => near.push((segment.owner, distance)),
        }
    });

    let (mut pulls, mut weights, mut strongest, mut calm) = (0.0, 0.0, 0.0_f64, 1.0);
    for (chain, distance) in near {
        let edge = edge_height(land, rules(surface.chains.other(chain, ground)).role);
        // The sea's shore, for sand with a foredune, is held by the profile: it is
        // what the height already is, so it pulls it nowhere, but it still counts
        // against the other borders (on the shore itself it is the only one that
        // does, so the shore is at exactly 0) and the wander still dies away on it.
        let held = land.foredune && surface.chains.borders_sea(chain);
        let reach = if held {
            (REACH_PER_METRE * (land.level - edge).abs()).clamp(SHORTEST_REACH, LONGEST_REACH)
        } else {
            (REACH_PER_METRE * (level - edge).abs()).clamp(SHORTEST_REACH, LONGEST_REACH)
        };
        if distance >= reach {
            continue;
        }
        let fade = 1.0 - smoothstep(0.0, reach, distance);
        let weight = fade / distance.max(1e-9);
        pulls += weight * if held { 0.0 } else { edge - level };
        weights += weight;
        strongest = strongest.max(fade);
        calm *= 1.0 - fade;
    }
    let blend = if weights > 0.0 {
        pulls / weights * strongest
    } else {
        0.0
    };
    let wander = if slufter.is_some() {
        slufter::wander(surface, point)
    } else {
        land.roughness
            * value_noise(
                surface.seed,
                point.x / land.wavelength,
                point.y / land.wavelength,
                SALT_RELIEF,
            )
            * dune.map_or(1.0, |dune| dune.calm)
    };
    let swale = land
        .swales
        .map_or(0.0, |swales| swales::relief(surface, point, swales));
    // How much of the sand's own level the foredune already stands over here, less what a
    // border near it takes away: nothing on a border, so that the ground on the other
    // side, which has no foredune, is lifted by the same hill and the height does not step.
    let over = dune.map_or(0.0, |dune| {
        (dune.level - land.level).max(0.0) * (1.0 - strongest)
    });
    let base = level + (wander + swale) * calm + blend;
    // a slufter's floor is the sea's sand about high water, which no hill of the dunes beside it lifts: the
    // dunes round off down to it (`rounded_off`)
    let height = if slufter.is_some() {
        base
    } else {
        hills::shape(surface, point, base, over)
    };
    rounded_off(surface, point, ground, land, height)
}

/// How far past a slufter's edge the land is rounded off down to it, in metres: dunes up to 25 m over the edge
/// at `ZWIN_DUNE_SLOPE`, higher than any the map's land stands.
pub(super) const ZWIN_DUNES: f64 = 100.0;

/// How steeply the ground rises from the edge of a zwin's marsh, metres up for each metre across: 1 in 4, a
/// dune's slope grown over, by eye. Its contours curve round the gap's corners, so the dunes end round.
pub(super) const ZWIN_DUNE_SLOPE: f64 = 0.25;

/// `height`, the height of `ground` at `point`, no higher than `ZWIN_DUNE_SLOPE` up from the edge of a
/// slufter, the marsh a zwin drains (Pascal, 2026-12-18: the dunes round off into the gap; painted, they stood
/// up from it in faces of 1 in 2 along the hexes' edges). All along its edge, not only by the gap: the slufter's
/// floor takes no hill (`height`), so a raised dune's hill, which reaches over its border, stood on the floor as
/// a wall where the dunes were not rounded down to it (Pascal 2026-12-19, on a slufter painted into the 70 by
/// 70 start map: "these is a bug!").
fn rounded_off(surface: &Surface, point: Point, ground: TileKind, land: Land, height: f64) -> f64 {
    let Some(beach) = surface.beach.as_ref() else {
        return height;
    };
    beach
        .zwins
        .iter()
        .filter(|zwin| zwin.marsh != ground)
        .fold(height, |height, zwin| {
            let reach = (height / ZWIN_DUNE_SLOPE).clamp(1.0, ZWIN_DUNES);
            let (low, high) = zwin.basin;
            if point.x < low.x - reach
                || point.x > high.x + reach
                || point.y < low.y - reach
                || point.y > high.y + reach
            {
                return height;
            }
            // the nearest point of an edge of this ground with the zwin's kind of marsh
            let mut edge: Option<(f64, Point)> = None;
            surface.chains.index.near(point, reach, |segment| {
                let chain = segment.owner;
                if !surface.chains.separates(chain, ground)
                    || surface.chains.other(chain, ground) != zwin.marsh
                {
                    return;
                }
                let distance = segment.distance(point);
                if edge.is_none_or(|(nearest, _)| distance < nearest) {
                    edge = Some((distance, nearest_on(segment.start, segment.end, point)));
                }
            });
            let Some((distance, on_edge)) = edge else {
                return height;
            };
            // the marsh a metre over the edge is this zwin's slufter, and not another marsh
            let away = on_edge - point;
            let across = if away.length() > 1e-6 {
                on_edge + away * (1.0 / away.length())
            } else {
                on_edge
            };
            let drained = slufter::draining(surface, across, zwin.marsh)
                .is_some_and(|drained| std::ptr::eq(drained, zwin));
            if !drained {
                return height;
            }
            let most = edge_height(land, rules(zwin.marsh).role) + distance * ZWIN_DUNE_SLOPE;
            height.min(most)
        })
}

/// The point of the segment from `start` to `end` nearest `point`.
fn nearest_on(start: Point, end: Point, point: Point) -> Point {
    let along = end - start;
    let length_squared = along.x * along.x + along.y * along.y;
    if length_squared < 1e-12 {
        return start;
    }
    let share = (((point.x - start.x) * along.x + (point.y - start.y) * along.y) / length_squared)
        .clamp(0.0, 1.0);
    start + along * share
}

/// The height on a chain between `land` and what is on its other side.
fn edge_height(land: Land, other: Role) -> f64 {
    match other {
        Role::Ground(beside) => (land.level + beside.level) / 2.0,
        Role::OpenWater(_) => 0.0,
        // A chain separates grounds, which are land or open water.
        Role::Pool(_) | Role::Line(_) => land.level,
    }
}
