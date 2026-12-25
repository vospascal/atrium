//! Falling rain: how many streaks are drawn for how hard it rains. The streaks are `falling.wgsl`'s:
//! instanced quads with no vertex data, drawn last in the world and hidden by what is nearer. What rain does
//! to water and land is `wet.wgsl`'s, and the rules of the weather itself are `weather/`'s.

/// Walking: the most streaks round the eye, in the near box and in the far one. By eye.
const WALK_NEAR: u32 = 6000;
const WALK_FAR: u32 = 18000;
/// From above: the most streaks in each of the two levels of the veil. By eye.
const VEIL_LEVEL: u32 = 3000;
/// The rain, in mm an hour, from which the most streaks are drawn.
const FULL_FROM: f64 = 30.0;

/// The most instances there are of the first layer (walking the near box, from above the first level), which the
/// shader tells the layers apart by.
const FIRST_LAYER: u32 = 6000;

/// The instances to draw for `rain` mm an hour: the first layer's are the numbers from 0, the second's from
/// `FIRST_LAYER`. The share of the most streaks goes with the square root of the rain: drizzle is seen, and a
/// downpour is not a white sheet. By eye.
pub fn streaks(rain: f64, walking: bool) -> [std::ops::Range<u32>; 2] {
    let share = (rain / FULL_FROM).clamp(0.0, 1.0).sqrt();
    let (first, second) = if walking {
        (WALK_NEAR, WALK_FAR)
    } else {
        (VEIL_LEVEL, VEIL_LEVEL)
    };
    let count = |most: u32| (f64::from(most) * share).round() as u32;
    [0..count(first), FIRST_LAYER..FIRST_LAYER + count(second)]
}

/// How far one sees through `rain` mm an hour alone, in metres, at the 2 % contrast of the haze (`frame.look`):
/// the extinction of rain, about 0.25 R^0.63 a kilometre (Atlas 1953, from V = 11.6 R^-0.63 km at its 5.5 %).
pub fn visibility_metres(rain: f64) -> f64 {
    1000.0 * 3.912 / (0.25 * rain.powf(0.63))
}

/// The grey the haze of rain turns towards, against the clear horizon's colour. By eye.
pub const HAZE_GREY: [f32; 3] = [0.66, 0.69, 0.73];

/// The haze of a walk (`colour`, and `visibility` in metres) with `rain` falling in it: the two
/// extinctions add, and the colour goes to the grey, in the `light` of the hour, by the share of the whole the rain is.
pub fn haze(colour: [f32; 3], visibility: f64, rain: f64, light: [f32; 3]) -> ([f32; 3], f64) {
    if rain <= 0.0 {
        return (colour, visibility);
    }
    let both = 1.0 / (1.0 / visibility + 1.0 / visibility_metres(rain));
    let share = (1.0 - both / visibility) as f32;
    let mixed = [0, 1, 2].map(|at| colour[at] + (HAZE_GREY[at] * light[at] - colour[at]) * share);
    (mixed, both)
}

/// The constants of the map's shader of the rain, as WGSL.
pub fn constants() -> String {
    // the shared file asks for numbers of the ground and of what grows, which the trees' shader has too
    let mut text = crate::trees_shader::constants();
    text.push_str(&layers());
    text
}

/// The constants `falling.wgsl` reads, as WGSL.
pub fn layers() -> String {
    format!(
        "// the instances of the first layer end here (`rain.rs`)\nconst RAIN_FIRST_LAYER: u32 = {FIRST_LAYER}u;\n// the rain that has all of them\nconst RAIN_FULL_FROM: f32 = {FULL_FROM:?};\n"
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn heavy_rain_hides_the_far_land_and_drizzle_hardly_does() {
        let clear = ([0.8, 0.85, 0.9], 10_000.0);
        let haze = |rain, light| haze(clear.0, clear.1, rain, [light; 3]);
        assert_eq!(haze(0.0, 1.0), clear);
        let (_, drizzle) = haze(0.3, 1.0);
        let (grey, downpour) = haze(30.0, 1.0);
        // by night it is no paler than the night
        assert!(haze(30.0, 0.4).0[0] < 0.6 * grey[0]);
        assert!(drizzle > 7_000.0, "{drizzle}");
        assert!((1_000.0..2_000.0).contains(&downpour), "{downpour}");
        assert!(grey[2] < clear.0[2]);
    }

    #[test]
    fn more_rain_is_more_streaks_and_no_rain_none() {
        for walking in [false, true] {
            assert!(streaks(0.0, walking).iter().all(|layer| layer.is_empty()));
            let [drizzle, _] = streaks(0.4, walking);
            let [moderate, _] = streaks(4.0, walking);
            let [downpour, second] = streaks(60.0, walking);
            assert!(!drizzle.is_empty() && drizzle.len() < moderate.len());
            assert!(moderate.len() < downpour.len() && downpour.end <= FIRST_LAYER);
            assert!(second.start == FIRST_LAYER && !second.is_empty());
        }
    }
}
