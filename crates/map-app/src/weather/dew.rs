//! The dew on the grass: it falls on a clear calm night, while the grass, which radiates to the sky, is colder than
//! the air's dew point, and the sun and the dry morning air take it off.

use super::state::{sun_through, Weather};
use super::wetting::FILM_MILLIMETRES;

/// How much colder than the air at 1.5 m grass gets under a clear sky in a calm, in degrees: by eye, within the 1 to 6
/// that searches give for the grass minimum (README, "Morning dew").
const COLDER_BY: f64 = 5.0;
/// From this share of the sky covered, and in a wind of this many m/s, grass is no colder than the air; up to
/// `CALM_BELOW` the wind takes nothing from its cooling. By eye.
pub(super) const NONE_FROM_COVER: f64 = 0.8;
pub(super) const NONE_FROM_WIND: f64 = 4.0;
const CALM_BELOW: f64 = 1.5;
/// How many mm an hour fall for each degree the grass is under the dew point, and the most: what the net radiation
/// of a clear night can condense. Set (by eye) so that a clear calm night gives the 0.1 to 0.3 mm measured on grass.
const FALLS_PER_DEGREE: f64 = 0.016;
const MOST_AN_HOUR: f64 = 0.045;
/// The light of the highest sun on the ground, W/m2; the share of it that dries; what the ground radiates away; and
/// the W/m2 that dry 1 mm an hour (the heat that evaporates water, 2.45 MJ a kg). Round textbook figures.
const SUNLIGHT: f64 = 1000.0;
const SUN_DRIES: f64 = 0.6;
const RADIATED: f64 = 60.0;
const WATTS_PER_MILLIMETRE: f64 = 680.0;
/// The mm an hour the air itself takes, for each degree it is over its dew point: what dries the dew in shade, over
/// some hours. By eye.
const AIR_DRIES_PER_DEGREE: f64 = 0.008;

/// The dew `hours` later, from `dew` mm, in this weather with the sun `elevation` radians high, on ground in the
/// sun or (`in_shade`) in shadow.
pub(super) fn after(
    dew: f64,
    weather: &Weather,
    elevation: f64,
    hours: f64,
    in_shade: bool,
) -> f64 {
    let falls = falling(weather);
    let grown = if elevation < 0.0 && falls > 0.0 {
        dew + falls * hours
    } else {
        let sun = if in_shade {
            0.0
        } else {
            drying(weather.cover(), elevation)
        };
        dew - (sun + AIR_DRIES_PER_DEGREE * weather.spread()) * hours
    };
    // rain washes it off, and the ground is then wet by the rain
    let washed = grown * (-weather.rain() * hours / FILM_MILLIMETRES).exp();
    washed.clamp(0.0, super::Quantity::Dew.range()[1])
}

/// The mm an hour that fall by night.
fn falling(weather: &Weather) -> f64 {
    let clear = (1.0 - weather.cover() / NONE_FROM_COVER).max(0.0);
    let calm =
        ((NONE_FROM_WIND - weather.wind().speed()) / (NONE_FROM_WIND - CALM_BELOW)).clamp(0.0, 1.0);
    let under = COLDER_BY * clear * calm - weather.spread();
    (FALLS_PER_DEGREE * under.max(0.0)).min(MOST_AN_HOUR)
}

/// The mm an hour the sun dries.
fn drying(cover: f64, elevation: f64) -> f64 {
    let warmed = SUN_DRIES * SUNLIGHT * elevation.sin().max(0.0) * sun_through(cover);
    (warmed - RADIATED).max(0.0) / WATTS_PER_MILLIMETRE
}
