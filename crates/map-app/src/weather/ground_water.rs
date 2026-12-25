//! The water that rain leaves on the ground, at one place: what wets the surface, what stands in its hollows, and what
//! the leaves over it hold. In, the rain; out, what the soil takes and what the sun and the wind dry. All in mm.
//! Pure, and in closed form, so that a long step is as exact as many short ones while the rain is the same.

use super::chance::eased;
use super::state::sun_through;
use super::wetting::FILM_MILLIMETRES;
use super::{damp, Weather};
use crate::sun::Sun;

/// The most water that stands, as a mean over the ground, before the rest runs off: in the open, and in the ruts and
/// hoof marks of trodden ground. By eye.
pub const STANDING_MOST: f64 = 4.0;
pub const TRODDEN_MOST: f64 = 8.0;
/// Ground that wheels and hooves have packed takes water this many times slower (a wheeled clay soil against the same
/// not wheeled, 4 to 5 times).
const PACKED: f64 = 4.5;
/// Water in a hollow is out of most of the wind: it dries at this share of open water's rate. By eye.
const IN_A_HOLLOW: f64 = 0.6;
/// What a crown in leaf holds before it drips, in mm (measured canopy storages are some 1 to 3 mm).
pub const CROWN_MOST: f64 = 1.0;
/// How long a crown goes on dripping after the rain, in hours: what it holds over `CROWN_KEEPS` of its most falls by
/// 1/e in this. By eye.
const DRIPS_HOURS: f64 = 0.25;
const CROWN_KEEPS: f64 = 0.7;
/// The share of the last byte that says how wet it is under a crown (`WET_UNDER` in `shower.wgsl`).
pub const UNDER_WET: f64 = 0.6;

/// The water at one place, in mm: each from 0 to its most.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct GroundWater {
    /// What darkens the surface, up to `FILM_MILLIMETRES`.
    pub film: f32,
    /// What stands on ground as its soil is.
    pub standing: f32,
    /// What stands on it where it is trodden.
    pub trodden: f32,
    /// What a crown over it holds.
    pub crown: f32,
    /// What darkens the surface under a crown.
    pub under: f32,
}

impl GroundWater {
    /// `hours` later under `rain` mm an hour, on ground that takes `drains` mm an hour, while open water dries at
    /// `dries` mm an hour.
    pub fn after(self, hours: f64, rain: f64, drains: f64, dries: f64) -> GroundWater {
        let kept = |held: f32, gains: f64, most: f64| {
            (f64::from(held) + gains * hours).clamp(0.0, most) as f32
        };
        let mut crown = kept(self.crown, rain - dries, CROWN_MOST);
        let keeps = (CROWN_KEEPS * CROWN_MOST) as f32;
        if rain == 0.0 && crown > keeps {
            crown = keeps + (crown - keeps) * (-hours / DRIPS_HOURS).exp() as f32;
        }
        // under a crown only what drips, and no sun or wind to speak of
        let dripped = 0.5 * (self.drips() + GroundWater { crown, ..self }.drips());
        GroundWater {
            film: kept(self.film, rain - dries, FILM_MILLIMETRES),
            standing: kept(
                self.standing,
                rain - drains - IN_A_HOLLOW * dries,
                STANDING_MOST,
            ),
            trodden: kept(
                self.trodden,
                rain - drains / PACKED - IN_A_HOLLOW * dries,
                TRODDEN_MOST,
            ),
            crown,
            under: kept(self.under, rain * dripped - 0.5 * dries, FILM_MILLIMETRES),
        }
    }

    pub fn is_dry(&self) -> bool {
        *self == GroundWater::default()
    }

    /// How much of the rain comes through a crown here, 0 while its leaves take it to 1: it drips.
    pub fn drips(&self) -> f64 {
        eased(CROWN_KEEPS, 0.95, f64::from(self.crown) / CROWN_MOST)
    }

    /// Each as a share of its most, 0 to 255 (`Rgba8Unorm`): the film, what stands on the soil and where it is trodden,
    /// and under a crown first how wet it is, up to `UNDER_WET`, and on from there how much drips on it: it does so
    /// only where it is wet.
    pub fn bytes(&self) -> [u8; 4] {
        let under = f64::from(self.under) / FILM_MILLIMETRES;
        let under = if under < 1.0 {
            UNDER_WET * under
        } else {
            UNDER_WET + (1.0 - UNDER_WET) * self.drips()
        };
        [
            f64::from(self.film) / FILM_MILLIMETRES,
            f64::from(self.standing) / STANDING_MOST,
            f64::from(self.trodden) / TRODDEN_MOST,
            under,
        ]
        .map(|share| (share * 255.0).round() as u8)
    }
}

/// How fast open water dries at `hour` of the day in this weather, in mm an hour: Penman's equation in Shuttleworth's
/// units (1993), with the sun's own height, the share of its light the clouds let through, and the longwave light the
/// ground loses to a clear sky. Never under 0: what the night brings is dew, which has a rule of its own.
pub fn dries(weather: &Weather, hour: f64) -> f64 {
    // the sun's light on level ground under a clear sky (Haurwitz 1945), and what the land keeps of it
    const CLEAR_WATTS: f64 = 1098.0;
    const KEPT: f64 = 0.77;
    const LOST_TO_A_CLEAR_SKY_WATTS: f64 = 80.0;
    const MEGAJOULES_A_DAY: f64 = 0.0864;
    const PSYCHROMETRIC: f64 = 0.066;
    let sine = Sun::at(hour).direction()[2];
    let through = sun_through(weather.sky_cover());
    let sun = if sine > 0.0 {
        CLEAR_WATTS * sine * (-0.057 / sine).exp() * through
    } else {
        0.0
    };
    let net = (KEPT * sun - LOST_TO_A_CLEAR_SKY_WATTS * through).max(0.0) * MEGAJOULES_A_DAY;
    let temperature = weather.temperature();
    // kPa, and kPa a degree
    let saturated = damp::saturation(temperature) / 10.0;
    let steeper = 4098.0 * saturated / (temperature + 237.3).powi(2);
    let lacking = saturated * (1.0 - weather.humidity());
    let blows = 6.43 * (1.0 + 0.536 * weather.wind().speed()) * lacking;
    let latent = 2.501 - 0.002361 * temperature;
    (steeper * net + PSYCHROMETRIC * blows) / (latent * (steeper + PSYCHROMETRIC)) / 24.0
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::weather::Pins;

    const PASTURE: f64 = 7.0;

    fn sunny() -> f64 {
        let day = Pins::parse("temperature=18,humidity=0.55,wind_speed=6").unwrap();
        dries(&day.still(), 13.0)
    }

    #[test]
    fn water_dries_as_was_measured_fastest_in_sun_and_wind() {
        let sunny = sunny();
        println!("a sunny windy noon dries {sunny:.2} mm an hour");
        // a clear summer's day evaporates some 5 to 7 mm, most of it round noon
        assert!((0.5..0.9).contains(&sunny), "{sunny}");
        let of = |text: &str, hour| dries(&Pins::parse(text).unwrap().still(), hour);
        let still = of("temperature=18,humidity=0.55,wind_speed=1", 13.0);
        let grey = of(
            "temperature=18,humidity=0.55,wind_speed=6,cloud_cover=1",
            13.0,
        );
        let night = of("temperature=12,humidity=0.95,wind_speed=1", 0.0);
        assert!(still < sunny && grey < 0.6 * sunny, "{still} {grey}");
        assert!((0.0..0.05).contains(&night), "{night}");
    }

    #[test]
    fn a_clay_track_holds_its_puddles_when_the_pasture_beside_it_is_dry() {
        // twenty minutes of a shower's core, then sun and wind
        let mut water = GroundWater::default().after(1.0 / 3.0, 25.0, PASTURE, 0.1);
        assert!(water.trodden > 5.0 && water.standing > 3.0, "{water:?}");
        water = water.after(2.0, 0.0, PASTURE, sunny());
        assert_eq!((water.film, water.standing), (0.0, 0.0));
        assert!(water.trodden > 2.0, "{water:?}");
        // and after 22 more such hours everything is dry, on bare rock too
        for drains in [0.0, 1.0, PASTURE] {
            let full = GroundWater::default().after(10.0, 60.0, drains, 0.0);
            assert!(!full.is_dry());
            let after = full.after(22.0, 0.0, drains, sunny());
            assert!(after.is_dry(), "{drains}: {after:?}");
        }
    }

    #[test]
    fn sand_holds_none_and_a_crown_drips_only_when_it_is_full() {
        let sand = GroundWater::default().after(0.5, 60.0, 300.0, 0.0);
        assert_eq!((sand.standing, sand.trodden), (0.0, 0.0));
        let first = GroundWater::default().after(0.05, 8.0, PASTURE, 0.0);
        assert_eq!(first.drips(), 0.0);
        let hour = first.after(1.0, 8.0, PASTURE, 0.0);
        assert_eq!(hour.drips(), 1.0);
        assert!(first.under == 0.0 && first.film > 0.3 && f64::from(hour.under) > 0.39);
        assert!(hour.after(1.0, 0.0, PASTURE, 0.1).drips() < 0.3);
    }

    #[test]
    fn the_water_stays_between_nothing_and_its_most() {
        let mut water = GroundWater::default();
        for step in 0..5000 {
            let rain = if step % 7 < 2 {
                f64::from(step % 53)
            } else {
                0.0
            };
            water = water.after(
                0.05,
                rain,
                f64::from(step % 11),
                0.01 * f64::from(step % 60),
            );
            for (held, most) in [
                (water.film, FILM_MILLIMETRES),
                (water.standing, STANDING_MOST),
                (water.trodden, TRODDEN_MOST),
                (water.crown, CROWN_MOST),
                (water.under, FILM_MILLIMETRES),
            ] {
                assert!((0.0..=most as f32).contains(&held));
            }
        }
    }
}
