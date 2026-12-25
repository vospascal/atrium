//! The sky over a walk: what is seen above the horizon from eye height, where the map from above shows
//! the paper it lies on. A drawn sky, as the rest is drawn: a few flat tones from a pale haze at the
//! horizon to a soft blue overhead, by how high the line of sight looks (`frame.look`'s `sky_horizon` and
//! `sky_zenith`). Below the horizon, past the edge of the land, the haze goes on: far land fades into it.
//!
//! Pure: the bands of the gradient are window triangles behind the world (`Draw::Triangles` first in the
//! list, which the ground and everything standing on it then cover), each band's edges coloured by the
//! elevation of the camera's ray through them. The camera has no roll, so a row of the screen looks
//! about equally high and the horizon is a level line.
//!
//! **The sky follows the hour** (`colours`): four pairs of colours, the day's, the low sun's, the dusk's and
//! the night's, mixed by how high the sun stands. Where they change is the sun's published twilights where
//! there is one (the night from the end of nautical twilight, as `sun.rs`'s light); the colours are the eye's.
//! How bright the sky is shown is not here: the light's tint (`sun::Light::tint`), which is the eye's
//! adaptation, darkens the sky with everything else.

use crate::camera::Camera;
use crate::geometry::PixelRect;
use crate::look::Look;
use crate::scene::Vertex;

/// The colours of the sky at one moment: at the horizon (and the haze below it), and overhead.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Colours {
    pub horizon: [f32; 3],
    pub zenith: [f32; 3],
}

/// The sun's elevation, in degrees, at which each pair of `frame.look` is the sky's whole colour; between two
/// the sky is mixed. The night's is the end of nautical twilight (-12, as `sun.rs`'s `NIGHT_FROM_DEGREES`);
/// the dusk's is inside civil twilight (0 to -6); the low sun's just over the horizon; the day's from where
/// the golden hour ends. The last three by eye inside those bounds.
const KEYS: [(f64, &str); 4] = [
    (-12.0, "night"),
    (-4.0, "dusk"),
    (2.0, "low"),
    (10.0, "day"),
];

/// The sky's colours with the sun `sun_elevation_degrees` over the horizon, or the day's when there is no
/// hour (the drawing's own light, which is no sun).
pub fn colours(look: &Look, sun_elevation_degrees: Option<f64>) -> Colours {
    let pair = |name: &str| {
        let prefix = if name == "day" {
            "sky".to_string()
        } else {
            format!("sky_{name}")
        };
        Colours {
            horizon: look.colour(&format!("{prefix}_horizon")),
            zenith: look.colour(&format!("{prefix}_zenith")),
        }
    };
    let Some(elevation) = sun_elevation_degrees else {
        return pair("day");
    };
    let (first, last) = (KEYS[0], KEYS[KEYS.len() - 1]);
    if elevation <= first.0 {
        return pair(first.1);
    }
    if elevation >= last.0 {
        return pair(last.1);
    }
    let after = KEYS
        .iter()
        .position(|(key, _)| elevation < *key)
        .unwrap_or(KEYS.len() - 1);
    let ((below, low_name), (above, high_name)) = (KEYS[after - 1], KEYS[after]);
    let share = ((elevation - below) / (above - below)) as f32;
    let (from, to) = (pair(low_name), pair(high_name));
    let mixed =
        |a: [f32; 3], b: [f32; 3]| std::array::from_fn(|at| a[at] + (b[at] - a[at]) * share);
    Colours {
        horizon: mixed(from.horizon, to.horizon),
        zenith: mixed(from.zenith, to.zenith),
    }
}

/// The sky's colours where it is for a share `layer` of it one even layer of cloud of the colour `cloud`. The layer
/// reaches the horizon, and what is far off fades into it: through a clear sky's colours there, the pale of the day or
/// the orange of a low sun shone from under it. As bright low as overhead is by eye (the CIE's standard overcast sky
/// is a third as bright at the horizon as overhead, and dark land under a darker sky reads as a storm).
pub fn under_a_layer(sky: Colours, cloud: [f32; 3], layer: f32) -> Colours {
    let under =
        |colour: [f32; 3]| std::array::from_fn(|at| colour[at] + (cloud[at] - colour[at]) * layer);
    Colours {
        horizon: under(sky.horizon),
        zenith: under(sky.zenith),
    }
}

/// How many bands the gradient is cut into from the top of the map area to its bottom: enough that the
/// linear blend inside each follows the curve. By eye.
const BANDS: usize = 24;

/// The elevation over the horizon, in degrees, from which the sky is the zenith's colour. By eye: the
/// pale band of a clear sky is the lowest part of it.
const ZENITH_FROM_DEGREES: f64 = 45.0;

/// The sky's colour at a ray `elevation_degrees` over the horizon (negative is below it): the
/// horizon's below and at the horizon, the zenith's from `ZENITH_FROM_DEGREES`, between them a curve
/// that leaves the horizon quickly, as a sky pales only near it.
pub fn colour_at(elevation_degrees: f64, horizon: [f32; 3], zenith: [f32; 3]) -> [f32; 3] {
    let share = (elevation_degrees / ZENITH_FROM_DEGREES)
        .clamp(0.0, 1.0)
        .sqrt() as f32;
    std::array::from_fn(|channel| horizon[channel] + (zenith[channel] - horizon[channel]) * share)
}

/// The sky's triangles over `area` for `camera`, or none when the camera is not a person walking: the map
/// from above lies on its paper.
pub fn triangles(camera: &Camera, area: PixelRect, sky: Colours) -> Vec<Vertex> {
    let Colours { horizon, zenith } = sky;
    if !camera.is_walking() {
        return Vec::new();
    }
    let (middle_x, _) = area.centre();
    let row_colour = |y: f64| {
        let (_, direction) = camera.ray(middle_x, y);
        let length = direction.iter().map(|part| part * part).sum::<f64>().sqrt();
        let elevation = (direction[2] / length).asin().to_degrees();
        colour_at(elevation, horizon, zenith)
            .map(|part| (part.clamp(0.0, 1.0) * 255.0).round() as u8)
    };
    let (left, right) = (area.left as f32, (area.left + area.width) as f32);
    let mut vertices = Vec::with_capacity(BANDS * 6);
    for band in 0..BANDS {
        let top = area.top + area.height * band as f64 / BANDS as f64;
        let bottom = area.top + area.height * (band + 1) as f64 / BANDS as f64;
        let (top_colour, bottom_colour) = (row_colour(top), row_colour(bottom));
        let corner = |x: f32, y: f64, colour: [u8; 3]| Vertex {
            position: [x, y as f32],
            depth: 1.0,
            colour,
            alpha: 255,
        };
        vertices.extend([
            corner(left, top, top_colour),
            corner(right, top, top_colour),
            corner(right, bottom, bottom_colour),
            corner(left, top, top_colour),
            corner(right, bottom, bottom_colour),
            corner(left, bottom, bottom_colour),
        ]);
    }
    vertices
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::clouds::{field, CloudWords};
    use crate::geometry::MetreRect;
    use crate::look::FRAME;
    use crate::sun::{Light, Sun};
    use crate::weather::{Pins, Weather};

    const HORIZON: [f32; 3] = [0.9, 0.9, 0.9];
    const ZENITH: [f32; 3] = [0.5, 0.6, 0.8];

    fn area() -> PixelRect {
        PixelRect {
            left: 440.0,
            top: 0.0,
            width: 2440.0,
            height: 1800.0,
        }
    }

    fn page() -> MetreRect {
        MetreRect {
            west: 0.0,
            south: 0.0,
            east: 600.0,
            north: 500.0,
        }
    }

    #[test]
    fn the_sky_is_the_horizons_below_and_at_it_and_the_zeniths_high_up_and_pales_towards_the_horizon(
    ) {
        assert_eq!(colour_at(-10.0, HORIZON, ZENITH), HORIZON);
        assert_eq!(colour_at(0.0, HORIZON, ZENITH), HORIZON);
        assert_eq!(colour_at(80.0, HORIZON, ZENITH), ZENITH);
        // half way up it is more than half the way to the zenith's colour: the pale band is low
        let half = colour_at(ZENITH_FROM_DEGREES / 2.0, HORIZON, ZENITH);
        assert!((HORIZON[2] - half[2]) / (HORIZON[2] - ZENITH[2]) > 0.5);
    }

    #[test]
    fn walking_the_sky_covers_the_map_area_and_is_bluer_at_the_top_and_from_above_there_is_none() {
        let walking = Camera::walking(page(), area(), (300.0, 250.0), 0.0, 95.0, 0.0);
        let colours = Colours {
            horizon: HORIZON,
            zenith: ZENITH,
        };
        let sky = triangles(&walking, area(), colours);
        assert_eq!(sky.len(), BANDS * 6);
        let (top, bottom) = (sky[0], sky[sky.len() - 1]);
        assert_eq!(top.position[1], 0.0);
        assert_eq!(bottom.position[1], 1800.0);
        assert!(
            top.colour[2] < bottom.colour[2],
            "the top is the bluer, darker one"
        );
        // looking 5 degrees up, the bottom of the screen is 25 below the horizon: the haze
        assert_eq!(
            bottom.colour,
            HORIZON.map(|part| (part * 255.0).round() as u8)
        );
        let above = Camera::centred(page(), area(), (300.0, 250.0), 200.0, 50.0, 0.0);
        assert!(triangles(&above, area(), colours).is_empty());
    }

    #[test]
    fn the_sky_is_the_days_without_an_hour_and_by_day_and_the_nights_after_nautical_twilight_and_mixed_between(
    ) {
        let look = crate::look::FRAME.defaults();
        let day = colours(&look, None);
        assert_eq!(day.horizon, look.colour("sky_horizon"));
        assert_eq!(colours(&look, Some(40.0)), day);
        let night = colours(&look, Some(-30.0));
        assert_eq!(night.zenith, look.colour("sky_night_zenith"));
        assert_eq!(colours(&look, Some(-12.0)), night);
        // at a key the key's pair, between two keys between their colours
        assert_eq!(
            colours(&look, Some(2.0)).horizon,
            look.colour("sky_low_horizon")
        );
        let (low, dusk) = (
            look.colour("sky_low_zenith"),
            look.colour("sky_dusk_zenith"),
        );
        let between = colours(&look, Some(-1.0)).zenith;
        for at in 0..3 {
            assert!(between[at] >= low[at].min(dusk[at]) && between[at] <= low[at].max(dusk[at]));
        }
        // the night's sky is darker than the day's, before any tint
        let sum = |colour: [f32; 3]| colour.iter().sum::<f32>();
        assert!(sum(night.zenith) < sum(day.zenith) / 2.0);
    }

    /// The brightness (Rec. 601) of the sky `elevation_degrees` up and `bearing` round under `weather` at `hour`, as
    /// `clouds_over` in `passes.wgsl` draws it from the ground.
    fn seen(weather: &Weather, hour: f64, elevation_degrees: f64, bearing: f64) -> f64 {
        let look = &FRAME.defaults();
        let light = Light::at(hour);
        let words = CloudWords::of(weather, [0.0; 4], Some(&light), [0.0, 0.0, 1.0]);
        let colours = under_a_layer(
            colours(look, Some(Sun::at(hour).elevation.to_degrees())),
            words.deep(),
            weather.one_layer() as f32,
        );
        let sky = colour_at(elevation_degrees, colours.horizon, colours.zenith);
        let up = elevation_degrees.to_radians();
        let away = f64::from(words.field[2]) / up.tan();
        let value = field([away * bearing.sin(), away * bearing.cos()], words.drift);
        let along = |from: f32, to: f32| {
            let along = ((value - from) / (to - from)).clamp(0.0, 1.0);
            along * along * (3.0 - 2.0 * along)
        };
        let [threshold, soft, base, _] = words.field;
        let there = along(threshold - 2.0 * soft, threshold + 2.0 * soft);
        let far = (-f64::from(base) / up.sin() / 9000.0).exp() as f32;
        let opacity = there * look.scalar("cloud_in_the_sky") * far;
        let core = along(threshold + 0.03, threshold + 0.13);
        [0.299, 0.587, 0.114]
            .iter()
            .enumerate()
            .map(|(at, weight)| {
                let white = [0.97, 0.97, 0.955][at] * words.look[at];
                let cloud = white + (words.deep()[at] - white) * core;
                weight * f64::from(sky[at] + (cloud - sky[at]) * opacity)
            })
            .sum()
    }

    /// The brightest place of the sky under `weather` against its darkest, less 1.
    fn uneven(weather: &Weather, hour: f64) -> f64 {
        let places = (0..60).flat_map(|up| (0..90).map(move |round| (up, round)));
        let (least, most) = places
            .map(|(up, round)| {
                let elevation = 0.5 + 1.4 * f64::from(up);
                seen(
                    weather,
                    hour,
                    elevation,
                    f64::from(round) * 4f64.to_radians(),
                )
            })
            .fold((f64::MAX, 0f64), |(least, most), seen| {
                (least.min(seen), most.max(seen))
            });
        most / least - 1.0
    }

    #[test]
    fn a_sky_that_rains_is_even_at_every_rain_and_hour_and_a_broken_or_showery_one_is_not() {
        for hour in [0.0, 3.0, 4.5, 7.0, 13.0, 19.5, 21.0] {
            for rain in [0.2, 0.4, 1.0, 2.5, 8.0, 30.0] {
                for cover in [0.0, 0.9, 1.0] {
                    let uneven = uneven(&Weather::of_sky(cover, rain), hour);
                    assert!(uneven < 0.02, "{hour} h, {rain} mm/h, {cover}: {uneven}");
                }
            }
        }
        let showery = Pins::parse("rain=1,showery=1,cloud_cover=0.5").unwrap();
        for weather in [Weather::of_sky(0.5, 0.0), showery.still()] {
            assert!(uneven(&weather, 13.0) > 0.15);
        }
    }
}
