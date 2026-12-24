//! How the sea looks in a strong wind, as numbers: how far it has gone from a breeze's sea to a storm's. The
//! shader is `storm.wgsl`; the sea's height and period stay `waves.rs`.

use std::fmt::Write;

use crate::water_shader::float;

/// The storm's look begins above this wind, in m/s at 10 m, and is whole at `STORM_FULL`: by eye, from
/// the top of Beaufort force 4 (7.9 m/s, small waves becoming longer) to force 7 (13.9 m/s, "sea heaps up").
pub const STORM_FROM_METRES_PER_SECOND: f64 = 8.0;
pub const STORM_FULL_METRES_PER_SECOND: f64 = 14.0;

/// How much of a storm's sea a wind of `speed` m/s makes of the water, from 0 to 1.
pub fn strength(speed: f64) -> f64 {
    let along = ((speed - STORM_FROM_METRES_PER_SECOND)
        / (STORM_FULL_METRES_PER_SECOND - STORM_FROM_METRES_PER_SECOND))
        .clamp(0.0, 1.0);
    along * along * (3.0 - 2.0 * along)
}

/// What the shader is told of the storm (`WaterWorld::storm`): x the strength.
pub fn words(speed: f64) -> [f32; 4] {
    [strength(speed) as f32, 0.0, 0.0, 0.0]
}

/// The short waves of the storm's sea: their periods in seconds. By eye, the wind sea's shorter waves beside
/// its peak; the lengths follow from the depth in the shader.
pub const SHORT_PERIODS_SECONDS: [f64; 4] = [3.1, 4.0, 5.2, 6.4];

/// The ways those waves go, in radians off the wind: inside the spread of a wind sea
/// (`waves::directional_spread_radians`, 0.45), so that their crests cross and are short.
pub const SHORT_TURNS_RADIANS: [f64; 4] = [-0.52, -0.17, 0.21, 0.46];

/// The constants `storm.wgsl` reads.
pub fn constants() -> String {
    let mut text = String::new();
    let mut array = |name: &str, values: [f64; 4]| {
        let list: Vec<String> = values.iter().map(|value| float(*value)).collect();
        let _ = writeln!(
            text,
            "const {name}: array<f32, 4> = array<f32, 4>({});",
            list.join(", ")
        );
    };
    array("STORM_SECONDS", SHORT_PERIODS_SECONDS);
    array("STORM_TURNS", SHORT_TURNS_RADIANS);
    text
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_breeze_is_no_storm_and_a_near_gale_is_a_whole_one() {
        for speed in [0.0, 4.0, 8.0] {
            assert_eq!(strength(speed), 0.0, "{speed}");
        }
        for speed in [14.0, 20.0, 30.0] {
            assert_eq!(strength(speed), 1.0, "{speed}");
        }
        assert!(strength(10.0) > 0.0 && strength(10.0) < strength(12.0));
    }

    #[test]
    fn the_short_waves_go_inside_the_spread_of_a_wind_sea_or_near_it() {
        let spread = crate::waves::directional_spread_radians();
        for turn in SHORT_TURNS_RADIANS {
            assert!(turn.abs() < 1.25 * spread, "{turn}");
        }
    }
}
