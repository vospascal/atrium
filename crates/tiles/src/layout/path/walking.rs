//! What walking a stretch of ground costs, and the steepest stretch a path takes: a pure function
//! of the points of a line and the heights under them, so the rule is tested without a map.
//!
//! **The cost is Tobler's hiking function** (W. Tobler, *Three presentations on geographical
//! analysis and modeling*, NCGIA Technical Report 93-1, 1993, fitted to Imhof's walking times of
//! 1950): a walker on a path goes `6 e^(-3.5 |s + 0.05|)` km/h on a gradient `s` (rise over
//! horizontal run, uphill positive): 6 km/h at its fastest, on a slight descent of 1 in 20, and
//! 5.04 km/h on the flat. A path is walked both ways, so what a stretch costs is the mean of the
//! time up it and the time down it, over the time on the flat: 1 on the flat and more on any
//! slope (the mean of `e^(3.5 s)` and `e^(-3.5 s)` near the flat, a cosh), so the search's
//! estimate, which counts every hex as the cheapest flat one, stays a lower bound.
//!
//! **The cost is taken over a half step and past 1 in 10.** Tobler fitted his function to the times
//! of whole stretches of mountain path and their mean gradients, not to the bumps under a stride,
//! and a trail is laid to a grade averaged over its stretches (`EASY`). So a half step, the ~15 m
//! from a hex's centre to its door, is costed by its grade, its rise over its run, and only for the
//! time Tobler gives past that of 1 in 10: open ground that rolls under the path, and a slope up
//! to 1 in 10, cost what the ground's kind says and no more, and the kinds' walk costs say where
//! the path goes. Costed every 2 m, the dunes' roll (a median of 0.08 on sand, a tenth of the
//! pieces steeper than 0.3) took a third more time than the flat and moved the path of the 70x70
//! start map of seed 1 off its dune path and across 900 m of polder over eight bridges. The grade
//! is still every 2 m for the steepest (below), so a bump too steep to walk is never hidden.
//!
//! **The steepest stretch a path takes is a gradient of 0.45** (24 degrees), the steepest that
//! walking was measured on by A. E. Minetti et al., *Energy cost of walking and running at extreme
//! uphill and downhill slopes*, Journal of Applied Physiology 93, 2002 (treadmill gradients from
//! -0.45 to +0.45): past it there is no published measure of what walking costs, and the ground is
//! climbed on hands or by steps. Below it a real path goes straight up: a dike's flank of 1 in
//! 2.5 (0.4) and a foredune's face of about 1 in 3. Above a gradient of about 0.25 a mountain path
//! zigzags instead (the critical slope of M. Llobera and T. J. Sluckin, *Zigzagging: theoretical
//! insights on climbing strategies*, Journal of Theoretical Biology 249, 2007, from Minetti's costs;
//! Minetti's optimum gradient for climbing is 0.20 to 0.30): the hex search has no zigzags at a
//! scale under a hex, so that is left to switchbacks, which are not built (README, known gaps).
//!
//! A stretch is `STRETCH` long: the line is cut into pieces of at most that, and each piece's
//! gradient is its rise over its run. Where the ground is under the water a bridge carries the
//! path, from `BRIDGE_MARGIN` before the water to as far past it, as the path's ribbon in the
//! model is laid (`model::ribbon`): a stretch there is level.

use crate::point::Point;

/// The steepest gradient a path takes, rise over run, uphill or down (Minetti et al. 2002).
pub(crate) const STEEPEST: f64 = 0.45;
/// How long a stretch of a line is, at most, whose gradient is measured, in metres.
pub(super) const STRETCH: f64 = 2.0;
/// How far before and after the water a bridge reaches, in metres: as `model::ribbon` lays it.
const BRIDGE_MARGIN: f64 = 2.0;
/// The grade of a stretch of path that costs no more than the flat, rise over run: 1 in 10, the
/// grade a trail is laid at to be walked comfortably for good (the "ten percent average guideline"
/// of IMBA, *Trail Solutions*, 2004, taken up by the USDA Forest Service's trail guides; a short
/// stretch steeper is fine, the average is what is held).
const EASY: f64 = 0.1;

/// Tobler's walking speed on a path, in km/h, on a gradient `gradient` (rise over run, uphill
/// positive).
#[cfg(test)]
fn tobler_speed(gradient: f64) -> f64 {
    6.0 * (-3.5 * (gradient + 0.05).abs()).exp()
}

/// How much longer a stretch of `gradient` takes than the same run on the flat, walked once each
/// way: the mean of Tobler's times up and down over the time on the flat. Exactly 1 on the flat.
fn time_factor(gradient: f64) -> f64 {
    // the time over the time on the flat is e^(3.5 (|s + 0.05| - 0.05)), which is 1 on the flat
    // to the bit, as `0.05 - 0.05` is 0
    let one_way = |gradient: f64| (3.5 * ((gradient + 0.05).abs() - 0.05)).exp();
    (one_way(gradient) + one_way(-gradient)) / 2.0
}

/// What walking a line costs: its run, and the run on the flat that takes as long.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Walked {
    /// The horizontal length, in metres.
    pub(super) run: f64,
    /// The run on the flat that takes as long, in metres: `run` where the line is flat.
    pub(super) time: f64,
}

impl Walked {
    /// How many times longer the line takes than the flat: 1 where it is flat, to the bit.
    pub(super) fn factor(self, other: Walked) -> f64 {
        (self.time + other.time) / (self.run + other.run)
    }
}

/// What walking the stretches between `points` costs, the heights under them being `heights`;
/// `None` when a stretch is steeper than `STEEPEST`. A stretch on a bridge (`BRIDGE_MARGIN` of the
/// water along the line) is level.
/// What walking the stretches between `points` costs, the heights under them being `heights`;
/// `None` when a stretch is steeper than `STEEPEST`. A stretch on a bridge (`BRIDGE_MARGIN` of the
/// water along the line) is level. The rest is costed by the grade of the whole line, the rise from
/// its first stretch off a bridge to its last over their run (`EASY`).
pub(super) fn walked(points: &[Point], heights: &[f64]) -> Option<Walked> {
    let along = distances_along(points);
    let bridged = bridged(&along, heights);
    let mut run = 0.0;
    let (mut dry_run, mut first, mut last) = (0.0, None, None);
    for index in 1..points.len() {
        let piece = along[index] - along[index - 1];
        run += piece;
        if bridged[index] || bridged[index - 1] || piece == 0.0 {
            continue;
        }
        if ((heights[index] - heights[index - 1]) / piece).abs() > STEEPEST {
            return None;
        }
        dry_run += piece;
        first.get_or_insert(heights[index - 1]);
        last = Some(heights[index]);
    }
    let grade = match (first, last) {
        (Some(first), Some(last)) if dry_run > 0.0 => (last - first) / dry_run,
        _ => 0.0,
    };
    Some(Walked {
        run,
        time: run + dry_run * beyond_easy(grade),
    })
}

/// What a grade of `grade` adds to walking a metre of it, as a share of a metre on the flat: Tobler's
/// time past what a grade of `EASY` takes, and nothing up to it (0 to the bit on the flat).
fn beyond_easy(grade: f64) -> f64 {
    (time_factor(grade) - time_factor(EASY)).max(0.0)
}

/// The steepest stretch of `line`, cut into stretches of `STRETCH`, with the ground's height
/// given by `height`: its gradient, uphill or down, and where it ends. Bridged stretches are level
/// (`walked`). `None` for a line with no length.
pub(crate) fn steepest(line: &[Point], height: impl Fn(Point) -> f64) -> Option<(f64, Point)> {
    gradients(line, height)
        .into_iter()
        .max_by(|one, other| one.0.total_cmp(&other.0))
}

/// Where each stretch of `line` steeper than `STEEPEST` ends, as `steepest` measures them.
pub(super) fn too_steep(line: &[Point], height: impl Fn(Point) -> f64) -> Vec<Point> {
    gradients(line, height)
        .into_iter()
        .filter(|(gradient, _)| *gradient > STEEPEST)
        .map(|(_, point)| point)
        .collect()
}

/// The gradient of every stretch of `line` off a bridge, uphill or down, and where it ends.
fn gradients(line: &[Point], height: impl Fn(Point) -> f64) -> Vec<(f64, Point)> {
    let points = cut_evenly(line, STRETCH);
    let heights: Vec<f64> = points.iter().map(|point| height(*point)).collect();
    let along = distances_along(&points);
    let bridged = bridged(&along, &heights);
    (1..points.len())
        .filter(|index| !bridged[*index] && !bridged[index - 1])
        .map(|index| {
            let run = along[index] - along[index - 1];
            let gradient = if run == 0.0 {
                0.0
            } else {
                ((heights[index] - heights[index - 1]) / run).abs()
            };
            (gradient, points[index])
        })
        .collect()
}

/// `line` cut into the fewest stretches of one length no longer than `longest`, its ends kept: a
/// stretch shorter than the rest, left at the end, would read a rise over a few centimetres as steep.
pub(super) fn cut_evenly(line: &[Point], longest: f64) -> Vec<Point> {
    let length: f64 = line.windows(2).map(|pair| pair[0].distance(pair[1])).sum();
    let pieces = (length / longest).ceil().max(1.0);
    let mut points = cut(line, length / pieces);
    // `cut` may leave a last stretch of a rounding error
    if points.len() as f64 > pieces + 1.0 {
        points.remove(points.len() - 2);
    }
    points
}

/// The points of `line` every `step` metres along it, and its last point.
pub(super) fn cut(line: &[Point], step: f64) -> Vec<Point> {
    let Some(&first) = line.first() else {
        return Vec::new();
    };
    let mut points = vec![first];
    let mut wanted = step;
    let mut walked = 0.0;
    for pair in line.windows(2) {
        let length = pair[0].distance(pair[1]);
        while wanted < walked + length {
            points.push(pair[0] + (pair[1] - pair[0]) * ((wanted - walked) / length));
            wanted += step;
        }
        walked += length;
    }
    let last = line[line.len() - 1];
    if points.last() != Some(&last) {
        points.push(last);
    }
    points
}

/// How far along `points` each is, from the first.
fn distances_along(points: &[Point]) -> Vec<f64> {
    let mut along = Vec::with_capacity(points.len());
    let mut walked = 0.0;
    for (index, point) in points.iter().enumerate() {
        if index > 0 {
            walked += points[index - 1].distance(*point);
        }
        along.push(walked);
    }
    along
}

/// Whether each point is on a bridge: within `BRIDGE_MARGIN` along the line of a point whose
/// ground is under the water.
fn bridged(along: &[f64], heights: &[f64]) -> Vec<bool> {
    let wet: Vec<f64> = (0..heights.len())
        .filter(|index| heights[*index] < 0.0)
        .map(|index| along[index])
        .collect();
    along
        .iter()
        .map(|at| wet.iter().any(|water| (water - at).abs() <= BRIDGE_MARGIN))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A straight line `run` long that rises `rise`, from 150 m above the water.
    fn straight(run: f64, rise: f64) -> (Vec<Point>, Vec<f64>) {
        let points = cut(&[Point::new(0.0, 0.0), Point::new(run, 0.0)], STRETCH);
        let heights = points
            .iter()
            .map(|point| 150.0 + point.x / run * rise)
            .collect();
        (points, heights)
    }

    #[test]
    fn tobler_is_6_km_h_on_a_descent_of_1_in_20_and_5_04_on_the_flat() {
        // Tobler 1993: the fastest, 6 km/h, at dh/dx = -0.05; on the flat 6 e^-0.175
        assert!((tobler_speed(-0.05) - 6.0).abs() < 1e-12);
        assert!((tobler_speed(0.0) - 5.036).abs() < 1e-3);
        // symmetric about the fastest gradient, and slower either side
        assert!((tobler_speed(-0.15) - tobler_speed(0.05)).abs() < 1e-12);
        assert!(tobler_speed(0.1) < tobler_speed(0.0) && tobler_speed(-0.2) < tobler_speed(-0.05));
        // 1 in 10 up: 6 e^-0.525 = 3.55 km/h; 1 in 10 down: 6 e^-0.175 = 5.04 km/h, the flat's
        assert!((tobler_speed(0.1) - 3.549).abs() < 1e-3);
        assert!((tobler_speed(-0.1) - tobler_speed(0.0)).abs() < 1e-12);
        // at Minetti's steepest, 0.45 up: 6 e^-1.75 = 1.04 km/h
        assert!((tobler_speed(STEEPEST) - 1.043).abs() < 1e-3);
    }

    #[test]
    fn the_time_factor_is_the_mean_of_tobler_up_and_down_over_the_flat() {
        for gradient in [0.0, 0.02, 0.05, 0.1, 0.25, 0.33, 0.45] {
            let flat = 1.0 / tobler_speed(0.0);
            let both = (1.0 / tobler_speed(gradient) + 1.0 / tobler_speed(-gradient)) / 2.0;
            assert!(
                (time_factor(gradient) - both / flat).abs() < 1e-12,
                "{gradient}"
            );
            assert_eq!(time_factor(gradient), time_factor(-gradient));
            assert!(time_factor(gradient) >= 1.0);
        }
        assert_eq!(time_factor(0.0), 1.0);
        // 1 in 10 takes 1.21 times the flat, a foredune's face of 1 in 3 2.74 times, a dike's
        // flank of 1 in 2.5 3.46 times, and the steepest 4.12 times
        assert!((time_factor(0.1) - 1.210).abs() < 1e-3);
        assert!((time_factor(1.0 / 3.0) - 2.737).abs() < 1e-3);
        assert!((time_factor(0.4) - 3.456).abs() < 1e-3);
        assert!((time_factor(STEEPEST) - 4.117).abs() < 1e-3);
    }

    #[test]
    fn a_grade_up_to_1_in_10_costs_the_flat_and_past_it_what_tobler_adds() {
        let factor = |grade: f64| {
            let (points, heights) = straight(14.7, 14.7 * grade);
            let line = walked(&points, &heights).unwrap();
            line.time / line.run
        };
        for grade in [0.05, 0.1, -0.1] {
            assert_eq!(factor(grade), 1.0, "{grade}");
        }
        // a foredune's face of 1 in 3: 2.737 - 1.210 more than the flat
        assert!((factor(1.0 / 3.0) - 2.527).abs() < 1e-3);
        // the steepest: 4.117 - 1.210
        assert!((factor(STEEPEST * 0.999_999) - 3.907).abs() < 1e-3);
    }

    #[test]
    fn ground_that_rolls_under_the_path_costs_its_grade_and_not_its_bumps() {
        // up and down 0.15 every 2 m, back where it began: the flat's cost; and the same roll on a
        // rise of 1 in 4 costs what the rise does
        let points = cut(&[Point::new(0.0, 0.0), Point::new(16.0, 0.0)], STRETCH);
        let rolling: Vec<f64> = (0..points.len())
            .map(|index| 150.0 + if index % 2 == 1 { 0.3 } else { 0.0 })
            .collect();
        let walked_rolling = walked(&points, &rolling).unwrap();
        assert_eq!(walked_rolling.time, walked_rolling.run);
        let rising: Vec<f64> = rolling
            .iter()
            .zip(&points)
            .map(|(height, point)| height + 0.25 * point.x)
            .collect();
        let walked_rising = walked(&points, &rising).unwrap();
        assert!((walked_rising.time / walked_rising.run - (1.0 + beyond_easy(0.25))).abs() < 1e-9);
    }

    #[test]
    fn a_flat_line_costs_its_run_to_the_bit() {
        let (points, _) = straight(29.44 / 2.0, 0.0);
        let walked = walked(&points, &vec![3.7; points.len()]).unwrap();
        assert_eq!(walked.time, walked.run);
        assert_eq!(walked.factor(walked), 1.0);
    }

    #[test]
    fn a_stretch_steeper_than_minetti_measured_is_not_walked() {
        let (points, heights) = straight(20.0, 20.0 * 0.44);
        assert!(walked(&points, &heights).is_some());
        let (points, heights) = straight(20.0, 20.0 * 0.46);
        assert!(walked(&points, &heights).is_none());
        // downhill alike
        let (points, heights) = straight(20.0, -20.0 * 0.46);
        assert!(walked(&points, &heights).is_none());
        // a 100 m cliff over 20 m is far past it
        let (points, heights) = straight(20.0, 100.0);
        assert!(walked(&points, &heights).is_none());
    }

    #[test]
    fn a_bridge_is_level_from_2_m_before_the_water_to_2_m_after() {
        // banks of 1 in 1 down to a ditch 2 m below the ground, bridged
        let points = cut(&[Point::new(0.0, 0.0), Point::new(20.0, 0.0)], 0.5);
        let heights: Vec<f64> = points
            .iter()
            .map(|point| 1.0 - (2.0 - (point.x - 10.0).abs()).clamp(0.0, 2.0) * 1.5)
            .collect();
        let walked = walked(&points, &heights).expect("the banks are under the bridge");
        assert_eq!(walked.time, walked.run);
        assert_eq!(
            steepest(&[Point::new(0.0, 0.0), Point::new(20.0, 0.0)], |point| {
                1.0 - (2.0 - (point.x - 10.0).abs()).clamp(0.0, 2.0) * 1.5
            })
            .map(|(gradient, _)| gradient),
            Some(0.0)
        );
    }

    #[test]
    fn cut_keeps_the_ends_and_cuts_every_stretch() {
        let line = [
            Point::new(0.0, 0.0),
            Point::new(3.0, 0.0),
            Point::new(3.0, 4.5),
        ];
        let points = cut(&line, STRETCH);
        assert_eq!(points[0], line[0]);
        assert_eq!(*points.last().unwrap(), line[2]);
        assert!(points
            .windows(2)
            .all(|pair| pair[0].distance(pair[1]) <= STRETCH + 1e-9));
    }
}
