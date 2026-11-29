//! The scene's clock as it reads: whether it is paused, how far it has run,
//! and what the plan has decided for the time ahead.

use std::sync::atomic::Ordering;

use super::{lock, Engine};
use crate::api::PlannedTake;

/// How far ahead `planned` looks at most (s).
const MAX_PLANNED_SECONDS: f32 = 60.0;

#[uniffi::export]
impl Engine {
    /// Whether the scene is paused.
    pub fn paused(&self) -> bool {
        self.paused.load(Ordering::Relaxed)
    }

    /// Seconds into the scene: what a timeline's playhead shows. It stands
    /// still while the scene is paused, and jumps when it is moved.
    pub fn scene_time(&self) -> f32 {
        self.planner().now() as f32
    }

    /// The takes the plan has decided for the next `seconds`, at most a
    /// minute ahead, by the sound that will utter them. A voice that is not
    /// one of the scene's sounds, such as the preset being auditioned, is
    /// left out.
    pub fn planned(&self, seconds: f32) -> Vec<PlannedTake> {
        let scene = lock(&self.scene);
        self.planner()
            .upcoming(seconds.clamp(0.0, MAX_PLANNED_SECONDS) as f64)
            .into_iter()
            .filter_map(|(slot, planned)| {
                let sound = scene
                    .description
                    .sources
                    .iter()
                    .find(|sound| sound.slot as usize == slot)?;
                Some(PlannedTake {
                    sound: sound.id.clone(),
                    take: planned.take,
                    starts_in: planned.at as f32,
                    seconds: planned.seconds as f32,
                })
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::super::test_support::{play_for, quiet, run, stepped, BLOCK_FRAMES, SAMPLE_RATE};
    use crate::api::{Band, Story, Weather};
    use crate::Command;
    use atrium::config::SceneConfig;

    /// The session's plan reaches the audio thread: birds whose takes are
    /// decided ahead are heard uttering them, and a rest made short is heard
    /// at once. At zero volume.
    #[test]
    fn planned_takes_are_heard_and_a_shorter_rest_at_once() {
        let engine = stepped("scenes/meadow-birds.yaml");
        quiet(&engine);
        run(
            &engine,
            Command::SoundGap {
                sound: "blackbird".into(),
                shortest: 0.1,
                longest: 0.2,
            },
        );
        let mut heard = std::collections::BTreeSet::new();
        for _ in 0..3 * SAMPLE_RATE as usize / BLOCK_FRAMES {
            play_for(&engine, BLOCK_FRAMES as f64 / SAMPLE_RATE as f64);
            if let Some(telemetry) = engine.latest_telemetry() {
                for source in &telemetry.sources {
                    if source.sound.as_deref() == Some("blackbird") {
                        heard.extend(source.take);
                    }
                }
            }
        }
        assert!(
            !heard.is_empty(),
            "the blackbird was planned but never heard"
        );

        // Paused, the scene's clock stands still: what is planned does not
        // come closer. Scrubbing the weather moves its story at once.
        run(&engine, Command::TransportPause { paused: true });
        play_for(&engine, 0.3);
        let before = engine.planned(30.0).first().map(|take| take.starts_in);
        play_for(&engine, 0.5);
        let after = engine.planned(30.0).first().map(|take| take.starts_in);
        assert!(engine.paused());
        assert_eq!(before, after, "a paused plan stands still");
        let paused_at = engine.scene_time();
        play_for(&engine, 0.3);
        assert_eq!(
            engine.scene_time(),
            paused_at,
            "the scene's time stands still"
        );
        run(&engine, Command::TransportPause { paused: false });
        run(&engine, Command::TransportSeek { seconds: 1234.0 });
        assert!(
            (engine.scene_time() - 1234.0).abs() < 0.5,
            "moved to 1234 s"
        );
        play_for(&engine, 0.3);
        assert!(engine.scene_time() > 1234.0, "and plays on from there");
        run(&engine, Command::SceneWeatherSpeed { speed: 60.0 });
        assert_eq!(engine.weather_speed(), 60.0);
        for hostile in [-1.0, f32::NAN, f32::INFINITY, 1e30] {
            assert!(matches!(
                engine.execute(Command::TransportSeek { seconds: hostile }),
                Err(crate::EngineError::Refused(_))
            ));
        }

        // What is planned is there to read, and the weather can be changed and
        // saved; conditions are known for the past and the future alike.
        assert!(engine
            .planned(30.0)
            .iter()
            .any(|take| take.sound == "blackbird"));
        run(
            &engine,
            Command::SceneWeather {
                weather: Weather {
                    story: Story::PassingStorm,
                    wind: Band {
                        low: 0.1,
                        high: 0.3,
                    },
                    rain: Band {
                        low: 0.0,
                        high: 0.0,
                    },
                    storm: Band {
                        low: 0.0,
                        high: 0.0,
                    },
                    daylight: Band {
                        low: 1.0,
                        high: 1.0,
                    },
                    wind_from: 225.0,
                },
            },
        );
        assert_eq!(
            engine.weather().expect("weather").story,
            Story::PassingStorm
        );
        let hour = engine.conditions(-3600.0, 3600.0, 721);
        assert_eq!(hour.len(), 721);
        assert!(hour.iter().all(|now| (0.0..=1.0).contains(&now.wind)));
        let saved =
            std::env::temp_dir().join(format!("atrium-weather-{}.yaml", std::process::id()));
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
        let weather = written.weather.clone().expect("the weather is saved");
        assert_eq!(weather.story, "passing storm");
        assert_eq!(weather.wind, atrium::config::Band::Between([0.1, 0.3]));
        written.build().expect("the saved scene builds");
        let _ = std::fs::remove_file(&saved);
    }
}
