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
    let height = hills::shape(
        surface,
        point,
        level + (wander + swale) * calm + blend,
        over,
    );
    rounded_off(surface, point, ground, land, height)
}

/// How far from where a zwin comes out the dunes are rounded off into its gap, in metres, fading out over
/// the last quarter: the gap is cut through a row of dunes some hexes deep, and the dunes facing the marsh
/// behind it fall to it too. By eye.
pub(super) const ZWIN_DUNES: f64 = 200.0;

/// How steeply the ground rises from the edge of a zwin's marsh, metres up for each metre across: 1 in 4, a
/// dune's slope grown over, by eye. Its contours curve round the gap's corners, so the dunes end round.
pub(super) const ZWIN_DUNE_SLOPE: f64 = 0.25;

/// `height`, the height of `ground` at `point`, no higher near a zwin than `ZWIN_DUNE_SLOPE` up from the edge
/// of its marsh (Pascal, 2026-12-18: the dunes round off into the gap; painted, they stood up from it in
/// faces of 1 in 2 along the hexes' edges).
fn rounded_off(surface: &Surface, point: Point, ground: TileKind, land: Land, height: f64) -> f64 {
    let Some(beach) = surface.beach.as_ref() else {
        return height;
    };
    beach
        .zwins
        .iter()
        .filter(|zwin| zwin.marsh != ground)
        .fold(height, |height, zwin| {
            let near = 1.0 - smoothstep(0.75 * ZWIN_DUNES, ZWIN_DUNES, point.distance(zwin.at));
            if near == 0.0 {
                return height;
            }
            let reach = (height / ZWIN_DUNE_SLOPE).max(1.0);
            let mut edge: Option<(f64, f64)> = None;
            surface.chains.index.near(point, reach, |segment| {
                let chain = segment.owner;
                if !surface.chains.separates(chain, ground)
                    || surface.chains.other(chain, ground) != zwin.marsh
                {
                    return;
                }
                let distance = segment.distance(point);
                if edge.is_none_or(|(nearest, _)| distance < nearest) {
                    let other = rules(zwin.marsh).role;
                    edge = Some((distance, edge_height(land, other)));
                }
            });
            let Some((distance, level)) = edge else {
                return height;
            };
            let most = level + distance * ZWIN_DUNE_SLOPE;
            height - near * (height - most).max(0.0)
        })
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
