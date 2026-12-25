//! How far one sees near the ground.

/// The contrast at which a thing is lost in the air, 2 %: `ln(1 / 0.02)` (Koschmieder).
const LOST_AT: f64 = 3.912;

/// The humidity under which drier air is taken as no clearer: the measurements' own end.
const DRIEST: f64 = 0.3;

/// What the air takes out of the light a metre when one sees `visibility` metres (Koschmieder).
pub(super) fn extinction(visibility: f64) -> f64 {
    LOST_AT / visibility
}

/// How far one sees through the damp of the air alone, in metres: -41.5 ln(RH) + 192.30 km with the relative
/// humidity in per cent (Gultepe and others, the FRAM measurements): 22 km at 60 %, 3.3 at 95, 1.2 at 100.
fn through_damp_air(humidity: f64) -> f64 {
    1000.0 * (-41.5 * (100.0 * humidity.max(DRIEST)).ln() + 192.30)
}

/// What the air takes out a metre without any fog: its damp and the rain in it (`rain::visibility_metres`).
fn without_fog(humidity: f64, rain: f64) -> f64 {
    let rain = if rain > 0.0 {
        extinction(crate::rain::visibility_metres(rain))
    } else {
        0.0
    };
    extinction(through_damp_air(humidity)) + rain
}

/// How far one sees, in metres: the damp, the rain and the fog each take their part, and the parts add up.
pub(super) fn visibility(humidity: f64, rain: f64, fog_extinction: f64) -> f64 {
    LOST_AT / (without_fog(humidity, rain) + fog_extinction)
}

/// What of the extinction at `visibility` is the air's damp's: what neither the rain nor the fog of
/// `fog_extinction` explains.
pub(super) fn of_the_haze(visibility: f64, rain: f64, fog_extinction: f64) -> f64 {
    let rain = if rain > 0.0 {
        extinction(crate::rain::visibility_metres(rain))
    } else {
        0.0
    };
    (extinction(visibility) - rain - fog_extinction).max(0.0)
}

/// What of the extinction at `visibility` is the fog's own, a metre: what the damp and the rain do not explain.
pub(super) fn of_the_fog(visibility: f64, humidity: f64, rain: f64) -> f64 {
    (extinction(visibility) - without_fog(humidity, rain)).max(0.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_sees_as_far_as_was_measured_at_each_humidity() {
        for (humidity, kilometres) in [(0.6, 22.4), (0.95, 3.3), (1.0, 1.2)] {
            assert!((visibility(humidity, 0.0, 0.0) / 1000.0 - kilometres).abs() < 0.06);
        }
        assert_eq!(visibility(0.1, 0.0, 0.0), visibility(0.3, 0.0, 0.0));
    }

    #[test]
    fn rain_and_fog_each_take_their_part_and_the_fog_s_is_found_back() {
        assert!((extinction(200.0) - 0.0196).abs() < 1e-4);
        let dry = visibility(0.9, 0.0, 0.0);
        let raining = visibility(0.9, 5.0, 0.0);
        let foggy = visibility(0.9, 5.0, 0.02);
        assert!(dry > raining && raining > foggy && foggy < 200.0);
        assert!((of_the_fog(foggy, 0.9, 5.0) - 0.02).abs() < 1e-12);
        assert!(of_the_fog(raining, 0.9, 5.0) < 1e-12);
    }
}
