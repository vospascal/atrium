//! The haze of clear air on a walk: how far one sees through it, and what it takes out of each colour. The rule of it
//! is in `passes.wgsl` (Koschmieder's law); its number is the weather's (`weather/sight.rs`).

use crate::fog::visibility_of;
use crate::weather::Weather;

/// The light a screen's red, green and blue stand for, in micrometres: the dominant wavelengths of the sRGB
/// primaries.
const WAVELENGTHS: [f64; 3] = [0.611, 0.549, 0.464];

/// The wavelength a visibility is told at, where the eye sees best, in micrometres.
const SEEN_AT: f64 = 0.55;

/// How far one sees through the walk's own haze, in metres: as far as the weather's damp lets one, and no less than
/// `hazy_day`, as what a damper air takes out over that lies near the ground and is the fog's (`fog::haze_excess`).
/// The two together are the weather's number.
pub fn visibility(weather: &Weather, hazy_day: f64) -> f64 {
    visibility_of(weather.haze_extinction()).max(hazy_day)
}

/// What the air takes out of red, green and blue against what it takes at `SEEN_AT`, with one seeing `visibility`
/// metres: (wavelength / 0.55)^-q, where q is 1.6 where one sees over 50 km and 1.3 down to 6 (Kruse, McGlauchlin and
/// McQuistan 1962, as given by Kim, McArthur and Korevaar, SPIE 4214, 2001). The clearer the air the finer what is in
/// it. A walk's own haze is never thicker than that: a mist is the fog's, and grey.
pub fn by_colour(visibility: f64) -> [f64; 3] {
    let power = if visibility > 50_000.0 { 1.6 } else { 1.3 };
    WAVELENGTHS.map(|wavelength| (wavelength / SEEN_AT).powf(-power))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fog::{extinction, haze_excess};
    use crate::weather::Pins;

    #[test]
    fn the_walk_s_haze_and_the_damp_s_together_are_the_weather_s_visibility() {
        for humidity in [0.4, 0.6, 0.8, 0.9, 0.98] {
            let weather = Pins::parse(&format!("humidity={humidity}"))
                .unwrap()
                .still();
            let walk = extinction(visibility(&weather, 10_000.0));
            let whole = walk + haze_excess(&weather, 10_000.0);
            assert!(
                (whole / weather.haze_extinction() - 1.0).abs() < 1e-9,
                "{humidity}"
            );
        }
    }

    #[test]
    fn haze_takes_out_more_of_the_blue_the_clearer_the_air() {
        let [red, green, blue] = by_colour(20_000.0);
        assert!((red - 0.872).abs() < 0.005 && (green - 1.0).abs() < 0.005);
        assert!((blue - 1.247).abs() < 0.005);
        let [clear_red, _, clear_blue] = by_colour(60_000.0);
        assert!(clear_red < red && clear_blue > blue);
    }
}
