//! The scene's weather: its story, the band of each condition, and the
//! conditions at any moment.

use atrium::config::SceneConfig;
use atrium::plan::Condition;

use super::Engine;
use crate::api::{Band, Conditions, EngineError, Weather};

/// The most moments one `conditions` call returns.
const MAX_CONDITION_STEPS: u32 = 2048;

#[uniffi::export]
impl Engine {
    /// The scene's weather: its story and the band of each condition.
    /// Nothing for a listening session, which runs no weather.
    pub fn weather(&self) -> Option<Weather> {
        let weather = self.planner().weather()?;
        let band = |condition| {
            let (low, high) = weather.band(condition);
            Band { low, high }
        };
        Some(Weather {
            story: weather.story.into(),
            wind: band(Condition::Wind),
            rain: band(Condition::Rain),
            storm: band(Condition::Storm),
            daylight: band(Condition::Daylight),
            wind_from: weather.wind_from(),
        })
    }

    /// The conditions from `from` to `to` seconds around now (negative is
    /// the past), at `steps` evenly spaced moments. The weather is a pure
    /// function of time, so the past is what was, and the future what will be
    /// unless the weather is changed.
    pub fn conditions(&self, from: f32, to: f32, steps: u32) -> Vec<Conditions> {
        let steps = steps.clamp(1, MAX_CONDITION_STEPS);
        (0..steps)
            .map(|step| {
                let along = if steps == 1 {
                    0.0
                } else {
                    step as f32 / (steps - 1) as f32
                };
                self.planner()
                    .conditions((from + (to - from) * along) as f64)
                    .into()
            })
            .collect()
    }

    /// How many times as fast as the scene the weather runs: 1 until
    /// `Command::SceneWeatherSpeed` changes it.
    pub fn weather_speed(&self) -> f32 {
        self.planner().weather_speed() as f32
    }
}

impl Engine {
    /// Let the weather `document` runs move the conditions from now on: its
    /// story, a calm day for a nature scene without one, and none for a
    /// listening session.
    pub(crate) fn play_weather(&self, document: &SceneConfig) -> Result<(), EngineError> {
        let weather = document
            .weather_story(self.planner().seed())
            .map_err(|error| EngineError::Scene(error.to_string()))?;
        self.planner().set_weather(weather);
        Ok(())
    }
}
