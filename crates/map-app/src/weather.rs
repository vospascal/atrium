//! The weather: a state of the world, one for the whole map. How much of the sky is cloud and how hard it
//! rains, and how wet the land is from it. The clouds and their shadows are made from the cover and the wind
//! (`clouds.rs`), the falling rain is `rain.rs`'s and what it does to water and land `wet.wgsl`'s.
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

/// Under rain at least this much of the sky is cloud, nearly all of it, and this much more for each mm an hour of
/// rain, all of it from 2.5 mm an hour, where rain is no longer light. A rule of the map, by eye: drizzle and
/// rain come from a closed or nearly closed layer of cloud, and a bright sky over them looked wrong.
const COVER_UNDER_RAIN: f64 = 0.96;
const COVER_PER_MILLIMETRE: f64 = 0.016;
/// The share of a clear sky's light that reaches the ground under an overcast one (Kasten and Czeplak 1980,
/// 1 - 0.75 (N/8)^3.4 at 8 oktas).
const OVERCAST_LIGHT: f64 = 0.25;
/// The rain, in mm an hour, up to which it is as light as rain gets, and from which it is a downpour.
const DRIZZLE_MILLIMETRES_PER_HOUR: f64 = 0.5;
const DOWNPOUR_MILLIMETRES_PER_HOUR: f64 = 30.0;
/// The share of a clear sky's light under the thin layer a drizzle falls from, a bright grey day, and under
/// the deep cloud of a downpour. By eye, for a light map: lighter than the measured mean of an overcast sky
/// but for the downpour.
const DRIZZLE_LIGHT: f64 = 0.6;
const DOWNPOUR_LIGHT: f64 = 0.28;
/// How wet drizzle makes the land of what a downpour does: it dries nearly as fast as it falls. By eye.
const DRIZZLE_WETNESS: f64 = 0.3;
/// The water a surface holds before it is as dark as it gets, in mm: porous surfaces darken at a few tenths of
/// a millimetre. By eye.
const FILM_MILLIMETRES: f64 = 0.4;
/// How fast a wet surface dries in the open, in mm an hour: of the order of a temperate day's evaporation (some
/// millimetres a day), so wet ground is dry again in about two hours. By eye.
const DRYING_MILLIMETRES_PER_HOUR: f64 = 0.2;

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Weather {
    cover: f64,
    rain: f64,
    wetness: f64,
}

impl Weather {
    /// `cover` is the share of the sky that is cloud (0 to 1), `rain` in mm an hour. The land is as wet as
    /// this rain makes it when it has rained long: a little in drizzle, wet through in a downpour, dry with
    /// none.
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
        let wetness = settled_wetness(rain);
        Ok(Weather {
            cover,
            rain,
            wetness,
        })
    }

    /// The same weather with the land this wet (0 dry to 1 as wet as it gets).
    pub fn with_wetness(self, wetness: f64) -> Result<Weather, String> {
        if !(0.0..=1.0).contains(&wetness) {
            return Err(format!("wetness is from 0 (dry) to 1, not {wetness}"));
        }
        Ok(Weather { wetness, ..self })
    }

    /// The weather `hours` on, with the same sky and rain: the land fills with water while it rains, faster
    /// the harder it rains, as far as that rain wets it, and dries while it is wetter than that.
    pub fn after(self, hours: f64) -> Weather {
        let hours = hours.max(0.0);
        let settled = settled_wetness(self.rain);
        let wetness = if self.wetness < settled {
            settled - (settled - self.wetness) * (-self.rain * hours / FILM_MILLIMETRES).exp()
        } else {
            (self.wetness - DRYING_MILLIMETRES_PER_HOUR * hours / FILM_MILLIMETRES).max(settled)
        };
        Weather { wetness, ..self }
    }

    /// `<cover>[,<rain in mm an hour>[,<wetness>]]`, as `0.4`, `1,3` or `0,0,0.8` (wet after rain).
    pub fn parse(text: &str) -> Result<Weather, String> {
        let number = |part: &str| {
            part.trim().parse::<f64>().map_err(|_| {
                format!("weather is <cloud cover>[,<rain mm an hour>[,<wetness>]], not `{text}`")
            })
        };
        let mut parts = text.split(',');
        let cover = number(parts.next().unwrap_or_default())?;
        let rain = parts.next().map(number).transpose()?.unwrap_or(0.0);
        let weather = Weather::new(cover, rain)?;
        match (parts.next(), parts.next()) {
            (None, _) => Ok(weather),
            (Some(wetness), None) => weather.with_wetness(number(wetness)?),
            _ => Err(format!("weather has at most three numbers, not `{text}`")),
        }
    }

    pub fn cover(self) -> f64 {
        self.cover
    }

    pub fn rain(self) -> f64 {
        self.rain
    }

    pub fn wetness(self) -> f64 {
        self.wetness
    }

    /// The share of the sky that is cloud as it is seen: the cover asked for, or what the rain needs if that
    /// is more.
    pub fn sky_cover(self) -> f64 {
        if self.rain == 0.0 {
            return self.cover;
        }
        let needed = (COVER_UNDER_RAIN + COVER_PER_MILLIMETRE * self.rain).min(1.0);
        self.cover.max(needed)
    }

    /// The share of a clear sky's light that reaches the ground where the sky is overcast: the measured mean
    /// without rain, and under rain the lighter the less it rains.
    pub fn overcast_light(self) -> f64 {
        if self.rain == 0.0 {
            return OVERCAST_LIGHT;
        }
        DRIZZLE_LIGHT + (DOWNPOUR_LIGHT - DRIZZLE_LIGHT) * heaviness(self.rain)
    }

    /// How heavy the clouds of an overcast sky look, 0 to 1: full without rain (the look that sky has) and
    /// in a downpour, less the lighter the rain.
    pub fn cloud_heaviness(self) -> f64 {
        if self.rain == 0.0 {
            1.0
        } else {
            settled_wetness(self.rain)
        }
    }

    /// Nothing of the weather is to be drawn.
    pub fn is_clear(self) -> bool {
        self.cover == 0.0 && self.rain == 0.0 && self.wetness == 0.0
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
            ..self
        }
    }
}

/// Where `rain` mm an hour lies from drizzle (0) to a downpour (1), by the logarithm: each doubling of the
/// rain is one step.
fn heaviness(rain: f64) -> f64 {
    let whole = (DOWNPOUR_MILLIMETRES_PER_HOUR / DRIZZLE_MILLIMETRES_PER_HOUR).ln();
    ((rain / DRIZZLE_MILLIMETRES_PER_HOUR).ln() / whole).clamp(0.0, 1.0)
}

/// How wet the land is when `rain` has fallen long.
fn settled_wetness(rain: f64) -> f64 {
    if rain <= 0.0 {
        0.0
    } else {
        DRIZZLE_WETNESS + (1.0 - DRIZZLE_WETNESS) * heaviness(rain)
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
        if (self.wetness - settled_wetness(self.rain)).abs() >= 0.005 {
            write!(formatter, ", ground {:.0} % wet", 100.0 * self.wetness)?;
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
    fn rain_closes_the_sky_and_no_rain_leaves_it_as_asked() {
        assert_eq!(Weather::new(0.2, 0.0).unwrap().sky_cover(), 0.2);
        assert!((Weather::new(0.0, 0.3).unwrap().sky_cover() - 0.9648).abs() < 1e-9);
        assert_eq!(Weather::new(0.0, 8.0).unwrap().sky_cover(), 1.0);
        assert_eq!(Weather::new(0.99, 0.3).unwrap().sky_cover(), 0.99);
    }

    #[test]
    fn the_land_gets_wet_in_rain_and_dries_after_it() {
        let dry = Weather::new(0.0, 30.0).unwrap().with_wetness(0.0).unwrap();
        // a minute or two of a downpour darken it most of the way
        assert!(dry.after(0.03).wetness() > 0.8);
        let halves = dry.after(0.005).after(0.005).wetness();
        assert!((halves - dry.after(0.01).wetness()).abs() < 1e-12);
        let after = Weather::new(0.0, 0.0).unwrap().with_wetness(1.0).unwrap();
        assert!((after.after(1.0).wetness() - 0.5).abs() < 1e-9);
        assert_eq!(after.after(3.0).wetness(), 0.0);
    }

    #[test]
    fn drizzle_leaves_the_day_light_and_a_downpour_darkens_it() {
        let [drizzle, rain, downpour] =
            [0.5, 4.0, 30.0].map(|rain| Weather::new(1.0, rain).unwrap());
        assert!(drizzle.overcast_light() > rain.overcast_light());
        assert!(rain.overcast_light() > downpour.overcast_light());
        assert!(drizzle.wetness() < rain.wetness() && rain.wetness() < downpour.wetness());
        assert_eq!(downpour.wetness(), 1.0);
        // without rain an overcast sky is as it was
        assert_eq!(Weather::new(1.0, 0.0).unwrap().overcast_light(), 0.25);
        // after a downpour drizzle lets the land dry to what drizzle keeps wet
        let easing = drizzle.with_wetness(1.0).unwrap().after(10.0);
        assert_eq!(easing.wetness(), drizzle.wetness());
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
        assert_eq!(Weather::parse("0,0,0.8").unwrap().wetness(), 0.8);
        assert_eq!(Weather::parse("1,30").unwrap().wetness(), 1.0);
        for wrong in ["", "cloudy", "0.5,", "2", "0.5,wet", "0,1,2", "0,0,0,0"] {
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
