//! The course of a reach: the control points a spline is drawn through, from
//! its uphill end to its downhill end.
//!
//! They are `centre, door, centre, door, ...`, as for a stream, but a tidal
//! creek winds more, so every centre is moved sideways, across the way the creek
//! runs through its hex: to one side in a hex an even number of steps from the
//! mouth hex, to the other in the next, so that a creek through a row of hexes
//! swings from side to side and has a bend in every hex. How far is a share
//! (from half to all) of `meander`, by the hex's own hash. A hex's centre is the same
//! point whichever reach asks, so reaches that meet at a fork meet at one point,
//! and a door is not moved, which is where reaches of two hexes meet.

use super::reaches::Reach;
use super::tree::Tree;
use crate::hex::{door_point, Hex};
use crate::point::Point;
use crate::random::cell_unit;

const SALT_MEANDER: u64 = 0x6372_6b6d_0001;

/// The point a creek runs through in `hex`: its centre, moved aside.
fn centre(tree: &Tree, hex: Hex, meander: f64, seed: u64) -> Point {
    let centre = hex.centre();
    let towards = match (tree.mouth_door(hex), tree.parent(hex)) {
        (Some(door), _) => door_point(hex.door_key(door)),
        (None, Some(parent)) => parent.centre(),
        (None, None) => return centre,
    };
    let along = towards - centre;
    let length = along.length();
    if length == 0.0 {
        return centre;
    }
    let across = Point::new(-along.y, along.x) * (1.0 / length);
    let side = if tree.depth(hex).is_multiple_of(2) {
        1.0
    } else {
        -1.0
    };
    let share = 0.5 + 0.5 * cell_unit(seed, i64::from(hex.q), i64::from(hex.r), SALT_MEANDER);
    centre + across * (side * share * meander)
}

/// The control points of `reach`, before the warp.
pub(super) fn control(tree: &Tree, reach: &Reach, meander: f64, seed: u64) -> Vec<Point> {
    let mut points = Vec::with_capacity(reach.hexes.len() * 2);
    for (index, hex) in reach.hexes.iter().enumerate() {
        points.push(centre(tree, *hex, meander, seed));
        if let Some(next) = reach.hexes.get(index + 1) {
            let direction = (0..6)
                .find(|direction| hex.neighbour(*direction) == *next)
                .expect("the hexes of a reach are neighbours");
            points.push(door_point(hex.door_key(direction)));
        }
    }
    if let Some(door) = reach.mouth {
        let last = reach.hexes[reach.hexes.len() - 1];
        points.push(door_point(last.door_key(door)));
    }
    points
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use super::*;
    use crate::layout::creeks::reaches::cut;

    /// A trunk of three hexes east from the mouth hex, which leaves west.
    fn row() -> Tree {
        let mut tree = Tree::new(BTreeMap::from([(Hex::new(0, 0), 3)]));
        tree.add(Hex::new(1, 0), Hex::new(0, 0));
        tree.add(Hex::new(2, 0), Hex::new(1, 0));
        tree.add(Hex::new(3, 0), Hex::new(2, 0));
        tree
    }

    #[test]
    fn a_creek_through_a_row_of_hexes_swings_to_alternate_sides_by_at_most_the_meander() {
        let tree = row();
        let mut sides = Vec::new();
        for hex in tree.hexes() {
            let moved = centre(&tree, hex, 6.0, 5);
            let aside = moved - hex.centre();
            assert!(aside.length() <= 6.0 + 1e-9 && aside.length() >= 3.0 - 1e-9);
            // The row is east-west, so the move is north or south, not along it.
            assert!(aside.x.abs() < 1e-9);
            sides.push(aside.y.signum());
        }
        assert_eq!(sides, [-1.0, 1.0, -1.0, 1.0]);
    }

    #[test]
    fn the_course_runs_through_the_doors_between_its_hexes_and_out_of_the_mouth() {
        let tree = row();
        let reaches = cut(&tree);
        assert_eq!(reaches.len(), 1);
        let points = control(&tree, &reaches[0], 6.0, 5);
        // Four centres, three doors between them, and the mouth door.
        assert_eq!(points.len(), 8);
        assert_eq!(points[1], door_point(Hex::new(3, 0).door_key(3)));
        assert_eq!(points[7], door_point(Hex::new(0, 0).door_key(3)));
    }

    #[test]
    fn two_reaches_that_meet_at_a_fork_meet_at_one_point() {
        let mut tree = row();
        tree.add(Hex::new(3, -1), Hex::new(2, 0));
        let reaches = cut(&tree);
        let fork = Hex::new(2, 0);
        let ends: Vec<Point> = reaches
            .iter()
            .filter(|reach| reach.hexes.contains(&fork))
            .map(|reach| {
                let points = control(&tree, reach, 6.0, 5);
                if reach.hexes[0] == fork {
                    points[0]
                } else {
                    points[points.len() - 1 - usize::from(reach.mouth.is_some())]
                }
            })
            .collect();
        assert_eq!(ends.len(), 3);
        assert!(ends.iter().all(|end| *end == ends[0]));
    }
}
