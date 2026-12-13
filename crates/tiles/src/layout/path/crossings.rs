//! Where a path crosses a water line, and where a gate stands.
//!
//! A gate is decided by the grounds on the two sides of the door the path goes
//! through; a door that is a line direction of either hex has none, because the
//! path is on a bridge there, or walks along the line (a dike, a lane).
//!
//! A water line is bridged by one of two mechanisms, by how it crosses its hex.
//! A winding water line (a stream) that turns at the hex's centre has the centre
//! as a control point and so does the path, so after the same warp both pass
//! through the same warped centre: the bridge is found by structure, there.
//! A straight line is never warped and its centre is not a control point, and
//! neither is it for a line that crosses between doors 120 degrees apart (see
//! `lines::passes_through_centre`), so the warped path and the line meet
//! somewhere near the centre and only intersecting the two finds exactly where.

use super::{Crossing, CrossingKind};
use crate::hex::{opposite, Hex, SPACING};
use crate::layout::chains::Chain;
use crate::layout::ground::Grounds;
use crate::layout::index::segments_of;
use crate::layout::lines::{Line, Origin};
use crate::layout::links::Links;
use crate::layout::sixths::Segment;
use crate::meet::meet;
use crate::point::Point;

/// Two crossings of one kind closer than this, in metres, are one: the path went through a point
/// where two of its segments, or two of the line's, meet.
const SAME_CROSSING: f64 = 0.05;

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

/// Where the path (the points of its warped line) goes through the border that
/// stands in the door of `hex` in `direction`, and which way it runs there: the
/// crossing of the path with the chain that has the door, nearest to `door`,
/// which is where the path would go through the door if the border did.
/// `None` if no chain has the door, or the path does not cross it.
pub(super) fn gate_on_border(
    chains: &[Chain],
    hex: Hex,
    direction: usize,
    path_line: &[Point],
    door: Point,
) -> Option<(Point, Point)> {
    let key = hex.door_key(direction);
    let chain = chains.iter().find(|chain| {
        chain
            .segments
            .iter()
            .any(|(segment, _)| matches!(segment, Segment::Half { door, .. } if *door == key))
    })?;
    let mut segments: Vec<(Point, Point)> = chain
        .line
        .windows(2)
        .map(|pair| (pair[0], pair[1]))
        .collect();
    if chain.closed && chain.line.len() > 2 {
        segments.push((chain.line[chain.line.len() - 1], chain.line[0]));
    }
    let mut best: Option<(f64, Point, Point)> = None;
    for pair in path_line.windows(2) {
        if pair[0].distance(door) > SPACING && pair[1].distance(door) > SPACING {
            continue;
        }
        for segment in &segments {
            let Some(point) = intersection(*segment, (pair[0], pair[1])) else {
                continue;
            };
            let distance = point.distance(door);
            if best.is_none_or(|(nearest, _, _)| distance < nearest) {
                let along = pair[1] - pair[0];
                best = Some((distance, point, along * (1.0 / along.length())));
            }
        }
    }
    best.map(|(_, point, direction)| (point, direction))
}

/// Where a path (the points of its warped line) crosses the `lines` inside
/// `hex`, nearest the hex's centre, and which way the path runs there. There is
/// an odd number of crossings when the path enters and leaves the hex on
/// different sides of the line; `None` only if rounding hides them all.
pub(super) fn bridge_on_line<'a>(
    hex: Hex,
    path_line: &[Point],
    lines: impl Iterator<Item = &'a Line>,
) -> Option<(Point, Point)> {
    let centre = hex.centre();
    let corners = [hex.corner_points().to_vec()];
    let near = |segment: &[Point]| {
        segment
            .iter()
            .any(|point| point.distance(centre) <= SPACING)
    };
    let mut best: Option<(f64, Point, Point)> = None;
    for line in lines {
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

/// The gates and bridges of a path that is only a line, as a way drawn by hand is: a bridge
/// where it crosses a water line the tiles laid (a creek is waded), a gate where it crosses a
/// border that is a fence or a hedge. In the order along the path, each with the way the path
/// runs there.
pub(super) fn along_line(path_line: &[Point], lines: &[Line], chains: &[Chain]) -> Vec<Crossing> {
    let water = lines
        .iter()
        .filter(|line| line.origin == Origin::Tiles && line.family.is_water())
        .map(|line| {
            (
                CrossingKind::Bridge { width: line.width },
                &line.points,
                line.closed,
            )
        });
    let borders = chains
        .iter()
        .filter(|chain| chain.border.is_some_and(|border| border.needs_gate()))
        .map(|chain| (CrossingKind::Gate, &chain.line, chain.closed));
    let crossable: Vec<(CrossingKind, Vec<(Point, Point)>)> = water
        .chain(borders)
        .map(|(kind, points, closed)| {
            let segments = segments_of(points, closed, 0);
            (
                kind,
                segments
                    .iter()
                    .map(|segment| (segment.start, segment.end))
                    .collect(),
            )
        })
        .collect();

    let mut found: Vec<(f64, Crossing)> = Vec::new();
    let mut before = 0.0;
    for pair in path_line.windows(2) {
        let length = pair[0].distance(pair[1]);
        if length == 0.0 {
            continue;
        }
        let direction = (pair[1] - pair[0]) * (1.0 / length);
        for (kind, segments) in &crossable {
            for segment in segments {
                if let Some(point) = intersection(*segment, (pair[0], pair[1])) {
                    found.push((
                        before + pair[0].distance(point),
                        Crossing {
                            kind: *kind,
                            point,
                            direction,
                        },
                    ));
                }
            }
        }
        before += length;
    }
    found.sort_by(|first, second| first.0.total_cmp(&second.0));
    let mut crossings: Vec<Crossing> = Vec::new();
    for (_, crossing) in found {
        let repeats = crossings.iter().any(|earlier| {
            earlier.kind == crossing.kind && earlier.point.distance(crossing.point) < SAME_CROSSING
        });
        if !repeats {
            crossings.push(crossing);
        }
    }
    crossings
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
