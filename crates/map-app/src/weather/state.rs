//! The weather at a moment: all its values together, and what the drawing asks of them.

use std::fmt;

use super::chance::eased;
use super::thunderstorm::{Thunderstorm, A_USUAL_MAP};
use super::wetting::{heaviness, settled};
use super::{damp, sight, Pins, Quantity};
use crate::geometry::MetreRect;
use crate::wind::Wind;

/// The eighths of the sky a cloud cover is said in (oktas).
pub const OKTAS: f64 = 8.0;

/// The covers the `K` key goes through, in oktas: clear, few, scattered, broken, overcast.
const KEY_OKTAS: [f64; 5] = [0.0, 2.0, 4.0, 6.0, 8.0];

/// Under rain all of the sky is cloud: drizzle falls from stratus, a "generally grey cloud layer with a fairly uniform
/// base", and rain from nimbostratus, "thick enough throughout to blot out the Sun" (WMO, International Cloud Atlas).
/// At 0.96, as it once was for a drizzle, the gaps and thin places left showed low in a walk's sky as bright streaks.
const COVER_UNDER_RAIN: f64 = 1.0;
/// From this cover on the clouds go over into one even layer, which they are at 1. By eye.
const LAYER_FROM: f64 = 0.96;
/// What rain does to the sky and its light comes in over the first of it, in mm an hour, so that neither jumps
/// as it begins to rain. By eye.
const RAIN_TELLS_FROM: f64 = 0.2;
/// The share of a clear sky's light that reaches the ground under an overcast one (Kasten and Czeplak 1980,
/// 1 - 0.75 (N/8)^3.4 at 8 oktas).
const OVERCAST_LIGHT: f64 = 0.25;
const OVERCAST_POWER: f64 = 3.4;
/// The share of a clear sky's light under the thin layer a drizzle falls from, a bright grey day, and under
/// the deep cloud of a downpour. By eye, for a light map: lighter than the measured mean of an overcast sky
/// but for the downpour.
const DRIZZLE_LIGHT: f64 = 0.6;
const DOWNPOUR_LIGHT: f64 = 0.28;
/// A moderate rain, in mm an hour.
const MODERATE_RAIN: f64 = 4.0;

/// The share of a clear sky's light that comes through a `cover` of cloud (Kasten and Czeplak).
pub(super) fn sun_through(cover: f64) -> f64 {
    1.0 - (1.0 - OVERCAST_LIGHT) * cover.powf(OVERCAST_POWER)
}

/// The weather at a moment. Each value lies in its range (`Quantity::range`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Weather {
    values: [f64; Quantity::COUNT],
    /// The ground of the map it is over: a storm's rain is there from its first corner to its last.
    over: MetreRect,
}

impl Default for Weather {
    /// The plain day: a clear sky, a light breeze and dry air.
    fn default() -> Weather {
        Weather {
            values: Quantity::ALL.map(Quantity::plain),
            over: A_USUAL_MAP,
        }
    }
}

impl Weather {
    /// The plain day over the ground of a map.
    pub(super) fn plain_over(over: MetreRect) -> Weather {
        Weather {
            over,
            ..Weather::default()
        }
    }

    /// The ground of the map it is over.
    pub(super) fn over(&self) -> MetreRect {
        self.over
    }

    /// The plain day with a thunderstorm so heavy, so far off and from there.
    #[cfg(test)]
    pub(super) fn of_storm(strength: f64, front: f64, from: f64) -> Weather {
        let pins = format!("thunder={strength},storm_front={front},storm_from={from}");
        Pins::parse(&pins).unwrap().still()
    }

    /// The plain day with `cover` of cloud and `rain` mm an hour.
    #[cfg(test)]
    pub fn of_sky(cover: f64, rain: f64) -> Weather {
        Pins::parse_sky(&format!("{cover},{rain}")).unwrap().still()
    }

    pub(super) fn set(&mut self, quantity: Quantity, value: f64) {
        self.values[quantity as usize] = value;
    }

    pub fn value(&self, quantity: Quantity) -> f64 {
        self.values[quantity as usize]
    }

    /// The wind at 10 m.
    pub fn wind(&self) -> Wind {
        Wind::new(
            self.value(Quantity::WindSpeed),
            self.value(Quantity::WindFrom),
        )
        .unwrap_or_default()
    }

    pub fn cover(&self) -> f64 {
        self.value(Quantity::CloudCover)
    }

    /// The height of the clouds' base over the water, in metres.
    pub fn cloud_base(&self) -> f64 {
        self.value(Quantity::CloudBase)
    }

    pub fn rain(&self) -> f64 {
        self.value(Quantity::Rain)
    }

    pub fn wetness(&self) -> f64 {
        self.value(Quantity::Wetness)
    }

    /// The air's temperature, in degrees Celsius.
    pub fn temperature(&self) -> f64 {
        self.value(Quantity::Temperature)
    }

    /// The air's relative humidity, 0 to 1.
    pub fn humidity(&self) -> f64 {
        self.value(Quantity::Humidity)
    }

    /// The temperature the air would have to cool to for its water to come out of it.
    pub fn dew_point(&self) -> f64 {
        damp::dew_point(self.temperature(), self.humidity())
    }

    /// How many degrees the air is over its dew point.
    pub fn spread(&self) -> f64 {
        (self.temperature() - self.dew_point()).max(0.0)
    }

    /// How far one sees near the ground, in metres.
    pub fn visibility(&self) -> f64 {
        self.value(Quantity::Visibility)
    }

    /// How high the fog stands over the ground, in metres: 0 with none.
    pub fn fog_depth(&self) -> f64 {
        self.value(Quantity::FogDepth)
    }

    /// What the fog itself takes out of the light a metre (Koschmieder, from the visibility): 0 with none.
    pub fn fog_extinction(&self) -> f64 {
        if self.fog_depth() > 0.0 {
            sight::of_the_fog(self.visibility(), self.humidity(), self.rain())
        } else {
            0.0
        }
    }

    /// What the air takes out of the light a metre that is neither the fog's nor the rain's: its damp.
    pub fn haze_extinction(&self) -> f64 {
        sight::of_the_haze(self.visibility(), self.rain(), self.fog_extinction())
    }

    /// The dew on the grass in the sun, in mm of water.
    pub fn dew(&self) -> f64 {
        self.value(Quantity::Dew)
    }

    /// The dew on grass in shadow, in mm of water.
    pub fn shade_dew(&self) -> f64 {
        self.value(Quantity::ShadeDew)
    }

    /// The rain the light of an overcast sky is told by, in mm an hour: a thunderstorm darkens only what it is over, by
    /// itself (`CloudWords`), so of its rain no more than a moderate one's counts.
    fn rain_of_the_sky(&self) -> f64 {
        let storm = Thunderstorm::of(self).map_or(0.0, |storm| storm.rain());
        self.rain() - (storm - MODERATE_RAIN).max(0.0).min(self.rain())
    }

    /// How much of what rain does to the sky it does already, 0 to 1.
    fn rain_tells(&self) -> f64 {
        eased(0.0, RAIN_TELLS_FROM, self.rain())
    }

    /// The share of the sky that is cloud as it is seen: the cover there is, or what the rain needs if that
    /// is more.
    pub fn sky_cover(&self) -> f64 {
        self.cover().max(COVER_UNDER_RAIN * self.rain_tells())
    }

    /// How far the sky is one even layer of cloud from horizon to horizon, 0 to 1: not on a showery day, whose rain
    /// has gaps between, nor under a thunderstorm, past whose cloud one sees the sky.
    pub fn one_layer(&self) -> f64 {
        self.beside_a_storm() * eased(LAYER_FROM, 1.0, self.cover_between_cells())
    }

    /// The share of a clear sky's light that reaches the ground where the sky is overcast: the measured mean
    /// without rain, and under rain the lighter the less it rains.
    pub fn overcast_light(&self) -> f64 {
        let raining =
            DRIZZLE_LIGHT + (DOWNPOUR_LIGHT - DRIZZLE_LIGHT) * heaviness(self.rain_of_the_sky());
        OVERCAST_LIGHT + (raining - OVERCAST_LIGHT) * self.rain_tells()
    }

    /// How heavy the clouds of an overcast sky look, 0 to 1: full without rain (the look that sky has) and
    /// in a downpour, less the lighter the rain.
    pub fn cloud_heaviness(&self) -> f64 {
        1.0 + (settled(self.rain_of_the_sky()) - 1.0) * self.rain_tells()
    }

    /// What must be held besides its wind, its sky and its wetness for a still to be this weather (`Pins::still`): the
    /// values that differ.
    pub fn others_held(&self) -> Pins {
        let said = [
            Quantity::WindSpeed,
            Quantity::WindFrom,
            Quantity::CloudCover,
            Quantity::Rain,
            Quantity::Wetness,
        ];
        let mut all = Pins::default();
        let mut others = Pins::default();
        // the ones the rest follows from come first (`Quantity::ALL`)
        for quantity in said.into_iter().chain(Quantity::ALL) {
            let value = self.value(quantity);
            if all.still_over(self.over).value(quantity) != value {
                all.hold(quantity, value);
                if !said.contains(&quantity) {
                    others.hold(quantity, value);
                }
            }
        }
        others
    }

    /// The same with dry ground: where each place has its own water (`wet_ground`), the one number says nothing.
    pub fn with_dry_ground(mut self) -> Weather {
        self.set(Quantity::Wetness, 0.0);
        self
    }

    /// Nothing of the weather is to be drawn.
    pub fn is_clear(&self) -> bool {
        self.cover() == 0.0 && self.rain() == 0.0 && self.wetness() == 0.0
    }

    /// The cover the `K` key goes to: the next of clear, few, scattered, broken and overcast, or the one before.
    pub fn next_cover(&self, back: bool) -> f64 {
        let oktas = self.cover() * OKTAS;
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
        next / OKTAS
    }
}

impl fmt::Display for Weather {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.cover() == 0.0 {
            write!(formatter, "clear sky")?;
        } else {
            write!(formatter, "cloud {:.0}/8", self.cover() * OKTAS)?;
        }
        if self.rain() > 0.0 {
            write!(formatter, ", rain {:.1} mm/h", self.rain())?;
        }
        if self.value(Quantity::Thunder) >= 0.01 {
            write!(formatter, ", {}", super::forecast::storm(self))?;
        }
        if (self.wetness() - settled(self.rain())).abs() >= 0.005 {
            write!(formatter, ", ground {:.0} % wet", 100.0 * self.wetness())?;
        }
        if self.fog_extinction() > 0.0 && self.visibility() < 1000.0 {
            write!(formatter, ", fog, one sees {:.0} m", self.visibility())?;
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
        assert_eq!(Weather::default().wind(), Wind::default());
        assert_eq!(Weather::of_sky(0.0, 0.0), Weather::default());
        assert_eq!(Weather::default().fog_extinction(), 0.0);
    }

    #[test]
    fn rain_closes_the_sky_and_no_rain_leaves_it_as_asked() {
        assert_eq!(Weather::of_sky(0.2, 0.0).sky_cover(), 0.2);
        assert_eq!(Weather::of_sky(0.0, 0.3).sky_cover(), 1.0);
        assert_eq!(Weather::of_sky(0.0, 8.0).sky_cover(), 1.0);
        assert!(Weather::of_sky(0.0, 0.1).sky_cover() < 1.0);
    }

    #[test]
    fn drizzle_leaves_the_day_light_and_a_downpour_darkens_it() {
        let [drizzle, rain, downpour] = [0.5, 4.0, 30.0].map(|rain| Weather::of_sky(1.0, rain));
        assert_eq!(drizzle.overcast_light(), 0.6);
        assert!(drizzle.overcast_light() > rain.overcast_light());
        assert!(rain.overcast_light() > downpour.overcast_light());
        assert!(drizzle.wetness() < rain.wetness() && rain.wetness() < downpour.wetness());
        assert_eq!(downpour.wetness(), 1.0);
        // without rain an overcast sky is as it was
        assert_eq!(Weather::of_sky(1.0, 0.0).overcast_light(), 0.25);
    }

    #[test]
    fn the_first_drops_change_neither_the_sky_nor_its_light_at_once() {
        let told = |rain: f64| {
            let weather = Weather::of_sky(0.5, rain);
            [
                weather.sky_cover(),
                weather.overcast_light(),
                weather.cloud_heaviness(),
            ]
        };
        for step in 0..100 {
            let [now, next] = [0, 1].map(|more| told(0.01 * f64::from(step + more)));
            for (now, next) in now.into_iter().zip(next) {
                assert!((now - next).abs() < 0.1, "{step}: {now} {next}");
            }
        }
    }

    #[test]
    fn the_key_goes_round_the_covers_both_ways() {
        let mut cover = 0.0;
        let mut seen = Vec::new();
        for _ in 0..5 {
            cover = Weather::of_sky(cover, 0.0).next_cover(false);
            seen.push(cover * OKTAS);
        }
        assert_eq!(seen, [2.0, 4.0, 6.0, 8.0, 0.0]);
        assert_eq!(Weather::default().next_cover(true), 1.0);
        assert_eq!(Weather::of_sky(0.3, 4.0).next_cover(true), 0.25);
    }
}
