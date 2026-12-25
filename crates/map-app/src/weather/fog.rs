//! The fog: there only where the air is within reach of its dew point and the wind is light.

use super::chance::eased;

/// Fog needs the air no more than this many degrees over its dew point (the usual rule).
pub(super) const WITHIN_DEGREES: f64 = 2.5;
/// A wind of this many m/s leaves no fog, and up to the lower one it takes none away: over 8 knots there is
/// none. The lower is by eye.
pub(super) const NONE_FROM_WIND: f64 = 4.0;
const WHOLE_TO_WIND: f64 = 2.0;
/// In saturated still air one sees this far, in metres: a dense fog. By eye.
const DENSEST_VISIBILITY: f64 = 100.0;
/// How sharply fog thickens as the air nears its dew point: at a degree over it there is a mist of 2 km, at half
/// a degree a fog of some 400 m. By eye.
const SHARPNESS: i32 = 6;
/// How high the fog stands: at a calm a few metres (shallow fog lies under 2 m of clear air up to 2 knots), and
/// in the breeze that stirs it up most some 150 m (radiation fog is given as some hundred metres deep, sea fog
/// as more). The heights and the breezes between are by eye.
const STILL_DEPTH: f64 = 2.0;
const STIRRED_DEPTH: f64 = 150.0;
const STIRRED_FROM: f64 = 0.5;
const STIRRED_FULL: f64 = 3.5;

/// How much of the fog this air would have a wind of `speed` m/s leaves, 0 to 1.
fn left_by(speed: f64) -> f64 {
    1.0 - eased(WHOLE_TO_WIND, NONE_FROM_WIND, speed)
}

/// How near the air is to its dew point, `spread` degrees under it: 0 out of reach, 1 at it.
fn nearness(spread: f64) -> f64 {
    (1.0 - spread / WITHIN_DEGREES).clamp(0.0, 1.0)
}

/// What fog takes out of the light a metre, in air `spread` degrees over its dew point and a wind of `speed` m/s.
pub(super) fn extinction(spread: f64, speed: f64) -> f64 {
    super::sight::extinction(DENSEST_VISIBILITY) * nearness(spread).powi(SHARPNESS) * left_by(speed)
}

/// How high the fog stands over the ground, in metres.
pub(super) fn depth(spread: f64, speed: f64) -> f64 {
    let stirred = eased(STIRRED_FROM, STIRRED_FULL, speed);
    (STILL_DEPTH + (STIRRED_DEPTH - STILL_DEPTH) * stirred)
        * nearness(spread).powi(2)
        * left_by(speed)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn there_is_no_fog_in_a_wind_or_in_dry_air() {
        for (spread, speed) in [(0.0, 4.0), (0.0, 12.0), (2.5, 1.0), (8.0, 0.0)] {
            assert_eq!(
                (extinction(spread, speed), depth(spread, speed)),
                (0.0, 0.0)
            );
        }
    }

    #[test]
    fn fog_is_dense_at_the_dew_point_and_mist_a_degree_over_it() {
        let seen = |spread: f64| 3.912 / extinction(spread, 1.0);
        assert!((seen(0.0) - 100.0).abs() < 1e-9);
        assert!((300.0..500.0).contains(&seen(0.5)), "{}", seen(0.5));
        assert!((1000.0..3000.0).contains(&seen(1.0)), "{}", seen(1.0));
    }

    #[test]
    fn a_calm_night_s_fog_is_shallow_and_a_breeze_stirs_it_deep() {
        assert_eq!(depth(0.0, 0.2), 2.0);
        assert!(depth(0.0, 1.0) < 20.0);
        assert!(depth(0.0, 2.8) > 60.0);
    }
}
