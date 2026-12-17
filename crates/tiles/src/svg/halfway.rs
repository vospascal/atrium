//! Half-way lines: which stretches of them are worth drawing.
//!
//! Where the interval is more than 0.5 m the contours also have a line half-way
//! between each level and the next (`Contour::is_halfway`). Drawn everywhere
//! they would double the lines on every slope and bury the dune's faces, so a
//! paper map draws them only where they are needed, on gentle ground, where two
//! neighbouring whole lines would be far apart and a low rise or a shallow dip
//! between them would not show at all.
//!
//! Ground is gentle where the line's two neighbours, half an interval above
//! and below it, would be more than `GENTLE_SPACING` apart: the slope is below
//! `gentle_below(interval)`. A stretch is kept when it is gentle, a gap in it
//! shorter than `MAX_GAP` is closed, and a stretch shorter than `MIN_STRETCH`
//! is dropped, so that a line does not flicker on and off along a slope that
//! hovers about the limit. The decision is made from numbers alone: how far
//! along the line each of its points is, and whether the ground there is gentle.

use crate::layout::Contour;
use crate::parallel::in_parallel;
use crate::point::Point;

use super::line_walk::{between, distances, length};

/// Neighbouring lines are this far apart where the ground is gentle enough to
/// draw a half-way line, in metres.
pub(super) const GENTLE_SPACING: f64 = 5.0;
/// A stretch shorter than this is not drawn, in metres.
pub(super) const MIN_STRETCH: f64 = 6.0;
/// A gap between two stretches shorter than this is drawn through, in metres.
pub(super) const MAX_GAP: f64 = 3.0;

/// The half-way lines are dashed this long and this far apart, in metres.
pub(super) const DASH: (f64, f64) = (1.0, 0.8);

/// The slope below which a half-way line is drawn, in metres up per metre
/// along: the two lines on either side are half an interval above and below it,
/// so they are more than `GENTLE_SPACING` apart when the slope is less than this.
pub(super) fn gentle_below(interval: f64) -> f64 {
    interval / 2.0 / GENTLE_SPACING
}

/// A half-way line and the stretches of it that are drawn.
#[derive(Debug, Clone)]
pub(super) struct Halfway {
    /// Which contour of the relief this is.
    pub(super) contour: usize,
    /// For each stretch, how far along the line it starts and ends, in metres;
    /// a stretch of a ring may end past the ring's length, having gone round.
    pub(super) ranges: Vec<(f64, f64)>,
    /// The same stretches as lines of points, in the world.
    pub(super) pieces: Vec<Vec<Point>>,
}

/// The stretches of the half-way lines among `contours` that are drawn, for the
/// ground that is gentle by `slope_at` (metres up per metre along, `None` where
/// not known) below the limit of `interval`. A line with no stretch has no entry.
pub(super) fn drawn(
    contours: &[Contour],
    interval: f64,
    slope_at: impl Fn(Point) -> Option<f64> + Sync,
) -> Vec<Halfway> {
    let limit = gentle_below(interval);
    let lines: Vec<(usize, &Contour)> = contours
        .iter()
        .enumerate()
        .filter(|(_, contour)| contour.is_halfway())
        .collect();
    // A line's stretches depend on that line alone: they are worked out on every core and kept in
    // the order of the lines.
    in_parallel(&lines, |&(number, contour)| {
        let points = &contour.points;
        let gentle: Vec<bool> = points
            .iter()
            .map(|point| slope_at(*point).is_some_and(|slope| slope < limit))
            .collect();
        let total = length(points, contour.closed);
        let ranges = stretches(&distances(points), &gentle, total, contour.closed);
        let pieces: Vec<Vec<Point>> = ranges
            .iter()
            .map(|(from, to)| between(points, contour.closed, *from, *to))
            .filter(|piece| piece.len() >= 2)
            .collect();
        (!pieces.is_empty()).then_some(Halfway {
            contour: number,
            ranges,
            pieces,
        })
    })
    .into_iter()
    .flatten()
    .collect()
}

/// One run of points that are all gentle or all not: from how far along it
/// starts to how far it ends.
#[derive(Clone, Copy, Debug)]
struct Run {
    from: f64,
    to: f64,
    gentle: bool,
}

impl Run {
    fn length(&self) -> f64 {
        self.to - self.from
    }
}

/// The stretches of a line `total` metres long to draw: as `(from, to)` metres
/// along it. `distances` is how far along each point of the line is and
/// `gentle` whether the ground is gentle at it. A ring is `closed`: its last
/// point is joined to its first and a stretch may go past its end.
///
/// Each point stands for the line half way to its neighbours on each side. A
/// gap shorter than `MAX_GAP` between two gentle runs is gentle too, then a
/// run shorter than `MIN_STRETCH` is dropped.
pub(super) fn stretches(
    distances: &[f64],
    gentle: &[bool],
    total: f64,
    closed: bool,
) -> Vec<(f64, f64)> {
    let count = distances.len();
    if count == 0 || count != gentle.len() || total <= 0.0 {
        return Vec::new();
    }
    // A ring is read from the start of a gentle run, so that no run goes round
    // its end; one that is all gentle is the whole ring, and one with none is nothing.
    let first = if closed {
        let start = (0..count).find(|&index| gentle[index] && !gentle[(index + count - 1) % count]);
        match start {
            Some(start) => start,
            None if gentle.iter().all(|flag| *flag) => {
                return if total >= MIN_STRETCH {
                    vec![(0.0, total)]
                } else {
                    Vec::new()
                };
            }
            None => return Vec::new(),
        }
    } else {
        0
    };
    // The points from `first` on, how far each is from it, along the line.
    let along = |number: usize| {
        let index = (first + number) % count;
        let wrapped = if index < first { total } else { 0.0 };
        distances[index] + wrapped - distances[first]
    };
    // Where the first run starts and the last ends: a line's own ends, and for a
    // ring half way to the point on the other side of the join.
    let start = if closed {
        (along(count - 1) - total + along(0)) / 2.0
    } else {
        0.0
    };
    let end = if closed { total + start } else { total };
    let mut runs: Vec<Run> = Vec::new();
    for number in 0..count {
        let flag = gentle[(first + number) % count];
        let from = if number == 0 {
            start
        } else {
            (along(number - 1) + along(number)) / 2.0
        };
        match runs.last_mut() {
            Some(run) if run.gentle == flag => {}
            _ => runs.push(Run {
                from,
                to: from,
                gentle: flag,
            }),
        }
        let to = if number + 1 == count {
            end
        } else {
            (along(number) + along(number + 1)) / 2.0
        };
        if let Some(run) = runs.last_mut() {
            run.to = to;
        }
    }
    close_gaps(&mut runs, closed);
    if closed && runs.len() > 1 && runs[0].gentle && runs[runs.len() - 1].gentle {
        // The gap that ended the ring was closed: the last run goes on into the first.
        let head = runs.remove(0);
        if let Some(last) = runs.last_mut() {
            last.to = total + head.to;
        }
    }
    runs.into_iter()
        .filter(|run| run.gentle && run.length() >= MIN_STRETCH)
        .map(|run| (run.from + distances[first], run.to + distances[first]))
        .collect()
}

/// Makes every run that is not gentle, shorter than `MAX_GAP` and between two
/// gentle ones gentle, and joins the neighbours that are then alike. The run
/// before the first and the one after the last are each other for a ring.
fn close_gaps(runs: &mut Vec<Run>, closed: bool) {
    let count = runs.len();
    let flips: Vec<bool> = (0..count)
        .map(|number| {
            let run = runs[number];
            let before = if number > 0 {
                Some(runs[number - 1])
            } else {
                closed.then(|| runs[count - 1])
            };
            let after = if number + 1 < count {
                Some(runs[number + 1])
            } else {
                closed.then(|| runs[0])
            };
            !run.gentle
                && run.length() < MAX_GAP
                && before.is_some_and(|other| other.gentle)
                && after.is_some_and(|other| other.gentle)
        })
        .collect();
    for (run, flip) in runs.iter_mut().zip(flips) {
        run.gentle |= flip;
    }
    let mut joined: Vec<Run> = Vec::new();
    for run in runs.drain(..) {
        match joined.last_mut() {
            Some(last) if last.gentle == run.gentle => last.to = run.to,
            _ => joined.push(run),
        }
    }
    *runs = joined;
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Points a metre apart along a line, and a stretch of them `gentle` where
    /// `rule` says.
    fn along_a_line(count: usize, rule: impl Fn(usize) -> bool) -> (Vec<f64>, Vec<bool>) {
        (
            (0..count).map(|index| index as f64).collect(),
            (0..count).map(rule).collect(),
        )
    }

    #[test]
    fn the_limit_is_the_slope_at_which_two_neighbouring_lines_are_5_m_apart() {
        // Half an interval over 5 m: 0.1 for a 1 m interval, 0.2 for 2 m.
        assert!((gentle_below(1.0) - 0.1).abs() < 1e-12);
        assert!((gentle_below(2.0) - 0.2).abs() < 1e-12);
        // Two lines half an interval above and below a line on a slope of
        // exactly that are 5 m from it each way... and 10 m from each other
        // along the ground: the whole lines are twice the half-way spacing.
        assert!(((1.0 / 2.0) / gentle_below(1.0) - GENTLE_SPACING).abs() < 1e-12);
    }

    #[test]
    fn a_stretch_of_gentle_ground_is_kept_from_where_it_starts_to_where_it_ends() {
        // 40 m of line, gentle from point 10 to point 29: half a metre either
        // way of the points, so from 9.5 to 29.5.
        let (distances, gentle) = along_a_line(40, |index| (10..30).contains(&index));
        let kept = stretches(&distances, &gentle, 39.0, false);
        assert_eq!(kept, [(9.5, 29.5)]);
        // Gentle all along: the whole line, ends included.
        let (distances, gentle) = along_a_line(40, |_| true);
        assert_eq!(stretches(&distances, &gentle, 39.0, false), [(0.0, 39.0)]);
        // Never gentle: nothing.
        let (distances, gentle) = along_a_line(40, |_| false);
        assert!(stretches(&distances, &gentle, 39.0, false).is_empty());
        assert!(stretches(&[], &[], 0.0, false).is_empty());
    }

    #[test]
    fn a_stretch_shorter_than_6_m_is_dropped_and_one_of_exactly_6_m_is_kept() {
        // Points 0..=4 gentle: 4.5 m of line from 0 to 4.5. Dropped.
        let (distances, gentle) = along_a_line(40, |index| index <= 4);
        assert!(stretches(&distances, &gentle, 39.0, false).is_empty());
        // Points 10..=15 are gentle: from 9.5 to 15.5, which is 6 m. Kept.
        let (distances, gentle) = along_a_line(40, |index| (10..=15).contains(&index));
        assert_eq!(stretches(&distances, &gentle, 39.0, false), [(9.5, 15.5)]);
        // Points 10..=14: 5 m. Dropped.
        let (distances, gentle) = along_a_line(40, |index| (10..=14).contains(&index));
        assert!(stretches(&distances, &gentle, 39.0, false).is_empty());
    }

    #[test]
    fn a_gap_shorter_than_3_m_is_closed_and_one_of_3_m_or_more_is_not() {
        // Two gentle stretches with 2 steep points between them: a 2 m gap.
        let (distances, gentle) = along_a_line(60, |index| {
            !(20..22).contains(&index) && (5..=50).contains(&index)
        });
        let kept = stretches(&distances, &gentle, 59.0, false);
        assert_eq!(kept, [(4.5, 50.5)]);
        // Three steep points: a 3 m gap, which stays.
        let (distances, gentle) = along_a_line(60, |index| {
            !(20..23).contains(&index) && (5..=50).contains(&index)
        });
        let kept = stretches(&distances, &gentle, 59.0, false);
        assert_eq!(kept, [(4.5, 19.5), (22.5, 50.5)]);
        // A gap at the end of the line is not between two stretches and is not closed.
        let (distances, gentle) = along_a_line(60, |index| (5..=56).contains(&index));
        assert_eq!(stretches(&distances, &gentle, 59.0, false), [(4.5, 56.5)]);
    }

    #[test]
    fn a_line_that_hovers_about_the_limit_is_not_drawn_as_a_flicker() {
        // Gentle for 3, steep for 1, all along 80 m: every steep point is a gap
        // of 1 m, and the line is drawn right through.
        let (distances, gentle) = along_a_line(80, |index| index % 4 != 3);
        let kept = stretches(&distances, &gentle, 79.0, false);
        assert_eq!(kept.len(), 1);
        assert!(kept[0].1 - kept[0].0 > 70.0, "{kept:?}");
    }

    #[test]
    fn a_ring_is_read_all_round_and_a_stretch_may_run_past_where_it_was_traced_from() {
        // 40 points a metre apart on a ring of 40 m, gentle on points 30..40 and 0..5:
        // one stretch of 15 m that goes round the start of the ring.
        let (distances, gentle) = along_a_line(40, |index| !(5..30).contains(&index));
        let kept = stretches(&distances, &gentle, 40.0, true);
        assert_eq!(kept.len(), 1);
        assert!((kept[0].0 - 29.5).abs() < 1e-9, "{kept:?}");
        assert!((kept[0].1 - 44.5).abs() < 1e-9, "{kept:?}");
        // A ring that is gentle all round is all of it; one that is not at all, nothing.
        let (distances, gentle) = along_a_line(40, |_| true);
        assert_eq!(stretches(&distances, &gentle, 40.0, true), [(0.0, 40.0)]);
        let (distances, gentle) = along_a_line(40, |_| false);
        assert!(stretches(&distances, &gentle, 40.0, true).is_empty());
        // A gap that goes round the end is closed like any other.
        let (distances, gentle) = along_a_line(40, |index| index != 0 && index != 39);
        let kept = stretches(&distances, &gentle, 40.0, true);
        assert_eq!(kept.len(), 1);
        assert!((kept[0].1 - kept[0].0 - 40.0).abs() < 1e-9, "{kept:?}");
    }

    #[test]
    fn two_gentle_stretches_of_a_ring_with_a_wide_gap_stay_two() {
        let (distances, gentle) = along_a_line(60, |index| {
            (5..20).contains(&index) || (35..50).contains(&index)
        });
        let kept = stretches(&distances, &gentle, 60.0, true);
        assert_eq!(kept, [(4.5, 19.5), (34.5, 49.5)]);
    }
}
