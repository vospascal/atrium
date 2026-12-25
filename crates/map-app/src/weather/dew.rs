//! The dew on the grass: it falls on a clear calm night while the grass is colder than the air's dew point, and
//! the sun takes it off in the morning.

use super::state::{sun_through, Weather};
use super::wetting::FILM_MILLIMETRES;

/// How much colder than the air at 2 m grass gets under a clear sky in a calm, in degrees. By eye: "several
/// degrees" is what the texts say.
const COLDER_BY: f64 = 5.0;
/// From this share of the sky covered, and in a wind of this many m/s, grass is no colder than the air.
pub(super) const NONE_FROM_COVER: f64 = 0.8;
pub(super) const NONE_FROM_WIND: f64 = 4.0;
/// How many mm an hour fall for each degree the grass is under the dew point. By eye, so that a good night
/// gives the 0.1 to 0.3 mm that is measured on Dutch grass.
const FALLS_PER_DEGREE: f64 = 0.014;
/// The light of the highest sun on the ground, W/m2; the share of it that dries; what the ground radiates away; and
/// the W/m2 that dry 1 mm an hour (the heat that evaporates water, 2.45 MJ a kg). Round textbook figures.
const SUNLIGHT: f64 = 1000.0;
const SUN_DRIES: f64 = 0.6;
const RADIATED: f64 = 60.0;
const WATTS_PER_MILLIMETRE: f64 = 680.0;

/// The dew `hours` later, from `dew` mm, in this weather with the sun `elevation` radians high.
pub(super) fn after(dew: f64, weather: &Weather, elevation: f64, hours: f64) -> f64 {
    let grown = if elevation < 0.0 {
        dew + falling(weather) * hours
    } else {
        dew - drying(weather.cover(), elevation) * hours
    };
    // rain washes it off, and the ground is then wet by the rain
    let washed = grown * (-weather.rain() * hours / FILM_MILLIMETRES).exp();
    washed.clamp(0.0, super::Quantity::Dew.range()[1])
}

/// The mm an hour that fall by night.
fn falling(weather: &Weather) -> f64 {
    let clear = (1.0 - weather.cover() / NONE_FROM_COVER).max(0.0);
    let calm = (1.0 - weather.wind().speed() / NONE_FROM_WIND).max(0.0);
    let under = COLDER_BY * clear * calm - weather.spread();
    FALLS_PER_DEGREE * under.max(0.0)
}

/// The mm an hour the sun dries.
fn drying(cover: f64, elevation: f64) -> f64 {
    let warmed = SUN_DRIES * SUNLIGHT * elevation.sin().max(0.0) * sun_through(cover);
    (warmed - RADIATED).max(0.0) / WATTS_PER_MILLIMETRE
}
