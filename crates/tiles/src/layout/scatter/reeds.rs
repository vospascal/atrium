//! Clumps of reeds along the water: both sides of every water line, round every
//! pond, and along every shore that is a reeds border; none where the sea's salt
//! water reaches (`height/tidal.rs`): on a salt marsh, within a metre of a shore of
//! the sea, or up a line as far as its water is mostly the sea's. Reed stands where
//! the tide moves fresh water, up a river, as on the Dutch tidal rivers and up the
//! Fal; it does not stand in sea water.
//!
//! Each line is walked at fixed steps; at each step and on each side a clump is
//! present with a chance taken from the hash of the world cell it would stand
//! in, so what grows does not depend on where the walk started.

use crate::kinds::{rules, Role};
use crate::layout::height::SALT_FROM;
use crate::layout::index::Discs;
use crate::layout::lines::Origin;
use crate::layout::path::CrossingKind;
use crate::meet::Border;
use crate::point::Point;
use crate::random::cell_unit;

use super::nearby::Nearby;
use super::World;

/// How tall a clump of reeds stands, in metres.
pub(crate) const REED_HEIGHT: f64 = 1.5;
/// How far apart the steps of a walk are, in metres.
const STEP: f64 = 2.5;
/// The chance of a clump at a step, along lines, shores and ponds, and along tidal creeks.
const CHANCE: f64 = 0.55;
const CREEK_CHANCE: f64 = 0.3;
/// How far a clump stands from the edge of a line, round a pond, and from a shore line, in metres.
const BESIDE_LINE: f64 = 0.6;
const BESIDE_POND: f64 = 0.6;
const BESIDE_SHORE: f64 = 0.5;
/// How near a shore of the sea no clump stands, in metres: there its roots are in salt water at a spring tide.
/// By eye, a little more than a clump stands from a shore.
const FROM_THE_SALT: f64 = 1.0;
/// How near a bridge and the path no clump stands, in metres.
const FROM_BRIDGE: f64 = 3.0;
const FROM_PATH: f64 = 2.0;

const SALT_REEDS: u64 = 0x7265_6564_0001;

pub(super) fn build(world: &World, nearby: &Nearby) -> Vec<Point> {
    // Each candidate with the width of the line it is beside (none for a pond or a shore).
    let mut candidates: Vec<(Point, f64, Option<f64>)> = Vec::new();
    for line in world.lines.iter().filter(|line| line.family.is_water()) {
        let chance = match line.origin {
            Origin::Tiles => CHANCE,
            Origin::Creek => CREEK_CHANCE,
        };
        for (point, normal) in walk(&line.points, line.closed) {
            if world.surface.line_salt_share(line, point) >= SALT_FROM {
                continue;
            }
            for side in [1.0, -1.0] {
                let offset = side * (line.width / 2.0 + BESIDE_LINE);
                candidates.push((point + normal * offset, chance, Some(line.width)));
            }
        }
    }
    for chain in world
        .chains
        .iter()
        .filter(|chain| chain.border == Some(Border::Reeds))
    {
        for (point, normal) in walk(&chain.line, chain.closed) {
            for side in [1.0, -1.0] {
                candidates.push((point + normal * (side * BESIDE_SHORE), CHANCE, None));
            }
        }
    }
    for pond in world.ponds {
        for (point, _) in walk(&pond.outline, true) {
            let outward = point - pond.centre;
            let length = outward.length();
            if length > 0.0 {
                candidates.push((point + outward * (BESIDE_POND / length), CHANCE, None));
            }
        }
    }

    let bridges = Discs::new(
        world.bounds,
        world
            .paths
            .iter()
            .flat_map(|path| &path.crossings)
            .filter(|crossing| matches!(crossing.kind, CrossingKind::Bridge { .. }))
            .map(|crossing| (crossing.point, 0.0)),
    );
    candidates
        .into_iter()
        .filter(|(point, chance, _)| {
            let cell = |coordinate: f64| (coordinate / STEP).floor() as i64;
            cell_unit(world.seed, cell(point.x), cell(point.y), SALT_REEDS) < *chance
        })
        .filter(|(point, _, beside)| {
            // A narrow line runs into a wider one: no reeds in the wider one's water.
            beside.is_none_or(|width| {
                let mut on_the_bank = true;
                nearby.lines_near(*point, 0.0, |other, distance| {
                    if other.family.is_water() && other.width > width {
                        on_the_bank &= distance >= other.width / 2.0;
                    }
                });
                on_the_bank
            })
        })
        .filter(|(point, _, beside)| {
            // A shore or a pond has no reeds where a line of water runs into it: that is water, not
            // bank. (Beside a line they stand outside its water already.)
            beside.is_some() || !world.surface.in_arriving_water(*point)
        })
        .map(|(point, _, _)| point)
        .filter(|point| {
            let mut clear_of_bridges = true;
            bridges.near(*point, FROM_BRIDGE, |_, distance, _| {
                clear_of_bridges &= distance >= FROM_BRIDGE;
            });
            // nor on a salt marsh (`height/tidal.rs`), a slufter's floor included, nor by a shore of the sea (along
            // it, and on the bank of a ditch or a canal where it meets the sea)
            clear_of_bridges
                && nearby.path_clear_by(*point, FROM_PATH)
                && !in_open_water(*point, nearby)
                && !world.surface.in_a_salt_marsh(*point)
                && world.surface.distance_to_salt_shore(*point, FROM_THE_SALT) >= FROM_THE_SALT
        })
        .collect()
}

/// Whether `point` is inside a region of open water: reeds do not grow in a lake.
fn in_open_water(point: Point, nearby: &Nearby) -> bool {
    nearby
        .patches
        .holding(point)
        .any(|held| matches!(rules(held.region.ground).role, Role::OpenWater(_)))
}

/// Points `STEP` apart along a line, each with the unit normal to the line there.
fn walk(points: &[Point], closed: bool) -> Vec<(Point, Point)> {
    let mut segments: Vec<(Point, Point)> =
        points.windows(2).map(|pair| (pair[0], pair[1])).collect();
    if closed && points.len() > 2 {
        segments.push((points[points.len() - 1], points[0]));
    }
    let mut walked = Vec::new();
    // How far into the next step the walk already is.
    let mut carried = 0.0;
    for (from, to) in segments {
        let along = to - from;
        let length = along.length();
        if length == 0.0 {
            continue;
        }
        let tangent = along * (1.0 / length);
        let normal = Point::new(-tangent.y, tangent.x);
        let mut distance = carried;
        while distance < length {
            walked.push((from + tangent * distance, normal));
            distance += STEP;
        }
        carried = distance - length;
    }
    walked
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_walk_has_a_point_every_step_with_a_normal_at_a_right_angle() {
        let line = [
            Point::new(0.0, 0.0),
            Point::new(10.0, 0.0),
            Point::new(10.0, 5.0),
        ];
        let walked = walk(&line, false);
        // Steps at 0, 2.5, 5, 7.5 along the first segment, then at 10, 12.5 along the whole line.
        assert_eq!(walked.len(), 6);
        assert_eq!(walked[1].0, Point::new(2.5, 0.0));
        assert_eq!(walked[1].1, Point::new(0.0, 1.0));
        assert!(walked[5].0.distance(Point::new(10.0, 2.5)) < 1e-9);
        let ring = [
            Point::new(0.0, 0.0),
            Point::new(5.0, 0.0),
            Point::new(5.0, 5.0),
        ];
        assert!(walk(&ring, true).len() > walk(&ring, false).len() - 1);
    }
}
