//! What to tell the engine of the voices, from those heard now and what it was last told. Pure, as `plan` is.
//!
//! A voice that comes begins with a rest of its own, so it is given at its level; one that goes fades over
//! [`FADE_SECONDS`]. It keeps its place among the engine's sources until it has faded, and one that comes waits for
//! that, so there are never more than [`MOST_VOICES`].

use atrium_earshot::{Voice, VoiceKind, MOST_VOICES};

use super::plan::{FADE_DECIBELS, FADE_SECONDS, LEVEL_STEP_DECIBELS};

/// The smallest move of a voice that is sent (metres).
const MOVE_STEP_METRES: f64 = 0.25;

/// Whose voice: its kind and its own name.
pub(crate) type Name = (VoiceKind, u64);

/// One thing to tell the engine. A level is A-weighted at 1 m, a place metres east, north and over the ground.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum VoiceChange {
    Add {
        name: Name,
        level: f64,
        place: [f64; 3],
    },
    Remove(Name),
    Level(Name, f64),
    Move(Name, [f64; 3]),
}

#[derive(Debug, Clone, Copy)]
struct Speaking {
    name: Name,
    level: f64,
    /// 0 gone, 1 wholly there.
    presence: f64,
    sent_level: f64,
    sent_place: [f64; 3],
}

#[derive(Debug, Clone, Default)]
pub(crate) struct VoicePlan {
    speaking: Vec<Speaking>,
}

fn name_of(voice: &Voice) -> Name {
    (voice.caller.kind, voice.caller.name)
}

fn place_of(voice: &Voice) -> [f64; 3] {
    [voice.caller.east, voice.caller.north, voice.caller.height]
}

impl VoicePlan {
    /// What to tell the engine `seconds` after the last step, now that `voices` are heard, the loudest first.
    pub(crate) fn step(&mut self, voices: &[Voice], seconds: f64) -> Vec<VoiceChange> {
        let fade = seconds / FADE_SECONDS;
        let mut changes = Vec::new();
        self.speaking.retain_mut(|one| {
            match voices.iter().find(|voice| name_of(voice) == one.name) {
                Some(voice) => {
                    one.presence = (one.presence + fade).min(1.0);
                    one.level = voice.at_one_metre_db_spl;
                    let place = place_of(voice);
                    let [east, north, up] =
                        [0, 1, 2].map(|axis| place[axis] - one.sent_place[axis]);
                    if east.hypot(north).hypot(up) >= MOVE_STEP_METRES {
                        one.sent_place = place;
                        changes.push(VoiceChange::Move(one.name, place));
                    }
                }
                None => {
                    one.presence -= fade;
                    // a hair of tolerance: ten tenths are a whole second
                    if one.presence <= 1e-9 {
                        changes.push(VoiceChange::Remove(one.name));
                        return false;
                    }
                }
            }
            let level = one.level - FADE_DECIBELS * (1.0 - one.presence);
            if (level - one.sent_level).abs() >= LEVEL_STEP_DECIBELS {
                one.sent_level = level;
                changes.push(VoiceChange::Level(one.name, level));
            }
            true
        });
        for voice in voices {
            let name = name_of(voice);
            if self.speaking.len() == MOST_VOICES {
                break;
            }
            if self.speaking.iter().any(|one| one.name == name) {
                continue;
            }
            let (level, place) = (voice.at_one_metre_db_spl, place_of(voice));
            changes.push(VoiceChange::Add { name, level, place });
            self.speaking.push(Speaking {
                name,
                level,
                presence: 1.0,
                sent_level: level,
                sent_place: place,
            });
        }
        changes
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use atrium_earshot::Caller;

    fn robin(name: u64, east: f64) -> Voice {
        Voice {
            caller: Caller {
                kind: VoiceKind::Robin,
                name,
                east,
                north: 0.0,
                height: 3.0,
            },
            bearing_degrees: 90.0,
            distance_metres: east,
            level_db_spl: 40.0,
            at_one_metre_db_spl: 77.8,
        }
    }

    #[test]
    fn a_voice_comes_at_its_level_and_fades_as_it_goes() {
        let mut plan = VoicePlan::default();
        let name = (VoiceKind::Robin, 1);
        let place = [20.0, 0.0, 3.0];
        let came = VoiceChange::Add {
            name,
            level: 77.8,
            place,
        };
        assert_eq!(plan.step(&[robin(1, 20.0)], 0.1), [came]);
        assert_eq!(plan.step(&[robin(1, 20.1)], 0.1), [], "a small move");
        assert_eq!(
            plan.step(&[robin(1, 21.0)], 0.1),
            [VoiceChange::Move(name, [21.0, 0.0, 3.0])]
        );
        let mut levels = vec![77.8];
        for _ in 0..9 {
            let [VoiceChange::Level(_, level)] = plan.step(&[], 0.1)[..] else {
                panic!("it fades");
            };
            levels.push(level);
        }
        assert!(levels
            .windows(2)
            .all(|pair| (3.9..4.1).contains(&(pair[0] - pair[1]))));
        assert_eq!(plan.step(&[], 0.1), [VoiceChange::Remove(name)]);
        assert_eq!(plan.step(&[], 0.1), []);
    }

    #[test]
    fn one_that_comes_waits_until_another_has_faded() {
        let mut plan = VoicePlan::default();
        let ten: Vec<Voice> = (0..10).map(|name| robin(name, 20.0)).collect();
        assert_eq!(plan.step(&ten, 0.1).len(), 10);
        let others: Vec<Voice> = (1..11).map(|name| robin(name, 20.0)).collect();
        let mut there = 10;
        let mut came_after = None;
        for tick in 1..=20 {
            for change in plan.step(&others, 0.1) {
                match change {
                    VoiceChange::Add { .. } => {
                        there += 1;
                        came_after = Some(tick);
                    }
                    VoiceChange::Remove(_) => there -= 1,
                    _ => {}
                }
                assert!(there <= MOST_VOICES);
            }
        }
        assert_eq!((there, came_after), (10, Some(10)));
    }
}
