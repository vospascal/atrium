//! When a sound plays: its rest between takes, how often it repeats one, and
//! each take's chance.

use super::validate::{number, refuse, MOST_SECONDS};
use crate::api::{Bout, EngineError, Gap, SourceDescription};
use crate::engine::{lock, rounded, sound_in, Engine};

/// The largest chance a take can be given next to its others.
const MOST_CHANCE: f32 = 1000.0;

impl Engine {
    /// Let `sound` rest between `shortest` and `longest` seconds between two
    /// takes, each to a tenth of a second. With both 0 it plays all the
    /// time. Anything with takes can rest, including a recording that loops:
    /// it then comes and goes. A gap that runs backwards, or a sound with no
    /// takes (a generator), is refused. `scene()` reports the new gap from
    /// then on.
    ///
    /// Within the same way of playing this is immediate. Changing between
    /// looping and resting builds the sound again in its voice, which takes a
    /// moment, like adding one.
    pub(super) fn sound_gap(
        &self,
        sound: &str,
        shortest: f32,
        longest: f32,
    ) -> Result<(), EngineError> {
        let (shortest, longest) = (rounded(shortest, 10.0), rounded(longest, 10.0));
        let mut edits = lock(&self.edits);
        let mut scene = lock(&self.scene);
        let slot = scene.slot_of(sound)?;
        let Some(source) = sound_in(&mut scene.description, slot) else {
            return Ok(());
        };
        let loops_now = source.gap.is_none();
        let loops_after = longest == 0.0 && source.takes.len() == 1;
        let Some(entity) = scene.entity_in(slot) else {
            return Ok(());
        };
        let before = entity.when.gap;
        entity.when.gap = Some([shortest, longest]);
        if loops_now != loops_after {
            // A sound that cannot rest the new way (one that orbits, say)
            // keeps the rest it had in the file too, so a save stays loadable.
            let rebuilt = self.rebuild(&mut edits, &mut scene, slot);
            if rebuilt.is_err() {
                if let Some(entity) = scene.entity_in(slot) {
                    entity.when.gap = before;
                }
            }
            return rebuilt;
        }
        if loops_after {
            return Ok(());
        }
        self.planner().set_gap(slot as usize, shortest, longest);
        if let Some(source) = sound_in(&mut scene.description, slot) {
            source.gap = Some(Gap { shortest, longest });
        }
        Ok(())
    }

    /// Let `sound` utter one take `fewest` to `most` times running before it
    /// chooses another: 1 and 1 changes every time. Immediate. A bout that
    /// runs backwards or starts below 1 is refused, and so is a sound that
    /// plays all the time, which has no takes to choose between.
    pub(super) fn sound_bout(
        &self,
        sound: &str,
        fewest: u32,
        most: u32,
    ) -> Result<(), EngineError> {
        let mut scene = lock(&self.scene);
        let slot = scene.slot_of(sound)?;
        let Some(source) = sound_in(&mut scene.description, slot) else {
            return Ok(());
        };
        self.planner().set_bout(slot as usize, fewest, most);
        source.bout = Bout { fewest, most };
        if let Some(entity) = scene.entity_in(slot) {
            entity.when.bout = Some([fewest, most]);
        }
        Ok(())
    }

    /// Choose the take named `take` of `sound` with `chance` next to its
    /// others, from 0 to 1000 to a tenth: 3 three times as often as 1, and 0
    /// never. The last take that can still be chosen cannot be set to 0, and
    /// a take the sound does not have is refused.
    pub(super) fn take_chance(
        &self,
        sound: &str,
        take: &str,
        chance: f32,
    ) -> Result<(), EngineError> {
        let chance = rounded(chance, 10.0);
        let mut scene = lock(&self.scene);
        let slot = scene.slot_of(sound)?;
        let Some(source) = sound_in(&mut scene.description, slot) else {
            return Ok(());
        };
        let index = take_index(source, take)?;
        self.planner().set_chance(slot as usize, index, chance);
        source.takes[index].chance = chance;
        if let Some(entity) = scene.entity_in(slot) {
            entity.when.chance.insert(take.to_owned(), chance);
        }
        Ok(())
    }
}

/// Where the take `take` is among the takes of `source`; a refusal naming
/// the takes it has for a name it has none for.
pub(super) fn take_index(source: &SourceDescription, take: &str) -> Result<usize, EngineError> {
    source
        .takes
        .iter()
        .position(|known| known.name == take)
        .ok_or_else(|| {
            let names: Vec<&str> = source
                .takes
                .iter()
                .map(|known| known.name.as_str())
                .collect();
            EngineError::Refused(if names.is_empty() {
                format!("{} has no takes", source.name)
            } else {
                format!(
                    "{} has no take `{take}`; its takes are {}",
                    source.name,
                    names.join(", ")
                )
            })
        })
}

impl Engine {
    /// Whether `sound.gap` can run: the gap runs forwards between numbers,
    /// and the sound has takes to rest between.
    pub(super) fn check_gap(
        &self,
        sound: &str,
        shortest: f32,
        longest: f32,
    ) -> Result<(), EngineError> {
        number("shortest", shortest)?;
        number("longest", longest)?;
        if shortest < 0.0 || longest < shortest || longest > MOST_SECONDS {
            return refuse(format!(
                "a gap runs from `shortest` to `longest` seconds, from 0 to {MOST_SECONDS}: not {shortest} to {longest}"
            ));
        }
        self.with_sound(sound, |source| {
            if source.takes.is_empty() {
                return refuse(format!(
                    "{} has no takes, so it has no rests between them",
                    source.name
                ));
            }
            Ok(())
        })
    }

    /// Whether `sound.bout` can run: the bout runs forwards from 1, and the
    /// sound rests between takes, so has takes to repeat.
    pub(super) fn check_bout(
        &self,
        sound: &str,
        fewest: u32,
        most: u32,
    ) -> Result<(), EngineError> {
        if fewest < 1 || most < fewest {
            return refuse(format!(
                "a bout runs from `fewest` to `most` times, from 1: not {fewest} to {most}"
            ));
        }
        self.with_sound(sound, |source| {
            if source.gap.is_none() {
                return refuse(format!(
                    "{} plays all the time, so it has no takes to repeat",
                    source.name
                ));
            }
            Ok(())
        })
    }

    /// Whether `take.chance` can run: the chance is a number in range, the
    /// sound has the take, and setting it to 0 would not leave the sound with
    /// no take it can choose.
    pub(super) fn check_chance(
        &self,
        sound: &str,
        take: &str,
        chance: f32,
    ) -> Result<(), EngineError> {
        number("chance", chance)?;
        if !(0.0..=MOST_CHANCE).contains(&chance) {
            return refuse(format!(
                "`chance` must be from 0 to {MOST_CHANCE}, not {chance}"
            ));
        }
        let chance = rounded(chance, 10.0);
        self.with_sound(sound, |source| {
            let index = take_index(source, take)?;
            let others_can_be_chosen = source
                .takes
                .iter()
                .enumerate()
                .any(|(other, known)| other != index && known.chance > 0.0);
            if chance == 0.0 && !others_can_be_chosen {
                return refuse(format!(
                    "`{take}` is the last take of {} that can be chosen, so it cannot be set to 0",
                    source.name
                ));
            }
            Ok(())
        })
    }

    /// Ask `check` about the sound `sound` as the scene describes it now.
    pub(super) fn with_sound(
        &self,
        sound: &str,
        check: impl FnOnce(&SourceDescription) -> Result<(), EngineError>,
    ) -> Result<(), EngineError> {
        let mut scene = lock(&self.scene);
        let slot = scene.slot_of(sound)?;
        match sound_in(&mut scene.description, slot) {
            Some(source) => check(source),
            None => Ok(()),
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::api::{Bout, EngineError, Gap};
    use crate::engine::test_support::{quiet, refused_alike, run, stepped, telemetry_when};
    use crate::Command;
    use atrium::config::SceneConfig;

    /// An orbiting recording cannot rest, so giving it a rest is refused, and
    /// the scene file keeps the rest it had: what is saved still loads.
    #[test]
    fn a_refused_rest_is_not_written() {
        std::env::set_current_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/../.."))
            .expect("repository root");
        let mut scene = SceneConfig::load("scenes/frog.yaml").expect("reads");
        let (id, mut frog) = scene
            .sounds
            .iter()
            .next()
            .map(|(id, frog)| (id.clone(), frog.clone()))
            .expect("a frog");
        frog.when.gap = Some([0.0, 0.0]);
        frog.moves = atrium_world::Moves::Orbit {
            radius: 1.0,
            speed: 0.5,
        };
        *scene.sounds.get_mut(&id).expect("the frog") = frog;
        let directory = std::env::temp_dir();
        let opened = directory.join(format!("atrium-orbit-{}.yaml", std::process::id()));
        let saved = directory.join(format!("atrium-orbit-saved-{}.yaml", std::process::id()));
        let (opened, saved) = (
            opened.to_str().expect("utf-8").to_owned(),
            saved.to_str().expect("utf-8").to_owned(),
        );
        scene.save(&opened).expect("written");
        let engine = stepped(&opened);
        let _ = std::fs::remove_file(&opened);
        quiet(&engine);

        assert!(
            engine
                .execute(Command::SoundGap {
                    sound: id.to_string(),
                    shortest: 2.0,
                    longest: 8.0
                })
                .is_err(),
            "an orbiting voice cannot rest"
        );
        assert_eq!(engine.scene().sources[0].gap, None, "it still loops");
        assert!(!engine.unsaved(), "the refused rest changed nothing");
        run(
            &engine,
            Command::SceneSave {
                path: saved.clone(),
                title: String::new(),
            },
        );
        let written = SceneConfig::load(&saved).expect("reads back");
        let _ = std::fs::remove_file(&saved);
        assert_eq!(
            written.sounds.get(&id).expect("the frog").when.gap,
            Some([0.0, 0.0]),
            "the file keeps the rest it had"
        );
        written.build().expect("what was saved still builds");
    }

    /// When a sound plays: its rest and its takes' chances change while it
    /// plays, a loop can be made to come and go and back, and a muted sound
    /// stays muted through that. At zero volume.
    #[test]
    fn rests_and_chances_change_while_playing() {
        let engine = stepped("scenes/frog.yaml");
        quiet(&engine);
        let gap_of = |sound: &str| {
            engine
                .scene()
                .sources
                .iter()
                .find(|source| source.id == sound)
                .expect("the sound")
                .gap
        };
        let gap = |sound: &str, shortest, longest| Command::SoundGap {
            sound: sound.into(),
            shortest,
            longest,
        };
        assert!(gap_of("frogs").is_some(), "a frog croaks now and then");

        run(
            &engine,
            Command::SoundMute {
                sound: "frogs".into(),
                muted: true,
            },
        );
        run(&engine, gap("frogs", 0.0, 0.0));
        assert_eq!(gap_of("frogs"), None, "one take with no rest loops");
        telemetry_when(&engine, |telemetry| {
            telemetry
                .sources
                .iter()
                .any(|source| source.sound.as_deref() == Some("frogs") && source.muted)
        });
        run(&engine, gap("frogs", 1.0, 2.04));
        assert_eq!(
            gap_of("frogs"),
            Some(Gap {
                shortest: 1.0,
                longest: 2.0
            }),
            "kept to a tenth of a second"
        );
        assert!(
            refused_alike(&engine, gap("frogs", 3.0, 1.0)).contains("`shortest` to `longest`"),
            "a backwards gap is refused"
        );
        assert_eq!(gap_of("frogs").map(|gap| gap.longest), Some(2.0));

        let cricket = run(
            &engine,
            Command::SoundAdd {
                preset: "sources/creatures/cricket.yaml".into(),
                position: None,
            },
        )
        .created
        .expect("a cricket builds");
        let takes: Vec<String> = engine
            .scene()
            .sources
            .iter()
            .find(|source| source.id == cricket)
            .expect("cricket")
            .takes
            .iter()
            .map(|take| take.name.clone())
            .collect();
        assert!(takes.len() > 1);
        let chance = |take: &str, chance| Command::TakeChance {
            sound: cricket.clone(),
            take: take.into(),
            chance,
        };
        let (last, others) = takes.split_last().expect("takes");
        for take in others {
            run(&engine, chance(take, 0.0));
        }
        assert!(
            refused_alike(&engine, chance(last, 0.0)).contains("is the last take"),
            "the last take that can be chosen refuses 0"
        );
        assert!(refused_alike(&engine, chance("no such take", 1.0)).contains("its takes are"));
        let chances: Vec<f32> = engine
            .scene()
            .sources
            .iter()
            .find(|source| source.id == cricket)
            .expect("cricket")
            .takes
            .iter()
            .map(|take| take.chance)
            .collect();
        assert_eq!(
            chances.iter().filter(|chance| **chance > 0.0).count(),
            1,
            "the last take that can be chosen keeps its chance: {chances:?}"
        );

        // Bouts, and one take heard on its own from the audition voice.
        let bout = |fewest, most| Command::SoundBout {
            sound: cricket.clone(),
            fewest,
            most,
        };
        run(&engine, bout(2, 3));
        assert!(matches!(
            engine.execute(bout(3, 1)),
            Err(EngineError::Refused(_))
        ));
        let kept = engine
            .scene()
            .sources
            .iter()
            .find(|source| source.id == cricket)
            .expect("cricket")
            .bout;
        assert_eq!(kept, Bout { fewest: 2, most: 3 });
        run(
            &engine,
            Command::AuditionTake {
                sound: cricket.clone(),
                take: Some(takes[0].clone()),
            },
        );
        telemetry_when(&engine, |telemetry| {
            telemetry
                .sources
                .iter()
                .any(|source| source.sound.is_none() && source.take == Some(0))
        });
        assert_eq!(
            engine.scene().sources.len(),
            2,
            "an audition is not a layer"
        );
        run(
            &engine,
            Command::AuditionTake {
                sound: cricket.clone(),
                take: None,
            },
        );

        let saved = std::env::temp_dir().join(format!("atrium-rests-{}.yaml", std::process::id()));
        let saved = saved.to_str().expect("utf-8").to_owned();
        let _ = std::fs::remove_file(&saved);
        run(
            &engine,
            Command::SceneSave {
                path: saved.clone(),
                title: String::new(),
            },
        );
        let written = SceneConfig::load(&saved).expect("reads");
        let (_, frogs) = written.sounds.iter().next().expect("frogs");
        assert_eq!(frogs.when.gap, Some([1.0, 2.0]));
        let (_, cricket) = written.sounds.iter().nth(1).expect("cricket");
        assert_eq!(
            cricket
                .when
                .chance
                .values()
                .filter(|chance| **chance == 0.0)
                .count(),
            chances.len() - 1
        );
        assert_eq!(cricket.when.bout, Some([2, 3]));
        written.build().expect("the saved scene builds");
        let _ = std::fs::remove_file(&saved);
    }
}
