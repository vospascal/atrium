//! How clear the sea is: how much of the sand under shallow water is seen through it. Light is taken
//! out of water as it goes, the same share each metre (Beer and Lambert), and the light that shows the
//! bed goes down to it and back up, so it crosses the water twice. At a beach's edge the water is a
//! few centimetres deep and the sand shows through almost whole; half a metre out it is mostly the
//! water's own colour. So the edge of the sea is no line: the water fades into the wet sand under it.

/// How much of the light is taken out of the sea near a sandy shore for each metre it goes, as the
/// share `1 - exp(-this)`: the diffuse attenuation of turbid coastal water, which is 0.5 to 2 per metre
/// (Kirk, *Light and Photosynthesis in Aquatic Ecosystems*, 3rd ed. 2011, chapter 6), at the turbid
/// end, as the surf stirs the sand up near the shore.
pub const LIGHT_FALLS_PER_METRE: f64 = 1.5;

#[cfg(test)]
mod tests {
    use super::*;

    /// How much of the bed is seen through water `depth` metres deep, from 1 at the water's edge to
    /// nothing in deep water: the light that crosses it down and back up, as `water.wgsl` has it.
    fn bed_seen(depth: f64) -> f64 {
        (-2.0 * LIGHT_FALLS_PER_METRE * depth.max(0.0)).exp()
    }

    #[test]
    fn the_sand_shows_through_the_edge_and_is_gone_a_metre_deep() {
        assert_eq!(bed_seen(0.0), 1.0);
        assert_eq!(bed_seen(-0.3), 1.0, "dry sand is all sand");
        // 5 cm of water: 86 % of the sand; 20 cm: 55 %; half a metre: 22 %; a metre: 5 %
        for (depth, seen) in [(0.05, 0.861), (0.2, 0.549), (0.5, 0.223), (1.0, 0.050)] {
            assert!(
                (bed_seen(depth) - seen).abs() < 0.001,
                "{depth} m: {}",
                bed_seen(depth)
            );
        }
    }
}
