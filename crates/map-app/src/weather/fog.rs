//! The fog: it forms where the air is within reach of its dew point and the wind is light, and it stays a while
//! into the morning, thinned by the sun from what there was at dawn (radiation fog is thickest just after sunrise
//! and usually gone by mid-morning: the US National Weather Service's fog guide; the research's "Fog and mist").

use super::chance::eased;
use super::state::Weather;

/// Fog needs the air no more than this many degrees over its dew point (the usual rule).
pub(super) const WITHIN_DEGREES: f64 = 2.5;
/// What fog that lingers may thin in before the air is too dry for any of it: from this many degrees over the dew
/// point it goes, and is gone at `WITHIN_DEGREES`. By eye.
const DRYING_FROM: f64 = 1.7;
/// A wind of this many m/s leaves no fog, and up to the lower one it takes none away: over 8 knots there is
/// none. The lower is by eye.
pub(super) const NONE_FROM_WIND: f64 = 4.0;
const WHOLE_TO_WIND: f64 = 2.0;
/// In saturated still air one sees this far, in metres: a dense fog. By eye.
const DENSEST_VISIBILITY: f64 = 100.0;
/// How sharply fog thickens as the air nears its dew point: at a degree over it there is a mist of 2 km, at half
/// a degree a fog of some 400 m. By eye.
const SHARPNESS: i32 = 6;
/// How high the fog stands (the height over which it thins to 1/e, the scale of its density): at a calm a few
/// metres (shallow fog lies under 2 m of clear air up to 2 knots), and in the breeze that stirs it up most some
/// 150 m (radiation fog is given as some hundred metres deep, sea fog as more). The heights and the breezes between
/// are by eye.
const STILL_DEPTH: f64 = 2.0;
const STIRRED_DEPTH: f64 = 150.0;
const STIRRED_FROM: f64 = 0.5;
const STIRRED_FULL: f64 = 3.5;
/// A fog that has just formed lies on the ground: this high in metres, and twice as high after each so many hours,
/// until it is as high as the breeze would have it. Ground fog is from tens of centimetres deep (Wikipedia, "Fog");
/// how fast it grows is by eye. A bank off the sea comes in at its height.
const FIRST_DEPTH: f64 = 0.8;
const DOUBLES_HOURS: f64 = 1.5;
/// Under this share of a dense fog there is none that has stood.
const STANDING: f64 = 0.05;
/// A sun this high, and higher, takes a dense fog of the night in this many hours; a lower sun in proportion to
/// the sine of its height. With it the fog of a calm night is mostly gone two to four hours after a June sunrise, as
/// the research's "fog gone 2-4 h after sunrise". By eye.
const BURNS_OFF_HOURS: f64 = 2.0;
const WHOLE_SUN_DEGREES: f64 = 20.0;
/// How much slower the sun thins a bank off the sea, which the sea goes on feeding. By eye.
const SEA_FOG_STAYS: f64 = 0.6;

/// How much of the fog this air would have a wind of `speed` m/s leaves, 0 to 1.
fn left_by(speed: f64) -> f64 {
    1.0 - eased(WHOLE_TO_WIND, NONE_FROM_WIND, speed)
}

/// How near the air is to its dew point, `spread` degrees under it: 0 out of reach, 1 at it.
fn nearness(spread: f64) -> f64 {
    (1.0 - spread / WITHIN_DEGREES).clamp(0.0, 1.0)
}

/// The fog the air allows as it is, as a share of a dense one: `spread` degrees over its dew point, in a wind of
/// `speed` m/s.
pub(super) fn amount(spread: f64, speed: f64) -> f64 {
    nearness(spread).powi(SHARPNESS) * left_by(speed)
}

/// The amount of fog `hours` after there was `before` of it, in this weather with the sun `elevation` radians high:
/// what the air allows, or what is left of what there was where that is more. What is left goes with the sun, and
/// with air that dries or a wind that rises.
pub(super) fn after(before: f64, weather: &Weather, elevation: f64, hours: f64) -> f64 {
    let (spread, speed) = (weather.spread(), weather.wind().speed());
    let sun = (elevation.sin() / WHOLE_SUN_DEGREES.to_radians().sin()).clamp(0.0, 1.0);
    let stays = 1.0 - SEA_FOG_STAYS * weather.value(super::Quantity::SeaFog);
    let left = before - sun * stays * hours / BURNS_OFF_HOURS;
    let allowed = (1.0 - eased(DRYING_FROM, WITHIN_DEGREES, spread)) * left_by(speed);
    amount(spread, speed).max(left.min(allowed))
}

/// What fog of `amount` takes out of the light a metre.
pub(super) fn extinction(amount: f64) -> f64 {
    super::sight::extinction(DENSEST_VISIBILITY) * amount
}

/// How many hours a fog has stood after `hours` more with `amount` of it: none where there is none.
pub(super) fn age(before: f64, amount: f64, hours: f64) -> f64 {
    if amount < STANDING {
        0.0
    } else {
        before + hours
    }
}

/// How high fog of `amount` stands over the ground in a wind of `speed` m/s, in metres, when it has stood `age`
/// hours; `sea_fog` is the share of it that came off the sea, which does not grow from the ground.
pub(super) fn depth(amount: f64, speed: f64, age: f64, sea_fog: f64) -> f64 {
    let stirred = eased(STIRRED_FROM, STIRRED_FULL, speed);
    let full = (STILL_DEPTH + (STIRRED_DEPTH - STILL_DEPTH) * stirred) * amount.cbrt();
    let grown = full.min(FIRST_DEPTH * (age / DOUBLES_HOURS).exp2());
    grown + (full - grown) * sea_fog
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::weather::{Pins, Quantity};

    /// A still weather `spread` degrees over its dew point with a wind of `speed` m/s.
    fn air(spread: f64, speed: f64) -> Weather {
        let temperature = 10.0;
        let humidity = crate::weather::damp::humidity(temperature, temperature - spread);
        Pins::default()
            .with(Quantity::Temperature, temperature)
            .and_then(|pins| pins.with(Quantity::Humidity, humidity))
            .and_then(|pins| pins.with(Quantity::WindSpeed, speed))
            .unwrap()
            .still()
    }

    #[test]
    fn there_is_no_fog_in_a_wind_or_in_dry_air() {
        for (spread, speed) in [(0.0, 4.0), (0.0, 12.0), (2.5, 1.0), (8.0, 0.0)] {
            assert_eq!(
                (
                    extinction(amount(spread, speed)),
                    depth(amount(spread, speed), speed, 8.0, 0.0)
                ),
                (0.0, 0.0)
            );
            assert_eq!(after(1.0, &air(spread + 0.01, speed), 0.0, 0.0), 0.0);
        }
    }

    #[test]
    fn fog_is_dense_at_the_dew_point_and_mist_a_degree_over_it() {
        let seen = |spread: f64| 3.912 / extinction(amount(spread, 1.0));
        assert!((seen(0.0) - 100.0).abs() < 1e-9);
        assert!((300.0..500.0).contains(&seen(0.5)), "{}", seen(0.5));
        assert!((1000.0..3000.0).contains(&seen(1.0)), "{}", seen(1.0));
    }

    #[test]
    fn a_calm_night_s_fog_is_shallow_and_a_breeze_stirs_it_deep() {
        let old = |speed| depth(1.0, speed, 24.0, 0.0);
        assert_eq!(old(0.2), 2.0);
        assert!(old(1.0) < 20.0);
        assert!(old(2.8) > 60.0);
    }

    #[test]
    fn a_fog_begins_on_the_ground_and_grows_deeper_and_a_sea_bank_comes_in_whole() {
        let after = |hours| depth(1.0, 1.0, hours, 0.0);
        assert!((0.5..1.0).contains(&after(0.0)), "{}", after(0.0));
        assert!((1.5..4.0).contains(&after(2.0)), "{}", after(2.0));
        assert!(after(4.0) > after(2.0));
        assert_eq!(after(20.0), depth(1.0, 1.0, f64::INFINITY, 0.0));
        assert_eq!(depth(1.0, 3.0, 0.0, 1.0), depth(1.0, 3.0, 24.0, 0.0));
        assert_eq!(age(3.0, 0.0, 1.0), 0.0);
        assert_eq!(age(3.0, 0.5, 1.0), 4.0);
    }

    #[test]
    fn a_high_sun_takes_a_dense_fog_in_two_hours_and_a_night_keeps_it() {
        let damp = air(1.0, 1.0);
        let high = WHOLE_SUN_DEGREES.to_radians();
        assert_eq!(after(1.0, &damp, -0.1, 3.0), 1.0);
        assert!((after(1.0, &damp, high, 1.0) - 0.5).abs() < 1e-9);
        // and never under what the air allows
        assert!((after(1.0, &damp, high, 3.0) - amount(1.0, 1.0)).abs() < 1e-9);
    }
}
