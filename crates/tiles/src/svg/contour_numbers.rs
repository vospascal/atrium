//! Where the numbers of the index lines go.
//!
//! A line longer than `MIN_LENGTH` carries its level about once per
//! `PER_LENGTH` of its length. The line is cut into that many equal sections
//! and a number sits in each, on the straightest stretch the section has that
//! is clear of the rim, so that the text runs along something that is nearly
//! straight. The decision is made from the points of the line alone; whether
//! a stretch collides with a number already placed is the caller's, who knows
//! the page.
//!
//! A number is not written over the path or under the crown of a tree
//! (`is_free`): a stretch that is not free is not one, and the next
//! straightest in the section is taken. A line with no free place has no number.

use crate::point::Point;

use super::line_walk::{length, resample};

/// A line this long or shorter has no number, in metres.
pub(super) const MIN_LENGTH: f64 = 25.0;
/// A line has one number for this much length, in metres.
pub(super) const PER_LENGTH: f64 = 70.0;
/// How far from the rim a number is, in metres.
pub(super) const RIM_MARGIN: f64 = 6.0;
/// A number's place is at least this far from the path, in metres.
pub(super) const PATH_CLEARANCE: f64 = 2.0;
/// ... and at least this much more than a tree's crown radius from the tree.
pub(super) const TREE_CLEARANCE: f64 = 1.0;
/// The points of the line are taken this far apart, in metres.
const SPACING: f64 = 1.0;
/// How far apart the two points are that give the direction at a point of the
/// line, in samples: far enough that the zig-zag of the grid does not count as a turn.
const BASELINE: usize = 3;

/// How many numbers a line of `length` metres carries: none up to `MIN_LENGTH`,
/// then one per `PER_LENGTH`, rounded, at least one.
pub(super) fn how_many(length: f64) -> usize {
    if length <= MIN_LENGTH {
        0
    } else {
        ((length / PER_LENGTH).round() as usize).max(1)
    }
}

/// Whether a number may stand at `point`: at least `PATH_CLEARANCE` from the
/// `path` (a line, empty for a map with none) and at least `TREE_CLEARANCE`
/// beyond the crown of each of the `trees`, given as a middle and a radius.
pub(super) fn is_free(point: Point, path: &[Point], trees: &[(Point, f64)]) -> bool {
    point.distance_to_line(path, false) >= PATH_CLEARANCE
        && trees
            .iter()
            .all(|(middle, radius)| point.distance(*middle) >= radius + TREE_CLEARANCE)
}

/// A stretch of a line a number can sit on.
#[derive(Clone, Copy, Debug)]
pub(super) struct Stretch {
    /// The point of the line the number is centred on.
    pub(super) middle: Point,
    /// Which way the line runs there: the unit vector from the start of the
    /// stretch to its end.
    pub(super) direction: Point,
    /// How much the line turns along it, in radians: the less the straighter.
    #[cfg_attr(not(test), allow(dead_code))]
    turning: f64,
}

/// For each section of the line, the stretches `window` metres long that are
/// `clear` at their middle and both ends, the straightest first. The sections
/// are `how_many(length)` equal parts of the line; a line with no number has none.
pub(super) fn stretches(
    points: &[Point],
    closed: bool,
    window: f64,
    clear: impl Fn(Point) -> bool,
) -> Vec<Vec<Stretch>> {
    let total = length(points, closed);
    let sections = how_many(total);
    if sections == 0 {
        return Vec::new();
    }
    let samples = resample(points, closed, SPACING);
    let count = samples.len();
    let step = total / if closed { count } else { count - 1 } as f64;
    let half = ((window / 2.0 / step).round() as usize).max(1);
    let at = |index: usize| samples[index % count];
    // The first and last sample of the window round `middle`.
    let ends = |middle: usize| -> Option<(usize, usize)> {
        if closed {
            // Indices past the end wrap round, so the window is `first..=last` as it stands.
            (count > 2 * half).then(|| (middle + count - half, middle + count + half))
        } else {
            (middle >= half && middle + half < count).then(|| (middle - half, middle + half))
        }
    };

    let mut found: Vec<Vec<(f64, usize, Stretch)>> = vec![Vec::new(); sections];
    for middle in 0..count {
        let Some((first, last)) = ends(middle) else {
            continue;
        };
        let (start, end) = (at(first), at(last));
        if !(clear(at(middle)) && clear(start) && clear(end)) {
            continue;
        }
        let chord = end - start;
        if chord.length() < window * 0.5 {
            // A ring that doubles back on itself in the window has no direction.
            continue;
        }
        let mut turning = 0.0;
        let mut before: Option<f64> = None;
        for index in first..=last.saturating_sub(BASELINE) {
            let heading = at(index + BASELINE) - at(index);
            let angle = heading.y.atan2(heading.x);
            if let Some(last_angle) = before {
                let mut change = (angle - last_angle).abs();
                if change > std::f64::consts::PI {
                    change = std::f64::consts::TAU - change;
                }
                turning += change;
            }
            before = Some(angle);
        }
        found[middle * sections / count].push((
            turning,
            middle,
            Stretch {
                middle: at(middle),
                direction: chord * (1.0 / chord.length()),
                turning,
            },
        ));
    }
    found
        .into_iter()
        .map(|mut section| {
            section
                .sort_by(|first, second| first.0.total_cmp(&second.0).then(first.1.cmp(&second.1)));
            section.into_iter().map(|(_, _, stretch)| stretch).collect()
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_line_has_no_number_up_to_25_m_then_one_per_70_m_rounded_and_at_least_one() {
        assert_eq!(how_many(0.0), 0);
        assert_eq!(how_many(25.0), 0);
        assert_eq!(how_many(25.1), 1);
        assert_eq!(how_many(34.9), 1);
        assert_eq!(how_many(104.9), 1);
        assert_eq!(how_many(105.1), 2);
        assert_eq!(how_many(139.0), 2);
        assert_eq!(how_many(176.0), 3);
        assert_eq!(how_many(700.0), 10);
    }

    /// A line that runs east for 90 m, with a wiggle of its own in the middle,
    /// and straight at both ends.
    fn line_with_a_wiggle() -> Vec<Point> {
        (0..=90)
            .map(|metre| {
                let x = f64::from(metre);
                let wiggle = if (35..55).contains(&metre) {
                    2.0 * (x * 0.8).sin()
                } else {
                    0.0
                };
                Point::new(x, wiggle)
            })
            .collect()
    }

    #[test]
    fn the_number_goes_on_the_straightest_stretch_and_not_on_the_wiggle() {
        let line = line_with_a_wiggle();
        // Ninety metres and a wiggle: one number, anywhere with a straight window.
        let sections = stretches(&line, false, 6.0, |_| true);
        assert_eq!(sections.len(), 1);
        let best = sections[0][0];
        assert!(best.turning < 1e-9, "{}", best.turning);
        assert!(!(32.0..58.0).contains(&best.middle.x), "{:?}", best.middle);
        // The best comes first: no later stretch is straighter.
        assert!(sections[0]
            .windows(2)
            .all(|pair| pair[0].turning <= pair[1].turning));
        // It runs along the line, east.
        assert!((best.direction.x - 1.0).abs() < 1e-9);
    }

    #[test]
    fn a_long_line_is_cut_into_sections_that_each_have_stretches_of_their_own() {
        let line: Vec<Point> = (0..=300)
            .map(|metre| Point::new(f64::from(metre), 0.0))
            .collect();
        let sections = stretches(&line, false, 6.0, |_| true);
        // 300 m is 4.3 numbers: four sections, each with its own part of the line.
        assert_eq!(sections.len(), 4);
        for (number, section) in sections.iter().enumerate() {
            assert!(!section.is_empty());
            let (low, high) = (75.0 * number as f64, 75.0 * (number + 1) as f64);
            assert!(section
                .iter()
                .all(|stretch| stretch.middle.x >= low - 1.0 && stretch.middle.x <= high + 1.0));
        }
        // A short line has no section at all.
        let short: Vec<Point> = (0..=20)
            .map(|metre| Point::new(f64::from(metre), 0.0))
            .collect();
        assert!(stretches(&short, false, 6.0, |_| true).is_empty());
    }

    #[test]
    fn a_stretch_is_left_out_where_its_middle_or_either_end_is_not_clear() {
        let line: Vec<Point> = (0..=100)
            .map(|metre| Point::new(f64::from(metre), 0.0))
            .collect();
        // Clear only east of x = 60: every stretch has its middle and ends there.
        let sections = stretches(&line, false, 6.0, |point| point.x >= 60.0);
        assert!(sections[0]
            .iter()
            .all(|stretch| stretch.middle.x - 3.0 >= 60.0 - 1.0));
        assert!(!sections[0].is_empty());
        assert!(stretches(&line, false, 6.0, |_| false)[0].is_empty());
    }

    #[test]
    fn a_ring_has_stretches_all_round_and_runs_along_the_ring_where_it_is() {
        let ring: Vec<Point> = (0..120)
            .map(|step| {
                let angle = f64::from(step) / 120.0 * std::f64::consts::TAU;
                Point::new(20.0 * angle.cos(), 20.0 * angle.sin())
            })
            .collect();
        // 125 m round: two numbers.
        let sections = stretches(&ring, true, 6.0, |_| true);
        assert_eq!(sections.len(), 2);
        for section in &sections {
            assert!(!section.is_empty());
            for stretch in section {
                // The direction is along the tangent: across the radius.
                let radius = stretch.middle * (1.0 / stretch.middle.length());
                let across = radius.x * stretch.direction.x + radius.y * stretch.direction.y;
                assert!(across.abs() < 0.2, "{across}");
            }
        }
    }

    #[test]
    fn a_place_is_free_2_m_from_the_path_and_a_metre_past_a_crown() {
        let path = [Point::new(0.0, 0.0), Point::new(10.0, 0.0)];
        let trees = [(Point::new(20.0, 0.0), 3.0)];
        // 2 m from the path is free, a little less is not; beyond its end it is
        // the end that counts.
        assert!(is_free(Point::new(5.0, 2.0), &path, &[]));
        assert!(!is_free(Point::new(5.0, 1.99), &path, &[]));
        assert!(!is_free(Point::new(5.0, -1.0), &path, &[]));
        assert!(is_free(Point::new(12.0, 0.0), &path, &[]));
        assert!(!is_free(Point::new(11.9, 0.0), &path, &[]));
        // A crown of 3 m: free at 4 m from the tree's middle, not at 3.99.
        assert!(is_free(Point::new(20.0, 4.0), &[], &trees));
        assert!(!is_free(Point::new(20.0, 3.99), &[], &trees));
        assert!(!is_free(Point::new(20.0, 0.0), &[], &trees));
        // No path and no trees: free everywhere.
        assert!(is_free(Point::new(0.0, 0.0), &[], &[]));
    }
}
