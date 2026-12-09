//! The course of a reach: the control points a spline is drawn through, from
//! its uphill end to its downhill end. None of them is at the centre of a hex,
//! and no two creeks turn at the same places in their hexes, so a creek does not
//! read as the hex lattice it grew on.
//!
//! * The *joints*, where a reach starts or ends in a fork or a tip, are one
//!   seeded point inside the hex, a distance `joint` from its centre and in any
//!   direction. A hex has one joint whichever reach asks, so the reaches that
//!   meet at a fork meet at one point. A reach that runs out through a mouth
//!   ends at the middle of the door, which is where the shore pins it.
//! * Between the joints it crosses the door to each next hex *somewhere along*
//!   the door, a seeded point that keeps the creek's half width and
//!   `door_margin` from the door's ends, so that creeks in hexes side by side
//!   keep apart.
//! * A hex that the lattice runs the creek through nearly straight (it leaves
//!   by the door opposite the one it came in by, or the middles of the doors
//!   before, in and after it turn by less than 15 degrees, as in the zigzag of
//!   two directions that makes a straight line) gets a *swing*: one more point
//!   beside the way across, on the other side from the swing of the hex before
//!   it if that had one, so a long straight run becomes a train of bends, a
//!   wave two hexes long. How far out is `swing` plus `swing_per_width` for
//!   every metre of the creek's width, three quarters to all of it by the hex's
//!   own hash, so a trunk swings wider than a tip, but never nearer to the edge
//!   of the hex than the creek's half width and the door margin, nor nearer to
//!   its centre than three metres: where there is no place for it on its side
//!   it swings to the other, and where there is none on either it does not
//!   swing.
//! * Last, a course that would pass within two metres of the centre of a hex it
//!   runs through is led round it, three metres off, because a centre is what
//!   the eye finds a lattice by.

use super::reaches::Reach;
use crate::hex::{door_point, Hex, RADIUS, SPACING};
use crate::kinds::CreekRules;
use crate::layout::curve;
use crate::point::Point;
use crate::random::cell_unit;

const SALT_JOINT_DISTANCE: u64 = 0x6372_6b6a_0001;
const SALT_JOINT_DIRECTION: u64 = 0x6372_6b6a_0002;
const SALT_DOOR: u64 = 0x6372_6b64_0001;
const SALT_SWING_SIZE: u64 = 0x6372_6b73_0001;
const SALT_SWING_SIDE: u64 = 0x6372_6b73_0002;

/// How much the lattice may turn at a door for the hexes either side of it to count as straight, in degrees.
const NEARLY_STRAIGHT: f64 = 15.0;

/// The share of the swing a hex's own hash may take away.
const SWING_VARIATION: f64 = 0.25;

/// A swing of less than this is not a bend, in metres, and is left out.
const LEAST_SWING: f64 = 1.0;

/// How finely the place for a swing is searched, in metres.
const SWING_STEP: f64 = 0.5;

/// How much further out than wanted a swing may go to be clear of the centre, in metres.
const SWING_MORE: f64 = 4.0;

/// How near to the centre of a hex it runs through a course may come, in metres.
const CENTRE_CLEARANCE: f64 = 2.0;

/// How far from the centre a course that came nearer is led round it, in metres.
const CENTRE_DETOUR: f64 = 3.0;

/// How many times a hex's course is led round its centre before it is left as it is.
const DETOURS: usize = 4;

/// Where the forks and the tips of `hex` are: its joint.
fn joint(hex: Hex, creek_rules: &CreekRules, seed: u64) -> Point {
    let (q, r) = (i64::from(hex.q), i64::from(hex.r));
    let (nearest, furthest) = creek_rules.joint;
    let distance = nearest + (furthest - nearest) * cell_unit(seed, q, r, SALT_JOINT_DISTANCE);
    let direction = std::f64::consts::TAU * cell_unit(seed, q, r, SALT_JOINT_DIRECTION);
    hex.centre() + Point::new(direction.cos(), direction.sin()) * distance
}

/// Where a creek of `width` crosses the door of `hex` in `direction`: anywhere along the door that
/// keeps its half width and the margin from both ends.
fn crossing(hex: Hex, direction: usize, width: f64, creek_rules: &CreekRules, seed: u64) -> Point {
    let door = hex.door_key(direction);
    let corners = hex.corner_points();
    let along = corners[(direction + 1) % 6] - corners[direction];
    let along = along * (1.0 / along.length());
    let room = (RADIUS / 2.0 - width / 2.0 - creek_rules.door_margin).max(0.0);
    let unit = cell_unit(seed, i64::from(door.0), i64::from(door.1), SALT_DOOR);
    door_point(door) + along * ((2.0 * unit - 1.0) * room)
}

/// How far inside the edges of `hex` the point is: its distance to the nearest edge, which is
/// negative when it is outside.
fn room(hex: Hex, point: Point) -> f64 {
    let aside = point - hex.centre();
    (0..6)
        .map(|direction| {
            let towards = hex.neighbour(direction).centre() - hex.centre();
            let along = (aside.x * towards.x + aside.y * towards.y) / towards.length();
            SPACING / 2.0 - along
        })
        .fold(f64::INFINITY, f64::min)
}

/// How far the way from `from` through `through` to `to` turns at `through`, in degrees.
fn turn(from: Point, through: Point, to: Point) -> f64 {
    let (first, second) = (through - from, to - through);
    let cross = first.x * second.y - first.y * second.x;
    let dot = first.x * second.x + first.y * second.y;
    cross.atan2(dot).to_degrees().abs()
}

/// The swing in `hex` for a course that comes in at `entry` and goes out at `exit`: a point
/// about `wanted` metres to one side of the middle of the way across, on `side` (1 for the left of
/// the way, -1 for the right) or, if there is no place for it there, the other. A place keeps
/// `margin` from the edges of the hex and `CENTRE_DETOUR` from its centre, and is as near to
/// `wanted` metres out as `SWING_MORE` more allows. It gives the place and the side it is on, or
/// `None` where there is no place.
fn swing(
    hex: Hex,
    (entry, exit): (Point, Point),
    wanted: f64,
    margin: f64,
    side: f64,
) -> Option<(Point, f64)> {
    let across = exit - entry;
    let left = Point::new(-across.y, across.x) * (1.0 / across.length());
    let middle = (entry + exit) * 0.5;
    let fit = |side: f64| {
        // The sizes from the wanted one outwards, a step more and a step less in turn.
        let steps = (SWING_MORE / SWING_STEP) as usize;
        (0..=2 * steps)
            .map(|number| {
                let step = number.div_ceil(2) as f64 * SWING_STEP;
                wanted + if number % 2 == 1 { step } else { -step }
            })
            .filter(|size| (LEAST_SWING..=wanted + SWING_MORE).contains(size))
            .map(|size| (middle + left * (side * size), size))
            .find(|(candidate, _)| {
                room(hex, *candidate) >= margin && candidate.distance(hex.centre()) >= CENTRE_DETOUR
            })
    };
    match (fit(side), fit(-side)) {
        (Some((point, size)), Some((_, other)))
            if (size - wanted).abs() <= (other - wanted).abs() + SWING_MORE =>
        {
            Some((point, side))
        }
        (Some((point, _)), None) => Some((point, side)),
        (_, Some((point, _))) => Some((point, -side)),
        (None, None) => None,
    }
}

/// The control points of `reach`, before the warp.
pub(super) fn control(reach: &Reach, creek_rules: &CreekRules, seed: u64) -> Vec<Point> {
    let width = reach.width.metres(creek_rules);
    let margin = width / 2.0 + creek_rules.door_margin;
    let hexes = &reach.hexes;
    let last = hexes.len() - 1;
    // The directions between the hexes of the reach, one after another.
    let directions: Vec<usize> = hexes
        .windows(2)
        .map(|pair| {
            (0..6)
                .find(|direction| pair[0].neighbour(*direction) == pair[1])
                .expect("the hexes of a reach are neighbours")
        })
        .collect();
    // The doors the reach goes out by: one for each hex but the last, and the mouth's if it has
    // one. These are the middles of the doors, which is how the lattice runs it.
    let mut doors: Vec<Point> = (0..last)
        .map(|index| door_point(hexes[index].door_key(directions[index])))
        .collect();
    let end = match reach.mouth {
        Some(door) => {
            let mouth = door_point(hexes[last].door_key(door));
            doors.push(mouth);
            mouth
        }
        None => joint(hexes[last], creek_rules, seed),
    };
    // The hexes that swing: those the lattice runs the creek through nearly straight. The first
    // has the joint in it, and the last has no way out unless it has a mouth.
    let swings: Vec<bool> = (0..=last)
        .map(|index| {
            let Some(exit) = doors.get(index).filter(|_| index >= 1) else {
                return false;
            };
            let leaving = if index < last {
                Some(directions[index])
            } else {
                reach.mouth
            };
            let turns_at_the_entry =
                index >= 2 && turn(doors[index - 2], doors[index - 1], *exit) >= NEARLY_STRAIGHT;
            let turns_at_the_exit = doors
                .get(index + 1)
                .is_some_and(|next| turn(doors[index - 1], *exit, *next) >= NEARLY_STRAIGHT);
            leaving == Some(directions[index - 1]) || !(turns_at_the_entry || turns_at_the_exit)
        })
        .collect();
    let crossings: Vec<Point> = (0..last)
        .map(|door| crossing(hexes[door], directions[door], width, creek_rules, seed))
        .collect();
    let mut points = vec![joint(hexes[0], creek_rules, seed)];
    // The side of the swing of the hex before this one, if it swung.
    let mut before: Option<f64> = None;
    for (index, hex) in hexes.iter().enumerate().skip(1) {
        points.push(crossings[index - 1]);
        if !swings[index] {
            before = None;
            continue;
        }
        let (q, r) = (i64::from(hex.q), i64::from(hex.r));
        let side = before.unwrap_or(if cell_unit(seed, q, r, SALT_SWING_SIDE) < 0.5 {
            1.0
        } else {
            -1.0
        });
        let exit = if index < last { crossings[index] } else { end };
        let wanted = (creek_rules.swing + creek_rules.swing_per_width * width)
            * (1.0 - SWING_VARIATION * cell_unit(seed, q, r, SALT_SWING_SIZE));
        if let Some((point, taken)) =
            swing(*hex, (crossings[index - 1], exit), wanted, margin, side)
        {
            points.push(point);
            before = Some(-taken);
        } else {
            before = None;
        }
    }
    points.push(end);
    for hex in hexes {
        keep_off_the_centre(&mut points, *hex);
    }
    points
}

/// Leads the spline through `points` round the centre of `hex` where it comes nearer to it than
/// `CENTRE_CLEARANCE`, by a control point `CENTRE_DETOUR` from the centre, on the side the course
/// passes it. The ends are not moved: a joint is the same point for every reach that meets there.
fn keep_off_the_centre(points: &mut Vec<Point>, hex: Hex) {
    let centre = hex.centre();
    for _ in 0..DETOURS {
        let sampled = curve::sample(points, false);
        let (nearest, distance) = sampled
            .points
            .iter()
            .enumerate()
            .map(|(index, point)| (index, point.distance(centre)))
            .fold((0, f64::INFINITY), |best, here| {
                if here.1 < best.1 {
                    here
                } else {
                    best
                }
            });
        if distance >= CENTRE_CLEARANCE {
            return;
        }
        // The control point the course has passed last before the nearest sample.
        let before = sampled
            .at_control
            .iter()
            .rposition(|at| *at <= nearest)
            .expect("the first control point is the first sample");
        let away = if distance > 1e-9 {
            (sampled.points[nearest] - centre) * (1.0 / distance)
        } else {
            // Right at the centre: to the left of the way the course is going.
            let ahead = sampled.points[(nearest + 1).min(sampled.points.len() - 1)]
                - sampled.points[nearest.saturating_sub(1)];
            Point::new(-ahead.y, ahead.x) * (1.0 / ahead.length())
        };
        points.insert(before + 1, centre + away * CENTRE_DETOUR);
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use super::*;
    use crate::kinds::{rules, TileKind};
    use crate::layout::creeks::reaches::{cut, Width};
    use crate::layout::creeks::tree::Tree;

    fn creek_rules() -> CreekRules {
        rules(TileKind::Marsh).creeks.unwrap()
    }

    /// A reach of `length` hexes running west along a row, from the uphill end in `(length - 1, 0)`
    /// to the mouth hex at the origin, which leaves by its western door.
    fn row(length: i32, width: Width) -> Reach {
        Reach {
            hexes: (0..length).rev().map(|q| Hex::new(q, 0)).collect(),
            mouth: Some(3),
            width,
        }
    }

    /// The door of `hex` that `point` is on, wherever along it.
    fn door_of(hex: Hex, point: Point) -> Option<usize> {
        let corners = hex.corner_points();
        (0..6).find(|direction| {
            point.distance_to_segment(corners[*direction], corners[(*direction + 1) % 6]) < 1e-6
        })
    }

    #[test]
    fn a_joint_is_the_joint_range_from_its_hex_centre_in_every_direction_round_it() {
        let creek_rules = creek_rules();
        let (nearest, furthest) = creek_rules.joint;
        let mut sectors = [0; 12];
        for seed in 1..=10 {
            for q in -6..6 {
                let hex = Hex::new(q, 3);
                let aside = joint(hex, &creek_rules, seed) - hex.centre();
                assert!(aside.length() >= nearest - 1e-9 && aside.length() <= furthest + 1e-9);
                let angle = aside.y.atan2(aside.x).to_degrees().rem_euclid(360.0);
                sectors[(angle / 30.0) as usize % 12] += 1;
            }
        }
        // Sixty joints in twelve sectors of thirty degrees: none is empty.
        assert!(sectors.iter().all(|count| *count > 0), "{sectors:?}");
        assert_eq!(
            joint(Hex::new(2, 3), &creek_rules, 4),
            joint(Hex::new(2, 3), &creek_rules, 4)
        );
    }

    #[test]
    fn two_reaches_that_meet_at_a_fork_meet_at_one_point_that_is_not_the_hex_centre() {
        let creek_rules = creek_rules();
        let mut tree = Tree::new(BTreeMap::from([(Hex::new(0, 0), 3)]));
        tree.add(Hex::new(1, 0), Hex::new(0, 0));
        tree.add(Hex::new(2, 0), Hex::new(1, 0));
        tree.add(Hex::new(3, 0), Hex::new(2, 0));
        tree.add(Hex::new(3, -1), Hex::new(2, 0));
        let reaches = cut(&tree);
        let fork = Hex::new(2, 0);
        let ends: Vec<Point> = reaches
            .iter()
            .filter(|reach| reach.hexes.contains(&fork))
            .map(|reach| {
                let points = control(reach, &creek_rules, 5);
                if reach.hexes[0] == fork {
                    points[0]
                } else {
                    points[points.len() - 1 - usize::from(reach.mouth.is_some())]
                }
            })
            .collect();
        assert_eq!(ends.len(), 3);
        assert!(ends.iter().all(|end| *end == ends[0]));
        assert!(ends[0].distance(fork.centre()) >= creek_rules.joint.0 - 1e-9);
    }

    #[test]
    fn a_course_crosses_each_door_along_it_with_room_to_spare_and_ends_in_the_middle_of_the_mouth_door(
    ) {
        let creek_rules = creek_rules();
        let reach = row(5, Width::Trunk);
        let half_width = creek_rules.trunk_width / 2.0;
        let mut off_the_middle = 0;
        for seed in 1..=20 {
            let points = control(&reach, &creek_rules, seed);
            for pair in reach.hexes.windows(2) {
                // The door between the two hexes: the western door of the first.
                let corners = pair[0].corner_points();
                let (start, end) = (corners[3], corners[4]);
                let crossings: Vec<Point> = points
                    .iter()
                    .copied()
                    .filter(|point| door_of(pair[0], *point) == Some(3))
                    .collect();
                assert_eq!(crossings.len(), 1, "seed {seed}");
                let kept = (crossings[0].distance(start)).min(crossings[0].distance(end));
                assert!(
                    kept >= half_width + creek_rules.door_margin - 1e-9,
                    "seed {seed}: {kept:.2} m from the end of a door"
                );
                if crossings[0].distance(door_point(pair[0].door_key(3))) > 0.5 {
                    off_the_middle += 1;
                }
            }
            let mouth = door_point(Hex::new(0, 0).door_key(3));
            assert_eq!(*points.last().unwrap(), mouth);
        }
        assert!(off_the_middle > 40, "{off_the_middle} of 80 off the middle");
    }

    #[test]
    fn no_control_point_is_at_a_hex_centre_and_no_course_comes_within_two_metres_of_one() {
        let creek_rules = creek_rules();
        for width in [Width::Trunk, Width::Reach, Width::Tip] {
            for length in 1..=5 {
                let reach = row(length, width);
                for seed in 1..=30 {
                    let points = control(&reach, &creek_rules, seed);
                    for hex in &reach.hexes {
                        for point in &points {
                            assert!(point.distance(hex.centre()) > 1.0, "{width:?} seed {seed}");
                        }
                        let course = curve::sample(&points, false).points;
                        let nearest = hex.centre().distance_to_line(&course, false);
                        assert!(
                            nearest >= CENTRE_CLEARANCE - 0.3,
                            "{width:?} of {length} hexes, seed {seed}: {nearest:.2} m from a centre"
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn a_row_of_hexes_swings_in_each_but_the_first_on_alternate_sides_and_a_trunk_swings_wider_than_a_tip(
    ) {
        let creek_rules = creek_rules();
        let reach = row(5, Width::Trunk);
        let mut widest = [0.0_f64; 2];
        let mut plain = 0;
        for seed in 1..=20 {
            let trunk = control(&reach, &creek_rules, seed);
            // The joint, then a door and a swing for each of the four hexes after the first, and the
            // mouth: none of the swings is dropped for want of room in a straight row. A course that
            // came near a centre has a point more, and is not looked at here.
            assert!(trunk.len() > 1 + 4 * 2, "seed {seed}");
            if trunk.len() == 1 + 4 * 2 + 1 {
                plain += 1;
            } else {
                continue;
            }
            // The side of the way each swing is on, by the cross product of the way across the hex
            // from door to door with the way from the first door to the swing.
            let sides: Vec<f64> = (1..=4)
                .map(|hex| {
                    let entry = trunk[2 * hex - 1];
                    let across = trunk[2 * hex + 1] - entry;
                    let aside = trunk[2 * hex] - entry;
                    (across.x * aside.y - across.y * aside.x).signum()
                })
                .collect();
            assert!(
                sides.windows(2).all(|pair| pair[0] != pair[1]),
                "seed {seed}: swings on sides {sides:?}"
            );
            for (index, width) in [Width::Trunk, Width::Tip].into_iter().enumerate() {
                let points = control(&row(5, width), &creek_rules, seed);
                let course = curve::sample(&points, false).points;
                let aside = course.iter().map(|point| point.y.abs()).fold(0.0, f64::max);
                widest[index] += aside / 20.0;
            }
        }
        assert!(plain >= 12, "{plain} of 20 courses need no detour");
        assert!(
            widest[0] > widest[1] + 1.0,
            "a trunk swings {:.1} m, a tip {:.1} m",
            widest[0],
            widest[1]
        );
    }

    #[test]
    fn a_course_keeps_to_its_own_hexes() {
        let creek_rules = creek_rules();
        for width in [Width::Trunk, Width::Reach, Width::Tip] {
            let reach = row(5, width);
            for seed in 1..=30 {
                let points = control(&reach, &creek_rules, seed);
                let course = curve::sample(&points, false).points;
                // The last point is on the mouth door, which is the edge of the hex.
                for point in &course[..course.len() - 1] {
                    assert!(
                        reach.hexes.contains(&Hex::containing(*point)),
                        "{width:?} seed {seed}: {point:?} is in {:?}",
                        Hex::containing(*point)
                    );
                }
            }
        }
    }
}
