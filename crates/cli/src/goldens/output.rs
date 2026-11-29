//! What the check says: a line for each golden, what moved under a changed
//! one, a last line that sums up, or all of it as JSON.

use serde_json::{json, Value};

use super::compare::{Comparison, Moved, Status};
use super::file::current_platform;

/// One golden checked.
pub(super) struct Item {
    pub(super) name: String,
    /// `30 s headphones`, when the golden could be read.
    pub(super) made: Option<String>,
    /// The platform that recorded it, when the golden could be read.
    pub(super) recorded_on: Option<String>,
    /// The comparison, or why there is none.
    pub(super) outcome: Result<Comparison, String>,
    pub(super) elapsed_seconds: f64,
}

impl Item {
    /// `identical`, `same within tolerance`, `changed` or `failed`.
    fn word(&self) -> &'static str {
        match &self.outcome {
            Ok(comparison) => match comparison.status {
                Status::Identical => "identical",
                Status::WithinTolerance => "same within tolerance",
                Status::Changed => "changed",
            },
            Err(_) => "failed",
        }
    }
}

/// How many goldens ended each way.
#[derive(Default)]
pub(super) struct Tally {
    pub(super) identical: usize,
    pub(super) within_tolerance: usize,
    pub(super) changed: usize,
    pub(super) failed: usize,
}

impl Tally {
    pub(super) fn add(&mut self, item: &Item) {
        match &item.outcome {
            Ok(comparison) => match comparison.status {
                Status::Identical => self.identical += 1,
                Status::WithinTolerance => self.within_tolerance += 1,
                Status::Changed => self.changed += 1,
            },
            Err(_) => self.failed += 1,
        }
    }

    pub(super) fn total(&self) -> usize {
        self.identical + self.within_tolerance + self.changed + self.failed
    }

    pub(super) fn is_clean(&self) -> bool {
        self.changed == 0 && self.failed == 0
    }
}

/// The platform that recorded the golden, when it is not this one: another's
/// maths library differs in the last bits, so its hash may.
fn other_platform(item: &Item) -> Option<&str> {
    item.recorded_on
        .as_deref()
        .filter(|platform| *platform != current_platform())
}

/// A number without the noise of a float: six decimals at most.
fn plain(value: f64) -> String {
    let rounded = (value * 1e6).round() / 1e6;
    format!("{rounded}")
}

/// The lines of one golden, as they are printed when it is done.
pub(super) fn item_text(item: &Item, name_width: usize) -> String {
    let made = item.made.as_deref().unwrap_or("");
    let mut text = format!(
        "{:<name_width$}  {made:<18}  {:<21}  {:>5.1} s\n",
        item.name,
        item.word(),
        item.elapsed_seconds,
    );
    match &item.outcome {
        Err(error) => {
            text += &format!("    {error}\n");
        }
        Ok(comparison) => {
            if comparison.status == Status::WithinTolerance {
                let platform = other_platform(item)
                    .map(|platform| {
                        format!("; recorded on {platform}, this is {}", current_platform())
                    })
                    .unwrap_or_default();
                text += &format!(
                    "    the samples differ, {} numbers moved, each within its tolerance{platform}\n",
                    comparison.moved.len()
                );
            }
            if comparison.status == Status::Changed {
                for note in &comparison.notes {
                    text += &format!("    {note}\n");
                }
                let beyond: Vec<&Moved> = comparison.beyond_tolerance().collect();
                let widest = beyond
                    .iter()
                    .map(|moved| moved.name.len())
                    .max()
                    .unwrap_or(0);
                for moved in &beyond {
                    text += &format!("    {}\n", moved_line(moved, widest));
                }
                let within = comparison.moved.len() - beyond.len();
                if within > 0 {
                    text += &format!("    and {within} more moved within their tolerance\n");
                }
                if let Some(platform) = other_platform(item) {
                    text += &format!(
                        "    recorded on {platform}, this is {}: bless on the platform that matters\n",
                        current_platform()
                    );
                }
            }
        }
    }
    text
}

/// `name   reference -> now unit   +difference   (tolerance …)`.
fn moved_line(moved: &Moved, name_width: usize) -> String {
    match (moved.reference, moved.now) {
        (Some(reference), Some(now)) => {
            let difference = now - reference;
            format!(
                "{:<name_width$}  {} -> {} {}   {}{}  (tolerance {})",
                moved.name,
                plain(reference),
                plain(now),
                moved.unit,
                if difference >= 0.0 { "+" } else { "" },
                plain(difference),
                plain(moved.tolerance),
            )
        }
        (Some(reference), None) => format!(
            "{:<name_width$}  {} {} -> no longer measured",
            moved.name,
            plain(reference),
            moved.unit
        ),
        (None, Some(now)) => format!(
            "{:<name_width$}  not in the golden -> {} {}",
            moved.name,
            plain(now),
            moved.unit
        ),
        (None, None) => moved.name.clone(),
    }
}

/// The last line: how many of each, and how long it took.
pub(super) fn summary_text(tally: &Tally, elapsed_seconds: f64) -> String {
    let mut parts = vec![format!("{} identical", tally.identical)];
    if tally.within_tolerance > 0 {
        parts.push(format!("{} same within tolerance", tally.within_tolerance));
    }
    if tally.changed > 0 {
        parts.push(format!("{} changed", tally.changed));
    }
    if tally.failed > 0 {
        parts.push(format!("{} failed", tally.failed));
    }
    let verdict = if tally.is_clean() {
        ""
    } else {
        "; a change made on purpose is recorded with --bless <name> --reason \"…\""
    };
    let total = tally.total();
    format!(
        "{total} golden{}: {} in {elapsed_seconds:.1} s{verdict}\n",
        if total == 1 { "" } else { "s" },
        parts.join(", "),
    )
}

/// The whole check as a JSON document.
pub(super) fn json_document(items: &[Item], tally: &Tally, elapsed_seconds: f64) -> Value {
    let goldens: Vec<Value> = items
        .iter()
        .map(|item| {
            let mut entry = json!({
                "name": item.name,
                "status": match &item.outcome {
                    Ok(comparison) => serde_json::to_value(comparison.status)
                        .expect("a status is a string"),
                    Err(_) => json!("failed"),
                },
                "made": item.made,
                "recorded_on": item.recorded_on,
                "elapsed_seconds": item.elapsed_seconds,
            });
            match &item.outcome {
                Ok(comparison) => {
                    entry["samples_identical"] = json!(comparison.samples_identical);
                    entry["notes"] = json!(comparison.notes);
                    entry["moved"] = serde_json::to_value(&comparison.moved).expect("plain data");
                }
                Err(error) => entry["error"] = json!(error),
            }
            entry
        })
        .collect();
    json!({
        "goldens": goldens,
        "summary": {
            "total": tally.total(),
            "identical": tally.identical,
            "same_within_tolerance": tally.within_tolerance,
            "changed": tally.changed,
            "failed": tally.failed,
            "passed": tally.is_clean(),
            "elapsed_seconds": elapsed_seconds,
        },
    })
}

#[cfg(test)]
mod tests {
    use super::super::measure::Group;
    use super::*;

    fn item(outcome: Result<Comparison, String>) -> Item {
        Item {
            name: "frog".into(),
            made: Some("30 s headphones".into()),
            recorded_on: Some("macos-aarch64".into()),
            outcome,
            elapsed_seconds: 2.34,
        }
    }

    fn comparison(status: Status, moved: Vec<Moved>) -> Comparison {
        Comparison {
            status,
            samples_identical: status == Status::Identical,
            notes: vec![],
            moved,
        }
    }

    fn moved(beyond_tolerance: bool) -> Moved {
        Moved {
            name: "LAeq".into(),
            unit: "dB SPL".into(),
            reference: Some(43.13),
            now: Some(44.13),
            difference: Some(1.0),
            tolerance: 0.05,
            beyond_tolerance,
            group: Some(Group::Level),
            audible_steps: 1.0,
        }
    }

    #[test]
    fn each_outcome_has_its_word_and_only_changed_and_failed_fail() {
        let words: Vec<(&str, bool)> = [
            Ok(comparison(Status::Identical, vec![])),
            Ok(comparison(Status::WithinTolerance, vec![moved(false)])),
            Ok(comparison(Status::Changed, vec![moved(true)])),
            Err("scenes/x.yaml: no such file".to_owned()),
        ]
        .into_iter()
        .map(|outcome| {
            let item = item(outcome);
            let mut tally = Tally::default();
            tally.add(&item);
            (item.word(), !tally.is_clean())
        })
        .collect();
        assert_eq!(
            words,
            [
                ("identical", false),
                ("same within tolerance", false),
                ("changed", true),
                ("failed", true)
            ]
        );
    }

    #[test]
    fn a_changed_golden_lists_what_moved_with_its_difference_and_tolerance() {
        let text = item_text(&item(Ok(comparison(Status::Changed, vec![moved(true)]))), 4);
        assert!(text.starts_with("frog  30 s headphones"), "{text}");
        assert!(
            text.contains("LAeq  43.13 -> 44.13 dB SPL   +1  (tolerance 0.05)"),
            "{text}"
        );
    }

    #[test]
    fn the_last_line_counts_and_says_how_to_bless_only_when_something_moved() {
        let mut tally = Tally::default();
        tally.add(&item(Ok(comparison(Status::Identical, vec![]))));
        tally.add(&item(Ok(comparison(Status::Identical, vec![]))));
        assert_eq!(
            summary_text(&tally, 61.25),
            "2 goldens: 2 identical in 61.2 s\n"
        );
        tally.add(&item(Ok(comparison(Status::Changed, vec![moved(true)]))));
        tally.add(&item(Err("gone".into())));
        let text = summary_text(&tally, 1.0);
        assert!(
            text.starts_with("4 goldens: 2 identical, 1 changed, 1 failed in 1.0 s; "),
            "{text}"
        );
        assert!(text.contains("--bless"));
    }

    #[test]
    fn the_json_has_every_golden_and_a_summary() {
        let items = vec![
            item(Ok(comparison(Status::Changed, vec![moved(true)]))),
            item(Err("gone".into())),
        ];
        let mut tally = Tally::default();
        items.iter().for_each(|item| tally.add(item));
        let document = json_document(&items, &tally, 3.0);
        assert_eq!(document["goldens"][0]["status"], "changed");
        assert_eq!(document["goldens"][0]["moved"][0]["now"], 44.13);
        assert_eq!(document["goldens"][1]["status"], "failed");
        assert_eq!(document["goldens"][1]["error"], "gone");
        assert_eq!(document["summary"]["passed"], false);
        assert_eq!(document["summary"]["failed"], 1);
    }
}
