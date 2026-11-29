//! What the scene is: a nature scene or a listening session. The kind
//! decides what runs: a listening session runs no weather story and keeps
//! standard, still air, whatever its file keeps of either, so switching to
//! listening and back brings them back as they were.

#[cfg(test)]
use atrium::config::SceneConfig;
use atrium::config::SceneKind;

use super::{Engine, Live};
use crate::api::EngineError;

impl Engine {
    /// Make `scene` a scene of `kind`: its weather and air as that kind runs
    /// them.
    pub(crate) fn play_kind(&self, scene: &mut Live, kind: SceneKind) -> Result<(), EngineError> {
        scene.document.kind = kind;
        scene.description.kind = kind.into();
        self.play_weather(&scene.document)?;
        let air = scene
            .document
            .air()
            .map_err(|error| EngineError::Scene(error.to_string()))?;
        self.play_air(scene, air.temperature_c, air.humidity_pct)
    }
}

#[cfg(test)]
mod tests {
    use super::super::test_support::{quiet, redo, run, stepped, stepped_scene, undo};
    use super::*;
    use crate::api::{SceneKind as Kind, Story};
    use crate::Command;

    fn scratch(name: &str) -> String {
        let directory =
            std::env::temp_dir().join(format!("atrium-scene-kind-{}", std::process::id()));
        std::fs::create_dir_all(&directory).expect("scratch directory");
        directory.join(name).to_str().expect("a path").to_owned()
    }

    fn save(engine: &Engine, path: &str, title: &str) {
        run(
            engine,
            Command::SceneSave {
                path: path.to_owned(),
                title: title.to_owned(),
            },
        );
    }

    /// A new empty scene is asked only for its kind, and plays, saves, and
    /// opens again as that kind: a nature scene in the meadow with a calm
    /// day, a listening session in the dry space with no weather.
    #[test]
    fn a_new_scene_of_each_kind_saves_and_reopens_as_that_kind() {
        for (kind, environment) in [
            (Kind::Nature, Some("environments/meadow.yaml".to_string())),
            (Kind::Listening, None),
        ] {
            let engine = stepped_scene(kind);
            quiet(&engine);
            assert!(!engine.unsaved(), "a new scene has nothing to lose yet");
            let scene = engine.scene();
            assert_eq!(
                (scene.kind, scene.space.clone()),
                (kind, environment.clone())
            );
            assert!(scene.sources.is_empty());
            assert_eq!(engine.weather().is_some(), kind == Kind::Nature);
            let path = scratch(&format!("new-{kind:?}.yaml"));
            save(&engine, &path, &format!("New {kind:?}"));
            assert!(!engine.unsaved());
            drop(engine);
            let reopened = stepped(&path);
            quiet(&reopened);
            assert!(!reopened.unsaved(), "a scene opened from a file is saved");
            let scene = reopened.scene();
            assert_eq!((scene.kind, scene.space), (kind, environment));
            assert_eq!(reopened.weather().is_some(), kind == Kind::Nature);
            let text = std::fs::read_to_string(&path).expect("it reads");
            assert_eq!(
                text.contains("kind: listening"),
                kind == Kind::Listening,
                "{text}"
            );
        }
    }

    /// A passing storm switched to a listening session runs no weather and
    /// keeps standard air, while its file keeps both; switched back, the
    /// storm and its air are as they were. Each switch undoes.
    #[test]
    fn switching_kind_and_back_restores_the_weather() {
        let engine = stepped("scenes/passing-storm.yaml");
        quiet(&engine);
        run(
            &engine,
            Command::SceneAtmosphere {
                temperature_c: 8.0,
                humidity_pct: 85.0,
            },
        );
        let weather = engine.weather().expect("a storm");
        assert_eq!(weather.story, Story::PassingStorm);
        let air = |engine: &Engine| (engine.scene().temperature_c, engine.scene().humidity_pct);
        assert_eq!(air(&engine), (8.0, 85.0));

        run(
            &engine,
            Command::SceneKindSet {
                kind: Kind::Listening,
            },
        );
        assert_eq!(engine.scene().kind, Kind::Listening);
        assert_eq!(engine.weather(), None, "no weather runs");
        assert_eq!(air(&engine), (20.0, 50.0), "standard air");
        assert!(
            engine
                .execute(Command::SceneWeather {
                    weather: weather.clone()
                })
                .is_err(),
            "nor can it be set"
        );
        assert!(engine
            .execute(Command::SceneAtmosphere {
                temperature_c: 5.0,
                humidity_pct: 50.0
            })
            .is_err());
        let path = scratch("storm-as-listening.yaml");
        save(&engine, &path, "");
        let kept = SceneConfig::load(&path).expect("it reads");
        assert!(
            kept.weather.is_some() && kept.atmosphere.is_some(),
            "kept in the file"
        );

        run(&engine, Command::SceneKindSet { kind: Kind::Nature });
        assert_eq!(engine.weather(), Some(weather.clone()), "the storm again");
        assert_eq!(air(&engine), (8.0, 85.0), "its air again");

        assert!(undo(&engine));
        assert_eq!(engine.scene().kind, Kind::Listening);
        assert_eq!(engine.weather(), None);
        assert!(undo(&engine));
        assert_eq!(engine.scene().kind, Kind::Nature);
        assert_eq!(engine.weather(), Some(weather));
        assert_eq!(air(&engine), (8.0, 85.0));
        assert!(redo(&engine));
    }
}
