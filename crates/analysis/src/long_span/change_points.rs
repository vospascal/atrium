//! Where the piece turns into something else: peaks of a checkerboard-kernel
//! novelty curve on the note profiles' self-similarity matrix (Foote 2000,
//! "Automatic audio segmentation using a measure of audio novelty", ICME),
//! each with how much likeness drops across it and how long the turn takes.
//!
//! - **Novelty.** For the boundary before window `n`, the kernel covers the
//!   four windows before and the four after (two minutes each side of 30 s
//!   windows). Its cells are +1 where both windows are on the same side
//!   (before and before, after and after) and −1 across, tapered by a
//!   Gaussian of 2 windows around the boundary, as Foote's. Here it is
//!   taken as a difference of weighted means: the likeness between windows
//!   on one side (never a window with itself) less the likeness across, so
//!   the curve is in likeness units, 0 where the matrix is the same
//!   everywhere, and about 1 where two sides of unrelated notes meet.
//! - **Peaks.** A boundary is a peak when its novelty is above those of the
//!   two boundaries before it (or equal to the nearest) and not below those
//!   two after it, and at least [`NOVELTY_THRESHOLD`].
//! - **Drop.** The mean likeness within each side's four windows, less the
//!   mean across, unweighted.
//! - **Turn.** The likeness of each window around the change to the state
//!   before it (the first two windows of the span: up to eight windows
//!   before the change, not past the midpoint to the previous change). The
//!   turn lasts from where that likeness falls through 90 % of its drop to
//!   where it falls through 10 %, the crossings interpolated linearly
//!   between window centres. "Its drop" is from the before state's own
//!   likeness to the after state's (the last two windows of the span). A
//!   change inside one window cannot read less than 0.8 of a window.

use crate::report::ChangePoint;

/// Windows each side of the boundary the kernel covers.
const KERNEL_HALF: usize = 4;
/// The Gaussian taper's standard deviation (windows).
const TAPER_SIGMA: f64 = 2.0;
/// Boundaries each side a peak must beat.
const PEAK_HALF: usize = 2;
/// The novelty a peak needs to be a change point: the windows after it are
/// at least this much less like the windows before than those are like each
/// other. See the README for what steady material scatters to.
pub(super) const NOVELTY_THRESHOLD: f64 = 0.10;
/// The states a turn is measured between are this many windows wide.
const STATE_WINDOWS: usize = 2;
/// A turn is looked for this many windows around the boundary.
const TURN_SPAN: usize = 8;

/// The novelty of every boundary (index `n`: before window `n`) and the
/// change points, from the self-similarity matrix.
pub(super) fn find(similarity: &[Vec<f64>], window_seconds: f64) -> (Vec<f64>, Vec<ChangePoint>) {
    let count = similarity.len();
    let mut novelty = vec![0.0f64; count];
    if count >= 2 * KERNEL_HALF {
        for (boundary, value) in novelty
            .iter_mut()
            .enumerate()
            .take(count - KERNEL_HALF + 1)
            .skip(KERNEL_HALF)
        {
            *value = novelty_at(similarity, boundary);
        }
    }
    let boundaries: Vec<usize> = (KERNEL_HALF..=count.saturating_sub(KERNEL_HALF))
        .filter(|boundary| count >= 2 * KERNEL_HALF && is_peak(&novelty, *boundary, count))
        .collect();
    let points = boundaries
        .iter()
        .enumerate()
        .map(|(index, boundary)| {
            let previous = index.checked_sub(1).map(|index| boundaries[index]);
            let next = boundaries.get(index + 1).copied();
            ChangePoint {
                seconds: *boundary as f64 * window_seconds,
                novelty: novelty[*boundary],
                likeness_drop: drop_across(similarity, *boundary),
                turn_seconds: turn(similarity, *boundary, previous, next)
                    .map(|windows| windows * window_seconds),
            }
        })
        .collect();
    (novelty, points)
}

fn is_peak(novelty: &[f64], boundary: usize, count: usize) -> bool {
    let value = novelty[boundary];
    if value < NOVELTY_THRESHOLD {
        return false;
    }
    let first = boundary.saturating_sub(PEAK_HALF).max(KERNEL_HALF);
    let last = (boundary + PEAK_HALF).min(count - KERNEL_HALF);
    (first..boundary).all(|other| value > novelty[other])
        && (boundary + 1..=last).all(|other| value >= novelty[other])
}

fn novelty_at(similarity: &[Vec<f64>], boundary: usize) -> f64 {
    let (mut within, mut within_weight) = (0.0, 0.0);
    let (mut across, mut across_weight) = (0.0, 0.0);
    for first in 0..2 * KERNEL_HALF {
        for second in 0..2 * KERNEL_HALF {
            if first == second {
                continue;
            }
            let distance = |index: usize| index as f64 + 0.5 - KERNEL_HALF as f64;
            let weight = (-(distance(first).powi(2) + distance(second).powi(2))
                / (2.0 * TAPER_SIGMA * TAPER_SIGMA))
                .exp();
            let value = similarity[boundary - KERNEL_HALF + first][boundary - KERNEL_HALF + second];
            if (first < KERNEL_HALF) == (second < KERNEL_HALF) {
                within += weight * value;
                within_weight += weight;
            } else {
                across += weight * value;
                across_weight += weight;
            }
        }
    }
    within / within_weight - across / across_weight
}

/// The unweighted mean likeness within the four windows each side less the
/// mean across.
fn drop_across(similarity: &[Vec<f64>], boundary: usize) -> f64 {
    let before = boundary - KERNEL_HALF..boundary;
    let after = boundary..boundary + KERNEL_HALF;
    let mean_of = |rows: &std::ops::Range<usize>, columns: &std::ops::Range<usize>| {
        let mut sum = 0.0;
        let mut count = 0usize;
        for row in rows.clone() {
            for column in columns.clone() {
                if row != column {
                    sum += similarity[row][column];
                    count += 1;
                }
            }
        }
        sum / count as f64
    };
    (mean_of(&before, &before) + mean_of(&after, &after)) / 2.0 - mean_of(&before, &after)
}

/// How many windows the turn at `boundary` takes, if it can be told.
fn turn(
    similarity: &[Vec<f64>],
    boundary: usize,
    previous: Option<usize>,
    next: Option<usize>,
) -> Option<f64> {
    let count = similarity.len();
    let first = [
        boundary.saturating_sub(TURN_SPAN),
        previous.map_or(0, |previous| (previous + boundary).div_ceil(2)),
    ]
    .into_iter()
    .max()?;
    let last = [
        (boundary + TURN_SPAN - 1).min(count - 1),
        next.map_or(count - 1, |next| ((boundary + next) / 2).saturating_sub(1)),
    ]
    .into_iter()
    .min()?;
    if last < first + 2 * STATE_WINDOWS - 1 {
        return None;
    }
    let before: Vec<usize> = (first..first + STATE_WINDOWS).collect();
    let after: Vec<usize> = (last + 1 - STATE_WINDOWS..=last).collect();
    // The likeness of window `t` to the before state, leaving out its own
    // pairing with itself.
    let to_before = |window: usize| -> f64 {
        let others: Vec<f64> = before
            .iter()
            .filter(|state| **state != window)
            .map(|state| similarity[window][*state])
            .collect();
        others.iter().sum::<f64>() / others.len() as f64
    };
    let curve: Vec<f64> = (first..=last).map(to_before).collect();
    let high = before.iter().map(|w| curve[w - first]).sum::<f64>() / STATE_WINDOWS as f64;
    let low = after.iter().map(|w| curve[w - first]).sum::<f64>() / STATE_WINDOWS as f64;
    let drop = high - low;
    if drop <= 0.0 {
        return None;
    }
    let upper = low + 0.9 * drop;
    let lower = low + 0.1 * drop;
    // Positions are in windows, a window's centre at its index.
    let started = crossing(&curve, STATE_WINDOWS - 1, upper)?;
    let ended = crossing(&curve, started.floor() as usize, lower)?;
    Some(ended - started)
}

/// The first position at or after index `from` where `curve` falls through
/// `level`, interpolated; `from` itself when it is already below.
fn crossing(curve: &[f64], from: usize, level: f64) -> Option<f64> {
    if *curve.get(from)? <= level {
        return Some(from as f64);
    }
    (from..curve.len() - 1).find_map(|index| {
        (curve[index + 1] <= level)
            .then(|| index as f64 + (curve[index] - level) / (curve[index] - curve[index + 1]))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A matrix of two blocks of `before` and `after` windows, alike
    /// (1) within a block, 0 across.
    fn blocks(before: usize, after: usize) -> Vec<Vec<f64>> {
        let count = before + after;
        (0..count)
            .map(|row| {
                (0..count)
                    .map(|column| f64::from((row < before) == (column < before)))
                    .collect()
            })
            .collect()
    }

    #[test]
    fn a_hard_switch_is_one_change_of_novelty_one_taking_under_a_window() {
        let (novelty, points) = find(&blocks(10, 10), 30.0);
        assert_eq!(points.len(), 1, "{novelty:?}");
        let point = points[0];
        assert_eq!(point.seconds, 300.0);
        assert!((point.novelty - 1.0).abs() < 1e-9);
        assert!((point.likeness_drop - 1.0).abs() < 1e-9);
        // From 1 to 0 in one step: 90 % to 10 % is 0.8 of a window.
        assert!((point.turn_seconds.expect("a turn") - 0.8 * 30.0).abs() < 1e-9);
    }

    #[test]
    fn a_flat_matrix_has_no_novelty() {
        let matrix = vec![vec![0.8; 12]; 12];
        let (novelty, points) = find(&matrix, 30.0);
        assert!(novelty.iter().all(|value| value.abs() < 1e-12));
        assert!(points.is_empty());
    }

    #[test]
    fn too_short_a_file_has_none() {
        assert!(find(&blocks(3, 3), 30.0).1.is_empty());
    }
}
