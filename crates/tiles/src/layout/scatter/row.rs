//! The rows of trees along planted lines: the pollard willows of a lane.
//!
//! A row is placed by distance along its line, measured from the end with the
//! smaller coordinates, so a given line always gets the same trees whichever
//! way it was found and whatever else is on the map. The two sides of the line
//! are staggered by half the spacing. A tree is left out where it would stand
//! in water or within the clearance of a water line or a pond, off the land, or
//! where the path crosses the lane (where the path follows the lane the trees
//! stand along it).

use std::cmp::Ordering;
use std::collections::BTreeMap;

use crate::hex::Hex;
use crate::kinds::{rules, Role, Row};
use crate::layout::lines::Line;
use crate::point::Point;
use crate::way::WayKind;

use super::trees::{Tree, TreeClass};
use super::water::Water;
use super::World;

/// How far a row tree keeps from the path where it crosses the lane, and from
/// water, beyond the edge of it, in metres.
const CLEARANCE: f64 = 2.5;

pub(super) fn build(world: &World, water: &Water) -> Vec<Tree> {
    let mut trees = Vec::new();
    let mut crossed: Option<Vec<Crossed>> = None;
    for line in world.lines {
        let Some(row) = line.family.row() else {
            continue;
        };
        let crossed = crossed.get_or_insert_with(|| crossed_stretches(world));
        for point in stand(line, row) {
            if is_kept(point, world, water, crossed) {
                trees.push(Tree {
                    point,
                    radius: row.crown,
                    height: row.height,
                    class: TreeClass::Row,
                    kind: line.kind,
                    by_the_tide: 0.0,
                });
            }
        }
    }
    trees
}

/// A line's points in a fixed direction: from the end with the smaller
/// coordinates (x first, then y). A closed line starts at its smallest point
/// and goes on to the smaller of its two neighbours.
fn oriented(line: &Line) -> Vec<Point> {
    let before = |first: Point, second: Point| {
        first
            .x
            .total_cmp(&second.x)
            .then(first.y.total_cmp(&second.y))
    };
    let mut points = line.points.clone();
    if line.closed {
        let smallest = (0..points.len())
            .min_by(|first, second| before(points[*first], points[*second]))
            .unwrap_or(0);
        points.rotate_left(smallest);
        if points.len() > 2 && before(points[points.len() - 1], points[1]) == Ordering::Less {
            points[1..].reverse();
        }
    } else if points.len() > 1 && before(points[points.len() - 1], points[0]) == Ordering::Less {
        points.reverse();
    }
    points
}

/// Where the trees of the row of `line` would stand: the first of the left
/// side a quarter of the spacing from the start, the first of the right side
/// three quarters, then every spacing.
fn stand(line: &Line, row: Row) -> Vec<Point> {
    let points = oriented(line);
    let mut segments: Vec<(Point, Point)> =
        points.windows(2).map(|pair| (pair[0], pair[1])).collect();
    if line.closed && points.len() > 2 {
        segments.push((points[points.len() - 1], points[0]));
    }
    let total: f64 = segments.iter().map(|(from, to)| from.distance(*to)).sum();
    let mut stand = Vec::new();
    for (side, first) in [(1.0, 0.25), (-1.0, 0.75)] {
        let mut distance = first * row.spacing;
        while distance < total {
            if let Some((point, normal)) = at_distance(&segments, distance) {
                stand.push(point + normal * (side * row.from_middle));
            }
            distance += row.spacing;
        }
    }
    stand
}

/// The point `distance` along the segments, and the unit normal to the line there.
fn at_distance(segments: &[(Point, Point)], distance: f64) -> Option<(Point, Point)> {
    let mut remaining = distance;
    for (from, to) in segments {
        let length = from.distance(*to);
        if length == 0.0 {
            continue;
        }
        if remaining <= length {
            let tangent = (*to - *from) * (1.0 / length);
            return Some((
                *from + tangent * remaining,
                Point::new(-tangent.y, tangent.x),
            ));
        }
        remaining -= length;
    }
    None
}

/// A stretch of a path longer than this, in metres, is filled in with points `FILL_SPACING` apart.
const LONGEST_GAP: f64 = 3.0;
const FILL_SPACING: f64 = 1.5;

/// A stretch of a path inside a hex of a planted line: the path's width and the points of its line.
struct Crossed {
    width: f64,
    points: Vec<Point>,
}

/// The stretches of every path inside the hexes of a planted line where the path
/// crosses it and does not follow it: the path goes through such a hex and
/// uses at least one door that is not a direction of the line.
fn crossed_stretches(world: &World) -> Vec<Crossed> {
    let mut lane_directions: BTreeMap<Hex, Vec<usize>> = BTreeMap::new();
    for line in world
        .lines
        .iter()
        .filter(|line| line.family.row().is_some())
    {
        for stretch in &line.stretches {
            let directions = lane_directions.entry(stretch.hex).or_default();
            directions.extend(stretch.entry.into_iter().chain(stretch.exit));
        }
    }
    let mut stretches = Vec::new();
    for path in world.paths {
        for (index, hex) in path.hexes.iter().enumerate() {
            let Some(directions) = lane_directions.get(hex) else {
                continue;
            };
            // The doors the path uses in this hex: the ones towards the hexes
            // before and after it. The ends of the path have one known.
            let mut doors = Vec::new();
            for neighbour in [index.checked_sub(1), Some(index + 1)]
                .into_iter()
                .flatten()
                .filter_map(|other| path.hexes.get(other))
            {
                doors.extend((0..6).find(|door| hex.neighbour(*door) == *neighbour));
            }
            let follows = !doors.is_empty() && doors.iter().all(|door| directions.contains(door));
            if follows {
                continue;
            }
            let corners = [hex.corner_points().to_vec()];
            let inside: Vec<Point> = close_set(&path.line)
                .into_iter()
                .filter(|point| point.inside(&corners))
                .collect();
            if !inside.is_empty() {
                stretches.push(Crossed {
                    width: path.width(),
                    points: inside,
                });
            }
        }
    }
    stretches
}

/// The points of `line` with points added along any stretch longer than `LONGEST_GAP`, so that a way
/// drawn with few points has some inside each hex it goes through. The generated path is sampled
/// closer than that and is left as it is.
fn close_set(line: &[Point]) -> Vec<Point> {
    let mut points = vec![line[0]];
    for pair in line.windows(2) {
        let length = pair[0].distance(pair[1]);
        let parts = if length > LONGEST_GAP {
            (length / FILL_SPACING).ceil() as usize
        } else {
            1
        };
        for part in 1..parts {
            points.push(pair[0] + (pair[1] - pair[0]) * (part as f64 / parts as f64));
        }
        points.push(pair[1]);
    }
    points
}

/// Whether a row tree stands at `point`: on land and not in water, clear of
/// water lines and ponds, and clear of the path where it crosses the lane.
fn is_kept(point: Point, world: &World, water: &Water, crossed: &[Crossed]) -> bool {
    let on_land = world
        .surface
        .ground(point)
        .is_some_and(|ground| matches!(rules(ground).role, Role::Ground(_)));
    if !on_land || water.comes_within(point, 0.0) {
        return false;
    }
    let near_water_line = world.lines.iter().any(|line| {
        line.family.is_water()
            && point.distance_to_line(&line.points, line.closed) <= line.width / 2.0 + CLEARANCE
    });
    let near_pond = world.ponds.iter().any(|pond| {
        point.inside(std::slice::from_ref(&pond.outline))
            || point.distance_to_line(&pond.outline, true) <= CLEARANCE
    });
    let near_crossing = crossed.iter().any(|stretch| {
        point.distance_to_line(&stretch.points, false)
            <= CLEARANCE + (stretch.width - WayKind::Footpath.width()) / 2.0
    });
    !(near_water_line || near_pond || near_crossing)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::kinds::{LineFamily, TileKind};
    use crate::layout::Origin;

    const ROW: Row = Row {
        spacing: 7.0,
        from_middle: 2.0,
        crown: 1.8,
        height: 4.0,
    };

    fn lane(points: Vec<Point>, closed: bool) -> Line {
        Line {
            origin: Origin::Tiles,
            kind: TileKind::Willows,
            family: LineFamily::Planted(ROW),
            straight: true,
            width: 2.5,
            closed,
            control: points.clone(),
            points,
            stretches: Vec::new(),
            flow: None,
        }
    }

    #[test]
    fn a_line_found_from_either_end_gets_the_same_row() {
        let points = vec![
            Point::new(40.0, 5.0),
            Point::new(20.0, 5.0),
            Point::new(0.0, 5.0),
            Point::new(-12.0, 25.0),
        ];
        let mut reversed = points.clone();
        reversed.reverse();
        let forward = stand(&lane(points, false), ROW);
        assert!(forward.len() > 10);
        assert_eq!(forward, stand(&lane(reversed, false), ROW));
    }

    #[test]
    fn a_closed_line_starts_at_its_smallest_point_whichever_point_and_way_round_it_is_given() {
        let square = vec![
            Point::new(0.0, 0.0),
            Point::new(20.0, 0.0),
            Point::new(20.0, 20.0),
            Point::new(0.0, 20.0),
        ];
        let wanted = stand(&lane(square.clone(), true), ROW);
        for turn in 0..4 {
            let mut turned = square.clone();
            turned.rotate_left(turn);
            let mut backwards = turned.clone();
            backwards.reverse();
            assert_eq!(stand(&lane(turned, true), ROW), wanted, "turn {turn}");
            assert_eq!(
                stand(&lane(backwards, true), ROW),
                wanted,
                "turn {turn} reversed"
            );
        }
    }

    #[test]
    fn the_sides_are_two_metres_from_the_middle_and_staggered_by_half_the_spacing() {
        let straight = lane(vec![Point::new(0.0, 0.0), Point::new(70.0, 0.0)], false);
        let trees = stand(&straight, ROW);
        let (left, right): (Vec<Point>, Vec<Point>) =
            trees.into_iter().partition(|tree| tree.y > 0.0);
        assert_eq!(left.len(), 10);
        assert_eq!(right.len(), 10);
        for tree in &left {
            assert!((tree.y - 2.0).abs() < 1e-9);
        }
        for tree in &right {
            assert!((tree.y + 2.0).abs() < 1e-9);
        }
        assert!((left[0].x - 1.75).abs() < 1e-9);
        assert!((right[0].x - 5.25).abs() < 1e-9);
        for pair in left.windows(2) {
            assert!((pair[1].x - pair[0].x - 7.0).abs() < 1e-9);
        }
    }
}
