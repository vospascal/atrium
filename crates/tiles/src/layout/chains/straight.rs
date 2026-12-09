//! A laid-out border (a fence, a hedge, a verge) as straight stretches.
//!
//! A border between two fields runs through the doors of its hexes, and along
//! any direction but the three axes of the grid the doors zigzag by about 7 m
//! either side of the line a person would draw. The midpoints of consecutive
//! doors do not: the two kinds of door lie on two parallel lines and every
//! midpoint on the one between them, so the zigzag goes and a run of doors on
//! one line is as it was. What is left is simplified (Douglas and Peucker: a
//! point stays if it is more than `TOLERANCE` off the straight line between
//! the points kept either side of it; on a long chain, stretches fitted to the
//! midpoints between the end nodes instead, because the nodes of a chain that
//! ends on a hex corner are half a door off the line of its doors), and where
//! a real corner was cut by the midpoints it is put back at the meeting of the
//! two straight stretches. The ends of an open chain stay exactly where they are.

use crate::point::Point;

/// How far a point may be off the straight line through its neighbours and be
/// left out, in metres. The doors of a border that does not run along an axis
/// of the grid are on two lines 14.7 m apart, so the midpoints of consecutive
/// doors zigzag by 7.4 m from one side to the other, 3.7 m either side of the
/// line a person would draw; a corner of the grid is cut by 3.7 m when the
/// midpoints are taken. Both are under this, and a jog of a hex is over it.
const TOLERANCE: f64 = 4.0;

/// A stretch shorter than this, between two longer ones that meet at an angle,
/// is a corner cut off by the midpoints, in metres.
const CUT_CORNER: f64 = 14.0;

/// The turn under which two stretches count as one direction: a corner is not
/// put back where the stretches are all but parallel, in degrees.
const PARALLEL: f64 = 12.0;

/// How many doors a chain has before its ends are left out of the simplifying.
const LONG_CHAIN: usize = 6;

/// `doors`, the points of a free chain (for an open one its end nodes and
/// every door between), as the corners of straight stretches that run through
/// the end nodes: the first stretch is the line from the first node to the
/// next real corner, the last from the last corner to the last node, and a
/// chain with no real corner is one stretch from node to node.
pub(super) fn straighten(doors: &[Point], closed: bool) -> Vec<Point> {
    if doors.len() < 3 {
        return doors.to_vec();
    }
    if closed {
        return ring(doors);
    }
    let last = doors.len() - 1;
    let midpoints = midpoints(doors);
    // The midpoints next to the end nodes are left out: a chain that begins
    // at the corner of a hex has its node a half door off the line of its
    // doors, and a line anchored on it would slant across the whole chain to
    // reach it.
    let inner = &midpoints[1..midpoints.len() - 1];
    // What is left is the line of the chain, and its real corners are the
    // points that join its stretches. A short chain is simplified against its
    // nodes, a long one fitted.
    let corners: Vec<Point> = if doors.len() < LONG_CHAIN {
        let mut all = vec![doors[0]];
        all.extend_from_slice(inner);
        all.push(doors[last]);
        let kept = simplified(&all);
        kept[1..kept.len() - 1].to_vec()
    } else {
        let fit = fitted(inner);
        fit[1..fit.len() - 1].to_vec()
    };
    let mut stretches = vec![doors[0]];
    stretches.extend(corners);
    stretches.push(doors[last]);
    sharpened(stretches, false)
}

/// How far a polyline turns from its first stretch to its last, in degrees:
/// left turns less right turns, so a zigzag is nothing and a line that comes
/// back the way it went is 180.
pub(super) fn turning(points: &[Point]) -> f64 {
    points
        .windows(3)
        .map(|corner| {
            let (before, after) = (corner[1] - corner[0], corner[2] - corner[1]);
            let cross = before.x * after.y - before.y * after.x;
            let dot = before.x * after.x + before.y * after.y;
            cross.atan2(dot).to_degrees()
        })
        .sum()
}

/// The shortest stretch a corner may leave either side of it, in metres: a
/// fence that bends is two lengths of fence, and not a short step.
const SHORTEST_LEG: f64 = 20.0;

/// How far a corner must be off the stretch it is put in, in metres, to count
/// as a corner and not as the stretch itself.
const REAL_CORNER: f64 = 1.0;

/// How far a corner of the straight stretches may be moved to a door, in metres.
const MOVE_CORNER: f64 = 10.0;

/// The ways to change stretch `stretch` of `straight` (the one from point
/// `stretch` to the next) by one corner, from the least change to the most:
/// a corner added in it, at a door of the chain or the middle between two,
/// wherever both legs are at least `SHORTEST_LEG` long; or a corner at either
/// end of it (not an end node) moved to a door or the middle between two
/// within `MOVE_CORNER`. A person who lays a fence round the corner of a pond
/// puts a corner of the field there, and the doors are where the grid says
/// the border has been.
pub(super) fn cornered(doors: &[Point], straight: &[Point], stretch: usize) -> Vec<Vec<Point>> {
    let (from, to) = (straight[stretch], straight[stretch + 1]);
    let places: Vec<Point> = doors.iter().copied().chain(midpoints(doors)).collect();
    let mut changes: Vec<(f64, Vec<Point>)> = Vec::new();
    for place in &places {
        let off = place.distance_to_segment(from, to);
        if off >= REAL_CORNER
            && place.distance(from) >= SHORTEST_LEG
            && place.distance(to) >= SHORTEST_LEG
        {
            let mut bent = straight[..=stretch].to_vec();
            bent.push(*place);
            bent.extend_from_slice(&straight[stretch + 1..]);
            changes.push((off, bent));
        }
    }
    for corner in [stretch, stretch + 1] {
        if corner == 0 || corner + 1 == straight.len() {
            continue;
        }
        for place in &places {
            let moved = place.distance(straight[corner]);
            if (REAL_CORNER..=MOVE_CORNER).contains(&moved) {
                let mut shifted = straight.to_vec();
                shifted[corner] = *place;
                changes.push((moved, shifted));
            }
        }
    }
    changes.sort_by(|first, second| first.0.total_cmp(&second.0));
    changes.into_iter().map(|(_, change)| change).collect()
}

/// The middle of every step from one door to the next.
fn midpoints(doors: &[Point]) -> Vec<Point> {
    doors
        .windows(2)
        .map(|pair| (pair[0] + pair[1]) * 0.5)
        .collect()
}

/// A ring of doors: the midpoints of its edges, simplified from the midpoint
/// that is farthest from the first.
fn ring(doors: &[Point]) -> Vec<Point> {
    let midpoints: Vec<Point> = (0..doors.len())
        .map(|index| (doors[index] + doors[(index + 1) % doors.len()]) * 0.5)
        .collect();
    let far = (1..midpoints.len())
        .max_by(|a, b| {
            midpoints[*a]
                .distance(midpoints[0])
                .total_cmp(&midpoints[*b].distance(midpoints[0]))
        })
        .unwrap_or(0);
    let first: Vec<Point> = midpoints[..=far].to_vec();
    let mut second: Vec<Point> = midpoints[far..].to_vec();
    second.push(midpoints[0]);
    let mut kept = simplified(&first);
    kept.pop();
    kept.extend(simplified(&second));
    kept.pop();
    sharpened(kept, true)
}

/// The points as straight stretches that each run through the middle of the
/// points they stand for: the line that fits a run best (least squares) when
/// none of its points is more than `TOLERANCE` off it, and otherwise the run
/// is cut at its farthest point and each part fitted. Douglas and Peucker
/// draw their stretches from one point to another, and the first and last
/// points of a zigzag are each as far off the line down its middle as the
/// zigzag goes: a line from one to the other would be that far off at the
/// other end, and the zigzag would stay. Corners are cut at a point, as there.
fn fitted(points: &[Point]) -> Vec<Point> {
    if points.len() <= 2 {
        return points.to_vec();
    }
    let count = points.len() as f64;
    let centre = points
        .iter()
        .fold(Point::new(0.0, 0.0), |sum, point| sum + *point)
        * (1.0 / count);
    let (mut xx, mut yy, mut xy) = (0.0, 0.0, 0.0);
    for point in points {
        let offset = *point - centre;
        xx += offset.x * offset.x;
        yy += offset.y * offset.y;
        xy += offset.x * offset.y;
    }
    let angle = 0.5 * (2.0 * xy).atan2(xx - yy);
    let along = Point::new(angle.cos(), angle.sin());
    let off = |point: Point| {
        let offset = point - centre;
        (offset.x * along.y - offset.y * along.x).abs()
    };
    let (farthest, worst) = (1..points.len() - 1)
        .map(|index| (index, off(points[index])))
        .fold(
            (0, 0.0),
            |best, found| if found.1 > best.1 { found } else { best },
        );
    if worst <= TOLERANCE {
        let onto = |point: Point| {
            let offset = point - centre;
            centre + along * (offset.x * along.x + offset.y * along.y)
        };
        return vec![onto(points[0]), onto(points[points.len() - 1])];
    }
    // The farthest point is a corner or a jog. Fit what is on each side of it
    // and put the corner where the two lines meet, if that is near it.
    let mut left = fitted(&points[..farthest]);
    let right = fitted(&points[farthest + 1..]);
    let corner = (left.len() >= 2 && right.len() >= 2)
        .then(|| {
            meeting(
                (left[left.len() - 2], left[left.len() - 1]),
                (right[0], right[1]),
            )
        })
        .flatten()
        .filter(|corner| corner.distance(points[farthest]) <= 2.0 * TOLERANCE);
    match corner {
        Some(corner) => {
            left.pop();
            left.push(corner);
            left.extend(right.into_iter().skip(1));
        }
        None => {
            left.push(points[farthest]);
            left.extend(right);
        }
    }
    left
}

/// Douglas and Peucker: the points of the polyline that stand out by more than
/// `TOLERANCE` from the straight line between the points kept either side.
fn simplified(points: &[Point]) -> Vec<Point> {
    let mut keep = vec![false; points.len()];
    keep[0] = true;
    keep[points.len() - 1] = true;
    let mut stack = vec![(0, points.len() - 1)];
    while let Some((first, last)) = stack.pop() {
        let mut farthest = (0.0, first);
        for index in first + 1..last {
            let off = points[index].distance_to_segment(points[first], points[last]);
            if off > farthest.0 {
                farthest = (off, index);
            }
        }
        if farthest.0 > TOLERANCE {
            keep[farthest.1] = true;
            stack.push((first, farthest.1));
            stack.push((farthest.1, last));
        }
    }
    points
        .iter()
        .zip(keep)
        .filter_map(|(point, keep)| keep.then_some(*point))
        .collect()
}

/// Where two straight lines meet, each through two points; `None` for lines
/// that are all but parallel.
fn meeting(first: (Point, Point), second: (Point, Point)) -> Option<Point> {
    let along_first = first.1 - first.0;
    let along_second = second.1 - second.0;
    let cross = along_first.x * along_second.y - along_first.y * along_second.x;
    let sine = cross / (along_first.length() * along_second.length());
    if sine.abs() < PARALLEL.to_radians().sin() {
        return None;
    }
    let between = second.0 - first.0;
    let on_first = (between.x * along_second.y - between.y * along_second.x) / cross;
    Some(first.0 + along_first * on_first)
}

/// The corners of a polyline (a ring if `closed`), where two long stretches
/// are joined by a short one, as the meeting of the two long ones.
fn sharpened(points: Vec<Point>, closed: bool) -> Vec<Point> {
    let count = points.len();
    let first = usize::from(!closed);
    let last = if closed {
        count
    } else {
        count.saturating_sub(2)
    };
    // Stretch `number` runs from vertex `number` to the next; where it is
    // replaced, `corners[number]` is the corner that stands for both its ends.
    let mut corners: Vec<Option<Point>> = vec![None; count];
    let mut number = first;
    while number < last {
        let at = |offset: usize| points[(number + offset + count - 1) % count];
        let (before, from, to, after) = (at(0), at(1), at(2), at(3));
        let short = from.distance(to);
        let wanted =
            short <= CUT_CORNER && before.distance(from) >= short && after.distance(to) >= short;
        let corner = if wanted {
            meeting((before, from), (to, after))
                .filter(|corner| corner.distance((from + to) * 0.5) <= CUT_CORNER / 2.0)
        } else {
            None
        };
        if corner.is_some() {
            corners[number] = corner;
            number += 2;
        } else {
            number += 1;
        }
    }
    let mut sharp = Vec::with_capacity(count);
    for (index, point) in points.iter().enumerate() {
        let previous = (index + count - 1) % count;
        if corners[index].is_some() {
            sharp.push(corners[index].unwrap_or(*point));
        } else if !(corners[previous].is_some() && (closed || index > 0)) {
            sharp.push(*point);
        }
    }
    sharp
}

#[cfg(test)]
mod tests {
    use super::*;

    fn line(points: &[(f64, f64)]) -> Vec<Point> {
        points.iter().map(|(x, y)| Point::new(*x, *y)).collect()
    }

    #[test]
    fn a_zigzag_of_doors_across_two_rows_is_one_straight_stretch() {
        // Doors on the east edges of hexes in a column: 25.5 m apart in y,
        // alternately 0 and 14.7 m in x, between a corner at each end.
        let doors = line(&[
            (7.4, 0.0),
            (0.0, 12.0),
            (14.7, 37.5),
            (0.0, 63.0),
            (14.7, 88.5),
            (7.4, 100.0),
        ]);
        let stretches = straighten(&doors, false);
        assert_eq!(stretches.len(), 2, "{stretches:?}");
        assert_eq!(stretches[0], doors[0]);
        assert_eq!(stretches[1], doors[5]);
    }

    #[test]
    fn doors_in_one_line_stay_where_they_were() {
        let doors = line(&[
            (0.0, 0.0),
            (14.7, 0.0),
            (44.0, 0.0),
            (73.0, 0.0),
            (80.0, 5.0),
        ]);
        let stretches = straighten(&doors, false);
        assert_eq!(stretches[0], doors[0]);
        assert_eq!(*stretches.last().unwrap(), doors[4]);
        for point in &stretches[1..stretches.len() - 1] {
            assert!(point.y.abs() < 6.0);
        }
    }

    #[test]
    fn a_real_corner_stays_a_corner() {
        // Two arms of three doors each meeting at a right angle at (60, 0).
        let doors = line(&[
            (0.0, 0.0),
            (15.0, 0.0),
            (30.0, 0.0),
            (45.0, 0.0),
            (60.0, 0.0),
            (60.0, 15.0),
            (60.0, 30.0),
            (60.0, 45.0),
            (60.0, 60.0),
        ]);
        let stretches = straighten(&doors, false);
        assert_eq!(stretches.len(), 3, "{stretches:?}");
        assert!(
            stretches[1].distance(Point::new(60.0, 0.0)) < 1e-9,
            "{stretches:?}"
        );
    }

    #[test]
    fn a_corner_is_added_at_the_door_nearest_to_the_stretch_that_leaves_both_legs_long() {
        let straight = line(&[(0.0, 0.0), (100.0, 0.0)]);
        let doors = line(&[
            (0.0, 0.0),
            (10.0, -3.0),
            (50.0, -6.0),
            (60.0, -12.0),
            (100.0, 0.0),
        ]);
        let bent = cornered(&doors, &straight, 0);
        // The door at (10, -3) and the middle (5, -1.5) leave a leg under 20 m;
        // of the rest the middle (30, -4.5) is the nearest to the stretch.
        assert_eq!(bent[0], line(&[(0.0, 0.0), (30.0, -4.5), (100.0, 0.0)]));
        for way in bent.iter().filter(|way| way.len() == 3) {
            assert!(way[1].distance(way[0]) >= SHORTEST_LEG);
            assert!(way[1].distance(way[2]) >= SHORTEST_LEG);
        }
    }

    #[test]
    fn a_corner_that_is_not_an_end_node_may_move_to_a_door_but_the_nodes_stay() {
        let straight = line(&[(0.0, 0.0), (40.0, 0.0), (80.0, 30.0)]);
        let doors = line(&[(0.0, 0.0), (40.0, -5.0), (80.0, 30.0)]);
        // The corner between the two stretches (point 1) may move to the door
        // 5 m off it; the end nodes, points 0 and 2, never move.
        let ways = cornered(&doors, &straight, 0);
        assert!(!ways.is_empty());
        assert!(ways
            .iter()
            .all(|way| way[0] == straight[0] && *way.last().unwrap() == straight[2]));
        assert!(ways.iter().any(|way| way[1] == doors[1]));
    }

    #[test]
    fn turning_is_left_less_right_so_a_zigzag_is_nothing_and_a_hairpin_is_half_a_turn() {
        let zigzag = line(&[(0.0, 0.0), (10.0, 5.0), (20.0, 0.0), (30.0, 5.0)]);
        assert!(turning(&zigzag).abs() < 1e-9, "{}", turning(&zigzag));
        let bend = line(&[(0.0, 0.0), (10.0, 0.0), (20.0, 10.0)]);
        assert!((turning(&bend) - 45.0).abs() < 1e-9);
        let hairpin = line(&[(0.0, 0.0), (20.0, 0.0), (20.0, 10.0), (0.0, 10.0)]);
        assert!((turning(&hairpin) - 180.0).abs() < 1e-9);
        let straight = line(&[(0.0, 0.0), (50.0, 0.0)]);
        assert_eq!(turning(&straight), 0.0);
    }

    #[test]
    fn the_ends_of_an_open_chain_are_kept_exactly() {
        let doors = line(&[(1.1, 2.2), (9.0, 14.0), (20.0, 3.0), (33.3, 4.4)]);
        let stretches = straighten(&doors, false);
        assert_eq!(stretches[0], doors[0]);
        assert_eq!(*stretches.last().unwrap(), doors[3]);
    }
}
