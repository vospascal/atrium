//! The weather as it is heard at a place: the wind of the moment, its gusts at the times the drawing has them and
//! the cold air ahead of a shower with them, and the rain of the cell that is overhead. Pure: the weather's
//! state, what the wind has carried and the world's time in, `atrium-earshot`'s air out.

use atrium_earshot::Air;

use crate::carried::Carried;
use crate::daytime::Day;
use crate::gusts;
use crate::sun::Sun;
use crate::weather::{Quantity, Running, Showers};

/// The weather of a world at a moment, with all that says where its gusts and its showers are.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Sky {
    weather: Running,
    carried: Carried,
    /// The world's time, in seconds.
    seconds: f64,
}

impl Sky {
    pub(crate) fn new(weather: Running, carried: Carried, seconds: f64) -> Sky {
        Sky {
            weather,
            carried,
            seconds,
        }
    }

    /// The sky of a world that begins now, `days_since_storm` ago.
    pub(crate) fn at_the_start(weather: Running, days_since_storm: Option<u32>) -> Sky {
        let carried = Carried::since_the_start(weather.now().wind(), days_since_storm);
        Sky::new(weather, carried, 0.0)
    }

    pub(crate) fn weather(&self) -> &Running {
        &self.weather
    }

    /// How high the sun is over the horizon, in degrees.
    pub(crate) fn sun_degrees(&self) -> f64 {
        Sun::at(self.weather.moment().hour).elevation.to_degrees()
    }

    /// The world's time, in seconds.
    pub(crate) fn seconds(&self) -> f64 {
        self.seconds
    }

    /// The air at `at`, metres east and north.
    pub(crate) fn air(&self, at: (f64, f64)) -> Air {
        let place = [at.0, at.1];
        let weather = self.weather.now();
        let wind = weather.wind();
        let showers = Showers::of(weather, self.carried.clouds(self.seconds));
        let gustiness = weather.value(Quantity::Gustiness);
        let blows =
            wind.speed() * gusts::heard_round(&self.carried, self.seconds, place, gustiness);
        let (way, ahead) = (wind.towards(), showers.outflow_at(place));
        Air {
            wind_speed: wind.speed(),
            wind_from_degrees: wind.bearing_degrees(),
            wind_now: (way[0] * blows + ahead[0]).hypot(way[1] * blows + ahead[1]),
            rain: showers.rain_at([at.0, at.1, 0.0]),
        }
    }

    /// `seconds` go by where the listener is, and with them `hours` of the day, as in the window
    /// (`Screen::advance_day`).
    pub(crate) fn pass(
        &mut self,
        seconds: f64,
        hours: f64,
        at: (f64, f64),
        days_since_storm: Option<u32>,
    ) {
        self.seconds += seconds;
        if hours > 0.0 {
            let day = Day {
                playing: true,
                speed: 3600.0 * hours / seconds,
            };
            self.weather.pass(hours);
            self.carried = self.carried.clouds_ahead(day.clouds_in(seconds));
        }
        let wind = self.weather.now().wind();
        if wind != self.carried.wind() {
            self.carried = self
                .carried
                .changed(wind, days_since_storm, self.seconds, [at.0, at.1]);
        }
    }
}
