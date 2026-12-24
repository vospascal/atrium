//! Falling rain: how many streaks are drawn for how hard it rains. The streaks are `rain.wgsl`'s:
//! instanced quads with no vertex data, drawn last in the world and hidden by what is nearer. What rain does
//! to water and land is `wet.wgsl`'s, and the rules of the weather itself are `weather.rs`'s.

/// Walking: the most streaks round the eye, in the near box and in the far one. By eye.
const WALK_NEAR: u32 = 1400;
const WALK_FAR: u32 = 4500;
/// From above: the most streaks in each of the two levels of the veil. By eye.
const VEIL_LEVEL: u32 = 2200;
/// The rain, in mm an hour, from which the most streaks are drawn.
const FULL_FROM: f64 = 30.0;

/// The most instances there are of the first layer (walking the near box, from above the first level), which the
/// shader tells the layers apart by.
const FIRST_LAYER: u32 = 2400;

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

/// The constants `rain.wgsl` reads, as WGSL.
pub fn constants() -> String {
    // the shared file asks for numbers of the ground and of what grows, which the trees' shader has too
    let mut text = crate::trees_shader::constants();
    text.push_str(&format!(
        "// the instances of the first layer end here (`rain.rs`)\nconst RAIN_FIRST_LAYER: u32 = {FIRST_LAYER}u;\n"
    ));
    text
}

#[cfg(test)]
mod tests {
    use super::*;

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
