//! What to tell the engine, from the beds heard now and what it was last told. Pure: no engine, no
//! map, no clock but the seconds it is given.
//!
//! A bed never jumps: its level, bearing and width go to what is heard with a time constant of
//! [`SMOOTHING_SECONDS`], and it fades in and out over [`FADE_SECONDS`] from [`FADE_DECIBELS`]
//! below. Nothing is sent while what was last sent is within a small step of what is wanted.

use atrium_earshot::{Bed, BedKind};

/// The time constant with which a bed's level, bearing and width follow what is heard (seconds).
pub(crate) const SMOOTHING_SECONDS: f64 = 0.5;
/// How long a bed takes to come and to go (seconds).
pub(crate) const FADE_SECONDS: f64 = 1.0;
/// How far below its level a bed begins and ends (dB).
pub(crate) const FADE_DECIBELS: f64 = 40.0;
/// The smallest change of level that is sent (dB).
pub(crate) const LEVEL_STEP_DECIBELS: f64 = 0.5;
/// The smallest change of bearing or width that is sent (degrees).
const ANGLE_STEP_DEGREES: f64 = 2.0;

/// The kinds of bed there are, in the order their changes are given.
pub(super) const KINDS: [BedKind; 6] = [
    BedKind::Surf,
    BedKind::Wind,
    BedKind::Rain,
    BedKind::Wood,
    BedKind::Reeds,
    BedKind::Stream,
];

/// One thing to tell the engine. A level is the bed's own, in dB(A).
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum Change {
    /// The bed comes: at this level, from this bearing and width.
    Add {
        kind: BedKind,
        level: f64,
        bearing: f64,
        width: f64,
    },
    Remove(BedKind),
    Level(BedKind, f64),
    /// The compass bearing it comes from.
    Bearing(BedKind, f64),
    /// The stretch of bearing it arrives from.
    Width(BedKind, f64),
}

/// A bed the engine holds: where it is on its way, and what it was last told.
#[derive(Debug, Clone, Copy)]
struct Held {
    level: f64,
    bearing: f64,
    width: f64,
    /// 0 gone, 1 wholly there.
    presence: f64,
    sent_level: f64,
    sent_bearing: f64,
    sent_width: f64,
}

#[derive(Debug, Clone, Default)]
pub(crate) struct Plan {
    held: [Option<Held>; KINDS.len()],
}

/// The signed way from `from` to `to` round the compass, -180 to 180.
fn turn(from: f64, to: f64) -> f64 {
    (to - from + 180.0).rem_euclid(360.0) - 180.0
}

fn faded(held: &Held) -> f64 {
    held.level - FADE_DECIBELS * (1.0 - held.presence)
}

impl Plan {
    /// What to tell the engine `seconds` after the last step, now that `beds` are heard.
    pub(crate) fn step(&mut self, beds: &[Bed], seconds: f64) -> Vec<Change> {
        let follow = 1.0 - (-seconds / SMOOTHING_SECONDS).exp();
        let fade = seconds / FADE_SECONDS;
        let mut changes = Vec::new();
        for (kind, slot) in KINDS.into_iter().zip(&mut self.held) {
            let heard = beds.iter().find(|bed| bed.kind == kind);
            match (slot.as_mut(), heard) {
                (None, None) => {}
                (None, Some(bed)) => {
                    let mut held = Held {
                        level: bed.level_db_spl,
                        bearing: bed.bearing_degrees,
                        width: bed.width_degrees,
                        presence: 0.0,
                        sent_level: 0.0,
                        sent_bearing: bed.bearing_degrees,
                        sent_width: bed.width_degrees,
                    };
                    held.sent_level = faded(&held);
                    changes.push(Change::Add {
                        kind,
                        level: held.sent_level,
                        bearing: held.bearing,
                        width: held.width,
                    });
                    *slot = Some(held);
                }
                (Some(held), heard) => {
                    match heard {
                        Some(bed) => {
                            held.level += (bed.level_db_spl - held.level) * follow;
                            held.bearing = (held.bearing
                                + turn(held.bearing, bed.bearing_degrees) * follow)
                                .rem_euclid(360.0);
                            held.width += (bed.width_degrees - held.width) * follow;
                            held.presence = (held.presence + fade).min(1.0);
                        }
                        None => {
                            held.presence -= fade;
                            // a hair of tolerance: ten tenths are a whole second
                            if held.presence <= 1e-9 {
                                changes.push(Change::Remove(kind));
                                *slot = None;
                                continue;
                            }
                        }
                    }
                    let level = faded(held);
                    if (level - held.sent_level).abs() >= LEVEL_STEP_DECIBELS {
                        held.sent_level = level;
                        changes.push(Change::Level(kind, level));
                    }
                    if turn(held.sent_bearing, held.bearing).abs() >= ANGLE_STEP_DEGREES {
                        held.sent_bearing = held.bearing;
                        changes.push(Change::Bearing(kind, held.bearing));
                    }
                    // all round is exactly 360: an arc just short of it is another sound
                    let all_round = |width: f64| width >= 360.0 - 0.5;
                    if (held.width - held.sent_width).abs() >= ANGLE_STEP_DEGREES
                        || all_round(held.width) != all_round(held.sent_width)
                    {
                        held.sent_width = held.width;
                        changes.push(Change::Width(kind, held.width));
                    }
                }
            }
        }
        changes
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn surf(bearing_degrees: f64, level_db_spl: f64) -> Bed {
        Bed {
            kind: BedKind::Surf,
            bearing_degrees,
            width_degrees: 120.0,
            distance_metres: 100.0,
            level_db_spl,
        }
    }

    /// Every change of `seconds` of tenths with the same beds.
    fn run(plan: &mut Plan, beds: &[Bed], seconds: f64) -> Vec<Change> {
        (0..(seconds * 10.0).round() as usize)
            .flat_map(|_| plan.step(beds, 0.1))
            .collect()
    }

    fn levels(changes: &[Change]) -> Vec<f64> {
        changes
            .iter()
            .filter_map(|change| match change {
                Change::Add { level, .. } | Change::Level(_, level) => Some(*level),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn a_bed_fades_in_over_a_second_and_then_nothing_is_sent() {
        let mut plan = Plan::default();
        let changes = run(&mut plan, &[surf(270.0, 60.0)], 1.1);
        let came = Change::Add {
            kind: BedKind::Surf,
            level: 20.0,
            bearing: 270.0,
            width: 120.0,
        };
        assert_eq!(changes[0], came);
        let levels = levels(&changes);
        assert_eq!(levels.len(), 11, "{levels:?}");
        assert!(levels.windows(2).all(|pair| pair[1] > pair[0]));
        assert!((levels[10] - 60.0).abs() < 0.5);
        assert_eq!(run(&mut plan, &[surf(270.0, 60.0)], 100.0), []);
        // steps smaller than what is sent are not sent
        assert_eq!(run(&mut plan, &[surf(271.0, 60.3)], 10.0), []);
    }

    #[test]
    fn a_bed_that_goes_fades_out_and_is_taken_away() {
        let mut plan = Plan::default();
        run(&mut plan, &[surf(270.0, 60.0)], 2.0);
        let changes = run(&mut plan, &[], 2.0);
        assert_eq!(changes.last(), Some(&Change::Remove(BedKind::Surf)));
        assert!(levels(&changes).windows(2).all(|pair| pair[1] < pair[0]));
        assert_eq!(changes.len(), 10, "nine steps down and the removal");
        assert_eq!(run(&mut plan, &[], 2.0), []);
    }

    #[test]
    fn a_level_and_a_bearing_never_jump() {
        let mut plan = Plan::default();
        run(&mut plan, &[surf(350.0, 40.0)], 2.0);
        // the bearing goes the short way over north, the level rises smoothly
        let changes = run(&mut plan, &[surf(30.0, 60.0)], 5.0);
        let mut bearing = 350.0;
        for change in &changes {
            if let Change::Bearing(_, next) = change {
                let step = turn(bearing, *next);
                assert!((0.0..=10.0).contains(&step), "{step}");
                bearing = *next;
            }
        }
        assert!(turn(bearing, 30.0).abs() < 2.0, "{bearing}");
        let mut level = 40.0;
        for next in levels(&changes) {
            assert!((0.0..=4.0).contains(&(next - level)), "{level} to {next}");
            level = next;
        }
        assert!((level - 60.0).abs() < 0.5);
    }

    /// A walk along the shore, 1,000 ticks: what is sent follows what changes, and what is held
    /// does not grow.
    #[test]
    fn a_thousand_ticks_send_only_what_changed() {
        let mut plan = Plan::default();
        let mut sent = 0;
        for tick in 0..1_000 {
            let level = 60.0 + 3.0 * (tick as f64 / 200.0).sin();
            sent += plan.step(&[surf(270.0, level)], 0.1).len();
        }
        assert!(sent < 60, "{sent}");
    }
}
