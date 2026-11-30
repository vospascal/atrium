//! How the files change over long spans, side by side: the likeness at
//! each distance, how many changes and how long they take, the tonal centre
//! and the tuning's wander.

use std::fmt::Write;

use super::comparison::{Difference, LagDifference, LongSpanDifferences};
use super::summary::{header, row};
use crate::long_span::span_label;
use crate::report::LongSpan;
use crate::statistics::quantile;

/// Where `other` differs from `reference` in how it changes over long spans.
pub fn compare_long_span(reference: &LongSpan, other: &LongSpan) -> LongSpanDifferences {
    let lags = reference
        .likeness_by_lag
        .iter()
        .filter_map(|first| {
            let second = other
                .likeness_by_lag
                .iter()
                .find(|second| (second.lag_seconds - first.lag_seconds).abs() < 1e-9)?;
            Some(LagDifference {
                lag_seconds: first.lag_seconds,
                notes_mean: Difference::of(first.notes.mean, second.notes.mean),
                notes_p10: Difference::of(first.notes.p10, second.notes.p10),
                layers_mean_decibels: Difference::of(
                    first.layers.mean_decibels,
                    second.layers.mean_decibels,
                ),
            })
        })
        .collect();
    let hours =
        |long_span: &LongSpan| long_span.windows.len() as f64 * long_span.window_seconds / 3600.0;
    let per_hour = |long_span: &LongSpan| long_span.change_points.len() as f64 / hours(long_span);
    let turn_median = |long_span: &LongSpan| {
        let turns: Vec<f64> = long_span
            .change_points
            .iter()
            .filter_map(|point| point.turn_seconds)
            .collect();
        quantile(&turns, 0.5)
    };
    let tuning_range = |long_span: &LongSpan| {
        Some(long_span.drift.tuning_maximum_cents? - long_span.drift.tuning_minimum_cents?)
    };
    let (first, second) = (&reference.drift, &other.drift);
    LongSpanDifferences {
        lags,
        change_points: Difference::of(
            reference.change_points.len() as f64,
            other.change_points.len() as f64,
        ),
        change_points_per_hour: Difference::of(per_hour(reference), per_hour(other)),
        turn_median_seconds: Difference::of_both(turn_median(reference), turn_median(other)),
        reference_tonal_centre: first.tonal_centre.clone(),
        other_tonal_centre: second.tonal_centre.clone(),
        tonal_centre_window_share: Difference::of(
            first.tonal_centre_window_share,
            second.tonal_centre_window_share,
        ),
        tonal_centre_changes_per_hour: Difference::of(
            first.tonal_centre_changes_per_hour,
            second.tonal_centre_changes_per_hour,
        ),
        tuning_median_cents: Difference::of_both(
            first.tuning_median_cents,
            second.tuning_median_cents,
        ),
        tuning_range_cents: Difference::of_both(tuning_range(reference), tuning_range(other)),
    }
}

/// The rows of the long span, for each of `others` whose `long_span` says
/// anything; nothing when none does.
pub(super) fn write<T>(
    text: &mut String,
    others: &[T],
    long_span: &dyn Fn(&T) -> Option<&LongSpanDifferences>,
) {
    if others.iter().all(|other| long_span(other).is_none()) {
        return;
    }
    let group = "long span";
    // The lags any file has, so a file without one shows a dash.
    let mut lags: Vec<f64> = others
        .iter()
        .filter_map(long_span)
        .flat_map(|differences| differences.lags.iter().map(|lag| lag.lag_seconds))
        .collect();
    lags.sort_by(f64::total_cmp);
    lags.dedup_by(|a, b| (*a - *b).abs() < 1e-9);
    let lag_of = |other: &T, wanted: f64| -> Option<LagDifference> {
        long_span(other)?
            .lags
            .iter()
            .find(|lag| (lag.lag_seconds - wanted).abs() < 1e-9)
            .copied()
    };
    for (index, wanted) in lags.iter().enumerate() {
        let apart = span_label(*wanted);
        let group = if index == 0 { group } else { "" };
        row(
            text,
            group,
            &format!("notes alike {apart} apart"),
            others,
            &|other| lag_of(other, *wanted).map(|lag| (lag.notes_mean, false)),
            2,
        );
        row(
            text,
            "",
            "  least alike 10 % of pairs",
            others,
            &|other| lag_of(other, *wanted).map(|lag| (lag.notes_p10, false)),
            2,
        );
        row(
            text,
            "",
            "  layers apart (dB)",
            others,
            &|other| lag_of(other, *wanted).map(|lag| (lag.layers_mean_decibels, false)),
            1,
        );
    }
    let get = |value: fn(&LongSpanDifferences) -> Option<Difference>| {
        move |other: &T| long_span(other).and_then(value).map(|found| (found, false))
    };
    row(
        text,
        if lags.is_empty() { group } else { "" },
        "change points",
        others,
        &get(|differences| Some(differences.change_points)),
        0,
    );
    row(
        text,
        "",
        "  per hour",
        others,
        &get(|differences| Some(differences.change_points_per_hour)),
        1,
    );
    row(
        text,
        "",
        "  median turn (s)",
        others,
        &get(|differences| differences.turn_median_seconds),
        0,
    );
    row(
        text,
        "",
        "tonal centre, share of windows",
        others,
        &get(|differences| Some(differences.tonal_centre_window_share)),
        2,
    );
    row(
        text,
        "",
        "  changes per hour",
        others,
        &get(|differences| Some(differences.tonal_centre_changes_per_hour)),
        1,
    );
    row(
        text,
        "",
        "tuning, median (cents)",
        others,
        &get(|differences| differences.tuning_median_cents),
        0,
    );
    row(
        text,
        "",
        "  highest less lowest (cents)",
        others,
        &get(|differences| differences.tuning_range_cents),
        0,
    );
    let centres: Vec<String> = others
        .iter()
        .enumerate()
        .filter_map(|(index, other)| {
            let differences = long_span(other)?;
            Some(format!("{}: {}", index + 1, differences.other_tonal_centre))
        })
        .collect();
    if let Some(reference) = others
        .iter()
        .find_map(|other| long_span(other).map(|d| d.reference_tonal_centre.clone()))
    {
        let _ = writeln!(
            text,
            "{:<12}{:<28}ref {reference}, {}",
            "",
            "  commonest tonal centre",
            centres.join(", ")
        );
    }
}

/// The comparison of long spans alone, for files too long to compare whole:
/// `reference_name` against each of `others` by name.
pub fn long_span_comparison_summary(
    reference_name: &str,
    others: &[(String, LongSpanDifferences)],
) -> String {
    let mut text = format!(
        "== Long span: {reference_name} (the reference) against {} ==\n",
        others
            .iter()
            .map(|(name, _)| name.as_str())
            .collect::<Vec<_>>()
            .join(", ")
    );
    let _ = writeln!(
        text,
        "a difference is the file's value minus the reference's: + = more in the file"
    );
    let _ = writeln!(text, "{}", header(others.len()));
    write(&mut text, others, &|(_, differences)| Some(differences));
    text
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::signal::{Settings, Signal};
    use crate::test_signals::tones_at;

    fn span(samples: &[f32]) -> LongSpan {
        crate::long_span::long_span(
            &Signal {
                interleaved: samples,
                channels: 1,
                sample_rate: 8000,
                channel_names: Vec::new(),
            },
            &Settings::default(),
        )
        .expect("long enough")
    }

    /// A steady chord against two chords: the second has a change the first
    /// has not, its likeness at 4 minutes is lower by about what the join
    /// costs, and the tuning of the sharp one reads 40 cents more.
    #[test]
    fn a_piece_that_turns_differs_from_one_that_holds() {
        let first = [(220.0, 0.1), (277.18, 0.1), (329.63, 0.1)];
        let second = [(293.66, 0.1), (369.99, 0.1), (440.0, 0.1)];
        let sharp = 2f64.powf(0.4 / 12.0);
        let held = span(&tones_at(8000, 600.0, &first));
        let turning: Vec<f32> = tones_at(8000, 300.0, &first)
            .into_iter()
            .chain(tones_at(
                8000,
                300.0,
                &second.map(|(frequency, amplitude)| (frequency * sharp, amplitude)),
            ))
            .collect();
        let turning = span(&turning);
        let differences = compare_long_span(&held, &turning);
        assert_eq!(differences.change_points.reference, 0.0);
        assert_eq!(differences.change_points.other, 1.0);
        assert!(differences.change_points_per_hour.difference > 0.0);
        // No turn to time in the held piece: no comparison of turns.
        assert!(differences.turn_median_seconds.is_none());
        let at_four_minutes = differences
            .lags
            .iter()
            .find(|lag| lag.lag_seconds == 240.0)
            .expect("both have 4 min");
        assert!(at_four_minutes.notes_mean.reference > 0.999);
        assert!(at_four_minutes.notes_mean.difference < -0.2);
        // The second chord's notes sit in other bands (220 Hz is low, 293 Hz
        // middle), so the layers differ too.
        assert!(at_four_minutes.layers_mean_decibels.difference > 0.1);
        // Pitches 40 cents up: the chord the second half sounds is sharp
        // by that, the first half is on pitch; the median lies between.
        let tuning = differences.tuning_median_cents.expect("both tuned");
        assert!(tuning.reference.abs() < 3.0);
        assert!(tuning.difference > 0.0 && tuning.difference < 45.0);
        assert!(differences.tonal_centre_changes_per_hour.difference > 0.0);

        let text = long_span_comparison_summary("held", &[("turning".to_owned(), differences)]);
        for wanted in ["notes alike 4 min apart", "change points", "tuning, median"] {
            assert!(text.contains(wanted), "{wanted}:\n{text}");
        }
    }
}
