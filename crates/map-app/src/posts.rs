//! The beach posts (strandpalen) standing: Pascal's model of one (`docs/sketches/strandpaal.glb`), made
//! light for the map in Blender (`scripts/optimize-model.py`: 600 triangles and a picture of 512 pixels,
//! from 210 000 and three of 2048; `art/map/models/strandpaal.glb`), drawn with its own picture. It is lit
//! as the map lights a thing that stands: the side towards the drawing's light a little whiter and the
//! side away from it darker, with the trees' tones (`trees.rs`). The generator says where each stands
//! (`Pieces::posts`); the foot is on the drawn ground. Pure: the triangles are a function of where the
//! posts are, of the ground and of the model.

use std::sync::OnceLock;

use crate::model::{Model, ModelledVertex};
use crate::terrain::Terrain;
use crate::trees;

/// The post's model, in the program.
pub const MODEL: &[u8] = include_bytes!("../../../art/map/models/strandpaal.glb");

/// How high a post stands over the sand, and how wide it is, in metres. A post is 4 to 5 m long and 20 to
/// 25 cm square, and stands 1 to 2.5 m out of the sand, which shifts round it (Pascal, 2026-12-14); the
/// height within that by eye, near the model's own proportion (1.90 high to 0.22 wide).
pub const HEIGHT: f64 = 2.2;
pub const WIDTH: f64 = 0.25;

/// How far a post goes down into the sand, in metres: deep enough that its foot is under the ground on a
/// beach's slope (a post 0.25 m wide on a slope of 1 in 2 is 0.13 m higher on one side than the other).
const SUNK: f64 = 0.15;

/// The model, read once.
pub fn model() -> &'static Model {
    static MODEL_READ: OnceLock<Model> = OnceLock::new();
    MODEL_READ.get_or_init(|| Model::read(MODEL).expect("the beach post's model is in the program"))
}

/// The triangles of every post on `terrain`'s held chunks.
pub fn triangles(terrain: &Terrain) -> Vec<ModelledVertex> {
    let mut into = Vec::new();
    for (east, north) in terrain.posts() {
        post(
            model(),
            east,
            north,
            terrain.height_or_paper(east, north),
            &mut into,
        );
    }
    into
}

/// How a point of the model whose normal (east, north, up) is `normal` is lit, as its colour: in red what
/// share of the picture's colour it keeps, in green how much it is mixed with white (`modelled_main` in
/// `shader.wgsl`). Whiter towards the light, darker away from it, the crowns' tones, the change over a
/// narrow turn so a bevel between two sides does not flicker.
fn lit(normal: [f64; 3]) -> [u8; 4] {
    let light = trees::light_direction().map(f64::from);
    let facing = normal[0] * light[0] + normal[1] * light[1] + normal[2] * light[2];
    let share = ((facing + 0.02) / 0.04).clamp(0.0, 1.0);
    let share = share * share * (3.0 - 2.0 * share);
    let keeps = trees::UNDERSIDE_KEEPS + (1.0 - trees::UNDERSIDE_KEEPS) * share;
    let white = trees::LIT_WHITE * share;
    [
        (keeps * 255.0).round() as u8,
        (white * 255.0).round() as u8,
        0,
        255,
    ]
}

/// The model's triangles for a post whose foot is at `east`, `north` on ground `ground` high: its width
/// made `WIDTH`, its length `HEIGHT` and `SUNK`, its foot `SUNK` under the ground. glTF's axes are x east,
/// y up and z south.
fn post(model: &Model, east: f64, north: f64, ground: f64, into: &mut Vec<ModelledVertex>) {
    let (least, most) = model.bounds();
    let middle = |axis: usize| f64::from(least[axis] + most[axis]) / 2.0;
    let across = f64::from((most[0] - least[0]).max(most[2] - least[2]));
    let (wide, tall) = (
        WIDTH / across,
        (HEIGHT + SUNK) / f64::from(most[1] - least[1]),
    );
    let placed: Vec<ModelledVertex> = model
        .points
        .iter()
        .map(|point| {
            let [x, y, z] = point.position.map(f64::from);
            let [normal_x, normal_y, normal_z] = point.normal.map(f64::from);
            // a normal under a stretch is stretched by its inverse
            let normal = [normal_x / wide, -normal_z / wide, normal_y / tall];
            let length =
                (normal[0] * normal[0] + normal[1] * normal[1] + normal[2] * normal[2]).sqrt();
            ModelledVertex {
                position: [
                    (east + (x - middle(0)) * wide) as f32,
                    (north - (z - middle(2)) * wide) as f32,
                    (ground - SUNK + (y - f64::from(least[1])) * tall) as f32,
                ],
                uv: point.uv,
                colour: lit(normal.map(|part| part / length.max(1e-9))),
            }
        })
        .collect();
    into.extend(
        model
            .triangles
            .iter()
            .flat_map(|triangle| triangle.map(|index| placed[index as usize])),
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_post_stands_its_height_over_the_ground_and_goes_into_it() {
        let mut into = Vec::new();
        post(model(), 10.0, -20.0, 1.5, &mut into);
        assert_eq!(into.len(), model().triangles.len() * 3);
        let ups: Vec<f64> = into
            .iter()
            .map(|vertex| f64::from(vertex.position[2]))
            .collect();
        let highest = ups.iter().copied().fold(f64::MIN, f64::max);
        let lowest = ups.iter().copied().fold(f64::MAX, f64::min);
        assert!((highest - (1.5 + HEIGHT)).abs() < 1e-4, "{highest}");
        assert!((lowest - (1.5 - SUNK)).abs() < 1e-4, "{lowest}");
        for vertex in &into {
            assert!((f64::from(vertex.position[0]) - 10.0).abs() <= WIDTH / 2.0 + 0.01);
            assert!((f64::from(vertex.position[1]) + 20.0).abs() <= WIDTH / 2.0 + 0.01);
        }
    }

    #[test]
    fn the_side_towards_the_light_is_lighter_than_the_side_away() {
        // the drawing's light is from the north-west and high
        let west = lit([-1.0, 0.0, 0.0]);
        let east = lit([1.0, 0.0, 0.0]);
        let top = lit([0.0, 0.0, 1.0]);
        assert!(
            west[1] > 0 && east[1] == 0 && east[0] < west[0],
            "{west:?} {east:?}"
        );
        assert_eq!(top, west);
    }

    #[test]
    fn the_head_is_at_the_top() {
        // the sides are red at the head and wood at the foot, in the picture in the middle of their
        // triangles (a point of a triangle is often on the rim of its island of the picture; the top is end
        // grain)
        let model = model();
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
