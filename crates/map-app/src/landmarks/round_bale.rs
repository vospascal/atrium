//! The round bale of straw: Pascal's model of one (`docs/sketches/round-hay-bale.glb`, 1.2 million triangles,
//! most of them loose straws), made light for the map in Blender (`art/map/models/round-hay-bale.glb`, 288
//! triangles and a picture of 256 pixels). Decimating the scan shredded it into loose triangles, so its colour is
//! baked onto a clean cylinder of its size instead (`scripts/optimize-model.py <scan> <light> 0 256 bake onto
//! <cylinder>`): 24 sides, 0.464 across its radius and 0.873 long along x, round its middle as the scan is, its
//! edges bevelled 6 cm in 2 steps and smoothed at 35°, made in Blender with `primitive_cylinder_add`.

use super::{Casts, Form, Stands};
use crate::image::Image;

/// A round baler rolls bales 1.2 to 1.8 m across and 1.2 m wide; 1.5 m across is the common size for straw. The
/// model lies on its round side with its axis east-west, and `Landmark::turn` turns it from there. It sinks 5 cm
/// into the stubble, so its round side sits on the ground on a field's gentle slope.
pub const FORM: Form = Form {
    model: include_bytes!("../../../../art/map/models/round-hay-bale.glb"),
    height: 1.45,
    width: None,
    sunk: 0.05,
    stands: Stands::OnTheGround,
    shaded: true,
    casts: Casts::Lying,
};

/// How much lighter each of red, green and blue of the model's picture is made: the scan's straw is a dull
/// brown beside the gold of the stubble it lies on, and Pascal's sketch has the bales pale gold
/// (`docs/sketches/polder-crop-fields-wide.png`). By eye.
const GOLD: [f32; 3] = [1.22, 1.17, 0.95];

/// The model's picture in the gold of fresh straw (`GOLD`).
pub fn gild(colour: &mut Image) {
    for pixel in colour.pixels.chunks_exact_mut(4) {
        for (channel, gain) in pixel.iter_mut().zip(GOLD) {
            *channel = (f32::from(*channel) * gain).min(255.0) as u8;
        }
    }
}

#[cfg(test)]
mod tests {
    use atrium_tiles::LandmarkKind;

    use super::super::model;

    #[test]
    fn it_lies_on_its_round_side_with_its_axis_east_west() {
        // its points lie round the x axis (east-west): nearly all as far from it as its round side is, and
        // round neither of the other two
        let model = model(LandmarkKind::RoundBale);
        let (least, most) = model.bounds();
        let middle: [f32; 3] = std::array::from_fn(|axis| (least[axis] + most[axis]) / 2.0);
        let round_about = |axis: usize| {
            let [first, second] = match axis {
                0 => [1, 2],
                1 => [0, 2],
                _ => [0, 1],
            };
            let distances: Vec<f32> = model
                .points
                .iter()
                .map(|point| {
                    (point.position[first] - middle[first])
                        .hypot(point.position[second] - middle[second])
                })
                .collect();
            let farthest = distances.iter().copied().fold(0.0, f32::max);
            distances
                .iter()
                .filter(|distance| **distance > 0.85 * farthest)
                .count() as f64
                / distances.len() as f64
        };
        let (along_x, along_y, along_z) = (round_about(0), round_about(1), round_about(2));
        assert!(
            along_x > 0.6 && along_x > along_y && along_x > along_z,
            "{along_x} {along_y} {along_z}"
        );
        // and it is about as long along its axis as it is tall: a bale 1.2 m wide and 1.5 m across
        let (long, tall) = (most[0] - least[0], most[1] - least[1]);
        assert!(long > 0.7 * tall && long < 1.2 * tall, "{long} {tall}");
    }
}
