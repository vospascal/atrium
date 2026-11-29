//! What a render is against its golden: the decision, with no render and no
//! file in it, so it is tested with plain numbers.
//!
//! A golden proves a sound unchanged, not right. So the question here is only
//! whether it moved, and if it did, in heard terms by how much.

use serde::Serialize;

use super::file::{Golden, SampleFacts};
use super::measure::{Group, Number};

/// Two numbers kept to a few decimals differ by their decimals' own noise:
/// 43.49 - 43.44 is 0.0499999999999972. A difference over the tolerance by
/// less than this is on it.
const FLOAT_NOISE: f64 = 1e-9;

/// What was just rendered and measured, as a golden's file keeps it.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Measured {
    pub(super) samples: SampleFacts,
    pub(super) seed: u64,
    pub(super) numbers: Vec<Number>,
}

/// How the render stands against its golden.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub(super) enum Status {
    /// The same samples, bit for bit.
    Identical,
    /// Other samples, every number within its tolerance: rounding, as another
    /// platform's maths library makes it.
    WithinTolerance,
    /// Something moved.
    Changed,
}

/// One number that differs from the golden's.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub(super) struct Moved {
    pub(super) name: String,
    pub(super) unit: String,
    /// `None`: the golden does not have it.
    pub(super) reference: Option<f64>,
    /// `None`: it is no longer measured.
    pub(super) now: Option<f64>,
    /// `now - reference`, when both are there.
    pub(super) difference: Option<f64>,
    /// How far it may move and be rounding.
    pub(super) tolerance: f64,
    pub(super) beyond_tolerance: bool,
    #[serde(skip)]
    pub(super) group: Option<Group>,
    /// The difference in steps a listener could hear, for the order.
    #[serde(skip)]
    pub(super) audible_steps: f64,
}

/// The result of one comparison.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub(super) struct Comparison {
    pub(super) status: Status,
    /// Whether the samples' hash is the golden's.
    pub(super) samples_identical: bool,
    /// What differs that is not a number: the seed, the channels, the length.
    pub(super) notes: Vec<String>,
    /// Every number that is not the golden's value, the largest change
    /// heard first; those beyond their tolerance come before those within.
    pub(super) moved: Vec<Moved>,
}

impl Comparison {
    pub(super) fn beyond_tolerance(&self) -> impl Iterator<Item = &Moved> {
        self.moved.iter().filter(|moved| moved.beyond_tolerance)
    }
}

/// `measured` against `golden`.
///
/// Identical samples and numbers that agree are `Identical`. Other samples
/// whose numbers all agree within their tolerances are `WithinTolerance`.
/// Everything else is `Changed`: a number beyond its tolerance, one that is
/// no longer measured or newly measured, another seed, channel count or
/// length, and also numbers that moved over identical samples, which means
/// the analyser changed, not the sound (said in the notes).
pub(super) fn compare(golden: &Golden, measured: &Measured) -> Comparison {
    let samples_identical = golden.samples == measured.samples;
    let mut notes = Vec::new();
    if golden.made.seed != measured.seed {
        notes.push(format!(
            "seed: {} when recorded, the scene now gives {}",
            golden.made.seed, measured.seed
        ));
    }
    if golden.samples.channels != measured.samples.channels {
        notes.push(format!(
            "channels: {} when recorded, now {}",
            golden.samples.channels, measured.samples.channels
        ));
    }
    if golden.samples.frames != measured.samples.frames {
        notes.push(format!(
            "length: {} frames when recorded, now {}",
            golden.samples.frames, measured.samples.frames
        ));
    }

    let mut moved = moved_numbers(golden, measured);
    moved.sort_by(|first, second| {
        second
            .beyond_tolerance
            .cmp(&first.beyond_tolerance)
            .then(first.group.cmp(&second.group))
            .then(
                second
                    .audible_steps
                    .partial_cmp(&first.audible_steps)
                    .unwrap_or(std::cmp::Ordering::Equal),
            )
            .then(first.name.cmp(&second.name))
    });
    let numbers_agree = moved.iter().all(|moved| !moved.beyond_tolerance);
    let status = if !notes.is_empty() || !numbers_agree {
        Status::Changed
    } else if samples_identical {
        Status::Identical
    } else {
        Status::WithinTolerance
    };
    if samples_identical && !numbers_agree {
        notes.push(
            "the samples are identical: the analyser reads them differently, the sound did not move"
                .to_owned(),
        );
    }
    Comparison {
        status,
        samples_identical,
        notes,
        moved,
    }
}

/// The numbers whose value is not the golden's, with those only one side has.
fn moved_numbers(golden: &Golden, measured: &Measured) -> Vec<Moved> {
    let mut moved = Vec::new();
    for recorded in &golden.numbers {
        let now = measured
            .numbers
            .iter()
            .find(|number| number.name == recorded.name);
        match now {
            Some(number) if number.value == recorded.value => {}
            Some(number) => {
                let difference = number.value - recorded.value;
                let tolerance = number.tolerance.around(recorded.value);
                moved.push(Moved {
                    name: number.name.clone(),
                    unit: number.unit.to_owned(),
                    reference: Some(recorded.value),
                    now: Some(number.value),
                    difference: Some(difference),
                    tolerance,
                    beyond_tolerance: difference.abs() > tolerance + FLOAT_NOISE,
                    group: Some(number.group),
                    audible_steps: difference.abs() / number.audible_step.around(recorded.value),
                });
            }
            None => moved.push(Moved {
                name: recorded.name.clone(),
                unit: recorded.unit.clone(),
                reference: Some(recorded.value),
                now: None,
                difference: None,
                tolerance: 0.0,
                beyond_tolerance: true,
                group: None,
                audible_steps: f64::INFINITY,
            }),
        }
    }
    for number in &measured.numbers {
        if golden
            .numbers
            .iter()
            .all(|recorded| recorded.name != number.name)
        {
            moved.push(Moved {
                name: number.name.clone(),
                unit: number.unit.to_owned(),
                reference: None,
                now: Some(number.value),
                difference: None,
                tolerance: 0.0,
                beyond_tolerance: true,
                group: Some(number.group),
                audible_steps: f64::INFINITY,
            });
        }
    }
    moved
}

#[cfg(test)]
mod tests {
    use super::super::file::tests::golden;
    use super::super::measure::Margin;
    use super::*;

    fn number(name: &str, group: Group, unit: &'static str, value: f64) -> Number {
        Number {
            name: name.into(),
            group,
            unit,
            value,
            tolerance: Margin::absolute(0.05),
            audible_step: Margin::absolute(1.0),
        }
    }

    /// What the golden of `golden()` would measure again, unchanged.
    fn unchanged() -> Measured {
        let golden = golden();
        Measured {
            samples: golden.samples.clone(),
            seed: golden.made.seed,
            numbers: vec![
                number("LAeq", Group::Level, "dB SPL", 43.13),
                number("noise swells", Group::Events, "swells", 2.0),
            ],
        }
    }

    #[test]
    fn the_same_samples_are_identical() {
        let comparison = compare(&golden(), &unchanged());
        assert_eq!(comparison.status, Status::Identical);
        assert!(comparison.samples_identical);
        assert!(comparison.moved.is_empty() && comparison.notes.is_empty());
    }

    #[test]
    fn other_samples_with_every_number_within_tolerance_are_the_same_within_tolerance() {
        let mut measured = unchanged();
        measured.samples.sha256 = "cd".repeat(32);
        measured.numbers[0].value = 43.17;
        let comparison = compare(&golden(), &measured);
        assert_eq!(comparison.status, Status::WithinTolerance);
        assert!(!comparison.samples_identical);
        assert_eq!(comparison.moved.len(), 1, "it moved, within its tolerance");
        assert_eq!(comparison.beyond_tolerance().count(), 0);
    }

    #[test]
    fn a_number_beyond_its_tolerance_is_a_change_and_the_largest_heard_comes_first() {
        let mut reference = golden();
        reference.numbers = vec![
            super::super::file::Recorded {
                name: "event rate".into(),
                value: 10.0,
                unit: "/min".into(),
            },
            super::super::file::Recorded {
                name: "LAeq".into(),
                value: 43.13,
                unit: "dB SPL".into(),
            },
            super::super::file::Recorded {
                name: "loudness band 3 from 100 Hz".into(),
                value: 0.5,
                unit: "sone/Bark".into(),
            },
            super::super::file::Recorded {
                name: "LCeq".into(),
                value: 54.0,
                unit: "dB SPL".into(),
            },
        ];
        let mut measured = unchanged();
        measured.samples.sha256 = "cd".repeat(32);
        measured.numbers = vec![
            number("event rate", Group::Events, "/min", 12.0),
            number("LAeq", Group::Level, "dB SPL", 44.13),
            number(
                "loudness band 3 from 100 Hz",
                Group::Heard,
                "sone/Bark",
                0.58,
            ),
            number("LCeq", Group::Level, "dB SPL", 54.01),
        ];
        let comparison = compare(&reference, &measured);
        assert_eq!(comparison.status, Status::Changed);
        let order: Vec<(&str, bool)> = comparison
            .moved
            .iter()
            .map(|moved| (moved.name.as_str(), moved.beyond_tolerance))
            .collect();
        assert_eq!(
            order,
            [
                // What is heard first, then levels, then events, those beyond
                // their tolerance before the one within it.
                ("loudness band 3 from 100 Hz", true),
                ("LAeq", true),
                ("event rate", true),
                ("LCeq", false),
            ]
        );
        let laeq = &comparison.moved[1];
        assert_eq!(
            (laeq.reference, laeq.now, laeq.unit.as_str()),
            (Some(43.13), Some(44.13), "dB SPL")
        );
        assert!((laeq.difference.expect("a difference") - 1.0).abs() < 1e-9);
    }

    #[test]
    fn within_a_group_the_larger_change_in_audible_steps_comes_first() {
        let mut reference = golden();
        reference.numbers = ["third octave 100 Hz", "third octave 1000 Hz"]
            .into_iter()
            .map(|name| super::super::file::Recorded {
                name: name.into(),
                value: 30.0,
                unit: "dB SPL".into(),
            })
            .collect();
        let mut measured = unchanged();
        measured.samples.sha256 = "cd".repeat(32);
        measured.numbers = vec![
            number("third octave 100 Hz", Group::Colour, "dB SPL", 30.5),
            number("third octave 1000 Hz", Group::Colour, "dB SPL", 33.0),
        ];
        let comparison = compare(&reference, &measured);
        assert_eq!(comparison.moved[0].name, "third octave 1000 Hz");
        assert_eq!(comparison.moved[1].name, "third octave 100 Hz");
    }

    #[test]
    fn a_number_that_appears_or_goes_is_a_change() {
        let mut measured = unchanged();
        measured.samples.sha256 = "cd".repeat(32);
        measured.numbers.pop();
        measured
            .numbers
            .push(number("binaural beat", Group::Events, "Hz", 6.0));
        let comparison = compare(&golden(), &measured);
        assert_eq!(comparison.status, Status::Changed);
        let gone = comparison
            .moved
            .iter()
            .find(|moved| moved.name == "noise swells")
            .expect("reported");
        assert_eq!((gone.reference, gone.now), (Some(2.0), None));
        let new = comparison
            .moved
            .iter()
            .find(|moved| moved.name == "binaural beat")
            .expect("reported");
        assert_eq!((new.reference, new.now), (None, Some(6.0)));
    }

    #[test]
    fn another_seed_channel_count_or_length_is_a_change_with_its_reason() {
        let mut measured = unchanged();
        measured.seed = 7;
        measured.samples.channels = 6;
        measured.samples.frames = 100;
        measured.samples.sha256 = "cd".repeat(32);
        let comparison = compare(&golden(), &measured);
        assert_eq!(comparison.status, Status::Changed);
        assert_eq!(comparison.notes.len(), 3, "{:?}", comparison.notes);
        assert!(comparison.notes[0].starts_with("seed: 1 "));
    }

    #[test]
    fn numbers_that_moved_over_identical_samples_mean_the_analyser_changed() {
        let mut measured = unchanged();
        measured.numbers[0].value = 45.0;
        let comparison = compare(&golden(), &measured);
        assert_eq!(comparison.status, Status::Changed);
        assert!(comparison.samples_identical);
        assert!(
            comparison.notes[0].contains("analyser"),
            "{:?}",
            comparison.notes
        );
    }
}
