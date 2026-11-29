//! What the scene is: its kind, its place, its weather and air, and its
//! file.

use atrium::config::{SceneKind, WeatherConfig};

use super::validate::{named, number, refuse, short, MOST_NAME_CHARS, MOST_PATH_CHARS};
use crate::api::{Band, EngineError, Weather};
use crate::engine::undo::Version;
use crate::engine::{lock, rounded, Engine};

/// The coldest and warmest air a scene can be given (°C).
const COLDEST: f32 = -20.0;
const WARMEST: f32 = 50.0;
/// The fastest the weather can run (times the scene's pace): a day in a
/// second is already far past anything heard.
const FASTEST_WEATHER: f32 = 100_000.0;

impl Engine {
    /// Make the scene a nature scene or a listening session from now on.
    /// Its weather and air stay in the scene file either way; a listening
    /// session only stops running them. `scene()` and `weather()` report the
    /// change at once. Its place stays what it is.
    pub(super) fn scene_kind(&self, kind: crate::api::SceneKind) -> Result<(), EngineError> {
        let mut scene = lock(&self.scene);
        self.play_kind(&mut scene, kind.into())
    }

    /// Play the scene in `place`, an environment file such as
    /// `environments/cathedral.yaml`, or with none in the dry space, where
    /// nothing reflects or rings. The scene file keeps it. The scene is built
    /// again there, which takes a moment, and the sound stops meanwhile;
    /// `scene()` reports the new place, and its sounds may play from other
    /// voices than before. A place that does not build is refused, and the
    /// scene plays on where it was.
    pub(super) fn scene_place(&self, place: Option<String>) -> Result<(), EngineError> {
        let mut edits = lock(&self.edits);
        let mut scene = lock(&self.scene);
        if scene.document.environment == place {
            return Ok(());
        }
        let mut document = scene.document.clone();
        document.environment = place;
        self.play_place(&mut edits, &mut scene, document)
    }

    /// Let `weather` move the conditions from now on, and keep it with the
    /// scene. Every sound that follows a condition follows the new story;
    /// what is already handed to the audio thread still plays. Each band is
    /// kept between 0 and 1 and in order, and the wind's direction as a
    /// bearing from 0 to 360. A listening session has no weather and refuses
    /// it.
    pub(super) fn scene_weather(&self, weather: Weather) -> Result<(), EngineError> {
        let story: atrium::plan::Story = weather.story.into();
        let in_file = |band: Band| {
            let (low, high) = (band.low.clamp(0.0, 1.0), band.high.clamp(0.0, 1.0));
            let (low, high) = (rounded(low.min(high), 100.0), rounded(low.max(high), 100.0));
            if low == high {
                atrium::config::Band::At(low)
            } else {
                atrium::config::Band::Between([low, high])
            }
        };
        let weather = WeatherConfig {
            story: story.name().to_string(),
            wind: in_file(weather.wind),
            rain: in_file(weather.rain),
            storm: in_file(weather.storm),
            daylight: in_file(weather.daylight),
            wind_from: rounded(weather.wind_from.rem_euclid(360.0), 1.0) % 360.0,
        };
        let mut scene = lock(&self.scene);
        let before = scene.document.weather.replace(weather);
        let played = self.play_weather(&scene.document);
        if played.is_err() {
            scene.document.weather = before;
        }
        played
    }

    /// Let the weather run `speed` times as fast as the scene: 60 runs an hour
    /// of weather in a minute, a time-lapse, while every sound still plays
    /// at its own pace.
    pub(super) fn scene_weather_speed(&self, speed: f32) -> Result<(), EngineError> {
        self.planner().set_weather_speed(speed as f64);
        Ok(())
    }

    /// Set the air sound travels through: `temperature_c` in °C, from −20 to
    /// 50, and relative `humidity_pct` from 0 to 100 (a value beyond is
    /// brought to the nearest). They decide how fast sound travels and how
    /// much treble the air takes from a distant sound. `scene()` reports them
    /// from then on, and the scene file keeps them as its own. A listening
    /// session keeps standard air and refuses it.
    pub(super) fn scene_atmosphere(
        &self,
        temperature_c: f32,
        humidity_pct: f32,
    ) -> Result<(), EngineError> {
        let temperature = rounded(temperature_c.clamp(COLDEST, WARMEST), 2.0);
        let humidity = rounded(humidity_pct.clamp(0.0, 100.0), 1.0);
        let mut scene = lock(&self.scene);
        scene
            .document
            .set_air(temperature, humidity)
            .map_err(|error| EngineError::Scene(error.to_string()))?;
        self.play_air(&mut scene, temperature, humidity)
    }

    /// Write the scene as it is now to `path`, under `title`. Every change
    /// made through a command is in it: levels, places, shapes, facings,
    /// sounds added and removed. What belongs to the listener is not: mutes,
    /// volume, output and head tracking. From then on the scene is saved
    /// until it is changed again.
    ///
    /// A file already at `path` is replaced only if the editor wrote it. A
    /// hand-written scene keeps its comments and is refused, so it is saved
    /// under a new name.
    pub(super) fn scene_save(&self, path: &str, title: &str) -> Result<(), EngineError> {
        let mut scene = lock(&self.scene);
        let title = title.trim();
        if !title.is_empty() {
            scene.document.title = Some(title.to_owned());
        }
        scene
            .document
            .save(path)
            .map_err(|error| EngineError::Scene(error.to_string()))?;
        let saved = Version::of(&scene);
        drop(scene);
        lock(&self.track).saved = Some(saved);
        self.unsaved
            .store(false, std::sync::atomic::Ordering::Relaxed);
        Ok(())
    }

    /// Whether the scene is a listening session, which has no weather and
    /// keeps standard air.
    fn is_listening(&self) -> bool {
        lock(&self.scene).document.kind == SceneKind::Listening
    }

    /// Whether `scene.weather` can run: every number is one, and the scene
    /// has weather.
    pub(super) fn check_weather(&self, weather: &Weather) -> Result<(), EngineError> {
        for (field, band) in [
            ("wind", weather.wind),
            ("rain", weather.rain),
            ("storm", weather.storm),
            ("daylight", weather.daylight),
        ] {
            number(&format!("{field}.low"), band.low)?;
            number(&format!("{field}.high"), band.high)?;
        }
        number("wind_from", weather.wind_from)?;
        if self.is_listening() {
            return refuse("a listening session has no weather");
        }
        Ok(())
    }

    /// Whether `scene.atmosphere` can run: both are numbers, and the scene
    /// has air of its own.
    pub(super) fn check_atmosphere(
        &self,
        temperature_c: f32,
        humidity_pct: f32,
    ) -> Result<(), EngineError> {
        number("temperature_c", temperature_c)?;
        number("humidity_pct", humidity_pct)?;
        if self.is_listening() {
            return refuse("a listening session keeps standard air");
        }
        Ok(())
    }
}

/// Whether `scene.place` can run: a place has a name.
pub(super) fn check_place(place: Option<&str>) -> Result<(), EngineError> {
    match place {
        Some(place) => named("place", place, MOST_PATH_CHARS).map(drop),
        None => Ok(()),
    }
}

/// Whether `scene.weather_speed` can run: the speed is a number the weather
/// can run at.
pub(super) fn check_weather_speed(speed: f32) -> Result<(), EngineError> {
    let speed = number("speed", speed)?;
    if !(speed > 0.0 && speed <= FASTEST_WEATHER) {
        return refuse(format!(
            "`speed` must be more than 0 and at most {FASTEST_WEATHER}, not {speed}"
        ));
    }
    Ok(())
}

/// Whether `scene.save` can run: the path and title are texts of a sensible
/// length. A hand-written file at the path is only found when it is
/// written.
pub(super) fn check_save(path: &str, title: &str) -> Result<(), EngineError> {
    named("path", path, MOST_PATH_CHARS)?;
    short("title", title, MOST_NAME_CHARS).map(drop)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::test_support::{play_for, quiet, run, stepped, stepped_scene};
    use crate::Command;

    fn scratch(name: &str) -> String {
        let directory =
            std::env::temp_dir().join(format!("atrium-scene-command-{}", std::process::id()));
        std::fs::create_dir_all(&directory).expect("scratch directory");
        directory.join(name).to_str().expect("a path").to_owned()
    }

    /// The weather is kept in the file in order and in range, and a band
    /// that is not a number, or a wind from nowhere, is refused with the
    /// scene as it was.
    #[test]
    fn weather_is_kept_in_range_and_refused_when_not_a_number() {
        let engine = stepped("scenes/meadow-birds.yaml");
        quiet(&engine);
        let band = |low, high| Band { low, high };
        let weather = |wind: Band, wind_from: f32| Weather {
            story: crate::api::Story::PassingStorm,
            wind,
            rain: band(0.0, 0.0),
            storm: band(0.0, 0.0),
            daylight: band(1.0, 1.0),
            wind_from,
        };
        let outcome = run(
            &engine,
            Command::SceneWeather {
                weather: weather(band(0.9, -0.5), 725.0),
            },
        );
        assert!(outcome.changed);
        let kept = engine.weather().expect("weather");
        assert_eq!((kept.wind.low, kept.wind.high), (0.0, 0.9));
        assert_eq!(kept.wind_from, 5.0);
        let before = engine.weather();
        for hostile in [
            weather(band(f32::NAN, 1.0), 0.0),
            weather(band(0.0, f32::INFINITY), 0.0),
            weather(band(0.0, 1.0), f32::NEG_INFINITY),
        ] {
            assert!(matches!(
                engine.execute(Command::SceneWeather { weather: hostile }),
                Err(EngineError::Refused(_))
            ));
        }
        assert_eq!(engine.weather(), before);
    }

    /// The air is clamped to its range, a number is required, and a
    /// listening session keeps standard air.
    #[test]
    fn the_air_is_clamped_and_refused_when_not_a_number() {
        let engine = stepped("scenes/frog.yaml");
        quiet(&engine);
        run(
            &engine,
            Command::SceneAtmosphere {
                temperature_c: 99.0,
                humidity_pct: -5.0,
            },
        );
        let scene = engine.scene();
        assert_eq!((scene.temperature_c, scene.humidity_pct), (50.0, 0.0));
        assert!(matches!(
            engine.execute(Command::SceneAtmosphere {
                temperature_c: f32::NAN,
                humidity_pct: 50.0
            }),
            Err(EngineError::Refused(_))
        ));
        let listening = stepped_scene(crate::SceneKind::Listening);
        assert!(matches!(
            listening.execute(Command::SceneAtmosphere {
                temperature_c: 10.0,
                humidity_pct: 50.0
            }),
            Err(EngineError::Refused(reason)) if reason.contains("standard air")
        ));
    }

    /// Saving writes the scene and makes it saved; a hand-written scene is
    /// never saved over; an empty path is refused.
    #[test]
    fn saving_writes_the_scene_and_clears_unsaved() {
        let engine = stepped("scenes/frog.yaml");
        quiet(&engine);
        assert!(!engine.unsaved(), "as loaded");
        run(
            &engine,
            Command::SceneAtmosphere {
                temperature_c: 12.0,
                humidity_pct: 70.0,
            },
        );
        play_for(&engine, 0.05);
        assert!(engine.unsaved());
        assert!(matches!(
            engine.execute(Command::SceneSave {
                path: "scenes/frog.yaml".into(),
                title: "Frog".into()
            }),
            Err(EngineError::Scene(_))
        ));
        assert!(engine.unsaved(), "a refused save saves nothing");
        assert!(matches!(
            engine.execute(Command::SceneSave {
                path: " ".into(),
                title: String::new()
            }),
            Err(EngineError::Refused(_))
        ));
        let path = scratch("frog-saved.yaml");
        let _ = std::fs::remove_file(&path);
        let outcome = run(
            &engine,
            Command::SceneSave {
                path: path.clone(),
                title: "Frog, cooler".into(),
            },
        );
        assert_eq!((outcome.changed, outcome.step), (false, None));
        assert!(!engine.unsaved());
        assert!(std::fs::read_to_string(&path)
            .expect("written")
            .contains("Frog, cooler"));
        let _ = std::fs::remove_file(&path);
    }
}
