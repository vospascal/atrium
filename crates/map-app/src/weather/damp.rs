//! The water in the air: the dew point, the relative humidity and the height clouds form at.

/// The constants of the Magnus formula over water (Sonntag 1990: within 0.35 degrees from -45 to 60).
const MAGNUS: f64 = 17.62;
const MAGNUS_DEGREES: f64 = 243.12;

/// How many metres air must rise for each degree it is warmer than its dew point before it makes cloud (Espy).
const RISE_PER_DEGREE: f64 = 125.0;

/// The pressure of the water in saturated air of `temperature` degrees, in hPa.
pub(super) fn saturation(temperature: f64) -> f64 {
    6.112 * (MAGNUS * temperature / (MAGNUS_DEGREES + temperature)).exp()
}

/// The dew point, in degrees, of air of `temperature` degrees with a relative `humidity` over 0.
pub(super) fn dew_point(temperature: f64, humidity: f64) -> f64 {
    let logarithm =
        humidity.max(1.0e-3).ln() + MAGNUS * temperature / (MAGNUS_DEGREES + temperature);
    MAGNUS_DEGREES * logarithm / (MAGNUS - logarithm)
}

/// The relative humidity of air of `temperature` degrees whose dew point is `dew_point`; saturated, 1, when that
/// is no lower.
pub(super) fn humidity(temperature: f64, dew_point: f64) -> f64 {
    let pressed = |degrees: f64| MAGNUS * degrees / (MAGNUS_DEGREES + degrees);
    (pressed(dew_point) - pressed(temperature)).exp().min(1.0)
}

/// The height, in metres, at which air rising from the ground makes cloud.
pub(super) fn cloud_base(temperature: f64, dew_point: f64) -> f64 {
    RISE_PER_DEGREE * (temperature - dew_point).max(0.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_dew_point_is_the_tables_and_the_humidity_is_its_inverse() {
        // 20 degrees at 50 %: 9.3; at 100 % the air's own temperature
        assert!((dew_point(20.0, 0.5) - 9.3).abs() < 0.05);
        assert!((dew_point(12.0, 1.0) - 12.0).abs() < 1e-9);
        for (temperature, wet) in [(5.0, 0.95), (17.0, 0.6), (30.0, 0.2)] {
            assert!((humidity(temperature, dew_point(temperature, wet)) - wet).abs() < 1e-9);
        }
        assert_eq!(humidity(10.0, 11.0), 1.0);
    }

    #[test]
    fn a_summer_afternoon_s_clouds_form_over_a_kilometre_up() {
        assert_eq!(cloud_base(21.0, 10.0), 1375.0);
        assert_eq!(cloud_base(10.0, 10.5), 0.0);
    }
}
