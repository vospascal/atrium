//! The beach post (strandpaal): Pascal's model of one (`docs/sketches/strandpaal.glb`), made light for the
//! map in Blender (`scripts/optimize-model.py`: 600 triangles and a picture of 512 pixels, from 210 000 and
//! three of 2048; `art/map/models/strandpaal.glb`).

use super::{Casts, Form, Stands};

/// A post is 4 to 5 m long and 20 to 25 cm square, and stands 1 to 2.5 m out of the sand, which shifts
/// round it (Pascal, 2026-12-14); the height within that by eye, near the model's own proportion (1.90
/// high to 0.22 wide). It goes 0.15 m into the sand: deep enough that its foot is under the ground on a
/// beach's slope (a post 0.25 m wide on a slope of 1 in 2 is 0.13 m higher on one side than the other).
pub const FORM: Form = Form {
    model: include_bytes!("../../../../art/map/models/strandpaal.glb"),
    height: 2.2,
    width: Some(0.25),
    sunk: 0.15,
    stands: Stands::OnTheGround,
    shaded: false,
    casts: Casts::Upright,
};

#[cfg(test)]
mod tests {
    use atrium_tiles::LandmarkKind;

    use super::super::model;

    #[test]
    fn the_head_is_at_the_top() {
        // the sides are red at the head and wood at the foot, in the picture in the middle of their
        // triangles (a point of a triangle is often on the rim of its island of the picture; the top is end
        // grain)
        let model = model(LandmarkKind::BeachPost);
        let (least, most) = model.bounds();
        let red_share = |from: f32, to: f32| {
            let sides: Vec<[f32; 2]> = model
                .triangles
                .iter()
                .map(|triangle| triangle.map(|index| model.points[index as usize]))
                .filter(|points| {
                    points.iter().all(|point| {
                        point.normal[1].abs() < 0.3 && (from..to).contains(&point.position[1])
                    })
                })
                .map(|points| {
                    [0, 1].map(|axis| points.iter().map(|point| point.uv[axis]).sum::<f32>() / 3.0)
                })
                .collect();
            let reds = sides
                .iter()
                .filter(|uv| {
                    let column = (uv[0].clamp(0.0, 0.999) * model.colour.width as f32) as usize;
                    let row = (uv[1].clamp(0.0, 0.999) * model.colour.height as f32) as usize;
                    let at = (row * model.colour.width as usize + column) * 4;
                    let pixel = &model.colour.pixels[at..at + 3];
                    pixel[0] > 150 && pixel[1] < 90
                })
                .count();
            assert!(!sides.is_empty());
            reds as f64 / sides.len() as f64
        };
        let head = red_share(most[1] - 0.3, most[1] + 0.01);
        let foot = red_share(least[1] - 0.01, least[1] + 0.8);
        assert!(head > 0.5 && foot < 0.05, "{head} {foot}");
    }
}
