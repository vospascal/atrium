//! The circle that shows where a person will stand, while the person's button is placing them (as
//! a map app's person is dragged over the map): a pale disc with a dark ring, lying on the ground
//! under the pointer. Pure geometry; the screen says where and how large, the frame draws it as
//! see-through triangles over the world (`Draw::Overlay`).

use crate::terrain::WorldVertex;

/// How many logical pixels across the circle's radius is on the screen, wherever it lies: a fixed
/// size like a pin's, not a size on the ground, so it is as easy to see far off as near. By eye.
pub const RADIUS_LOGICAL_PIXELS: f64 = 18.0;

/// The circle is never smaller on the ground than this, in metres: up close it is a person's place.
pub const LEAST_RADIUS_METRES: f64 = 0.6;

/// How far over the ground the circle lies, in metres: clear of its small rises. By eye.
const LIFT_METRES: f64 = 0.08;

/// The share of the radius the dark ring is wide.
const RING_SHARE: f64 = 0.22;

/// Points round the circle.
const SEGMENTS: usize = 32;

/// The disc, white and see-through, and the ring, as the stack's buttons' text is dark.
const DISC: [u8; 3] = [255, 255, 255];
const DISC_ALPHA: u8 = 110;
const RING: [u8; 3] = [43, 43, 38];
const RING_ALPHA: u8 = 230;

/// The triangles of the circle round `centre` (east, north) with `radius` metres, each point at
/// the height of the ground under it (`height_at`), so it lies on a slope as on flat ground.
pub fn circle(
    centre: (f64, f64),
    radius: f64,
    height_at: impl Fn(f64, f64) -> f64,
) -> Vec<WorldVertex> {
    let vertex = |east: f64, north: f64, colour: [u8; 3], alpha: u8| WorldVertex {
        position: [
            east as f32,
            north as f32,
            (height_at(east, north) + LIFT_METRES) as f32,
        ],
        colour: premultiplied(colour, alpha),
    };
    let at = |segment: usize, share: f64| {
        let angle = segment as f64 / SEGMENTS as f64 * std::f64::consts::TAU;
        (
            centre.0 + radius * share * angle.cos(),
            centre.1 + radius * share * angle.sin(),
        )
    };
    let inner = 1.0 - RING_SHARE;
    let mut triangles = Vec::with_capacity(SEGMENTS * 9);
    for segment in 0..SEGMENTS {
        let next = segment + 1;
        // the disc: a fan from the middle to the ring's inside
        let (from, to) = (at(segment, inner), at(next, inner));
        triangles.push(vertex(centre.0, centre.1, DISC, DISC_ALPHA));
        triangles.push(vertex(from.0, from.1, DISC, DISC_ALPHA));
        triangles.push(vertex(to.0, to.1, DISC, DISC_ALPHA));
        // the ring: two triangles from its inside to its outside
        let (outer_from, outer_to) = (at(segment, 1.0), at(next, 1.0));
        for (east, north) in [from, outer_from, outer_to, from, outer_to, to] {
            triangles.push(vertex(east, north, RING, RING_ALPHA));
        }
    }
    triangles
}

/// A colour with its alpha multiplied in, as the see-through triangles are blended (the path's
/// preview, `path_preview.rs`, blends the same way).
pub fn premultiplied(colour: [u8; 3], alpha: u8) -> [u8; 4] {
    let times = |channel: u8| (u16::from(channel) * u16::from(alpha) / 255) as u8;
    [times(colour[0]), times(colour[1]), times(colour[2]), alpha]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_circle_lies_on_the_ground_under_it_and_reaches_its_radius_and_no_further() {
        let slope = |east: f64, _north: f64| east * 0.1;
        let triangles = circle((10.0, 20.0), 2.0, slope);
        assert_eq!(triangles.len(), SEGMENTS * 9);
        for vertex in &triangles {
            let [east, north, height] = vertex.position.map(f64::from);
            let from_middle = (east - 10.0).hypot(north - 20.0);
            assert!(from_middle <= 2.0 + 1e-4, "{from_middle}");
            assert!((height - (slope(east, north) + LIFT_METRES)).abs() < 1e-4);
        }
        // the ring's outside is the radius, all round
        let outermost = triangles
            .iter()
            .map(|vertex| {
                f64::from(vertex.position[0] - 10.0).hypot(f64::from(vertex.position[1] - 20.0))
            })
            .fold(0.0, f64::max);
        assert!((outermost - 2.0).abs() < 1e-4);
    }

    #[test]
    fn the_colours_are_premultiplied_and_the_ring_is_darker_than_the_disc() {
        assert_eq!(premultiplied([255, 255, 255], 0), [0, 0, 0, 0]);
        assert_eq!(premultiplied([255, 0, 0], 255), [255, 0, 0, 255]);
        let triangles = circle((0.0, 0.0), 1.0, |_, _| 0.0);
        assert_eq!(triangles[0].colour, premultiplied(DISC, DISC_ALPHA));
        assert_eq!(triangles[3].colour, premultiplied(RING, RING_ALPHA));
    }
}
