//! Hearing a kind before it is placed, or one take of a sound on its own,
//! from the audition voice.

use super::edits::Edits;
use super::{lock, Engine, AUDITION_SLOT};
use crate::api::EngineError;

impl Engine {
    /// Stop the audition in progress, if there is one, and the plan for its
    /// voice. With none, nothing is touched: the last voice may then hold one
    /// of the scene's own sounds, whose plan must stay.
    pub(crate) fn end_audition(&self, edits: &mut Edits) -> Result<(), EngineError> {
        if edits.auditioned {
            edits.stop_audition()?;
            self.planner().remove_voice(AUDITION_SLOT);
        }
        Ok(())
    }

    /// The audition voice is free to play from, or `EngineError::NoFreeVoice`
    /// when one of the scene's own sounds plays from it. The commands that
    /// use it ask this before they run (`Engine::check`) and again under the
    /// edit ring's lock, since a sound can be added in between.
    pub(crate) fn require_audition_voice(&self) -> Result<(), EngineError> {
        let taken = lock(&self.scene)
            .description
            .sources
            .iter()
            .any(|source| source.slot as usize == AUDITION_SLOT);
        if taken {
            Err(EngineError::NoFreeVoice)
        } else {
            Ok(())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::test_support::{
        play_for, quiet, refused_alike, run, stepped, BLOCK_FRAMES, SAMPLE_RATE,
    };
    use super::*;
    use crate::Command;
    use atrium_world::EntityId;

    /// In a scene whose sounds take all sixteen voices, the last one is the
    /// scene's: hearing a kind or a take is refused, and stopping an
    /// audition that never started leaves that sound's plan alone. Before,
    /// the play button on a take replaced the sixteenth sound outright.
    #[test]
    fn a_full_scene_keeps_its_last_voice() {
        std::env::set_current_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/../.."))
            .expect("repository root");
        let mut scene = atrium::config::SceneConfig::load("scenes/frog.yaml").expect("reads");
        let (id, frog) = scene.sounds.iter().next().expect("a frog");
        let (id, frog) = (id.to_string(), frog.clone());
        // Robins fill the other voices: their phrases last a second or two and
        // come every few seconds, so the plan always has one coming. A frog's
        // chorus lasts over a minute and is rarely in the plan's window.
        for copy in 2..=atrium_core::telemetry::MAX_SOURCES {
            let mut placed = frog.clone();
            placed.sound.preset = Some("sources/creatures/birds/robin.yaml".into());
            placed.place.x += copy as f32;
            scene
                .sounds
                .push(
                    EntityId::new(format!("{id}-{copy}")).expect("an id"),
                    placed,
                )
                .expect("added");
        }
        let path = std::env::temp_dir().join(format!("atrium-full-{}.yaml", std::process::id()));
        let path = path.to_str().expect("utf-8").to_owned();
        scene.save(&path).expect("saved");
        let engine = stepped(&path);
        let _ = std::fs::remove_file(&path);
        quiet(&engine);
        // The robin that plays from the last voice, the audition voice's.
        let last = format!("{id}-{}", atrium_core::telemetry::MAX_SOURCES);
        let last_is_planned = || engine.planned(60.0).iter().any(|take| take.sound == last);
        let mut waited = 0.0;
        while !last_is_planned() {
            assert!(waited < 5.0, "the last robin was never planned");
            play_for(&engine, 0.05);
            waited += 0.05;
        }

        let first = engine.scene().sources[0].id.clone();
        run(&engine, Command::AuditionPreset { preset: None });
        run(
            &engine,
            Command::AuditionTake {
                sound: first.clone(),
                take: None,
            },
        );
        assert!(
            last_is_planned(),
            "stopping nothing dropped the last robin's plan"
        );
        let full = "all 16 voices are in use";
        assert_eq!(
            refused_alike(
                &engine,
                Command::AuditionPreset {
                    preset: Some("sources/creatures/frog.yaml".into())
                }
            ),
            full
        );
        let take = engine.scene().sources[0].takes[0].name.clone();
        assert_eq!(
            refused_alike(
                &engine,
                Command::AuditionTake {
                    sound: first,
                    take: Some(take)
                }
            ),
            full
        );
        assert_eq!(
            refused_alike(
                &engine,
                Command::SoundAdd {
                    preset: "sources/creatures/frog.yaml".into(),
                    position: None
                }
            ),
            full
        );
        assert!(
            last_is_planned(),
            "a refused audition dropped the last robin's plan"
        );
        let last = engine.scene().sources.into_iter().last().expect("sixteen");
        assert_eq!(last.slot as usize, AUDITION_SLOT);
        assert!(
            last.id.ends_with("-16"),
            "the sixteenth sound is still the scene's"
        );
    }

    /// Hearing a kind before placing it, and one of a sound's takes on its
    /// own: both are heard within a moment, even for a kind that rests
    /// between takes.
    #[test]
    fn a_kind_and_a_take_are_heard_at_once_on_their_own() {
        let engine = stepped("scenes/meadow-birds.yaml");
        quiet(&engine);
        // Whether the audition voice utters a take within `seconds` of the
        // scene's time.
        let heard_within = |seconds: u64| {
            let blocks = seconds as usize * SAMPLE_RATE as usize / BLOCK_FRAMES;
            for _ in 0..blocks {
                play_for(&engine, BLOCK_FRAMES as f64 / SAMPLE_RATE as f64);
                if let Some(telemetry) = engine.latest_telemetry() {
                    if telemetry
                        .sources
                        .iter()
                        .any(|source| source.sound.is_none() && source.take.is_some())
                    {
                        return true;
                    }
                }
            }
            false
        };
        run(
            &engine,
            Command::AuditionPreset {
                preset: Some("sources/creatures/birds/robin.yaml".into()),
            },
        );
        assert!(
            heard_within(2),
            "a kind that rests is heard at once when previewed"
        );
        run(&engine, Command::AuditionPreset { preset: None });

        let robin = engine
            .scene()
            .sources
            .iter()
            .find(|source| source.id == "robin")
            .cloned()
            .expect("a robin");
        run(
            &engine,
            Command::AuditionTake {
                sound: robin.id.clone(),
                take: Some(robin.takes[2].name.clone()),
            },
        );
        assert!(heard_within(2), "one take on its own is heard at once");
    }
}
