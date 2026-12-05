//! Foreground: what stands out over the bed in two files. Struck notes and
//! swells of noise are compared as a whole, by the medians each report
//! already holds (and over the listed swells for their edges), their rates
//! a minute; the strikes' frequency as a ratio, as a centroid is, since two
//! pieces seldom strike the same notes. The crackle compares number by
//! number (its rates a second, so files of different lengths compare), each
//! only where both files have it. Leading notes compare octave by octave,
//! every octave either file reports.

use super::comparison::{
    ClickBandDifference, ClickDifferences, ClickRateDifference, Difference, ForegroundDifferences,
    NoiseSwellDifferences, OctaveLeadDifference, Ratio, StrikeDifferences,
};
use crate::report::{ClickEars, ClickSteadiness, Clicks, NoiseSwell, OctaveLead, Report, Spread};
use crate::statistics::quantile;

pub(super) fn compare(reference: &Report, other: &Report) -> ForegroundDifferences {
    let (first, second) = (&reference.foreground, &other.foreground);
    let medians = |one: Option<Spread>, two: Option<Spread>| {
        Difference::of_both(
            one.map(|spread| spread.median),
            two.map(|spread| spread.median),
        )
    };
    let ratio =
        |one: Option<f64>, two: Option<f64>| one.zip(two).map(|(one, two)| Ratio::of(one, two));

    let (strikes_first, strikes_second) = (&first.strikes, &second.strikes);
    let (beat_first, beat_second) = (strikes_first.beat, strikes_second.beat);
    let strikes = StrikeDifferences {
        per_minute: Difference::of(strikes_first.per_minute, strikes_second.per_minute),
        gap_median_seconds: medians(strikes_first.gap_seconds, strikes_second.gap_seconds),
        ring_median_seconds: medians(strikes_first.ring_seconds, strikes_second.ring_seconds),
        prominence_median_decibels: medians(
            strikes_first.prominence_decibels,
            strikes_second.prominence_decibels,
        ),
        frequency_median_hertz: ratio(
            strikes_first.frequency_hertz.map(|spread| spread.median),
            strikes_second.frequency_hertz.map(|spread| spread.median),
        ),
        reference_beat: beat_first,
        other_beat: beat_second,
        beat_period_seconds: beat_first
            .zip(beat_second)
            .map(|(one, two)| Difference::of(one.period_seconds, two.period_seconds)),
    };

    let (swells_first, swells_second) = (&first.noise_swells, &second.noise_swells);
    let per_minute = |report: &Report| {
        let minutes = report.signal.seconds / 60.0;
        if minutes > 0.0 {
            report.foreground.noise_swells.count as f64 / minutes
        } else {
            0.0
        }
    };
    let edge_median = |swells: &[NoiseSwell], edge: fn(&NoiseSwell) -> f64| {
        quantile(&swells.iter().map(edge).collect::<Vec<_>>(), 0.5)
    };
    let edges = |edge: fn(&NoiseSwell) -> f64| {
        ratio(
            edge_median(&swells_first.swells, edge),
            edge_median(&swells_second.swells, edge),
        )
    };
    let noise_swells = NoiseSwellDifferences {
        per_minute: Difference::of(per_minute(reference), per_minute(other)),
        low_median_hertz: edges(|swell| swell.low_hertz),
        high_median_hertz: edges(|swell| swell.high_hertz),
        rise_median_seconds: medians(swells_first.rise_seconds, swells_second.rise_seconds),
        fall_median_seconds: medians(swells_first.fall_seconds, swells_second.fall_seconds),
        height_median_decibels: medians(
            swells_first.height_decibels,
            swells_second.height_decibels,
        ),
    };

    let mut octaves: Vec<i32> = first
        .leading_notes
        .iter()
        .chain(&second.leading_notes)
        .map(|lead| lead.octave)
        .collect();
    octaves.sort_unstable();
    octaves.dedup();
    let leading_notes = octaves
        .into_iter()
        .map(|octave| {
            let find =
                |leads: &[OctaveLead]| leads.iter().find(|lead| lead.octave == octave).cloned();
            let (one, two) = (find(&first.leading_notes), find(&second.leading_notes));
            let relative_decibels_median = Difference::of_both(
                one.as_ref().map(|lead| lead.relative_decibels.median),
                two.as_ref().map(|lead| lead.relative_decibels.median),
            );
            OctaveLeadDifference {
                octave,
                reference: one,
                other: two,
                relative_decibels_median,
            }
        })
        .collect();

    ForegroundDifferences {
        strikes,
        noise_swells,
        clicks: clicks(&first.clicks, &second.clicks),
        leading_notes,
    }
}

fn clicks(reference: &Clicks, other: &Clicks) -> ClickDifferences {
    let rates = reference
        .rates
        .iter()
        .filter_map(|first| {
            let second = other
                .rates
                .iter()
                .find(|rate| rate.rise_decibels == first.rise_decibels)?;
            Some(ClickRateDifference {
                rise_decibels: first.rise_decibels,
                per_second: Difference::of(first.per_second, second.per_second),
            })
        })
        .collect();
    let colour = reference
        .colour
        .iter()
        .zip(&other.colour)
        .flat_map(|(first, second)| {
            first.bands.iter().filter_map(|band| {
                let found = second
                    .bands
                    .iter()
                    .find(|candidate| candidate.low_hertz == band.low_hertz)?;
                Some(ClickBandDifference {
                    low_hertz: band.low_hertz,
                    high_hertz: band.high_hertz,
                    relative_decibels: Difference::of(
                        band.relative_decibels,
                        found.relative_decibels,
                    ),
                })
            })
        })
        .collect();
    let steadiness = |pick: fn(&ClickSteadiness) -> f64| {
        Difference::of_both(
            reference.steadiness.as_ref().map(pick),
            other.steadiness.as_ref().map(pick),
        )
    };
    let ears = |pick: fn(&ClickEars) -> f64| {
        Difference::of_both(
            reference.ears.as_ref().map(pick),
            other.ears.as_ref().map(pick),
        )
    };
    ClickDifferences {
        rates,
        gap_variation: Difference::of_both(reference.gap_variation, other.gap_variation),
        min_per_ten_seconds: steadiness(|steadiness| steadiness.min_per_ten_seconds),
        max_per_ten_seconds: steadiness(|steadiness| steadiness.max_per_ten_seconds),
        colour,
        ear_correlation: ears(|ears| ears.correlation_median),
        ear_level_difference_decibels: ears(|ears| ears.level_difference_median_decibels),
        hiss_decibels_under: Difference::of_both(
            reference.hiss_decibels_under,
            other.hiss_decibels_under,
        ),
    }
}
