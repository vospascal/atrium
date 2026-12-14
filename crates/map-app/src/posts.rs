//! The beach posts (strandpalen) standing: a square post of wood with a painted head, as Pascal's model
//! has it (`docs/sketches/strandpaal.glb` and `.png`), drawn as the map draws a thing that stands: flat
//! colours, the side towards the drawing's light a little whiter and the side away from it darker, with
//! the trees' tones (`trees.rs`). The generator says where each stands (`Pieces::posts`); the foot is on
//! the drawn ground. Pure: the triangles are a function of where the posts are and of the ground.

use crate::terrain::{Terrain, WorldVertex};
use crate::trees;

/// How high a post stands over the sand, and how wide it is, in metres. A post is 4 to 5 m long and 20 to
/// 25 cm square, and stands 1 to 2.5 m out of the sand, which shifts round it (Pascal, 2026-12-14); the
/// height within that by eye, from the model's proportion (1.90 high to 0.22 wide).
pub const HEIGHT: f64 = 2.2;
pub const WIDTH: f64 = 0.25;

/// How far a post goes down into the sand, in metres: deep enough that its foot is under the ground on a
/// beach's slope (a post 0.25 m wide on a slope of 1 in 2 is 0.13 m higher on one side than the other).
const SUNK: f64 = 0.3;

/// The paint and the wood, from the top down, each with the share of the height it takes, read off the
/// model's picture: a red head, a thin black and a thin red band, a black band, and the bare weathered
/// wood under it.
const BANDS: [([u8; 3], f64); 5] = [
    ([0xc0, 0x2c, 0x2a], 0.19),
    ([0x2e, 0x2c, 0x2a], 0.03),
    ([0xc0, 0x2c, 0x2a], 0.03),
    ([0x2e, 0x2c, 0x2a], 0.18),
    ([0xa9, 0xa2, 0x96], 0.57),
];

/// The triangles of every post on `terrain`'s held chunks.
pub fn triangles(terrain: &Terrain) -> Vec<WorldVertex> {
    let mut into = Vec::new();
    for (east, north) in terrain.posts() {
        post(east, north, terrain.height_or_paper(east, north), &mut into);
    }
    into
}

/// The colour of a face of the post whose outward normal is `normal`: whiter towards the light, darker
/// away from it, the crowns' tones.
fn toned(colour: [u8; 3], normal: [f64; 3]) -> [u8; 4] {
    let light = trees::light_direction().map(f64::from);
    let facing = normal[0] * light[0] + normal[1] * light[1] + normal[2] * light[2];
    let channel = |value: u8| {
        let value = f64::from(value);
        let toned = if facing > 0.0 {
            value + (255.0 - value) * trees::LIT_WHITE
        } else {
            value * trees::UNDERSIDE_KEEPS
        };
        toned.round().clamp(0.0, 255.0) as u8
    };
    [
        channel(colour[0]),
        channel(colour[1]),
        channel(colour[2]),
        255,
    ]
}

/// The four sides of each band and the top of a post whose foot is at `east`, `north` on ground `ground`
/// high, sides facing east, north, west and south.
fn post(east: f64, north: f64, ground: f64, into: &mut Vec<WorldVertex>) {
    let half = WIDTH / 2.0;
    let corners = [
        (east + half, north - half),
        (east + half, north + half),
        (east - half, north + half),
        (east - half, north - half),
    ];
    let mut top = ground + HEIGHT;
    for (index, (colour, share)) in BANDS.iter().enumerate() {
        let bottom = if index + 1 == BANDS.len() {
            ground - SUNK
        } else {
            top - share * HEIGHT
        };
        for side in 0..4 {
            let (from, to) = (corners[side], corners[(side + 1) % 4]);
            // the outward normal of the side from `from` to `to`, the corners going round anticlockwise
            let normal = [to.1 - from.1, from.0 - to.0, 0.0];
            let length = normal[0].hypot(normal[1]);
            let tone = toned(*colour, normal.map(|part| part / length));
            let at = |(east, north): (f64, f64), up: f64| WorldVertex {
                position: [east as f32, north as f32, up as f32],
                colour: tone,
            };
            into.extend([
                at(from, bottom),
                at(to, bottom),
                at(to, top),
                at(from, bottom),
                at(to, top),
                at(from, top),
            ]);
        }
        if index == 0 {
            let tone = toned(*colour, [0.0, 0.0, 1.0]);
            let at = |(east, north): (f64, f64)| WorldVertex {
                position: [east as f32, north as f32, top as f32],
                colour: tone,
            };
            into.extend([
                at(corners[0]),
                at(corners[1]),
                at(corners[2]),
                at(corners[0]),
                at(corners[2]),
                at(corners[3]),
            ]);
        }
        top = bottom;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_bands_fill_the_post_and_its_head_is_red() {
        let shares: f64 = BANDS.iter().map(|(_, share)| share).sum();
        assert!((shares - 1.0).abs() < 1e-9, "{shares}");
        assert!(BANDS[0].0[0] > 2 * BANDS[0].0[1]);
    }

    #[test]
    fn a_post_stands_its_height_over_the_ground_and_goes_into_it() {
        let mut into = Vec::new();
        post(10.0, -20.0, 1.5, &mut into);
        // five bands of four sides and the top, two triangles each
        assert_eq!(into.len(), (5 * 4 + 1) * 6);
        let ups: Vec<f64> = into
            .iter()
            .map(|vertex| f64::from(vertex.position[2]))
            .collect();
        let highest = ups.iter().copied().fold(f64::MIN, f64::max);
        let lowest = ups.iter().copied().fold(f64::MAX, f64::min);
        assert!((highest - (1.5 + HEIGHT)).abs() < 1e-5, "{highest}");
        assert!((lowest - (1.5 - SUNK)).abs() < 1e-5, "{lowest}");
        for vertex in &into {
            assert!((f64::from(vertex.position[0]) - 10.0).abs() <= WIDTH / 2.0 + 1e-6);
            assert!((f64::from(vertex.position[1]) + 20.0).abs() <= WIDTH / 2.0 + 1e-6);
        }
    }

    #[test]
    fn the_side_towards_the_light_is_lighter_than_the_side_away() {
        // the drawing's light is from the north-west
        let colour = BANDS[4].0;
        let west = toned(colour, [-1.0, 0.0, 0.0]);
        let east = toned(colour, [1.0, 0.0, 0.0]);
        assert!(
            west[0] > colour[0] && east[0] < colour[0],
            "{west:?} {east:?}"
        );
    }
}
