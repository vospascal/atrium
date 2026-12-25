//! What the air and the ground take away from a sound on its way to the listener.

/// Atmospheric absorption at 1 kHz, 10 °C, 80 % relative humidity, 101.325 kPa, computed from the
/// formula of ISO 9613-1:1993 (which gives 3.66 at 70 %, the 3.7 of ISO 9613-2's table 2).
const ABSORPTION_DECIBELS_PER_METRE: f64 = 3.57 / 1000.0;

/// The height above ground that a breaking wave's sound starts at. By eye.
const SURF_SOURCE_HEIGHT_METRES: f64 = 0.5;

/// ISO 9613-2's ground effect is faded in between these distances: the surf's level at the
/// reference distance was measured over the ground near the waterline, so the effect counts from
/// a few hundred metres on. By choice.
const GROUND_EFFECT_BEGINS_METRES: f64 = 200.0;
const GROUND_EFFECT_FULL_METRES: f64 = 400.0;

/// The most a listener upwind loses in the shadow zone, in dB. By ear; the literature reports
/// 10 to 30 dB.
const UPWIND_SHADOW_MOST_DECIBELS: f64 = 15.0;

/// The shadow begins at this many times the sum of source and listener height (ISO 9613-2's
/// figures hold for downwind, and beyond about ten heights upwind they overstate the level), and
/// is full at ten times that distance.
const SHADOW_BEGINS_HEIGHTS: f64 = 10.0;

/// The wind speed from which the shadow is as deep as it gets. By ear.
const SHADOW_FULL_WIND_METRES_PER_SECOND: f64 = 3.0;

/// 0 up to `from`, 1 from `to`, straight between.
fn ramp(from: f64, to: f64, value: f64) -> f64 {
    ((value - from) / (to - from)).clamp(0.0, 1.0)
}

/// ISO 9613-2:1996, 7.3.2, the simple method over mostly porous ground:
/// `4.8 - (2 h_m / d) (17 + 300 / d)`, not below 0.
fn ground_decibels(distance: f64, listener_height: f64) -> f64 {
    let mean_height = (SURF_SOURCE_HEIGHT_METRES + listener_height.max(0.0)) / 2.0;
    let full = (4.8 - (2.0 * mean_height / distance) * (17.0 + 300.0 / distance)).max(0.0);
    full * ramp(
        GROUND_EFFECT_BEGINS_METRES,
        GROUND_EFFECT_FULL_METRES,
        distance,
    )
}

/// The loss in the upwind shadow. `toward_listener` is the unit vector from the source to the
/// listener (east, north), `wind_from_degrees` as in `Air`.
fn shadow_decibels(
    distance: f64,
    listener_height: f64,
    toward_listener: (f64, f64),
    wind_speed: f64,
    wind_from_degrees: f64,
) -> f64 {
    // Where the wind comes from, as a unit vector: a sound travels upwind when it goes that way.
    let (east, north) = wind_from_degrees.to_radians().sin_cos();
    let upwind = (toward_listener.0 * east + toward_listener.1 * north).max(0.0);
    let begins = SHADOW_BEGINS_HEIGHTS * (SURF_SOURCE_HEIGHT_METRES + listener_height.max(0.0));
    UPWIND_SHADOW_MOST_DECIBELS
        * upwind
        * ramp(0.0, SHADOW_FULL_WIND_METRES_PER_SECOND, wind_speed)
        * ramp(begins, 10.0 * begins, distance)
}

/// Everything the path takes from the level, in dB.
pub(crate) fn path_loss_decibels(
    distance: f64,
    listener_height: f64,
    toward_listener: (f64, f64),
    wind_speed: f64,
    wind_from_degrees: f64,
) -> f64 {
    ABSORPTION_DECIBELS_PER_METRE * distance
        + ground_decibels(distance, listener_height)
        + shadow_decibels(
            distance,
            listener_height,
            toward_listener,
            wind_speed,
            wind_from_degrees,
        )
}
