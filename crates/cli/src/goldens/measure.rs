//! The numbers a golden keeps from the analyser's report: a few dozen,
//! chosen to say what was heard, each with its unit, how finely it is kept
//! (so a number written to a file and a number just measured are the same
//! number), how far it may move and still be rounding, and how far is one
//! step a listener could hear (which only orders what moved).
//!
//! The tolerances are the point of this file. A rendered sound is the same
//! on every run, so a number moves for a reason or because another
//! platform's maths library differs in the last bits of a `sin` or an `exp`;
//! that is a relative 1e-7 or less, which these margins clear by two or
//! three orders of magnitude and a sound change of a tenth of a decibel
//! clears the other way. They are in `goldens/README.md`, each with its
//! reason.

use atrium_analysis::{band_loudness, bark_to_hertz, LevelUnit, Levels, Report};

/// How far a number may move and still be the same number: the larger of an
/// absolute amount and a share of the recorded value.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Margin {
    pub(super) absolute: f64,
    pub(super) relative: f64,
}

impl Margin {
    pub(super) const fn absolute(absolute: f64) -> Self {
        Self {
            absolute,
            relative: 0.0,
        }
    }

    const fn both(absolute: f64, relative: f64) -> Self {
        Self { absolute, relative }
    }

    /// The margin around `reference`.
    pub(super) fn around(self, reference: f64) -> f64 {
        self.absolute.max(self.relative * reference.abs())
    }
}

/// What a number is about. A change in what is heard comes first when
/// the check says what moved; the order of the variants is the order.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Group {
    /// Loudness, its critical bands, sharpness, roughness.
    Heard,
    /// Levels, overall and per channel.
    Level,
    /// The long-term spectrum.
    Colour,
    /// Where it comes from: width, front against surround.
    Space,
    /// What happens in it: onsets, struck notes, swells, a beat.
    Events,
}

/// One measured number.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Number {
    pub(super) name: String,
    pub(super) group: Group,
    pub(super) unit: &'static str,
    /// Rounded to the decimals its kind keeps.
    pub(super) value: f64,
    /// Within this of the recorded value it is rounding, not sound.
    pub(super) tolerance: Margin,
    /// About one step a listener could hear; it orders what moved by how
    /// much it matters to the ear, and decides nothing else.
    pub(super) audible_step: Margin,
}

/// What a kind of number is: how it is kept and judged.
#[derive(Clone, Copy)]
struct Kind {
    group: Group,
    unit: &'static str,
    decimals: i32,
    tolerance: Margin,
    audible_step: Margin,
}

impl Kind {
    fn number(self, name: impl Into<String>, value: f64) -> Number {
        let scale = 10f64.powi(self.decimals);
        Number {
            name: name.into(),
            group: self.group,
            unit: self.unit,
            value: (value * scale).round() / scale,
            tolerance: self.tolerance,
            audible_step: self.audible_step,
        }
    }
}

/// The specific loudness of one critical band (the mean over its Bark). A
/// band of 0.002 sone/Bark or less is far under the hearing threshold's
/// notice next to a loud band's 0.5, so the floor is absolute; above it,
/// half a percent is 0.07 dB of level.
const LOUDNESS_BAND: Kind = Kind {
    group: Group::Heard,
    unit: "sone/Bark",
    decimals: 4,
    tolerance: Margin::both(0.002, 0.005),
    audible_step: Margin::absolute(0.05),
};
const LOUDNESS: Kind = Kind {
    group: Group::Heard,
    unit: "sone",
    decimals: 3,
    tolerance: Margin::both(0.01, 0.005),
    audible_step: Margin::absolute(0.2),
};
const SHARPNESS: Kind = Kind {
    group: Group::Heard,
    unit: "acum",
    decimals: 4,
    tolerance: Margin::absolute(0.005),
    audible_step: Margin::absolute(0.05),
};
const ROUGHNESS: Kind = Kind {
    group: Group::Heard,
    unit: "asper",
    decimals: 4,
    tolerance: Margin::both(0.001, 0.01),
    audible_step: Margin::absolute(0.005),
};
/// A level, or a band's level, in dB: 0.05 dB is a twentieth of the step a
/// listener hears (about 1 dB) and a hundred times what a maths library's
/// last bits make.
const fn level(unit: &'static str, group: Group) -> Kind {
    Kind {
        group,
        unit,
        decimals: 2,
        tolerance: Margin::absolute(0.05),
        audible_step: Margin::absolute(1.0),
    }
}
const CENTROID: Kind = Kind {
    group: Group::Colour,
    unit: "Hz",
    decimals: 1,
    tolerance: Margin::both(0.5, 0.005),
    audible_step: Margin::both(1.0, 0.05),
};
const WIDTH: Kind = Kind {
    group: Group::Space,
    unit: "1 - IACC",
    decimals: 3,
    tolerance: Margin::absolute(0.005),
    audible_step: Margin::absolute(0.05),
};
const FRONT_MINUS_SURROUND: Kind = Kind {
    group: Group::Space,
    unit: "dB",
    decimals: 2,
    tolerance: Margin::absolute(0.05),
    audible_step: Margin::absolute(1.0),
};
/// A rate of events: half a percent of it. One more event in 30 s is 2 a
/// minute, far more than that, so an event that appears or goes is a change,
/// and a detector's threshold crossed by a last bit would be too (the
/// README says so).
const PER_MINUTE: Kind = Kind {
    group: Group::Events,
    unit: "/min",
    decimals: 2,
    tolerance: Margin::both(0.0, 0.005),
    audible_step: Margin::both(1.0, 0.1),
};
const COUNT: Kind = Kind {
    group: Group::Events,
    unit: "swells",
    decimals: 0,
    tolerance: Margin::absolute(0.0),
    audible_step: Margin::absolute(1.0),
};
/// A binaural beat's rate: the analyser reads partials from 16 s spectra,
/// 0.06 Hz apart; 0.05 Hz is about one bin.
const BEAT: Kind = Kind {
    group: Group::Events,
    unit: "Hz",
    decimals: 3,
    tolerance: Margin::absolute(0.05),
    audible_step: Margin::absolute(0.1),
};

/// The golden's numbers from a report, in the order they are kept in the
/// file: what is heard, levels, colour, space, events. A number the report
/// does not have (loudness for speaker feeds, a silent channel's level, a
/// width of one channel) is not in the list.
pub(super) fn measure(report: &Report) -> Vec<Number> {
    let mut numbers = Vec::new();
    let level_unit = match report.unit {
        LevelUnit::SoundPressureLevel => "dB SPL",
        LevelUnit::FullScale => "dBFS",
    };
    let levels = |group| level(level_unit, group);

    if let Some(heard) = &report.heard {
        for (band, loudness) in band_loudness(heard).into_iter().enumerate() {
            let from_hertz = bark_to_hertz(band as f64);
            numbers.push(LOUDNESS_BAND.number(
                format!("loudness band {} from {} Hz", band + 1, from_hertz.round()),
                loudness,
            ));
        }
        numbers.push(LOUDNESS.number("loudness mean", heard.loudness_mean_sone));
        numbers.push(LOUDNESS.number("loudness N5", heard.loudness_n5_sone));
        numbers.push(SHARPNESS.number("sharpness", heard.sharpness_median_acum));
        numbers.push(ROUGHNESS.number("roughness", heard.roughness_median_asper));
    }

    let overall: &Levels = &report.level.overall;
    for (name, value) in [
        ("LAeq", overall.laeq),
        ("Leq", overall.leq),
        ("LCeq", overall.lceq),
        ("LAFmax", overall.lafmax),
        ("peak", overall.peak),
    ] {
        push_finite(&mut numbers, levels(Group::Level), name, value);
    }
    for channel in &report.level.channels {
        push_finite(
            &mut numbers,
            levels(Group::Level),
            &format!("LAeq {}", channel.channel),
            channel.laeq,
        );
    }

    for band in &report.colour.third_octaves {
        push_finite(
            &mut numbers,
            levels(Group::Colour),
            &format!("third octave {} Hz", band.centre_hertz),
            band.level,
        );
    }
    numbers.push(CENTROID.number("centroid", report.colour.centroid_hertz));

    if let Some(space) = &report.space {
        if let Some(width) = space.pair.as_ref().and_then(|pair| pair.width) {
            numbers.push(WIDTH.number("width", width));
        }
        if let Some(distribution) = &space.distribution {
            numbers.push(FRONT_MINUS_SURROUND.number(
                "front minus surround",
                distribution.front_minus_surround_decibels,
            ));
        }
    }

    numbers.push(PER_MINUTE.number("onsets per minute", report.events.onsets_per_minute));
    numbers.push(PER_MINUTE.number(
        "struck notes per minute",
        report.foreground.strikes.per_minute,
    ));
    numbers.push(COUNT.number("noise swells", report.foreground.noise_swells.count as f64));
    numbers.push(COUNT.number("level swells", report.movement.swells.count as f64));
    if let Some(beat) = report.movement.binaural_beats.first() {
        numbers.push(BEAT.number("binaural beat", beat.beat_hertz));
    }
    numbers
}

/// `value` if it is a number: a silent channel's level is minus infinity.
fn push_finite(numbers: &mut Vec<Number>, kind: Kind, name: &str, value: f64) {
    if value.is_finite() {
        numbers.push(kind.number(name, value));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_number_is_kept_to_the_decimals_of_its_kind() {
        let number = level("dB SPL", Group::Level).number("LAeq", 43.126_9);
        assert_eq!(number.value, 43.13);
        assert_eq!(COUNT.number("noise swells", 2.0).value, 2.0);
        assert_eq!(LOUDNESS_BAND.number("band", 0.156_249).value, 0.1562);
    }

    #[test]
    fn a_margin_is_the_larger_of_its_absolute_amount_and_its_share() {
        let margin = Margin::both(0.002, 0.005);
        assert_eq!(margin.around(0.1), 0.002);
        assert!((margin.around(2.0) - 0.01).abs() < 1e-12);
        assert!((margin.around(-2.0) - 0.01).abs() < 1e-12);
        assert_eq!(Margin::absolute(0.05).around(1000.0), 0.05);
    }

    #[test]
    fn what_is_heard_is_listed_before_levels_and_levels_before_events() {
        assert!(Group::Heard < Group::Level);
        assert!(Group::Level < Group::Colour);
        assert!(Group::Space < Group::Events);
    }
}
