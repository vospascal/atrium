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
//! Some kinds of ground have more than a level and a wander, if their kind says
//! so: sand by the sea stands as the foredune's profile (`foredune`), which
//! takes the place of the sea's pull and is what the other borders then pull
//! from; wet ground by open water has swales (`swales`), part of the wander;
//! and chalk and slate stand as downs (`downs`), which come down to other land
//! on their own ground (the border between them stands at the other land's
//! level and pulls neither), and end in a cliff at the sea (`cliff`), which
//! takes the place of the sea's pull and of its calming of the wander; where the person has lowered chalk at the sea
//! the cliff gives way to ledges (`ledges`). Where two
//! kinds of downs meet, each is blended with the other near their border
//! (`DOWNS_BLENDED`).

use crate::kinds::{rules, Cliff, Land, Role, TileKind};
use crate::point::{smoothstep, Point};
use crate::random::value_noise;

use super::{cliff, downs, foredune, hills, ledges, slufter, swales, Surface};

/// The farthest a border pulls the height, in metres.
const LONGEST_REACH: f64 = 14.0;
/// The nearest a border pulls it, in metres.
const SHORTEST_REACH: f64 = 3.0;
/// How many metres of reach a metre of height to pull over gives.
const REACH_PER_METRE: f64 = 4.0;
/// Tells the noise of the relief apart from every other use of the seed.
const SALT_RELIEF: u64 = 0x6865_6967_6874_0001;

pub(super) fn height(surface: &Surface, point: Point, ground: TileKind, land: Land) -> f64 {
    let own = alone(surface, point, ground, land);
    let own = match land.cliff {
        Some(cliff) => up_to_the_land_beside(surface, point, ground, cliff, own),
        None => own,
    };
    if land.downs.is_none() {
        return own;
    }
    // the nearest border with another kind that stands as downs
    let mut beside: Option<(TileKind, Land, f64)> = None;
    surface
        .chains
        .index
        .within(point, DOWNS_BLENDED, |segment| {
            if !surface.chains.separates(segment.owner, ground) {
                return;
            }
            let other = surface.chains.other(segment.owner, ground);
            let Role::Ground(other_land) = rules(other).role else {
                return;
            };
            if other_land.downs.is_none() || other == ground {
                return;
            }
            let distance = segment.distance(point);
            if beside.is_none_or(|(_, _, nearest)| distance < nearest) {
                beside = Some((other, other_land, distance));
            }
        });
    let Some((other, other_land, distance)) = beside else {
        return own;
    };
    let share = 0.5 * (1.0 - smoothstep(0.0, DOWNS_BLENDED, distance));
    own + share * (alone(surface, point, other, other_land) - own)
}

/// How far from a border between two kinds that stand as downs the two are blended, in metres: half of each on
/// the border, from both sides, and the ground's own wholly from this far. Each kind comes down to other land
/// under its own scarp, measured from its own borders, and is cut by its own cliff from its own shore, so where
/// chalk met slate the two stood apart on their border (1.5 m in a tenth of a metre by a pasture, a wall's
/// height by the sea). Wide enough that a difference of 15 m leans the ground by no more than 1 in 2.5. By eye.
const DOWNS_BLENDED: f64 = 30.0;

/// How far from its border with a land with no cliff a ground with a cliff is lifted to that land's height where
/// the cliff cuts it lower, in metres: by eye, so the lift of a dune's 5 m leans the ground by no more than 1 in 1.3,
/// under the face's slope.
const END_BLENDED: f64 = 10.0;

/// The height `own` of `ground`, a ground with a cliff, at `point`, lifted near a border with a land with no cliff
/// to that land's own height there where it stands higher: on the border wholly, and from `END_BLENDED` away not at
/// all, by a smoothstep; only within `END_BLENDED` of its shore with open water, where the cliff cuts it, and fading
/// by a smoothstep away from it; and rising from that shore no steeper than the cliff's face, so the shore stays at 0. Of several such lands near, the one that lifts the most, so the lift has no step where the nearest of them
/// changes.
///
/// Where a cliff ends at the sea beside other land the cliff's foot, measured from its own shore, met that land as
/// measured from its own: by a heath, whose ground stands 2 m over the sea a few metres in, the chalk stood at its
/// foot's 0.1 m, a step of 1.7 m along the border down to the shore, and by sand's foredune more. Away from the
/// sea the scarp brings the down to the other land's level on the border, so nothing is lifted there.
fn up_to_the_land_beside(
    surface: &Surface,
    point: Point,
    ground: TileKind,
    cliff: Cliff,
    own: f64,
) -> f64 {
    // the nearest border with each land with no cliff within reach, and the nearest shore of this ground with open
    // water, the sea's or a lake's
    let mut beside: Vec<(TileKind, Land, f64)> = Vec::new();
    let mut from_the_water = END_BLENDED;
    surface.chains.index.within(point, END_BLENDED, |segment| {
        if !surface.chains.separates(segment.owner, ground) {
            return;
        }
        let distance = segment.distance(point);
        if surface.chains.borders_open_water(segment.owner) {
            from_the_water = from_the_water.min(distance);
            return;
        }
        let other = surface.chains.other(segment.owner, ground);
        let Role::Ground(other_land) = rules(other).role else {
            return;
        };
        if other_land.cliff.is_some() {
            return;
        }
        match beside.iter_mut().find(|(kind, ..)| *kind == other) {
            Some((_, _, nearest)) => *nearest = nearest.min(distance),
            None => beside.push((other, other_land, distance)),
        }
    });
    let mut lifted = own;
    for (other, other_land, distance) in beside {
        if distance >= END_BLENDED {
            continue;
        }
        // rising from the shore no steeper than the face, so the shore stays at 0
        let theirs =
            alone(surface, point, other, other_land).min(cliff.face_slope * from_the_water);
        // only where the cliff cuts the ground, by the water: away from it the scarp meets the other land already
        let share = (1.0 - smoothstep(0.0, END_BLENDED, distance))
            * (1.0 - smoothstep(0.0, END_BLENDED, from_the_water));
        lifted = lifted.max(own + share * (theirs - own));
    }
    lifted
}

/// Over how far from a wall behind a beach its border takes the wander of the rock away, in metres: by eye.
const WALL_WANDER: f64 = 30.0;

/// The height of `ground` at `point` by its own figures alone.
fn alone(surface: &Surface, point: Point, ground: TileKind, land: Land) -> f64 {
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
        // The sea's shore, for ground with a cliff, is the cliff's (`cliff::capped`): the down runs on to it,
        // wander and all, and the cliff cuts it off.
        if land.cliff.is_some() && surface.chains.borders_sea(chain) {
            continue;
        }
        let other = rules(surface.chains.other(chain, ground)).role;
        let edge = edge_height(land, other);
        // The sea's shore, for sand with a foredune, is held by the profile: it is
        // what the height already is, so it pulls it nowhere, but it still counts
        // against the other borders (on the shore itself it is the only one that
        // does, so the shore is at exactly 0) and the wander still dies away on it.
        // So is a border of a down with other land, by the scarp (`downs`).
        let held = (land.foredune && surface.chains.borders_sea(chain))
            || (land.downs.is_some()
                && matches!(other, Role::Ground(beside) if beside.downs.is_none()));
        let reach = if held {
            (REACH_PER_METRE * (land.level - edge).abs()).clamp(SHORTEST_REACH, LONGEST_REACH)
        } else {
            (REACH_PER_METRE * (level - edge).abs()).clamp(SHORTEST_REACH, LONGEST_REACH)
        };
        if distance >= reach {
            continue;
        }
        let mut fade = 1.0 - smoothstep(0.0, reach, distance);
        // a wall behind a beach does not calm the rock's wander: its top is as uneven as a sea cliff's
        if land.cliff.is_some() && matches!(other, Role::Ground(beside) if beside.foredune) {
            if let Some(walls) = surface.walls.as_ref() {
                fade *= walls
                    .nearest(point, WALL_WANDER)
                    .map_or(1.0, |(from, _)| smoothstep(0.0, WALL_WANDER, from));
            }
        }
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
        // a down rises with its raised tiles and comes down to other land under its scarp, and a cliff cuts it
        // off at the sea; the hills of other kinds' raised tiles are laid on after, as on any ground
        let down = land.downs.map_or(base, |downs| {
            downs::height(surface, point, ground, downs, base)
        });
        let cut = land.cliff.map_or(down, |profile| {
            let cut = cliff::capped(surface, point, profile, down);
            cliff::behind_a_beach(surface, point, profile, cut)
        });
        let shaped = hills::shape(surface, point, cut, over);
        // where the person has lowered chalk at the sea the ground has slipped, and stands in ledges (`ledges`)
        match land
            .cliff
            .and_then(|cliff| cliff.slips.map(|slips| (cliff, *slips)))
        {
            Some((cliff, slips)) => ledges::cut(surface, point, cliff, slips, shaped),
            None => shaped,
        }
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
pub(super) fn nearest_on(start: Point, end: Point, point: Point) -> Point {
    let along = end - start;
    let length_squared = along.x * along.x + along.y * along.y;
    if length_squared < 1e-12 {
        return start;
    }
    let share = (((point.x - start.x) * along.x + (point.y - start.y) * along.y) / length_squared)
        .clamp(0.0, 1.0);
    start + along * share
}

/// The height on a chain between `land` and what is on its other side: between two lands the mean of their
/// levels, but a down comes down to other land on its own ground, so a border of a down with other land is at
/// the other land's level, from both sides.
fn edge_height(land: Land, other: Role) -> f64 {
    match other {
        Role::Ground(beside) => match (land.downs, beside.downs) {
            (Some(_), None) => beside.level,
            (None, Some(_)) => land.level,
            (Some(_), Some(_)) | (None, None) => (land.level + beside.level) / 2.0,
        },
        Role::OpenWater(_) => 0.0,
        // A chain separates grounds, which are land or open water.
        Role::Pool(_) | Role::Line(_) => land.level,
    }
}
