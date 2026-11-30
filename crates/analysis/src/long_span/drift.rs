//! How far the tonal centre, tuning, level and brightness wander over the
//! windows.

use crate::report::{Drift, LongSpanWindow};
use crate::statistics::quantile;

/// The drift of `windows`, `window_seconds` long each.
pub(super) fn drift(windows: &[LongSpanWindow], window_seconds: f64) -> Drift {
    let mut counts: Vec<(&str, usize)> = Vec::new();
    for window in windows {
        match counts
            .iter_mut()
            .find(|(centre, _)| *centre == window.tonal_centre)
        {
            Some((_, count)) => *count += 1,
            None => counts.push((&window.tonal_centre, 1)),
        }
    }
    // The first to reach the highest count wins a tie.
    let (centre, count) = counts.iter().fold(("", 0), |best, (centre, count)| {
        if *count > best.1 {
            (*centre, *count)
        } else {
            best
        }
    });
    let changes = windows
        .windows(2)
        .filter(|pair| pair[0].tonal_centre != pair[1].tonal_centre)
        .count();
    let hours = windows.len() as f64 * window_seconds / 3600.0;
    let tunings: Vec<f64> = windows
        .iter()
        .filter_map(|window| window.tuning_cents)
        .collect();
    let extreme = |values: &[f64], largest: bool| -> Option<f64> {
        values
            .iter()
            .copied()
            .reduce(|a, b| if largest { a.max(b) } else { a.min(b) })
    };
    let levels: Vec<f64> = windows.iter().map(|window| window.laeq).collect();
    let centroids: Vec<f64> = windows.iter().map(|window| window.centroid_hertz).collect();
    Drift {
        tonal_centre: centre.to_owned(),
        tonal_centre_window_share: count as f64 / windows.len().max(1) as f64,
        tonal_centre_changes_per_hour: changes as f64 / hours.max(f64::MIN_POSITIVE),
        tuning_median_cents: quantile(&tunings, 0.5),
        tuning_minimum_cents: extreme(&tunings, false),
        tuning_maximum_cents: extreme(&tunings, true),
        laeq_minimum: extreme(&levels, false).unwrap_or(0.0),
        laeq_maximum: extreme(&levels, true).unwrap_or(0.0),
        centroid_minimum_hertz: extreme(&centroids, false).unwrap_or(0.0),
        centroid_maximum_hertz: extreme(&centroids, true).unwrap_or(0.0),
    }
}
