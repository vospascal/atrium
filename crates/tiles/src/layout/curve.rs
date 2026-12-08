//! A Catmull-Rom spline through control points, sampled evenly.
//!
//! Every control point is itself a sample, exactly. Lines that share a door or
//! a centre therefore still share that point after the warp, and the layout's
//! crossings rely on it. The output says where each control point is among the
//! samples, so that a stretch of a line between two control points can be found.

use crate::point::Point;

/// About how far apart the samples are, in metres.
pub(crate) const SAMPLE_SPACING: f64 = 1.5;

/// How many pieces a segment is cut into to measure it.
const FINE_STEPS: usize = 64;

/// The samples of a spline and where its control points are among them.
#[derive(Debug)]
pub(crate) struct Sampled {
    pub(crate) points: Vec<Point>,
    /// The index in `points` of each control point, in the order they were given.
    pub(crate) at_control: Vec<usize>,
}

/// A uniform Catmull-Rom spline through `control`, sampled about
/// `SAMPLE_SPACING` apart. An open spline starts and ends on its end points,
/// which are clamped (a line carries on straight in the direction it arrives);
/// a closed one runs from the last point back round to the first, which is
/// not repeated at its end.
pub(crate) fn sample(control: &[Point], closed: bool) -> Sampled {
    let count = control.len();
    if count < 2 {
        return Sampled {
            points: control.to_vec(),
            at_control: (0..count).collect(),
        };
    }
    let at = |index: isize| -> Point {
        if closed {
            control[index.rem_euclid(count as isize) as usize]
        } else {
            control[index.clamp(0, count as isize - 1) as usize]
        }
    };
    let segments = if closed { count } else { count - 1 };
    let mut samples = Vec::new();
    let mut at_control = Vec::with_capacity(count);
    for segment in 0..segments as isize {
        let (before, from, to, after) = (
            at(segment - 1),
            at(segment),
            at(segment + 1),
            at(segment + 2),
        );
        // The curve of this segment, finely, and how long it is.
        let fine: Vec<Point> = (0..=FINE_STEPS)
            .map(|step| catmull_rom(before, from, to, after, step as f64 / FINE_STEPS as f64))
            .collect();
        let mut length_to = vec![0.0];
        for pair in fine.windows(2) {
            length_to.push(length_to.last().copied().unwrap_or(0.0) + pair[0].distance(pair[1]));
        }
        let length = length_to[FINE_STEPS];
        let steps = ((length / SAMPLE_SPACING).ceil() as usize).max(1);
        at_control.push(samples.len());
        samples.push(from);
        // Samples evenly along the length, not evenly in the spline's parameter,
        // which runs faster where the control points are far apart.
        let mut at = 0;
        for step in 1..steps {
            let wanted = length * step as f64 / steps as f64;
            while length_to[at + 1] < wanted {
                at += 1;
            }
            let along = (wanted - length_to[at])
                / (length_to[at + 1] - length_to[at]).max(f64::MIN_POSITIVE);
            samples.push(fine[at] + (fine[at + 1] - fine[at]) * along);
        }
    }
    if !closed {
        at_control.push(samples.len());
        samples.push(control[count - 1]);
    }
    Sampled {
        points: samples,
        at_control,
    }
}

fn catmull_rom(before: Point, from: Point, to: Point, after: Point, along: f64) -> Point {
    let squared = along * along;
    let cubed = squared * along;
    let blend = |before: f64, from: f64, to: f64, after: f64| {
        0.5 * (2.0 * from
            + (to - before) * along
            + (2.0 * before - 5.0 * from + 4.0 * to - after) * squared
            + (3.0 * from - before - 3.0 * to + after) * cubed)
    };
    Point::new(
        blend(before.x, from.x, to.x, after.x),
        blend(before.y, from.y, to.y, after.y),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn control() -> Vec<Point> {
        vec![
            Point::new(0.0, 0.0),
            Point::new(8.0, 3.0),
            Point::new(15.0, -2.0),
            Point::new(30.0, 5.0),
            Point::new(33.0, 20.0),
        ]
    }

    #[test]
    fn every_control_point_is_a_sample_exactly() {
        for closed in [false, true] {
            let sampled = sample(&control(), closed);
            for point in control() {
                assert!(
                    sampled.points.contains(&point),
                    "closed {closed}: {point:?}"
                );
            }
        }
    }

    #[test]
    fn an_open_curve_starts_and_ends_on_its_end_points() {
        let samples = sample(&control(), false).points;
        assert_eq!(samples[0], control()[0]);
        assert_eq!(*samples.last().unwrap(), control()[4]);
    }

    #[test]
    fn samples_are_about_a_spacing_apart() {
        for closed in [false, true] {
            let samples = sample(&control(), closed).points;
            let mut pairs: Vec<(Point, Point)> =
                samples.windows(2).map(|pair| (pair[0], pair[1])).collect();
            if closed {
                pairs.push((*samples.last().unwrap(), samples[0]));
            }
            for (first, second) in pairs {
                let apart = first.distance(second);
                assert!(apart > 0.7 && apart <= 1.5 + 1e-9, "{apart}");
            }
        }
    }

    #[test]
    fn a_closed_curve_does_not_repeat_its_first_point() {
        let samples = sample(&control(), true).points;
        assert_eq!(
            samples
                .iter()
                .filter(|point| **point == control()[0])
                .count(),
            1
        );
    }

    #[test]
    fn two_points_make_a_straight_line() {
        let samples = sample(&[Point::new(0.0, 0.0), Point::new(9.0, 0.0)], false).points;
        assert!(samples.iter().all(|point| point.y.abs() < 1e-12));
        assert_eq!(samples.len(), 7);
    }

    #[test]
    fn the_index_of_each_control_point_is_given_and_leads_to_that_point() {
        for closed in [false, true] {
            let sampled = sample(&control(), closed);
            assert_eq!(sampled.at_control.len(), control().len());
            for (index, point) in control().iter().enumerate() {
                assert_eq!(sampled.points[sampled.at_control[index]], *point);
            }
            // In order along the curve.
            assert!(sampled.at_control.windows(2).all(|pair| pair[0] < pair[1]));
            assert_eq!(sampled.at_control[0], 0);
        }
        let open = sample(&control(), false);
        assert_eq!(*open.at_control.last().unwrap(), open.points.len() - 1);
        let single = sample(&[Point::new(1.0, 2.0)], false);
        assert_eq!(single.at_control, [0]);
    }
}
