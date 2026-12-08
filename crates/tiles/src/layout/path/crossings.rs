//! Where the path crosses a water line, and where a gate stands.
//!
//! A gate is decided by the grounds on the two sides of the door the path goes
//! through; a door that is a line direction of either hex has none, because the
//! path is on a bridge there, or walks along the line (a dike, a lane).
//!
//! The two kinds of water line are bridged by two mechanisms, because they are
//! two kinds of line. A winding water line (a stream) has the hex's centre as
//! a control point and so does the path, so after the same warp both pass
//! through the same warped centre: the bridge is found by structure, there.
//! A straight line is never warped and its centre is not a control point, so
//! the warped path and the raw line meet somewhere near the centre and only
//! intersecting the two finds exactly where.

use crate::hex::{opposite, Hex, SPACING};
use crate::layout::ground::Grounds;
use crate::layout::lines::Line;
use crate::layout::links::Links;
use crate::meet::meet;
use crate::point::Point;

/// Whether the path needs a gate to go from `hex` through its door in
/// `direction` into the hex beyond: the grounds at the door differ and what
/// stands between them is a fence or a hedge. A door that is a line direction
/// of either hex has none.
pub(in crate::layout) fn needs_gate(
    grounds: &Grounds,
    links: &Links,
    hex: Hex,
    direction: usize,
) -> bool {
    let next = hex.neighbour(direction);
    let back = opposite(direction);
    let is_line_direction = |hex: Hex, door: usize| {
        links
            .get(hex)
            .is_some_and(|line_hex| line_hex.directions().contains(&door))
    };
    if is_line_direction(hex, direction) || is_line_direction(next, back) {
        return false;
    }
    match (grounds.at_door(hex, direction), grounds.at_door(next, back)) {
        (Some(from), Some(to)) => from != to && meet(from, to).needs_gate(),
        _ => false,
    }
}

/// Where two segments cross, if they do.
fn intersection(first: (Point, Point), second: (Point, Point)) -> Option<Point> {
    let along_first = first.1 - first.0;
    let along_second = second.1 - second.0;
    let denominator = along_first.x * along_second.y - along_first.y * along_second.x;
    if denominator == 0.0 {
        return None;
    }
    let between = second.0 - first.0;
    let on_first = (between.x * along_second.y - between.y * along_second.x) / denominator;
    let on_second = (between.x * along_first.y - between.y * along_first.x) / denominator;
    ((0.0..=1.0).contains(&on_first) && (0.0..=1.0).contains(&on_second))
        .then(|| first.0 + along_first * on_first)
}

/// Where a path (the points of its warped line) crosses the straight water
/// lines inside `hex`, nearest the hex's centre, and which way the path runs
/// there. There is an odd number of crossings when the path enters and leaves
/// the hex on different sides of the line; `None` only if rounding hides them all.
pub(super) fn bridge_on_straight_line(
    hex: Hex,
    path_line: &[Point],
    lines: &[Line],
) -> Option<(Point, Point)> {
    let centre = hex.centre();
    let corners = [hex.corner_points().to_vec()];
    let near = |segment: &[Point]| {
        segment
            .iter()
            .any(|point| point.distance(centre) <= SPACING)
    };
    let mut best: Option<(f64, Point, Point)> = None;
    for line in lines.iter().filter(|line| line.straight) {
        let mut segments: Vec<(Point, Point)> = line
            .points
            .windows(2)
            .map(|pair| (pair[0], pair[1]))
            .collect();
        if line.closed && line.points.len() > 2 {
            segments.push((line.points[line.points.len() - 1], line.points[0]));
        }
        for segment in segments.iter().filter(|(from, to)| near(&[*from, *to])) {
            for pair in path_line.windows(2).filter(|pair| near(pair)) {
                let Some(point) = intersection(*segment, (pair[0], pair[1])) else {
                    continue;
                };
                if !point.inside(&corners) {
                    continue;
                }
                let distance = point.distance(centre);
                if best.is_none_or(|(nearest, _, _)| distance < nearest) {
                    let along = pair[1] - pair[0];
                    let direction = along * (1.0 / along.length());
                    best = Some((distance, point, direction));
                }
            }
        }
    }
    best.map(|(_, point, direction)| (point, direction))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn two_segments_cross_where_they_cross_and_not_beyond_their_ends() {
        let across = intersection(
            (Point::new(-5.0, 0.0), Point::new(5.0, 0.0)),
            (Point::new(1.0, -3.0), Point::new(1.0, 4.0)),
        )
        .unwrap();
        assert!(across.distance(Point::new(1.0, 0.0)) < 1e-12);
        assert!(intersection(
            (Point::new(-5.0, 0.0), Point::new(5.0, 0.0)),
            (Point::new(7.0, -3.0), Point::new(7.0, 4.0)),
        )
        .is_none());
        assert!(intersection(
            (Point::new(0.0, 0.0), Point::new(5.0, 0.0)),
            (Point::new(0.0, 1.0), Point::new(5.0, 1.0)),
        )
        .is_none());
    }
}
