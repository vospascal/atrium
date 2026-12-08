//! A polyline cut into points an even distance apart along it.

use crate::point::Point;

/// The points of `line` every `step` metres along it, starting at its first
/// point and ending at its last (the last piece is the one that is shorter).
/// A point that repeats the one before is dropped, so no two points are the
/// same; a line of fewer than two distinct points gives what is there.
pub(super) fn every(line: &[Point], step: f64) -> Vec<Point> {
    let mut points: Vec<Point> = Vec::new();
    let Some(first) = line.first() else {
        return points;
    };
    points.push(*first);
    // How far along the line the next point is wanted.
    let mut wanted = step;
    let mut walked = 0.0;
    for pair in line.windows(2) {
        let length = pair[0].distance(pair[1]);
        while wanted <= walked + length && length > 0.0 {
            let fraction = (wanted - walked) / length;
            points.push(pair[0] + (pair[1] - pair[0]) * fraction);
            wanted += step;
        }
        walked += length;
    }
    let last = line[line.len() - 1];
    if points
        .last()
        .is_none_or(|point| point.distance(last) > 1e-9)
    {
        points.push(last);
    }
    points
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_bent_line_is_cut_every_step_along_it_and_keeps_both_ends() {
        let line = [
            Point::new(0.0, 0.0),
            Point::new(3.0, 0.0),
            Point::new(3.0, 4.0),
        ];
        let points = every(&line, 0.5);
        assert_eq!(points.first(), Some(&line[0]));
        assert_eq!(points.last(), Some(&line[2]));
        // Seven metres at half a metre: fifteen points.
        assert_eq!(points.len(), 15);
        for pair in points.windows(2) {
            assert!((pair[0].distance(pair[1]) - 0.5).abs() < 1e-9 || pair[0] == points[13]);
        }
        // The corner is passed exactly at six steps.
        assert!(points[6].distance(Point::new(3.0, 0.0)) < 1e-9);
    }

    #[test]
    fn a_short_last_piece_is_kept_and_repeated_points_are_not() {
        let line = [
            Point::new(0.0, 0.0),
            Point::new(0.0, 0.0),
            Point::new(1.2, 0.0),
        ];
        let points = every(&line, 0.5);
        assert_eq!(points.len(), 4);
        assert!((points[3].x - 1.2).abs() < 1e-12);
        assert_eq!(every(&[Point::new(1.0, 1.0)], 0.5).len(), 1);
        assert!(every(&[], 0.5).is_empty());
    }
}
