//! The long span as text: the windows' table, compressed for a long file;
//! the likeness by distance; the change points; the drift.

use std::fmt::Write;

use crate::report::{LongSpan, LongSpanWindow};

/// Labels are this wide, as the report summary's.
const LABEL: usize = 12;
/// A file with more windows than this shows every n-th (and the windows at
/// change points).
const SHOWN_WINDOWS: usize = 20;

/// The long span alone as text, under `heading` (the file and how it was
/// made).
pub fn long_span_summary(heading: &str, long_span: &LongSpan) -> String {
    let mut text = format!("== {heading} ==\n");
    write_summary(&mut text, long_span);
    text
}

/// `1:30`, or `1:01:30` from an hour.
pub(crate) fn clock(seconds: f64) -> String {
    let total = seconds.round() as u64;
    if total >= 3600 {
        format!("{}:{:02}:{:02}", total / 3600, total / 60 % 60, total % 60)
    } else {
        format!("{}:{:02}", total / 60, total % 60)
    }
}

/// `45 s` under two minutes, `8 min` from, `1 h` from.
pub(crate) fn span_label(seconds: f64) -> String {
    if seconds < 120.0 {
        format!("{seconds:.0} s")
    } else if seconds < 3600.0 {
        format!("{:.0} min", seconds / 60.0)
    } else {
        format!("{:.1} h", seconds / 3600.0)
    }
}

pub(crate) fn write_summary(text: &mut String, long_span: &LongSpan) {
    let unit = long_span.unit.symbol();
    let count = long_span.windows.len();
    let _ = writeln!(
        text,
        "{:<LABEL$}{count} windows of {:.0} s ({}); levels in {unit}; notes 40 Hz to 4 kHz",
        "long span",
        long_span.window_seconds,
        clock(count as f64 * long_span.window_seconds)
    );
    write_windows(text, long_span);
    write_likeness(text, long_span);
    write_change_points(text, long_span);
    write_drift(text, long_span);
}

/// The indices of the windows shown: all up to [`SHOWN_WINDOWS`], else every
/// n-th and the two windows either side of each change point.
fn shown(long_span: &LongSpan) -> Vec<usize> {
    let count = long_span.windows.len();
    if count <= SHOWN_WINDOWS {
        return (0..count).collect();
    }
    let step = count.div_ceil(SHOWN_WINDOWS);
    let mut shown: Vec<usize> = (0..count).step_by(step).collect();
    for point in &long_span.change_points {
        let boundary = (point.seconds / long_span.window_seconds).round() as usize;
        shown.extend([boundary.saturating_sub(1), boundary.min(count - 1)]);
    }
    shown.sort_unstable();
    shown.dedup();
    shown
}

fn write_windows(text: &mut String, long_span: &LongSpan) {
    let unit = long_span.unit.symbol();
    let _ = writeln!(
        text,
        "{:<LABEL$}{:>8} {:>6} {:>5} {:>7} {:>4} {:>8} {:>8} {:>5} {:>5} {:>5} {:>5} {:>7}",
        "",
        "start",
        "centre",
        "share",
        "tuning",
        "oct",
        "LAeq",
        "centroid",
        "sub",
        "low",
        "mid",
        "air",
        "onsets"
    );
    let _ = writeln!(
        text,
        "{:<LABEL$}{:>8} {:>6} {:>5} {:>7} {:>4} {:>8} {:>8} {:>23} {:>7}",
        "per window", "m:ss", "", "%", "cents", "C", unit, "Hz", "dB re the whole window", "/min"
    );
    let mut previous: Option<usize> = None;
    for index in shown(long_span) {
        if previous.is_some_and(|previous| index > previous + 1) {
            let _ = writeln!(text, "{:<LABEL$}{:>8}", "", "...");
        }
        previous = Some(index);
        let window = &long_span.windows[index];
        let _ = writeln!(text, "{:<LABEL$}{}", "", window_row(window));
    }
}

fn window_row(window: &LongSpanWindow) -> String {
    let tuning = window
        .tuning_cents
        .map_or("-".to_owned(), |cents| format!("{cents:+.0}"));
    let bands = window.bands;
    format!(
        "{:>8} {:>6} {:>5.0} {:>7} {:>4} {:>8.1} {:>8.0} {:>5.0} {:>5.0} {:>5.0} {:>5.0} {:>7.1}",
        clock(window.start_seconds),
        window.tonal_centre,
        window.tonal_centre_share * 100.0,
        tuning,
        window.loudest_octave,
        window.laeq,
        window.centroid_hertz,
        bands.sub_decibels,
        bands.low_decibels,
        bands.middle_decibels,
        bands.air_decibels,
        window.onsets_per_minute
    )
}

fn write_likeness(text: &mut String, long_span: &LongSpan) {
    if long_span.likeness_by_lag.is_empty() {
        let _ = writeln!(text, "{:<LABEL$}no two windows to compare", "likeness");
        return;
    }
    let _ = writeln!(
        text,
        "{:<LABEL$}notes: cosine of note profiles (1 = the same notes in the same proportions); \
         layers: mean |difference| of the four band balances (dB)",
        "likeness"
    );
    let _ = writeln!(
        text,
        "{:<LABEL$}{:>8} {:>6} {:>7} {:>6} {:>6} {:>10} {:>6} {:>6}",
        "by distance", "apart", "pairs", "mean", "min", "10 %", "mean dB", "max", "90 %"
    );
    for lag in &long_span.likeness_by_lag {
        let _ = writeln!(
            text,
            "{:<LABEL$}{:>8} {:>6} {:>7.2} {:>6.2} {:>6.2} {:>10.1} {:>6.1} {:>6.1}",
            "",
            span_label(lag.lag_seconds),
            lag.pairs,
            lag.notes.mean,
            lag.notes.minimum,
            lag.notes.p10,
            lag.layers.mean_decibels,
            lag.layers.maximum_decibels,
            lag.layers.p90_decibels
        );
    }
}

fn write_change_points(text: &mut String, long_span: &LongSpan) {
    let points = &long_span.change_points;
    if points.is_empty() {
        let _ = writeln!(
            text,
            "{:<LABEL$}none: no peak of the checkerboard novelty reaches {:.2}",
            "changes", long_span.novelty_threshold
        );
        return;
    }
    let _ = writeln!(
        text,
        "{:<LABEL$}{} where the novelty peaks above {:.2} (the windows after are that much less like \
         the windows before than those are like each other)",
        "changes",
        points.len(),
        long_span.novelty_threshold
    );
    for point in points {
        let turn = point
            .turn_seconds
            .map_or("not within the span".to_owned(), |seconds| {
                format!("{seconds:.0} s")
            });
        let _ = writeln!(
            text,
            "{:<LABEL$}at {:>7}  novelty {:.2}  likeness drops {:.2}  the turn takes {turn}",
            "",
            clock(point.seconds),
            point.novelty,
            point.likeness_drop
        );
    }
}

fn write_drift(text: &mut String, long_span: &LongSpan) {
    let drift = &long_span.drift;
    let unit = long_span.unit.symbol();
    let tuning = match (
        drift.tuning_median_cents,
        drift.tuning_minimum_cents,
        drift.tuning_maximum_cents,
    ) {
        (Some(median), Some(low), Some(high)) => {
            format!("tuning median {median:+.0} cents ({low:+.0} to {high:+.0})")
        }
        _ => "no tuning (no peak stands clear)".to_owned(),
    };
    let _ = writeln!(
        text,
        "{:<LABEL$}tonal centre {} in {:.0} % of the windows, changing {:.1} /h; {tuning}",
        "drift",
        drift.tonal_centre,
        drift.tonal_centre_window_share * 100.0,
        drift.tonal_centre_changes_per_hour
    );
    let _ = writeln!(
        text,
        "{:<LABEL$}LAeq {:.1} to {:.1} {unit} (range {:.1} dB); centroid {:.0} to {:.0} Hz",
        "",
        drift.laeq_minimum,
        drift.laeq_maximum,
        drift.laeq_maximum - drift.laeq_minimum,
        drift.centroid_minimum_hertz,
        drift.centroid_maximum_hertz
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clocks_and_spans_are_read_at_a_glance() {
        assert_eq!(clock(0.0), "0:00");
        assert_eq!(clock(330.0), "5:30");
        assert_eq!(clock(3690.0), "1:01:30");
        assert_eq!(span_label(30.0), "30 s");
        assert_eq!(span_label(480.0), "8 min");
        assert_eq!(span_label(5400.0), "1.5 h");
    }
}
