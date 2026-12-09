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
//!   beside the way across, on the other side from the swing before it if the
//!   hex before had one, so a long straight run becomes a train of bends. A
//!   wide creek swings once in a hex, half way across, which is a wave two
//!   hexes long; a narrow one swings twice, a quarter and three quarters of
//!   the way across, a wave one hex long, because a meander is about
//!   `meander_per_width` times as long as its channel is wide
//!   (`swings_in_a_hex`). A narrow one also swings once in the half hex at
//!   either end of it, between the door and the joint, however that half runs
//!   and by no more than `END_SWING` of its length: a side creek is often two
//!   hexes long, which is two such halves and nothing between them, and it was
//!   drawn as one straight line. How far out is `swing` plus `swing_per_width` for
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

/// How far out a swing between a door and a joint goes at most, as a part of the way between them:
/// more on so short a way is a hairpin.
const END_SWING: f64 = 0.3;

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

/// How many swings a creek of `width` makes in a hex it runs straight through. Two swings on
/// alternate sides are one wave, a hex is `SPACING` across, and a wave is `meander_per_width`
/// widths long, so that is two hexes' length over the wave's, to the nearest whole swing; but at
/// least one, and no more than two: a third would be a bend every 10 m, which a spline through
/// so few points turns into a zigzag.
fn swings_in_a_hex(width: f64, creek_rules: &CreekRules) -> usize {
    let wave = creek_rules.meander_per_width * width;
    ((2.0 * SPACING / wave).round() as usize).clamp(1, 2)
}

/// A swing in `hex` for a course that comes in at `entry` and goes out at `exit`: a point
/// about `wanted` metres to one side of the way across, `along` of the way from `entry` to `exit`
/// (a half is the middle), on `side` (1 for the left of
/// the way, -1 for the right) or, if there is no place for it there, the other. A place keeps
/// `margin` from the edges of the hex and `CENTRE_DETOUR` from its centre, and is as near to
/// `wanted` metres out as `more` more allows. It gives the place and the side it is on, or
/// `None` where there is no place.
fn swing(
    hex: Hex,
    (entry, exit): (Point, Point),
    along: f64,
    (wanted, more): (f64, f64),
    margin: f64,
    side: f64,
) -> Option<(Point, f64)> {
    let across = exit - entry;
    let left = Point::new(-across.y, across.x) * (1.0 / across.length());
    let middle = entry + across * along;
    let fit = |side: f64| {
        // The sizes from the wanted one outwards, a step more and a step less in turn.
        let steps = (more / SWING_STEP) as usize;
        (0..=2 * steps)
            .map(|number| {
                let step = number.div_ceil(2) as f64 * SWING_STEP;
                wanted + if number % 2 == 1 { step } else { -step }
            })
            .filter(|size| (LEAST_SWING..=wanted + more).contains(size))
            .map(|size| (middle + left * (side * size), size))
            .find(|(candidate, _)| {
                room(hex, *candidate) >= margin && candidate.distance(hex.centre()) >= CENTRE_DETOUR
            })
    };
    match (fit(side), fit(-side)) {
        (Some((point, size)), Some((_, other)))
            if (size - wanted).abs() <= (other - wanted).abs() + more =>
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
    // Where along the way across a hex the swings are.
    let places: &[f64] = if swings_in_a_hex(width, creek_rules) == 2 {
        &[0.25, 0.75]
    } else {
        &[0.5]
    };
    let two_in_a_hex = places.len() == 2;
    // How far out a hex's swings are wanted, and the side its hash gives the first.
    let wanted_in = |hex: Hex| {
        let (q, r) = (i64::from(hex.q), i64::from(hex.r));
        (creek_rules.swing + creek_rules.swing_per_width * width)
            * (1.0 - SWING_VARIATION * cell_unit(seed, q, r, SALT_SWING_SIZE))
    };
    let side_of = |hex: Hex| {
        let (q, r) = (i64::from(hex.q), i64::from(hex.r));
        if cell_unit(seed, q, r, SALT_SWING_SIDE) < 0.5 {
            1.0
        } else {
            -1.0
        }
    };
    // The swing of a narrow creek between a door and a joint of `hex`, on `side`.
    let end_swing = |hex: Hex, way: (Point, Point), side: f64| {
        let wanted = wanted_in(hex).min(END_SWING * way.0.distance(way.1));
        (two_in_a_hex && wanted >= LEAST_SWING)
            .then(|| swing(hex, way, 0.5, (wanted, 0.0), margin, side))
            .flatten()
    };
    // The side the next swing takes, if the hex before this one swung: the other
    // side from its last swing.
    let mut before: Option<f64> = None;
    let first_exit = if last >= 1 { crossings[0] } else { end };
    if let Some((point, taken)) = end_swing(hexes[0], (points[0], first_exit), side_of(hexes[0])) {
        points.push(point);
        before = Some(-taken);
    }
    for (index, hex) in hexes.iter().enumerate().skip(1) {
        points.push(crossings[index - 1]);
        let mut side = before.unwrap_or(side_of(*hex));
        if index == last && reach.mouth.is_none() {
            // The last half hex, from the door to the joint.
            if let Some((point, _)) = end_swing(*hex, (crossings[index - 1], end), side) {
                points.push(point);
            }
            continue;
        }
        if !swings[index] {
            before = None;
            continue;
        }
        let exit = if index < last { crossings[index] } else { end };
        let mut swung = false;
        for along in places {
            if let Some((point, taken)) = swing(
                *hex,
                (crossings[index - 1], exit),
                *along,
                (wanted_in(*hex), SWING_MORE),
                margin,
                side,
            ) {
                points.push(point);
                side = -taken;
                swung = true;
            }
        }
        before = swung.then_some(side);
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
                let reach = row(5, width);
                let points = control(&reach, &creek_rules, seed);
                // How far each swing is from the way across its hex, door to door: the points
                // between two doors, which are not in the first hex (the joint's).
                let is_door = |point: &Point| {
                    reach
                        .hexes
                        .iter()
                        .any(|hex| door_of(*hex, *point).is_some())
                };
                let doors: Vec<usize> = (0..points.len())
                    .filter(|at| is_door(&points[*at]))
                    .collect();
                let mut swings = Vec::new();
                for pair in doors.windows(2) {
                    for swing in &points[pair[0] + 1..pair[1]] {
                        swings.push(swing.distance_to_segment(points[pair[0]], points[pair[1]]));
                    }
                }
                assert!(!swings.is_empty(), "{width:?} seed {seed}");
                widest[index] += swings.iter().sum::<f64>() / swings.len() as f64 / 20.0;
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
    fn a_trunk_swings_once_in_a_hex_and_the_narrower_creeks_twice() {
        let creek_rules = creek_rules();
        assert_eq!(swings_in_a_hex(creek_rules.trunk_width, &creek_rules), 1);
        assert_eq!(swings_in_a_hex(creek_rules.reach_width, &creek_rules), 2);
        assert_eq!(swings_in_a_hex(creek_rules.tip_width, &creek_rules), 2);
        // A row of five hexes out through a mouth: the first hex has the joint and the half way
        // from it to the door, each of the four after it the whole way across.
        let (mut trunk_points, mut tip_points) = (0, 0);
        for seed in 1..=20 {
            trunk_points += control(&row(5, Width::Trunk), &creek_rules, seed).len();
            tip_points += control(&row(5, Width::Tip), &creek_rules, seed).len();
        }
        // Joint, four doors, mouth and four swings are ten; twice the swings and one in the
        // first half are fifteen. A swing with no place is left out and a detour round a
        // centre adds a point, so the counts are not exact: twenty trunks have about 200
        // points, and twenty tips at least four more each.
        assert!((190..=215).contains(&trunk_points), "{trunk_points}");
        assert!(tip_points >= trunk_points + 4 * 20, "{tip_points}");
    }

    #[test]
    fn a_tip_of_two_hexes_swings_in_both_its_halves_and_a_trunk_of_two_does_not() {
        let creek_rules = creek_rules();
        let two = |width: Width| Reach {
            hexes: vec![Hex::new(1, 0), Hex::new(0, 0)],
            mouth: None,
            width,
        };
        let (mut swings, mut longer) = (0, 0);
        for seed in 1..=30 {
            // A point that leads the course round a centre is not a swing.
            let is_detour = |point: &Point| {
                [Hex::new(1, 0), Hex::new(0, 0)]
                    .iter()
                    .any(|hex| (point.distance(hex.centre()) - CENTRE_DETOUR).abs() < 1e-6)
            };
            // Joint, door, joint and no swing between them for a trunk.
            let trunk = control(&two(Width::Trunk), &creek_rules, seed);
            assert_eq!(
                trunk.iter().filter(|point| !is_detour(point)).count(),
                3,
                "seed {seed}"
            );
            let tip: Vec<Point> = control(&two(Width::Tip), &creek_rules, seed)
                .into_iter()
                .filter(|point| !is_detour(point))
                .collect();
            swings += tip.len() - 3;
            let straight = tip[0].distance(tip[tip.len() - 1]);
            let course = curve::sample(&tip, false).points;
            let length: f64 = course
                .windows(2)
                .map(|pair| pair[0].distance(pair[1]))
                .sum();
            if length > 1.1 * straight {
                longer += 1;
            }
            // No swing is a hairpin: each is at most `END_SWING` of its half out.
            let door = tip
                .iter()
                .position(|point| door_of(Hex::new(1, 0), *point).is_some())
                .expect("the course crosses the door between its hexes");
            for (range, ends) in [
                (1..door, (tip[0], tip[door])),
                (door + 1..tip.len() - 1, (tip[door], tip[tip.len() - 1])),
            ] {
                for point in &tip[range] {
                    let out = point.distance_to_segment(ends.0, ends.1);
                    assert!(
                        out <= END_SWING * ends.0.distance(ends.1) + 1e-9,
                        "seed {seed}: {out:.1} m out on a way of {:.1} m",
                        ends.0.distance(ends.1)
                    );
                }
            }
        }
        // Sixty halves in thirty tips: most are long enough and have a place for their swing.
        assert!(swings >= 40, "{swings} swings in 60 halves");
        assert!(
            longer >= 15,
            "{longer} of 30 tips are over a tenth longer than straight"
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
