//! How the line of a path is smoothed: a drawn one, so a hand's shake is not kept, and the generated
//! one, so it does not kink where it turns at a hex's centre or door. One rule for both, so a path a
//! person draws and the one the map comes with bend alike.
//!
//! The line is walked every half metre and each point is moved to the average of the line round it,
//! weighted by a bell curve `SMOOTHING_METRES` wide along it (a Gaussian filter): a wobble much
//! shorter than that is gone, a bend much longer is kept. The ends stay where they are: past each end
//! the line is continued by its own reflection through the end point, so the average there is the end
//! itself and its heading is kept, and a path still meets what it was snapped to or the bridge it was
//! pinned to. Cutting corners (Chaikin's), tried first on drawn paths, rounded each corner but kept
//! every wobble longer than the points it was given (Pascal 2026-12-13: "some smoothing", and the
//! generated path's kinks pointed at).

use crate::point::Point;

/// How finely the line is walked before it is smoothed, in metres.
const WALK_METRES: f64 = 0.5;

/// The width of the bell curve a path's line is averaged with, its standard deviation along the line
/// in metres. By eye: a hand's shake on a drag is a metre or two on the ground at the scales a path
/// is drawn at, and the generated path's turns at a door are a few metres; a field path's bends are
/// tens of metres. 3 m takes the first two and keeps the last.
pub const SMOOTHING_METRES: f64 = 3.0;

/// How far apart the points of a smoothed line are kept, in metres: finer than any bend that is left,
/// and few enough that a long drawn path is a short line of text.
const KEPT_METRES: f64 = 1.0;

/// The line through `points` (east, north in metres) smoothed as a path is: walked every half metre,
/// averaged over `SMOOTHING_METRES`, and kept every metre. Both ends stay where they are.
pub fn smoothed_line(points: &[(f64, f64)]) -> Vec<(f64, f64)> {
    let line: Vec<Point> = points
        .iter()
        .map(|(east, north)| Point::new(*east, *north))
        .collect();
    smoothed(&line)
        .into_iter()
        .map(|point| (point.x, point.y))
        .collect()
}

/// `line` smoothed as `smoothed_line` does, except where it is held: each of `held` (in order along the
/// line) is a stretch of it kept as it is, a single point (a bridge, a gate) or a run of its own points
/// (where the path walks along a dike). The line between two held stretches is smoothed with its ends
/// on them, so the path goes through every one of them and is smooth between.
pub(crate) fn smoothed_through(line: &[Point], held: &[Vec<Point>]) -> Vec<Point> {
    let Some(&first) = line.first() else {
        return Vec::new();
    };
    // the index in `line` nearest `point`, at or after `from`
    let nearest = |point: Point, from: usize| {
        (from..line.len())
            .min_by(|one, other| {
                line[*one]
                    .distance(point)
                    .total_cmp(&line[*other].distance(point))
            })
            .unwrap_or(from)
    };
    let mut result = Vec::new();
    let (mut from, mut from_point) = (0, first);
    for stretch in held {
        let (Some(&start), Some(&end)) = (stretch.first(), stretch.last()) else {
            continue;
        };
        let start_index = nearest(start, from);
        let end_index = nearest(end, start_index);
        let mut between = vec![from_point];
        between.extend_from_slice(&line[(from + 1).min(start_index)..start_index]);
        between.push(start);
        joined(&mut result, &smoothed(&between));
        joined(&mut result, stretch);
        (from, from_point) = (end_index, end);
    }
    let mut rest = vec![from_point];
    rest.extend_from_slice(&line[(from + 1).min(line.len())..]);
    joined(&mut result, &smoothed(&rest));
    result
}

/// How far either side of a joint between two paths, in metres along the line, the joined path is
/// smoothed again: three bell curves' widths, past which a point moves by less than a centimetre.
const JOINT_REACH_METRES: f64 = 3.0 * SMOOTHING_METRES;

/// `line` smoothed again within `JOINT_REACH_METRES` of its point `joint`, where two paths were joined,
/// and as it was beyond: the corner where they met is rounded and the rest of each is left alone. The
/// smoothed piece keeps its ends and their headings, so it meets the rest without a bend.
pub(crate) fn smoothed_around(line: &[Point], joint: usize) -> Vec<Point> {
    if joint >= line.len() {
        return line.to_vec();
    }
    let mut along = vec![0.0];
    for pair in line.windows(2) {
        along.push(along[along.len() - 1] + pair[0].distance(pair[1]));
    }
    let total = along[along.len() - 1];
    let (start, end) = (
        (along[joint] - JOINT_REACH_METRES).max(0.0),
        (along[joint] + JOINT_REACH_METRES).min(total),
    );
    // the point `metres` along the line, and the index of the first point of the line past it
    let point_at = |metres: f64| -> (Point, usize) {
        let next = along
            .iter()
            .position(|at| *at > metres)
            .unwrap_or(line.len());
        if next == 0 || next == line.len() {
            return (line[next.min(line.len() - 1)], next);
        }
        let (from, to) = (line[next - 1], line[next]);
        let share = (metres - along[next - 1]) / (along[next] - along[next - 1]);
        (from + (to - from) * share, next)
    };
    let (start_point, after_start) = point_at(start);
    let (end_point, after_end) = point_at(end);
    // the line up to the start of the reach, the reach smoothed, and the line on from its end
    let mut result = line[..after_start].to_vec();
    let mut reach = vec![start_point];
    reach.extend_from_slice(&line[after_start..after_end.max(after_start)]);
    reach.push(end_point);
    joined(&mut result, &smoothed(&reach));
    joined(&mut result, &line[after_end.min(line.len())..]);
    result
}

/// `points` added to the end of `line`, the first of them left out where it is the line's last point.
fn joined(line: &mut Vec<Point>, points: &[Point]) {
    let skip = usize::from(line.last().is_some() && line.last() == points.first());
    line.extend_from_slice(&points[skip.min(points.len())..]);
}

fn smoothed(line: &[Point]) -> Vec<Point> {
    resampled(&smoothed_walked(&resampled(line, WALK_METRES)), KEPT_METRES)
}

/// The points of `walked`, which are `WALK_METRES` apart, each moved to the average of the line round
/// it weighted by the bell curve; the ends stay, the line continued past each by its reflection.
fn smoothed_walked(walked: &[Point]) -> Vec<Point> {
    let count = walked.len();
    if count < 3 {
        return walked.to_vec();
    }
    let reach = (3.0 * SMOOTHING_METRES / WALK_METRES).ceil() as usize;
    let (first, last) = (walked[0], walked[count - 1]);
    // the point `offset` places from the start, the line reflected through its ends outside it
    let at = |offset: isize| -> Point {
        if offset < 0 {
            let mirrored = walked[offset.unsigned_abs().min(count - 1)];
            first * 2.0 - mirrored
        } else if offset as usize >= count {
            let mirrored = walked[(2 * (count - 1)).saturating_sub(offset as usize)];
            last * 2.0 - mirrored
        } else {
            walked[offset as usize]
        }
    };
    let weights: Vec<f64> = (0..=reach)
        .map(|step| {
            let along = step as f64 * WALK_METRES / SMOOTHING_METRES;
            (-0.5 * along * along).exp()
        })
        .collect();
    let total: f64 = weights[0] + 2.0 * weights[1..].iter().sum::<f64>();
    (0..count)
        .map(|index| {
            if index == 0 || index == count - 1 {
                return walked[index];
            }
            let mut sum = Point::new(0.0, 0.0);
            for step in -(reach as isize)..=(reach as isize) {
                sum = sum + at(index as isize + step) * weights[step.unsigned_abs()];
            }
            sum * (1.0 / total)
        })
        .collect()
}

/// The points of the line through `points` every `spacing` metres along it, the first and the last
/// of it kept. The last gap is between half a spacing and one and a half, so that the end is never a
/// point a hair's breadth from the one before it.
fn resampled(points: &[Point], spacing: f64) -> Vec<Point> {
    let Some(&first) = points.first() else {
        return Vec::new();
    };
    let total: f64 = points
        .windows(2)
        .map(|pair| pair[0].distance(pair[1]))
        .sum();
    let mut samples = vec![first];
    let mut next_at = spacing;
    let mut walked = 0.0;
    for pair in points.windows(2) {
        let (from, to) = (pair[0], pair[1]);
        let stretch = from.distance(to);
        while next_at < total - spacing / 2.0 && next_at <= walked + stretch {
            samples.push(from + (to - from) * ((next_at - walked) / stretch));
            next_at += spacing;
        }
        walked += stretch;
    }
    let last = points[points.len() - 1];
    if samples.last().unwrap_or(&first).distance(last) > 0.0 {
        samples.push(last);
    }
    samples
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The furthest `line` gets from the line north = 0, in metres.
    fn furthest_off_the_axis(line: &[(f64, f64)]) -> f64 {
        line.iter().map(|point| point.1.abs()).fold(0.0, f64::max)
    }

    fn distance(from: (f64, f64), to: (f64, f64)) -> f64 {
        (to.0 - from.0).hypot(to.1 - from.1)
    }

    #[test]
    fn a_hands_shake_is_smoothed_away_and_both_ends_stay_where_they_were_put() {
        // forty metres east with a shake of half a metre every four metres, as a quick hand draws
        let shaky: Vec<(f64, f64)> = (0..=160)
            .map(|step| {
                let east = f64::from(step) * 0.25;
                (east, (east * std::f64::consts::TAU / 4.0).sin() * 0.5)
            })
            .collect();
        let curve = smoothed_line(&shaky);
        assert_eq!(curve.first(), shaky.first());
        assert_eq!(curve.last(), shaky.last());
        // a bell curve 3 m wide takes a 4 m wobble down to exp(-2 (pi 3/2)^2) of it: nothing
        let inner = &curve[3..curve.len() - 3];
        assert!(
            furthest_off_the_axis(inner) < 0.05,
            "{}",
            furthest_off_the_axis(inner)
        );
        for pair in curve.windows(2) {
            let gap = distance(pair[0], pair[1]);
            assert!(gap > 0.4 && gap < 1.6, "{gap}");
        }
    }

    #[test]
    fn a_wide_bend_is_kept_and_a_straight_line_stays_straight() {
        // a quarter circle of 30 m radius: a field path's bend
        let radius = 30.0;
        let bend: Vec<(f64, f64)> = (0..=90)
            .map(|degree| {
                let angle = f64::from(degree).to_radians();
                (radius * angle.sin(), radius - radius * angle.cos())
            })
            .collect();
        let off_the_circle = smoothed_line(&bend)
            .iter()
            .map(|point| (distance(*point, (0.0, radius)) - radius).abs())
            .fold(0.0, f64::max);
        // a bell curve of 3 m pulls a 30 m circle in by about width^2 / 2 radius, 0.15 m
        assert!(off_the_circle < 0.25, "{off_the_circle}");
        let straight = smoothed_line(&[(0.0, 0.0), (7.0, 0.0), (25.0, 0.0)]);
        assert!(furthest_off_the_axis(&straight) < 1e-9);
        assert_eq!(straight.last(), Some(&(25.0, 0.0)));
    }

    #[test]
    fn an_end_keeps_its_place_and_its_heading_so_a_snapped_end_still_meets_its_path() {
        // a line that runs north for 10 m and then east: the start's heading is north
        let smooth = smoothed_line(&[(0.0, 0.0), (0.0, 10.0), (10.0, 10.0)]);
        assert_eq!(smooth[0], (0.0, 0.0));
        let heading = (smooth[1].0 - smooth[0].0).atan2(smooth[1].1 - smooth[0].1);
        assert!(heading.abs() < 0.05, "{heading}");
        // and the corner is rounded: the nearest the curve gets to it is well off it
        let nearest = smooth
            .iter()
            .map(|point| distance(*point, (0.0, 10.0)))
            .fold(f64::MAX, f64::min);
        assert!(nearest > 1.0, "{nearest}");
    }

    #[test]
    fn a_line_smoothed_through_held_stretches_keeps_them_and_is_smooth_between() {
        // a zigzag east with corners every 5 m, held at a point 10 m along and along 20 m to 25 m
        let zigzag: Vec<Point> = (0..=8)
            .map(|step| Point::new(f64::from(step) * 5.0, if step % 2 == 0 { 0.0 } else { 1.5 }))
            .collect();
        let held = vec![vec![Point::new(10.0, 0.0)], vec![zigzag[4], zigzag[5]]];
        let smooth = smoothed_through(&zigzag, &held);
        let on_it = |pin: Point| {
            smooth
                .iter()
                .map(|point| point.distance(pin))
                .fold(f64::MAX, f64::min)
        };
        assert!(on_it(Point::new(10.0, 0.0)) < 1e-9);
        // the held run is kept as it is: its corner at 25 m is still there
        assert!(on_it(zigzag[5]) < 1e-9);
        assert_eq!(smooth[0], zigzag[0]);
        assert_eq!(smooth[smooth.len() - 1], zigzag[8]);
        // the corners that are not held are rounded off
        let highest_before = smooth
            .iter()
            .filter(|point| point.x < 18.0)
            .map(|point| point.y)
            .fold(0.0, f64::max);
        assert!(highest_before < 1.2, "{highest_before}");
        // nothing held is the plain smoothing
        let plain: Vec<(f64, f64)> = smoothed_through(&zigzag, &[])
            .into_iter()
            .map(|point| (point.x, point.y))
            .collect();
        let line: Vec<(f64, f64)> = zigzag.iter().map(|point| (point.x, point.y)).collect();
        assert_eq!(plain, smoothed_line(&line));
    }

    #[test]
    fn a_joint_is_rounded_and_the_line_away_from_it_is_left_as_it_was() {
        // two straight paths meeting at a right angle at (30, 0): east along the axis, then north
        let mut line: Vec<Point> = (0..=30)
            .map(|east| Point::new(f64::from(east), 0.0))
            .collect();
        line.extend((1..=30).map(|north| Point::new(30.0, f64::from(north))));
        let smooth = smoothed_around(&line, 30);
        // the corner is cut: the nearest the line gets to it is well off it
        let nearest = smooth
            .iter()
            .map(|point| point.distance(Point::new(30.0, 0.0)))
            .fold(f64::MAX, f64::min);
        assert!(nearest > 1.0, "{nearest}");
        // further than the reach from the joint, every point is where it was
        assert_eq!(&smooth[..15], &line[..15]);
        assert_eq!(&smooth[smooth.len() - 15..], &line[line.len() - 15..]);
        // and the line is not broken where the smoothed piece meets the rest
        for pair in smooth.windows(2) {
            assert!(pair[0].distance(pair[1]) < 1.6);
        }
    }

    #[test]
    fn two_points_are_the_straight_line_between_them_and_none_are_none() {
        let straight = smoothed_line(&[(0.0, 0.0), (5.0, 1.0)]);
        assert_eq!(
            (straight[0], straight[straight.len() - 1]),
            ((0.0, 0.0), (5.0, 1.0))
        );
        assert!(straight
            .iter()
            .all(|point| (point.1 - point.0 / 5.0).abs() < 1e-9));
        assert!(smoothed_line(&[]).is_empty());
    }
}
