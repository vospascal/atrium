//! The scene's clock: pausing it, moving it, and bringing loops into step.

use std::sync::atomic::Ordering;

use atrium_core::commands::Command as AudioCommand;

use super::validate::{number_within, refuse, MOST_SECONDS};
use crate::api::{EngineError, SceneDescription};
use crate::engine::{lock, Engine};

impl Engine {
    /// Pause the scene, or play it on. Paused, the session's clock stops:
    /// every sound, the plan and the weather hold where they are, and resume
    /// from there. It fades out and in, so nothing clicks.
    pub(super) fn transport_pause(&self, paused: bool) -> Result<(), EngineError> {
        self.command(AudioCommand::SetPaused { paused })?;
        self.paused.store(paused, Ordering::Relaxed);
        Ok(())
    }

    /// Move the scene to `seconds`, as a playhead is dragged along its
    /// timeline: every sound and the weather are as they would be there, a
    /// take under way starts partway, and it plays on from that moment.
    pub(super) fn transport_seek(&self, seconds: f32) -> Result<(), EngineError> {
        self.planner().seek(seconds as f64);
        lock(&self.analysis).seek();
        Ok(())
    }

    /// Bring the loops `sounds` onto the playhead of the loop `anchor`, to
    /// the sample: a song's stems added one by one, or a copy, start at
    /// their own beginning and play out of step until then. Each dips out
    /// for 5 ms, jumps and dips back in, so nothing clicks; the anchor plays
    /// on untouched. A loop shorter or longer than the anchor lands at the
    /// anchor's time wrapped round its own length.
    ///
    /// It is refused, naming the sound, when `anchor` is not a loop: a voice
    /// that rests between takes is timed by the plan, and a generator has no
    /// playhead. A sound in `sounds` that is not a loop is skipped, and one
    /// the scene does not have is refused. Nothing is saved: it is where the
    /// sounds play, not what the scene is, and loops loaded together start in
    /// step anyway.
    pub(super) fn transport_play_in_step(
        &self,
        anchor: &str,
        sounds: &[String],
    ) -> Result<(), EngineError> {
        let command = self.play_in_step_command(anchor, sounds)?;
        self.command(command)
    }

    /// The audio command that brings `sounds` onto `anchor`'s playhead, or
    /// why it cannot be made. The body of `transport_play_in_step` and its
    /// check are this one function.
    fn play_in_step_command(
        &self,
        anchor: &str,
        sounds: &[String],
    ) -> Result<AudioCommand, EngineError> {
        let scene = lock(&self.scene);
        let anchor = scene.slot_of(anchor)?;
        let slots = sounds
            .iter()
            .map(|sound| scene.slot_of(sound))
            .collect::<Result<Vec<_>, _>>()?;
        in_step_with(&scene.description, anchor, &slots)
    }

    /// Whether `transport.play_in_step` can run: the sounds are the
    /// scene's and the anchor is a loop.
    pub(super) fn check_play_in_step(
        &self,
        anchor: &str,
        sounds: &[String],
    ) -> Result<(), EngineError> {
        self.play_in_step_command(anchor, sounds).map(drop)
    }
}

/// Whether `transport.seek` can run: `seconds` is a time the scene has.
pub(super) fn check_seek(seconds: f32) -> Result<(), EngineError> {
    number_within("seconds", seconds, 0.0, MOST_SECONDS).map(drop)
}

/// The command that brings the loops of `slots` onto `anchor`'s playhead,
/// or why it cannot: `anchor` holds no loop. Of `slots`, only the loops other
/// than the anchor are kept.
fn in_step_with(
    scene: &SceneDescription,
    anchor: u16,
    slots: &[u16],
) -> Result<AudioCommand, EngineError> {
    let sound = |slot: u16| scene.sources.iter().find(|source| source.slot == slot);
    match sound(anchor) {
        None => return refuse(format!("no sound plays from voice {anchor}")),
        Some(source) if !source.loops => {
            return refuse(format!(
                "{} does not loop, so it has no playhead to bring others onto",
                source.name
            ))
        }
        Some(_) => {}
    }
    let slots = slots
        .iter()
        .filter(|&&slot| slot != anchor && sound(slot).is_some_and(|source| source.loops))
        .fold(0u16, |mask, &slot| mask | 1 << slot);
    Ok(AudioCommand::PlayInStep { anchor, slots })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::test_support::{quiet, run, stepped};
    use crate::Command;
    use atrium::config::SceneConfig;

    fn description_of(path: &str) -> SceneDescription {
        std::env::set_current_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/../.."))
            .expect("repository root");
        SceneConfig::load(path)
            .and_then(SceneConfig::build)
            .expect("builds")
            .description
            .into()
    }

    fn slot_of(scene: &SceneDescription, id: &str) -> u16 {
        scene
            .sources
            .iter()
            .find(|source| source.id == id)
            .unwrap_or_else(|| panic!("no {id}"))
            .slot
    }

    /// The default scene's three recordings all loop, so any one of them
    /// can lead and the others join it; the anchor and a voice with no
    /// sound are left out of the mask. The birds of the meadow rest between
    /// takes and the wind is generated: none of them loops, so none can
    /// lead.
    #[test]
    fn only_loops_lead_and_join() {
        let default = description_of("scenes/default.yaml");
        assert!(default.sources.iter().all(|source| source.loops));
        let (djembe, campfire, purring) = (
            slot_of(&default, "djembe"),
            slot_of(&default, "campfire"),
            slot_of(&default, "purring"),
        );
        assert_eq!((djembe, campfire, purring), (0, 1, 2));
        match in_step_with(&default, campfire, &[djembe, campfire, purring, 9]) {
            Ok(AudioCommand::PlayInStep { anchor, slots }) => {
                assert_eq!((anchor, slots), (1, 0b101))
            }
            other => panic!("expected the djembe and the purring to join, got {other:?}"),
        }

        let meadow = description_of("scenes/meadow-birds.yaml");
        assert!(meadow.sources.iter().all(|source| !source.loops));
        let blackbird = slot_of(&meadow, "blackbird");
        match in_step_with(&meadow, blackbird, &[0, 1, 2]) {
            Err(EngineError::Refused(reason)) => assert_eq!(
                reason,
                "Blackbird does not loop, so it has no playhead to bring others onto"
            ),
            other => panic!("a resting bird cannot lead, got {other:?}"),
        }
        assert!(matches!(
            in_step_with(&default, 7, &[0]),
            Err(EngineError::Refused(reason)) if reason == "no sound plays from voice 7"
        ));
    }

    /// On a playing scene: loops are brought into step, a frog added from
    /// the library rests between its calls and so cannot lead; a sound that
    /// is not in the scene is refused by name. At zero volume.
    #[test]
    fn play_in_step_needs_a_loop_to_lead() {
        let engine = stepped("scenes/default.yaml");
        quiet(&engine);
        run(
            &engine,
            Command::TransportPlayInStep {
                anchor: "campfire".into(),
                sounds: vec!["djembe".into(), "purring".into()],
            },
        );
        let frog = run(
            &engine,
            Command::SoundAdd {
                preset: "sources/creatures/frog.yaml".into(),
                position: None,
            },
        )
        .created
        .expect("the frog is created");
        assert_eq!(frog, "frog");
        match engine.execute(Command::TransportPlayInStep {
            anchor: frog.clone(),
            sounds: vec!["djembe".into(), "campfire".into()],
        }) {
            Err(EngineError::Refused(reason)) => assert!(reason.starts_with("Frog does not loop")),
            other => panic!("a resting frog cannot lead, got {other:?}"),
        }
        run(
            &engine,
            Command::TransportPlayInStep {
                anchor: "djembe".into(),
                sounds: vec!["campfire".into(), frog],
            },
        );
        match engine.execute(Command::TransportPlayInStep {
            anchor: "djembe".into(),
            sounds: vec!["drums".into()],
        }) {
            Err(EngineError::Refused(reason)) => assert!(reason.contains("no sound `drums`")),
            other => panic!("an unknown sound is refused, got {other:?}"),
        }
    }
}
