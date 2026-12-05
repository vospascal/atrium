//! The one-screen text: every number with its unit and what it is, one line
//! per group, then the file over time in twenty steps. Made for a reader who
//! cannot listen and has only this and the picture, so nothing is left to
//! be inferred from position alone; and the layout is fixed, so the
//! summaries of several files given one after another line up row for row.

use std::fmt::Write;

use crate::notes::{nearest_midi, note_name};
use crate::report::{Clicks, Movement, Report, Spread, Subband};
use crate::statistics::quantile;

/// Labels are this wide, so every row's values start in the same column.
const LABEL: usize = 12;

/// The subbands the texture rows show: low, low-mid, presence, air.
const SHOWN_SUBBANDS: [f64; 4] = [125.0, 500.0, 2000.0, 8000.0];

/// The partials the movement rows show (the report keeps up to 12).
const SHOWN_PARTIALS: usize = 6;

/// The commonest struck notes the foreground rows name.
const SHOWN_STRUCK_NOTES: usize = 4;

/// A ratio within a quarter tone (50 cents) of a named interval is named.
const INTERVAL_TOLERANCE_CENTS: f64 = 50.0;

/// The summary of `report`, under `heading` (the file and how it was made).
pub fn summary(heading: &str, report: &Report) -> String {
    let mut text = String::new();
    let unit = report.unit.symbol();
    let facts = &report.signal;
    let level = &report.level.overall;
    let line = |text: &mut String, label: &str, body: String| {
        let _ = writeln!(text, "{label:<LABEL$}{body}");
    };

    let _ = writeln!(text, "== {heading} ==");
    let calibration = match facts.full_scale_db_spl {
        Some(full_scale) => format!("levels in dB SPL (RMS 1.0 = {full_scale:.1} dB SPL)"),
        None => "levels in dBFS (RMS 1.0 = 0 dBFS; a full-scale sine is -3.0 dBFS)".to_owned(),
    };
    let combination = match facts.combination.as_str() {
        "ears_mean" => "overall = mean of the two ears' powers",
        "room_sum" => "overall = sum of the speakers' powers",
        _ => "overall = the one channel",
    };
    line(
        &mut text,
        "file",
        format!(
            "{} ch ({}), {} Hz, {:.1} s; {calibration}; {combination}",
            facts.channel_names.len(),
            facts.channel_names.join(" "),
            facts.sample_rate,
            facts.seconds
        ),
    );

    line(
        &mut text,
        "level",
        format!(
            "LAeq {:.1} {unit} | LCeq {:.1} {unit} (LC-LA {:+.1} dB, low end) | Leq {:.1} {unit} | while sounding {:.1} {unit}",
            level.laeq,
            level.lceq,
            level.lceq - level.laeq,
            level.leq,
            level.while_sounding
        ),
    );
    line(
        &mut text,
        "",
        format!(
            "LAFmax {:.1} {unit} (over while sounding {:+.1} dB) | peak {:.1} {unit}, crest {:.1} dB",
            level.lafmax,
            level.lafmax - level.while_sounding,
            level.peak,
            level.crest_decibels
        ),
    );
    line(
        &mut text,
        "",
        format!(
            "L90 {:.1} {unit} (the bed) | L50 {:.1} {unit} | L10 {:.1} {unit} | L10-L90 {:.1} dB (how eventful)",
            level.l90,
            level.l50,
            level.l10,
            level.l10 - level.l90
        ),
    );
    if report.level.channels.len() > 1 {
        let channels: Vec<String> = report
            .level
            .channels
            .iter()
            .map(|channel| format!("{} {:.1}", channel.channel, channel.laeq))
            .collect();
        line(
            &mut text,
            "channels",
            format!("LAeq ({unit}): {}", channels.join(", ")),
        );
    }

    let colour = &report.colour;
    line(
        &mut text,
        "colour",
        format!(
            "centroid {:.0} Hz; third-octave levels relative to Leq (dB):",
            colour.centroid_hertz
        ),
    );
    for half in colour.third_octaves.chunks(15) {
        let mut frequencies = format!("{:>LABEL$}", "Hz");
        let mut values = format!("{:>LABEL$}", "dB re Leq");
        for band in half {
            let _ = write!(frequencies, "{:>5}", frequency_label(band.centre_hertz));
            let _ = write!(values, "{:>5.0}", band.relative_decibels.max(-99.0));
        }
        let _ = writeln!(text, "{frequencies}\n{values}");
    }

    write_heard(&mut text, report);
    write_texture(&mut text, report);

    let events = &report.events;
    let seconds_or_none =
        |value: Option<f64>| value.map_or("none".to_owned(), |seconds| format!("{seconds:.2} s"));
    line(
        &mut text,
        "events",
        format!(
            "onsets {:.1} /min ({} in {:.1} s); interval between onsets: median {}, 10 % {}, 90 % {}",
            events.onsets_per_minute,
            events.onset_seconds.len(),
            facts.seconds,
            seconds_or_none(events.interval_median_seconds),
            seconds_or_none(events.interval_p10_seconds),
            seconds_or_none(events.interval_p90_seconds)
        ),
    );

    write_space(&mut text, report);
    write_movement(&mut text, report);
    write_foreground(&mut text, report);
    if let Some(long_span) = &report.long_span {
        crate::long_span::write_summary(&mut text, long_span);
    }
    write_strip(&mut text, report);
    text
}

/// Loudness, sharpness and roughness, then the specific loudness per
/// critical band of one Bark.
fn write_heard(text: &mut String, report: &Report) {
    let Some(heard) = &report.heard else {
        let why = if report.signal.full_scale_db_spl.is_none() {
            "no calibration: the models need the level in dB SPL"
        } else {
            "three or more channels are speaker feeds, not ears"
        };
        let _ = writeln!(text, "{:<LABEL$}not measured ({why})", "heard");
        return;
    };
    let ears = if heard.combination == "ears_mean" {
        "; the mean of the two ears"
    } else {
        ""
    };
    let _ = writeln!(
        text,
        "{:<LABEL$}loudness mean {:.2} sone, N5 {:.2} sone, N50 {:.2} sone (ISO 532-1) | sharpness {:.2} acum (DIN 45692) | roughness {:.3} asper (Daniel & Weber){ears}",
        "heard",
        heard.loudness_mean_sone,
        heard.loudness_n5_sone,
        heard.loudness_n50_sone,
        heard.sharpness_median_acum,
        heard.roughness_median_asper,
    );
    let _ = writeln!(
        text,
        "{:<LABEL$}specific loudness per critical band (sone/Bark), the band from (Hz):",
        ""
    );
    let bands: Vec<(f64, f64)> = crate::compare::band_loudness(heard)
        .into_iter()
        .enumerate()
        .map(|(band, loudness)| (crate::heard::bark_to_hertz(band as f64), loudness))
        .collect();
    for half in bands.chunks(12) {
        let mut frequencies = format!("{:>LABEL$}", "Hz");
        let mut values = format!("{:>LABEL$}", "sone/Bark");
        for (low_hertz, loudness) in half {
            let _ = write!(frequencies, "{:>6}", frequency_label(*low_hertz));
            let _ = write!(values, "{loudness:>6.3}");
        }
        let _ = writeln!(text, "{frequencies}\n{values}");
    }
}

fn write_texture(text: &mut String, report: &Report) {
    let texture = &report.texture;
    let _ = writeln!(
        text,
        "{:<LABEL$}32 cochlear subbands, envelopes compressed ^0.3 at 400 Hz (McDermott & Simoncelli 2011)",
        "texture"
    );
    let shown: Vec<&Subband> = SHOWN_SUBBANDS
        .iter()
        .filter_map(|wanted| {
            texture.subbands.iter().min_by(|a, b| {
                (a.centre_hertz / wanted)
                    .ln()
                    .abs()
                    .total_cmp(&(b.centre_hertz / wanted).ln().abs())
            })
        })
        .collect();
    let mut header = format!("{:>LABEL$}", "subband Hz");
    let mut variation = format!("{:>LABEL$}", "M2 var/mean2");
    let mut skew = format!("{:>LABEL$}", "M3 skewness");
    let mut peaky = format!("{:>LABEL$}", "M4 kurtosis");
    for subband in &shown {
        let _ = write!(header, "{:>8}", frequency_label(subband.centre_hertz));
        let _ = write!(variation, "{:>8.3}", subband.variance_over_mean_squared);
        let _ = write!(skew, "{:>8.2}", subband.skewness);
        let _ = write!(peaky, "{:>8.2}", subband.kurtosis);
    }
    let _ = writeln!(
        text,
        "{header}   (ratios; M4 of a Gaussian is 3)\n{variation}\n{skew}\n{peaky}"
    );

    let filters = texture.modulation_centres_hertz.len();
    let sounding: Vec<&Subband> = texture
        .subbands
        .iter()
        .filter(|subband| subband.mean > 0.0)
        .collect();
    let mut rates = format!("{:>LABEL$}", "mod. Hz");
    let mut powers = format!("{:>LABEL$}", "% of var.");
    for filter in 0..filters {
        let average = if sounding.is_empty() {
            0.0
        } else {
            sounding
                .iter()
                .map(|subband| subband.modulation_power[filter])
                .sum::<f64>()
                / sounding.len() as f64
        };
        let _ = write!(
            rates,
            "{:>5}",
            rate_label(texture.modulation_centres_hertz[filter])
        );
        let _ = write!(powers, "{:>5.1}", 100.0 * average);
    }
    let _ = writeln!(
        text,
        "{:>LABEL$}modulation power per filter (Q 2), mean over subbands, % of the envelope's variance:\n{rates}\n{powers}",
        ""
    );

    let mean_of = |values: &[f64]| {
        if values.is_empty() {
            0.0
        } else {
            values.iter().sum::<f64>() / values.len() as f64
        }
    };
    let correlation_at = |offset: usize| {
        texture
            .correlations
            .iter()
            .find(|correlation| correlation.offset == offset)
            .map_or(0.0, |correlation| mean_of(&correlation.values))
    };
    let c1: Vec<String> = texture
        .c1
        .iter()
        .map(|band| {
            format!(
                "{} Hz {:.2}",
                rate_label(band.modulation_centre_hertz),
                mean_of(&band.neighbours)
            )
        })
        .collect();
    let _ = writeln!(
        text,
        "{:>LABEL$}C, envelope correlation, mean: subbands 1 apart {:.2}, 5 apart {:.2} (1 = move together)\n{:>LABEL$}C1, neighbours' modulation bands, mean: {}",
        "",
        correlation_at(1),
        correlation_at(5),
        "",
        c1.join(", ")
    );
}

fn write_space(text: &mut String, report: &Report) {
    let Some(space) = &report.space else {
        let _ = writeln!(text, "{:<LABEL$}none: one channel", "space");
        return;
    };
    if let Some(pair) = &space.pair {
        let number = |value: Option<f64>, digits: usize| {
            value.map_or("-".to_owned(), |value| format!("{value:.digits$}"))
        };
        let _ = writeln!(
            text,
            "{:<LABEL$}{}/{}: width {} (1 - IACC, 500 Hz-2 kHz; 0 = one source, 1 = diffuse); ITD median {} ms (left leads +), IQR {} ms, over {} of {} frames",
            "space",
            pair.left,
            pair.right,
            number(pair.width, 2),
            number(pair.itd_median_milliseconds, 2),
            number(pair.itd_interquartile_milliseconds, 2),
            pair.itd_frames,
            pair.frames
        );
        let mut header = format!("{:>LABEL$}", "octave Hz");
        let mut iacc = format!("{:>LABEL$}", "IACC");
        let mut frames = format!("{:>LABEL$}", "IACC frames");
        let mut coherence = format!("{:>LABEL$}", "env. coher.");
        let mut ild = format!("{:>LABEL$}", "ILD R-L dB");
        let mut spread = format!("{:>LABEL$}", "ILD sd dB");
        for band in &pair.octave_bands {
            let _ = write!(header, "{:>7}", frequency_label(band.centre_hertz));
            let _ = write!(iacc, "{:>7}", number(band.iacc, 2));
            let _ = write!(frames, "{:>7}", number(band.iacc_median_of_frames, 2));
            let _ = write!(coherence, "{:>7}", number(band.envelope_coherence, 2));
            let _ = write!(ild, "{:>7}", number(band.ild_mean_decibels, 1));
            let _ = write!(
                spread,
                "{:>7}",
                number(band.ild_standard_deviation_decibels, 1)
            );
        }
        let _ = writeln!(
            text,
            "{header}   (IACC: whole file; frames: median of 100 ms;\n{iacc}    env. coher.: do the ears' band levels\n{frames}    move together, 1 = yes)\n{coherence}\n{ild}\n{spread}"
        );
    }
    if let Some(distribution) = &space.distribution {
        let unit = report.unit.symbol();
        let _ = writeln!(
            text,
            "{:<LABEL$}front (L C R) {:.1} {unit}, surround (Ls Rs) {:.1} {unit}, front - surround {:+.1} dB",
            "room",
            distribution.front,
            distribution.surround,
            distribution.front_minus_surround_decibels
        );
    }
}

fn write_movement(text: &mut String, report: &Report) {
    let movement: &Movement = &report.movement;
    let number = |value: Option<f64>, digits: usize| {
        value.map_or("-".to_owned(), |value| format!("{value:.digits$}"))
    };
    let beats: Vec<String> = movement
        .binaural_beats
        .iter()
        .map(|beat| {
            format!(
                "{:.2} L / {:.2} R = {:+.2} Hz",
                beat.left_hertz, beat.right_hertz, beat.beat_hertz
            )
        })
        .collect();
    let _ = writeln!(
        text,
        "{:<LABEL$}partials hold {:.0} % of the power ({} found; lines within 2 Hz are one); binaural beats: {}",
        "movement",
        100.0 * movement.tonal_share,
        movement.partials.len(),
        if beats.is_empty() { "none".to_owned() } else { beats.join(", ") }
    );
    let _ = writeln!(
        text,
        "{:>LABEL$}{:>6}{:>8}{:>7}{:>8}{:>7}{:>11}{:>10}{:>9}{:>8}{:>8}   (level, pitch: how far they move; L-R Hz: the",
        "Hz", "lines", "apart", "width", "dB/Leq", "over", "level dB", "pitch c", "L-R Hz", "+/-", "ILD"
    );
    let _ = writeln!(
        text,
        "{:>LABEL$}{:>6}{:>8}{:>7}{:>8}{:>7}{:>11}{:>10}{:>9}{:>8}{:>8}    ears' phase turning, +/- its spread per 10 s)",
        "", "", "Hz", "Hz", "", "floor", "p10-p90", "sd", "", "per 10s", "R-L dB"
    );
    for partial in movement.partials.iter().take(SHOWN_PARTIALS) {
        let ears = partial.interaural.as_ref();
        let _ = writeln!(
            text,
            "{:>LABEL$.2}{:>6}{:>8}{:>7.1}{:>8.1}{:>7.1}{:>11}{:>10}{:>9}{:>8}{:>8}",
            partial.frequency_hertz,
            partial.lines,
            number(partial.line_spacing_hertz, 2),
            partial.high_hertz - partial.low_hertz,
            partial.relative_decibels,
            partial.prominence_decibels,
            number(partial.level_p10_p90_decibels, 1),
            number(partial.pitch_standard_deviation_cents, 1),
            number(ears.map(|ears| ears.rotation_hertz), 2),
            number(ears.and_then(|ears| ears.rotation_spread_hertz), 2),
            number(ears.map(|ears| ears.level_difference_decibels), 1),
        );
    }

    let slow = &movement.slow;
    let mut header = format!("{:>LABEL$}", "octaves Hz");
    let mut spread = format!("{:>LABEL$}", "level sd dB");
    let mut slope = format!("{:>LABEL$}", "mod. slope");
    for band in &slow.octave_bands {
        let _ = write!(header, "{:>7}", frequency_label(band.centre_hertz));
        let _ = write!(spread, "{:>7.1}", band.standard_deviation_decibels);
        let _ = write!(slope, "{:>7}", number(band.modulation_slope, 2));
    }
    let _ = writeln!(
        text,
        "{:<LABEL$}1 s levels: how much each octave moves, and the slope of that movement over 0.01-0.5 Hz (0 even, -1 = 1/f, -2 = random walk)\n{header}\n{spread}\n{slope}",
        "slow"
    );
    let _ = writeln!(
        text,
        "{:>LABEL$}broadband sd {:.1} dB, slope {} | octaves move together: neighbours {}, all pairs {} | centroid sd {:.2} oct, against level {} (+ louder is brighter)",
        "",
        slow.broadband_standard_deviation_decibels,
        number(slow.broadband_modulation_slope, 2),
        number(slow.neighbour_correlation, 2),
        number(slow.all_pairs_correlation, 2),
        slow.centroid_standard_deviation_octaves,
        number(slow.centroid_level_correlation, 2)
    );
    let swells = &movement.swells;
    let _ = writeln!(
        text,
        "{:<LABEL$}{} rising and falling 3 dB or more: rise median {} s, decay median {} s | skew of the level's change {} (+ quick rise, slow fall)",
        "swells",
        swells.count,
        number(swells.rise_median_seconds, 1),
        number(swells.decay_median_seconds, 1),
        number(swells.rate_of_change_skewness, 2)
    );
    let pulse = match &movement.pulse {
        Some(pulse) => format!(
            "{:.2} Hz ({:.0} dB over the median rate), depth {:.2} ({:.1} dB peak to trough), rise 10-90 % {:.1} ms, decay 90-10 % {:.1} ms",
            pulse.rate_hertz,
            pulse.prominence_decibels,
            pulse.depth,
            20.0 * ((1.0 + pulse.depth) / (1.0 - pulse.depth).max(1e-6)).log10(),
            1000.0 * pulse.rise_seconds,
            1000.0 * pulse.decay_seconds
        ),
        None => "none from 1 to 50 Hz".to_owned(),
    };
    let _ = writeln!(text, "{:<LABEL$}{pulse}", "pulse");
}

fn write_foreground(text: &mut String, report: &Report) {
    let foreground = &report.foreground;
    let strikes = &foreground.strikes;
    if strikes.count == 0 {
        let _ = writeln!(
            text,
            "{:<LABEL$}none: no tone struck and ringing out, 150 Hz-6 kHz",
            "struck"
        );
    } else {
        let _ = writeln!(
            text,
            "{:<LABEL$}{} notes struck and ringing out, {:.1} /min | gap between them {} | ring (time to fall 20 dB) {}",
            "struck",
            strikes.count,
            strikes.per_minute,
            spread_words(strikes.gap_seconds, 2, "s"),
            spread_words(strikes.ring_seconds, 2, "s")
        );
        let midis: Vec<i32> = strikes
            .strikes
            .iter()
            .map(|strike| nearest_midi(strike.frequency_hertz))
            .collect();
        // The middle of them, p10 to p90: one stray strike far off does not
        // set the range.
        let range = match strikes.frequency_hertz {
            Some(spread) => {
                let (lowest, highest) = (nearest_midi(spread.p10), nearest_midi(spread.p90));
                if lowest == highest {
                    note_name(lowest)
                } else {
                    format!("{} to {} (p10-p90)", note_name(lowest), note_name(highest))
                }
            }
            None => "-".to_owned(),
        };
        let mut counts: Vec<(i32, usize)> = Vec::new();
        for midi in &midis {
            match counts.iter_mut().find(|(counted, _)| counted == midi) {
                Some((_, count)) => *count += 1,
                None => counts.push((*midi, 1)),
            }
        }
        counts.sort_by(|first, second| second.1.cmp(&first.1).then(first.0.cmp(&second.0)));
        let commonest: Vec<String> = counts
            .iter()
            .take(SHOWN_STRUCK_NOTES)
            .map(|(midi, count)| format!("{count} {}", note_name(*midi)))
            .collect();
        let _ = writeln!(
            text,
            "{:>LABEL$}rise over what sounded at their pitch in the second before: {} | notes {range}; commonest {}",
            "",
            spread_words(strikes.prominence_decibels, 1, "dB"),
            commonest.join(", ")
        );
        let beat = match &strikes.beat {
            Some(beat) => format!(
                "a beat every {:.3} s ({:.0} /min), coherence {:.2} (1 = every strike on it)",
                beat.period_seconds,
                60.0 / beat.period_seconds,
                beat.coherence
            ),
            None => "no steady beat from 0.2 to 3 s".to_owned(),
        };
        let with_partials: Vec<_> = strikes
            .strikes
            .iter()
            .filter(|strike| !strike.partials.is_empty())
            .collect();
        let ratios: Vec<f64> = with_partials
            .iter()
            .map(|strike| strike.partials[0].frequency_hertz / strike.frequency_hertz)
            .collect();
        let levels: Vec<f64> = with_partials
            .iter()
            .map(|strike| strike.partials[0].relative_decibels)
            .collect();
        let partials = match (quantile(&ratios, 0.5), quantile(&levels, 0.5)) {
            (Some(ratio), Some(level)) => format!(
                "{} of {} carry partials, the strongest typically {}, {:.0} dB under",
                with_partials.len(),
                strikes.strikes.len(),
                interval_words(ratio),
                -level
            ),
            _ => "none carries partials".to_owned(),
        };
        let _ = writeln!(text, "{:>LABEL$}{beat} | {partials}", "");
    }

    let swells = &foreground.noise_swells;
    if swells.count == 0 {
        let _ = writeln!(
            text,
            "{:<LABEL$}none: no swell of noise in a band, 500 Hz-16 kHz",
            "noise"
        );
    } else {
        let edge = |value: fn(&crate::report::NoiseSwell) -> f64| {
            let edges: Vec<f64> = swells.swells.iter().map(value).collect();
            quantile(&edges, 0.5).map_or("-".to_owned(), hertz_words)
        };
        let _ = writeln!(
            text,
            "{:<LABEL$}{} swells of noise in a band, typically {} to {} (median edges) | gap between them {}",
            "noise",
            swells.count,
            edge(|swell| swell.low_hertz),
            edge(|swell| swell.high_hertz),
            spread_words(swells.gap_seconds, 1, "s")
        );
        let _ = writeln!(
            text,
            "{:>LABEL$}rise {} | fall {} | height over the bed {}",
            "",
            spread_words(swells.rise_seconds, 1, "s"),
            spread_words(swells.fall_seconds, 1, "s"),
            spread_words(swells.height_decibels, 1, "dB")
        );
    }

    write_clicks(text, &foreground.clicks);

    let octaves = &foreground.leading_notes;
    if octaves.is_empty() {
        let _ = writeln!(
            text,
            "{:<LABEL$}none: no octave from C2 to B7 holds tones",
            "leading"
        );
        return;
    }
    let _ = writeln!(
        text,
        "{:<LABEL$}per octave, over 4 s frames: its level against the file (median, p10, p90), how often its loudest note changes, the notes loudest most often",
        "leading"
    );
    let _ = writeln!(
        text,
        "{:>LABEL$}{:>9}{:>7}{:>7}{:>13}   share of frames",
        "octave", "level dB", "p10", "p90", "changes /min"
    );
    for octave in octaves {
        let notes: Vec<String> = octave
            .notes
            .iter()
            .map(|note| {
                format!(
                    "{} {:.0} %",
                    note_name(i32::from(note.midi)),
                    100.0 * note.share
                )
            })
            .collect();
        let _ = writeln!(
            text,
            "{:>LABEL$}{:>9.1}{:>7.1}{:>7.1}{:>13.1}   {}",
            format!("C{0}-B{0}", octave.octave),
            octave.relative_decibels.median,
            octave.relative_decibels.p10,
            octave.relative_decibels.p90,
            octave.changes_per_minute,
            notes.join(", ")
        );
    }
}

/// "median 3.43 s, p10-p90 1.71-8.56 s", or "-" when there is none.
fn spread_words(spread: Option<Spread>, digits: usize, unit: &str) -> String {
    spread.map_or("-".to_owned(), |spread| {
        format!(
            "median {:.digits$} {unit}, p10-p90 {:.digits$}-{:.digits$} {unit}",
            spread.median, spread.p10, spread.p90
        )
    })
}

/// The crackle: how many clicks over the hiss, how random and steady, what
/// colour, whether the ears hear the same ones.
fn write_clicks(text: &mut String, clicks: &Clicks) {
    if clicks.rates.is_empty() {
        let _ = writeln!(text, "{:<LABEL$}not measured: under 1 s", "crackle");
        return;
    }
    let channels = match clicks.channels {
        1 => "the channel".to_owned(),
        2 => "mean of the 2 ears".to_owned(),
        count => format!("mean of {count} channels"),
    };
    let rates: Vec<String> = clicks
        .rates
        .iter()
        .map(|rate| format!("{:.1} over {:.0} dB", rate.per_second, rate.rise_decibels))
        .collect();
    let _ = writeln!(
        text,
        "{:<LABEL$}clicks a second above 3 kHz, rising over the 50 ms median of the 0.5 ms envelope: {} ({channels})",
        "crackle",
        rates.join(" | ")
    );
    let ten_decibels = clicks
        .rates
        .iter()
        .find(|rate| rate.rise_decibels == 10.0)
        .map_or(0.0, |rate| rate.per_second);
    if ten_decibels == 0.0 {
        let _ = writeln!(text, "{:>LABEL$}no click of 10 dB or more", "");
        return;
    }
    let variation = clicks.gap_variation.map_or("-".to_owned(), |variation| {
        format!(
            "{variation:.2} ({})",
            if variation > 0.8 {
                "random, as rain on a roof"
            } else if variation < 0.4 {
                "a rhythm"
            } else {
                "between random and a rhythm"
            }
        )
    });
    let steady = clicks.steadiness.map_or("-".to_owned(), |steadiness| {
        format!(
            "{:.1} to {:.1} in {} windows",
            steadiness.min_per_ten_seconds, steadiness.max_per_ten_seconds, steadiness.windows
        )
    });
    let _ = writeln!(
        text,
        "{:>LABEL$}gaps between 10 dB clicks vary {variation} (1 = random, 0 = a rhythm) | 10 dB clicks per 10 s: {steady}",
        ""
    );
    let colour = clicks.colour.as_ref().map_or("-".to_owned(), |colour| {
        let bands: Vec<String> = colour
            .bands
            .iter()
            .map(|band| {
                format!(
                    "{}-{} kHz {:+.1}",
                    band.low_hertz / 1000.0,
                    band.high_hertz / 1000.0,
                    band.relative_decibels
                )
            })
            .collect();
        format!(
            "{} dB against 1-2 kHz (from {} clicks)",
            bands.join(", "),
            colour.clicks
        )
    });
    let ears = match (clicks.ears, clicks.channels) {
        (Some(ears), _) => format!(
            "correlation {:.2} (1 = the same click in both), level differs {:.1} dB (medians of {} clicks)",
            ears.correlation_median, ears.level_difference_median_decibels, ears.clicks
        ),
        (None, 2) => "-".to_owned(),
        (None, _) => "one channel".to_owned(),
    };
    let hiss = clicks.hiss_decibels_under.map_or("-".to_owned(), |hiss| {
        format!("{hiss:.1} dB under the whole")
    });
    let _ = writeln!(
        text,
        "{:>LABEL$}strong clicks (15 dB): colour {colour} | ears {ears} | hiss above 3 kHz {hiss}",
        ""
    );
}

/// 562 Hz, 1.8 kHz: a frequency in prose.
fn hertz_words(hertz: f64) -> String {
    if hertz < 1000.0 {
        format!("{hertz:.0} Hz")
    } else {
        format!("{:.1} kHz", hertz / 1000.0)
    }
}

/// A partial's frequency over its strike's in plain words: "an octave up"
/// near 2, "an octave and a fifth up" near 3, "a fifth up" near 1.5 (and
/// "down" under 1), otherwise the ratio, "x2.76".
fn interval_words(ratio: f64) -> String {
    let (size, direction) = if ratio >= 1.0 {
        (ratio, "up")
    } else {
        (1.0 / ratio, "down")
    };
    for (interval, name) in [
        (2.0, "an octave"),
        (3.0, "an octave and a fifth"),
        (1.5, "a fifth"),
    ] {
        if (1200.0 * (size / interval).log2()).abs() <= INTERVAL_TOLERANCE_CENTS {
            return format!("{name} {direction}");
        }
    }
    format!("x{ratio:.2}")
}

fn write_strip(text: &mut String, report: &Report) {
    let strip = &report.over_time.strip;
    let step = strip
        .first()
        .map_or(0.0, |segment| segment.end_seconds - segment.start_seconds);
    let _ = writeln!(
        text,
        "{:<LABEL$}{} steps of {step:.1} s",
        "over time",
        strip.len()
    );
    let mut starts = format!("{:>LABEL$}", "start s");
    let mut levels = format!("{:>LABEL$}", "LAeq");
    let mut onsets = format!("{:>LABEL$}", "onsets");
    let mut widths = format!("{:>LABEL$}", "width");
    // Whole seconds when the steps are; tenths for a short file.
    let digits = if step >= 2.0 { 0 } else { 1 };
    for segment in strip {
        let _ = write!(starts, "{:>5.digits$}", segment.start_seconds);
        let _ = write!(levels, "{:>5.0}", segment.laeq.max(-999.0));
        let _ = write!(onsets, "{:>5}", segment.onsets);
        let _ = write!(
            widths,
            "{:>5}",
            segment
                .width
                .map_or("-".to_owned(), |width| format!("{width:.2}"))
        );
    }
    let _ = writeln!(
        text,
        "{starts}\n{levels}   {}\n{onsets}   per step",
        report.unit.symbol()
    );
    if report
        .space
        .as_ref()
        .is_some_and(|space| space.pair.is_some())
    {
        let _ = writeln!(text, "{widths}   1 - IACC");
    }
}

/// 25, 1k, 1k25, 12k5: a nominal frequency in four characters.
pub(crate) fn frequency_label(hertz: f64) -> String {
    if hertz < 1000.0 {
        return format!("{hertz:.0}");
    }
    let thousands = hertz / 1000.0;
    let whole = thousands.trunc();
    let rest = ((thousands - whole) * 100.0).round() as u32;
    match rest {
        0 => format!("{whole:.0}k"),
        rest if rest % 10 == 0 => format!("{whole:.0}k{}", rest / 10),
        rest => format!("{whole:.0}k{rest:02}"),
    }
}

/// 0.5, 4.5, 12, 200: a modulation rate in at most four characters.
pub(crate) fn rate_label(hertz: f64) -> String {
    if hertz < 10.0 {
        format!("{hertz:.1}")
    } else {
        format!("{hertz:.0}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::signal::{Settings, Signal};
    use crate::test_signals::{interleave, Noise, RATE};

    #[test]
    fn frequencies_are_named_in_four_characters() {
        assert_eq!(frequency_label(31.5), "32");
        assert_eq!(frequency_label(1250.0), "1k25");
        assert_eq!(frequency_label(1600.0), "1k6");
        assert_eq!(frequency_label(12_500.0), "12k5");
        assert_eq!(frequency_label(20_000.0), "20k");
        // The cochlear centres are not nominal: 8844 Hz.
        assert_eq!(frequency_label(8844.0), "8k84");
    }

    /// Within a quarter tone of 2, 3 and 1.5 a ratio is named; 2.76 (a
    /// bell's minor-third-and-octave partial) is not.
    #[test]
    fn intervals_are_named_in_plain_words() {
        assert_eq!(interval_words(2.0), "an octave up");
        assert_eq!(interval_words(2.05), "an octave up");
        assert_eq!(interval_words(2.99), "an octave and a fifth up");
        assert_eq!(interval_words(1.5), "a fifth up");
        assert_eq!(interval_words(0.5), "an octave down");
        assert_eq!(interval_words(2.76), "x2.76");
        assert_eq!(interval_words(2.07), "x2.07");
    }

    /// Two files of different lengths and channels give summaries whose
    /// rows line up: the same labels in the same order, each value row as
    /// long as its counterpart.
    #[test]
    fn summaries_line_up() {
        let mut noise = Noise::new(21);
        let mono = noise.white(0.1, 4.0);
        let left = noise.white(0.1, 6.0);
        let right = noise.white(0.05, 6.0);
        let stereo = interleave(&[&left, &right]);
        let analyse = |samples: &[f32], channels: usize| {
            crate::analyse(
                &Signal {
                    interleaved: samples,
                    channels,
                    sample_rate: RATE,
                    channel_names: Vec::new(),
                },
                &Settings::default(),
            )
        };
        let first = summary("mono", &analyse(&mono, 1));
        let second = summary("stereo", &analyse(&stereo, 2));
        let rows = |text: &str, label: &str| {
            text.lines()
                .find(|line| line.trim_start().starts_with(label))
                .map(str::len)
        };
        for label in [
            "Hz",
            "dB re Leq",
            "M2 var/mean2",
            "% of var.",
            "start s",
            "LAeq",
            "onsets",
            "octaves Hz",
            "level sd dB",
            "mod. slope",
        ] {
            assert_eq!(rows(&first, label), rows(&second, label), "{label}");
            assert!(rows(&first, label).is_some(), "{label}");
        }
        assert!(second.contains("IACC"));
        assert!(first.contains("none: one channel"));
        assert!(first.contains("pulse"));
        for label in ["struck", "noise", "leading"] {
            assert!(first.lines().any(|line| line.starts_with(label)), "{label}");
        }
        assert!(first.lines().count() <= 52, "one screen:\n{first}");
        assert!(second.lines().count() <= 52, "one screen:\n{second}");
    }
}
