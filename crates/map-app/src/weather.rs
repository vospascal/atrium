//! The weather: a state of the world, one for the whole map. How much of the sky is cloud and how hard it
//! rains. The clouds and their shadows are made from the cover and the wind (`clouds.rs`); the rain is
//! held and told to the shader and nothing draws it yet.
//!
//! It is held where the wind is held (`Screen`), changed by the `K` key, `--weather`, the `world` tool and
//! a scenario's `weather:` line. A clear sky is the default, and a clear sky draws what was drawn before
//! there was weather.

use std::fmt;

/// The most rain the map takes, in mm an hour: twice what counts as a violent shower (the WMO's limit of a
/// violent rain shower is 50 mm an hour).
pub const MAXIMUM_RAIN_MILLIMETRES_PER_HOUR: f64 = 100.0;

/// The eighths of the sky a cloud cover is said in (oktas).
pub const OKTAS: f64 = 8.0;

/// The covers the `K` key goes through, in oktas: clear, few, scattered, broken, overcast.
const KEY_OKTAS: [f64; 5] = [0.0, 2.0, 4.0, 6.0, 8.0];

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Weather {
    cover: f64,
    rain: f64,
}

impl Weather {
    /// `cover` is the share of the sky that is cloud (0 to 1), `rain` in mm an hour.
    pub fn new(cover: f64, rain: f64) -> Result<Weather, String> {
        if !(0.0..=1.0).contains(&cover) {
            return Err(format!(
                "a cloud cover is from 0 (clear) to 1 (overcast), not {cover}"
            ));
        }
        if !(0.0..=MAXIMUM_RAIN_MILLIMETRES_PER_HOUR).contains(&rain) {
            return Err(format!(
                "rain is from 0 to {MAXIMUM_RAIN_MILLIMETRES_PER_HOUR} mm an hour, not {rain}"
            ));
        }
        Ok(Weather { cover, rain })
    }

    /// `<cover>` or `<cover>,<rain in mm an hour>`, as `0.4` or `1,3`.
    pub fn parse(text: &str) -> Result<Weather, String> {
        let number = |part: &str| {
            part.trim()
                .parse::<f64>()
                .map_err(|_| format!("weather is <cloud cover>[,<rain mm an hour>], not `{text}`"))
        };
        match text.split_once(',') {
            Some((cover, rain)) => Weather::new(number(cover)?, number(rain)?),
            None => Weather::new(number(text)?, 0.0),
        }
    }

    pub fn cover(self) -> f64 {
        self.cover
    }

    pub fn rain(self) -> f64 {
        self.rain
    }

    /// Nothing of the weather is to be drawn.
    pub fn is_clear(self) -> bool {
        self.cover == 0.0 && self.rain == 0.0
    }

    /// What the `K` key does: the next cover of clear, few, scattered, broken and overcast, or the one
    /// before; the rain stays.
    pub fn stepped(self, back: bool) -> Weather {
        let oktas = self.cover * OKTAS;
        let next = if back {
            KEY_OKTAS
                .iter()
                .rev()
                .find(|held| **held < oktas - 0.01)
                .copied()
                .unwrap_or(OKTAS)
        } else {
            KEY_OKTAS
                .iter()
                .find(|held| **held > oktas + 0.01)
                .copied()
                .unwrap_or(0.0)
        };
        Weather {
            cover: next / OKTAS,
            rain: self.rain,
        }
    }
}

impl fmt::Display for Weather {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.cover == 0.0 {
            write!(formatter, "clear sky")?;
        } else {
            write!(formatter, "cloud {:.0}/8", self.cover * OKTAS)?;
        }
        if self.rain > 0.0 {
            write!(formatter, ", rain {:.1} mm/h", self.rain)?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_clear_sky_is_the_default() {
        assert!(Weather::default().is_clear());
        assert_eq!(Weather::default().to_string(), "clear sky");
    }

    #[test]
    fn a_weather_is_checked_and_read_from_the_command_line_form() {
        for wrong in [
            Weather::new(-0.1, 0.0),
            Weather::new(1.1, 0.0),
            Weather::new(0.5, -1.0),
            Weather::new(f64::NAN, 0.0),
            Weather::new(0.0, 101.0),
        ] {
            assert!(wrong.is_err());
        }
        assert_eq!(
            Weather::parse("0.5").unwrap(),
            Weather::new(0.5, 0.0).unwrap()
        );
        assert_eq!(
            Weather::parse(" 1 , 2.5 ").unwrap().to_string(),
            "cloud 8/8, rain 2.5 mm/h"
        );
        for wrong in ["", "cloudy", "0.5,", "2", "0.5,wet"] {
            assert!(Weather::parse(wrong).is_err(), "{wrong}");
        }
    }

    #[test]
    fn the_key_goes_round_the_covers_both_ways() {
        let mut weather = Weather::default();
        let mut seen = Vec::new();
        for _ in 0..5 {
            weather = weather.stepped(false);
            seen.push(weather.cover() * OKTAS);
        }
        assert_eq!(seen, [2.0, 4.0, 6.0, 8.0, 0.0]);
        assert_eq!(Weather::default().stepped(true).cover(), 1.0);
        let odd = Weather::new(0.3, 4.0).unwrap().stepped(true);
        assert_eq!((odd.cover(), odd.rain()), (0.25, 4.0));
    }
}
