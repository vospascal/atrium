//! Walking along a line by distance: its length, points spaced evenly along
//! it, how far along it each point is, and the piece of it between two
//! distances. The numbers on contour lines, the ticks and the half-way lines
//! all read a line this way, because a line from the contour tracer has points
//! that are not evenly spaced (a point to a crossing of a grid side).

use crate::point::Point;

/// The length of a line of points; a ring also has its last point joined to its first.
pub(super) fn length(points: &[Point], closed: bool) -> f64 {
    let along: f64 = points
        .windows(2)
        .map(|pair| pair[0].distance(pair[1]))
        .sum();
    match (closed, points.first(), points.last()) {
        (true, Some(first), Some(last)) if points.len() > 2 => along + last.distance(*first),
        _ => along,
    }
}

/// The area enclosed by a line of points, in square metres: a ring, or an
/// open line with the chord between its ends.
pub(super) fn area(ring: &[Point]) -> f64 {
    let twice: f64 = ring
        .iter()
        .enumerate()
        .map(|(index, from)| {
            let to = ring[(index + 1) % ring.len()];
            from.x * to.y - to.x * from.y
        })
        .sum();
    twice.abs() / 2.0
}

/// The lowest-left and highest-right corners of the box that holds `points`;
/// infinite and reversed for none.
pub(super) fn bounds(points: &[Point]) -> (Point, Point) {
    points.iter().fold(
        (
            Point::new(f64::INFINITY, f64::INFINITY),
            Point::new(f64::NEG_INFINITY, f64::NEG_INFINITY),
        ),
        |(low, high), point| {
            (
                Point::new(low.x.min(point.x), low.y.min(point.y)),
                Point::new(high.x.max(point.x), high.y.max(point.y)),
            )
        },
    )
}

/// How far along the line each of its points is, from its first, in metres.
pub(super) fn distances(points: &[Point]) -> Vec<f64> {
    let mut along = 0.0;
    points
        .iter()
        .enumerate()
        .map(|(index, point)| {
            if index > 0 {
                along += points[index - 1].distance(*point);
            }
            along
        })
        .collect()
}

/// The piece of the line from `from` to `to` metres along it, with both of its
/// ends on the line. A ring is walked round again past its end, so `to` may be
/// more than its length. `from` and `to` are held to the line's length when it
/// is open, and a piece with no length is none.
pub(super) fn between(points: &[Point], closed: bool, from: f64, to: f64) -> Vec<Point> {
    let mut path = points.to_vec();
    if closed && points.len() > 2 {
        path.push(points[0]);
    }
    let total = length(&path, false);
    if path.len() < 2 || total <= 0.0 || to <= from {
        return Vec::new();
    }
    // A ring goes round as many times as the piece needs.
    let laps = if closed {
        (to / total).ceil() as usize
    } else {
        1
    };
    let mut unrolled = path.clone();
    for _ in 1..laps {
        unrolled.extend(path[1..].iter().copied());
    }
    let along = distances(&unrolled);
    let end = *along.last().unwrap_or(&0.0);
    let (from, to) = (from.clamp(0.0, end), to.clamp(0.0, end));
    if to <= from {
        return Vec::new();
    }
    let at = |wanted: f64| {
        let after = along
            .partition_point(|reached| *reached < wanted)
            .clamp(1, unrolled.len() - 1);
        let (start, finish) = (unrolled[after - 1], unrolled[after]);
        let long = along[after] - along[after - 1];
        let part = if long > 0.0 {
            ((wanted - along[after - 1]) / long).clamp(0.0, 1.0)
        } else {
            0.0
        };
        start + (finish - start) * part
    };
    let mut piece = vec![at(from)];
    piece.extend(
        unrolled
            .iter()
            .zip(&along)
            .filter(|(_, reached)| **reached > from && **reached < to)
            .map(|(point, _)| *point),
    );
    piece.push(at(to));
    piece
}

/// Points evenly spaced along the line, about `spacing` apart: a ring gives
/// `round(length / spacing)` points and no repeat of the first, an open line
/// one more with both its ends in it. A line with no length gives its one point.
pub(super) fn resample(points: &[Point], closed: bool, spacing: f64) -> Vec<Point> {
    let total = length(points, closed);
    if points.len() < 2 || total <= 0.0 {
        return points.iter().take(1).copied().collect();
    }
    let pieces = ((total / spacing).round() as usize).max(1);
    let step = total / pieces as f64;
    let count = if closed { pieces } else { pieces + 1 };

    let mut segments: Vec<(Point, Point)> =
        points.windows(2).map(|pair| (pair[0], pair[1])).collect();
    if closed && points.len() > 2 {
        segments.push((points[points.len() - 1], points[0]));
    }
    let mut resampled = Vec::with_capacity(count);
    let (mut segment, mut before) = (0, 0.0);
    for number in 0..count {
        let wanted = number as f64 * step;
        loop {
            let (from, to) = segments[segment];
            let long = from.distance(to);
            if wanted <= before + long || segment + 1 == segments.len() {
                let along = if long > 0.0 {
                    ((wanted - before) / long).clamp(0.0, 1.0)
                } else {
                    0.0
                };
                resampled.push(from + (to - from) * along);
                break;
            }
            before += long;
            segment += 1;
        }
    }
    resampled
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_line_is_as_long_as_its_segments_and_a_ring_has_one_more() {
        let corner = [
            Point::new(0.0, 0.0),
            Point::new(3.0, 0.0),
            Point::new(3.0, 4.0),
        ];
        assert_eq!(length(&corner, false), 7.0);
        assert_eq!(length(&corner, true), 12.0);
        assert_eq!(length(&[], false), 0.0);
        assert_eq!(length(&[Point::new(1.0, 1.0)], true), 0.0);
    }

    #[test]
    fn points_are_evenly_spaced_along_an_open_line_with_both_ends_and_round_a_ring_without_a_repeat(
    ) {
        let line = [
            Point::new(0.0, 0.0),
            Point::new(10.0, 0.0),
            Point::new(10.0, 5.0),
        ];
        let spaced = resample(&line, false, 1.0);
        assert_eq!(spaced.len(), 16);
        assert_eq!(spaced[0], line[0]);
        assert!(spaced[15].distance(line[2]) < 1e-9);
        // A metre apart along the line: 10 steps east, then 5 north.
        assert!(spaced[10].distance(Point::new(10.0, 0.0)) < 1e-9);
        assert!(spaced[12].distance(Point::new(10.0, 2.0)) < 1e-9);

        let square = [
            Point::new(0.0, 0.0),
            Point::new(4.0, 0.0),
            Point::new(4.0, 4.0),
            Point::new(0.0, 4.0),
        ];
        let ring = resample(&square, true, 2.0);
        assert_eq!(ring.len(), 8);
        assert_eq!(ring[0], square[0]);
        assert!(ring[4].distance(Point::new(4.0, 4.0)) < 1e-9);
        assert!(ring[7].distance(Point::new(0.0, 2.0)) < 1e-9);
        assert_eq!(resample(&[Point::new(2.0, 3.0)], false, 1.0).len(), 1);
        assert!(resample(&[], true, 1.0).is_empty());
    }

    #[test]
    fn a_line_encloses_the_area_of_its_polygon_whichever_way_it_is_traced() {
        let square = [
            Point::new(0.0, 0.0),
            Point::new(4.0, 0.0),
            Point::new(4.0, 5.0),
            Point::new(0.0, 5.0),
        ];
        assert_eq!(area(&square), 20.0);
        let mut backwards = square;
        backwards.reverse();
        assert_eq!(area(&backwards), 20.0);
    }

    #[test]
    fn the_box_of_a_line_holds_all_its_points() {
        let line = [
            Point::new(2.0, -1.0),
            Point::new(-3.0, 4.0),
            Point::new(5.0, 0.0),
        ];
        assert_eq!(
            bounds(&line),
            (Point::new(-3.0, -1.0), Point::new(5.0, 4.0))
        );
        let (low, high) = bounds(&[]);
        assert!(low.x > high.x && low.y > high.y);
    }

    #[test]
    fn each_point_knows_how_far_along_the_line_it_is() {
        let line = [
            Point::new(0.0, 0.0),
            Point::new(3.0, 0.0),
            Point::new(3.0, 4.0),
        ];
        assert_eq!(distances(&line), [0.0, 3.0, 7.0]);
        assert!(distances(&[]).is_empty());
    }

    #[test]
    fn a_piece_of_a_line_starts_and_ends_on_it_and_keeps_the_corners_between() {
        let line = [
            Point::new(0.0, 0.0),
            Point::new(10.0, 0.0),
            Point::new(10.0, 10.0),
        ];
        let piece = between(&line, false, 4.0, 13.0);
        assert_eq!(
            piece,
            [
                Point::new(4.0, 0.0),
                Point::new(10.0, 0.0),
                Point::new(10.0, 3.0)
            ]
        );
        assert!((length(&piece, false) - 9.0).abs() < 1e-12);
        // The whole line, and held to it where it is open.
        assert_eq!(between(&line, false, -5.0, 99.0), line);
        assert!(between(&line, false, 5.0, 5.0).is_empty());
        assert!(between(&line, false, 30.0, 40.0).is_empty());
    }

    #[test]
    fn a_piece_of_a_ring_can_run_past_the_point_the_ring_was_traced_from() {
        let square = [
            Point::new(0.0, 0.0),
            Point::new(4.0, 0.0),
            Point::new(4.0, 4.0),
            Point::new(0.0, 4.0),
        ];
        // The ring is 16 m round: from 14 m to 18 m is the last 2 m and the first 2 m.
        let piece = between(&square, true, 14.0, 18.0);
        assert_eq!(
            piece,
            [
                Point::new(0.0, 2.0),
                Point::new(0.0, 0.0),
                Point::new(2.0, 0.0)
            ]
        );
        // Right round, ending where it began.
        let round = between(&square, true, 0.0, 16.0);
        assert_eq!(round.len(), 5);
        assert_eq!(round[0], round[4]);
    }
}
