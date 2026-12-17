//! The tile under the pointer while a kind is chosen, lit up (Pascal 2026-12-17: "when you want to build
//! something on a existing tile i think it should visualy light up", and of six pictures of a tile in a box of
//! light: "bit less strong but styel like this would work"): a thin light line round the tile, a glow that
//! fades from the line toward the middle, a veil that stands on the line and fades upward, and a few thin rays
//! in the veil, so that the tile is also found among grass. A colour for the line and one for the rest, both
//! white as the look has them, nothing that moves and no bloom.
//! Pure geometry, as `pin.rs` is; the screen says which tile and gives the look's numbers (`frame.look`,
//! `hover_*`), the frame draws it as see-through triangles over the world (`Draw::Overlay`).

use crate::pin::premultiplied;
use crate::terrain::WorldVertex;

/// How far over the ground the line and the glow lie, in metres: clear of its small rises. By eye.
const LIFT_METRES: f64 = 0.08;

/// Each side is cut in this many along it, so that the line follows the ground as a changed tile's flat
/// hexagon does.
const PARTS: usize = 10;

/// The veil is cut at these shares of its height, and is its alpha times `(1 - share)^VEIL_FADE` at each: more
/// of the light is near the ground, as a mist's is, and enough of it high up that the box is seen round what
/// stands on the tile.
const VEIL_ROWS: [f64; 5] = [0.0, 0.1, 0.3, 0.6, 1.0];
const VEIL_FADE: f64 = 1.5;

/// Rays on each side, each half this wide in metres, and each between these shares of the veil's height.
const RAYS_PER_SIDE: usize = 7;
const RAY_HALF_METRES: f64 = 0.07;
const RAY_HEIGHTS: (f64, f64) = (0.45, 1.2);

/// The corners of the tile to light up.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Hover {
    pub corners: [(f64, f64); 6],
}

/// How it is lit: the numbers of `frame.look`. A width is a share of the way from the tile's side to its
/// middle, an alpha is of 255.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Light {
    /// The line's colour, and the colour of the glow, the veil and the rays.
    pub line: [u8; 3],
    pub mist: [u8; 3],
    pub line_alpha: u8,
    pub line_width: f64,
    pub glow_alpha: u8,
    pub glow_width: f64,
    pub veil_alpha: u8,
    pub veil_metres: f64,
    pub ray_alpha: u8,
}

/// The triangles of the light of `hover`, each point of the line and the glow on the ground under it
/// (`height_at`) and the veil and its rays standing over the tile's sides. A part with no alpha or no size
/// has no triangles.
pub fn light(
    hover: &Hover,
    light: &Light,
    height_at: impl Fn(f64, f64) -> f64,
) -> Vec<WorldVertex> {
    let corners = hover.corners;
    let middle = (
        corners.iter().map(|corner| corner.0).sum::<f64>() / 6.0,
        corners.iter().map(|corner| corner.1).sum::<f64>() / 6.0,
    );
    let vertex = |colour: [u8; 3], at: (f64, f64), up: f64, alpha: f64| WorldVertex {
        position: [
            at.0 as f32,
            at.1 as f32,
            (height_at(at.0, at.1) + LIFT_METRES + up) as f32,
        ],
        colour: premultiplied(colour, alpha.round().clamp(0.0, 255.0) as u8),
    };
    // the point a share along a side, and from there a share of the way to the middle
    let on_side = |side: usize, along: f64, inward: f64| {
        let (from, to) = (corners[side], corners[(side + 1) % 6]);
        let at = (
            from.0 + (to.0 - from.0) * along,
            from.1 + (to.1 - from.1) * along,
        );
        (
            at.0 + (middle.0 - at.0) * inward,
            at.1 + (middle.1 - at.1) * inward,
        )
    };
    let mut triangles = Vec::new();
    // a band on the ground from `outer` to `inner` of the way to the middle, with an alpha at each
    let band =
        |colour: [u8; 3], outer: (f64, u8), inner: (f64, u8), triangles: &mut Vec<WorldVertex>| {
            if inner.0 <= outer.0 || (outer.1 == 0 && inner.1 == 0) {
                return;
            }
            let (outer_alpha, inner_alpha) = (f64::from(outer.1), f64::from(inner.1));
            for side in 0..6 {
                for part in 0..PARTS {
                    let (near, far) =
                        (part as f64 / PARTS as f64, (part + 1) as f64 / PARTS as f64);
                    triangles.extend([
                        vertex(colour, on_side(side, near, outer.0), 0.0, outer_alpha),
                        vertex(colour, on_side(side, far, outer.0), 0.0, outer_alpha),
                        vertex(colour, on_side(side, far, inner.0), 0.0, inner_alpha),
                        vertex(colour, on_side(side, near, outer.0), 0.0, outer_alpha),
                        vertex(colour, on_side(side, far, inner.0), 0.0, inner_alpha),
                        vertex(colour, on_side(side, near, inner.0), 0.0, inner_alpha),
                    ]);
                }
            }
        };
    let line = light.line_width.clamp(0.0, 1.0);
    let glow = (line + light.glow_width).clamp(line, 1.0);
    band(
        light.line,
        (0.0, light.line_alpha),
        (line, light.line_alpha),
        &mut triangles,
    );
    band(
        light.mist,
        (line, light.glow_alpha),
        (glow, 0),
        &mut triangles,
    );
    if light.veil_metres <= 0.0 {
        return triangles;
    }
    // a strip standing on a side between two shares along it, from one height and alpha to another
    let mut standing = |side: usize, along: (f64, f64), foot: (f64, f64), top: (f64, f64)| {
        let (near, far) = (on_side(side, along.0, 0.0), on_side(side, along.1, 0.0));
        triangles.extend([
            vertex(light.mist, near, foot.0, foot.1),
            vertex(light.mist, far, foot.0, foot.1),
            vertex(light.mist, far, top.0, top.1),
            vertex(light.mist, near, foot.0, foot.1),
            vertex(light.mist, far, top.0, top.1),
            vertex(light.mist, near, top.0, top.1),
        ]);
    };
    if light.veil_alpha > 0 {
        let row = |share: f64| {
            (
                light.veil_metres * share,
                f64::from(light.veil_alpha) * (1.0 - share).powf(VEIL_FADE),
            )
        };
        for side in 0..6 {
            for part in 0..PARTS {
                let along = (part as f64 / PARTS as f64, (part + 1) as f64 / PARTS as f64);
                for rows in VEIL_ROWS.windows(2) {
                    standing(side, along, row(rows[0]), row(rows[1]));
                }
            }
        }
    }
    if light.ray_alpha > 0 {
        for side in 0..6 {
            let (from, to) = (corners[side], corners[(side + 1) % 6]);
            let half = RAY_HALF_METRES / (to.0 - from.0).hypot(to.1 - from.1);
            for ray in 0..RAYS_PER_SIDE {
                // where in its seventh of the side the ray stands, and how high it goes: the same for
                // every tile, so that the light does not flicker from one tile to the next
                let (place, reach) = (scatter(side, ray, 0), scatter(side, ray, 1));
                let along = ((ray as f64 + place) / RAYS_PER_SIDE as f64).clamp(half, 1.0 - half);
                let height =
                    light.veil_metres * (RAY_HEIGHTS.0 + (RAY_HEIGHTS.1 - RAY_HEIGHTS.0) * reach);
                standing(
                    side,
                    (along - half, along + half),
                    (0.0, f64::from(light.ray_alpha)),
                    (height, 0.0),
                );
            }
        }
    }
    triangles
}

/// The light at `share` of its strength (0 to 1): what is drawn of it where things stand before it.
/// Nothing at no strength.
pub fn weaker(light: &[WorldVertex], share: f64) -> Vec<WorldVertex> {
    if share <= 0.0 {
        return Vec::new();
    }
    let share = share.min(1.0);
    light
        .iter()
        .map(|vertex| WorldVertex {
            position: vertex.position,
            colour: vertex
                .colour
                .map(|channel| (f64::from(channel) * share).round() as u8),
        })
        .collect()
}

/// A number from 0 to 1 for a ray of a side, as scattered as a throw of dice and the same each time.
fn scatter(side: usize, ray: usize, which: u32) -> f64 {
    let mut bits = (side as u32)
        .wrapping_mul(0x9E37_79B1)
        .wrapping_add((ray as u32).wrapping_mul(0x85EB_CA77))
        .wrapping_add(which.wrapping_mul(0xC2B2_AE3D));
    bits ^= bits >> 15;
    bits = bits.wrapping_mul(0x2C1B_3C6D);
    bits ^= bits >> 12;
    bits = bits.wrapping_mul(0x297A_2D39);
    bits ^= bits >> 15;
    f64::from(bits) / f64::from(u32::MAX)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A hexagon ten metres from its middle to a corner, round (100, -50).
    fn tile() -> Hover {
        Hover {
            corners: std::array::from_fn(|corner| {
                let angle = corner as f64 / 6.0 * std::f64::consts::TAU;
                (100.0 + 10.0 * angle.cos(), -50.0 + 10.0 * angle.sin())
            }),
        }
    }

    fn lit(line: u8, glow: u8, veil: u8, ray: u8) -> Light {
        Light {
            line: [255, 250, 230],
            mist: [120, 220, 215],
            line_alpha: line,
            line_width: 0.1,
            glow_alpha: glow,
            glow_width: 0.3,
            veil_alpha: veil,
            veil_metres: 3.0,
            ray_alpha: ray,
        }
    }

    fn from_middle(vertex: &WorldVertex) -> f64 {
        f64::from(vertex.position[0] - 100.0).hypot(f64::from(vertex.position[1] + 50.0))
    }

    #[test]
    fn the_line_is_on_the_ground_round_the_tile_and_the_glow_fades_to_nothing_inside_it() {
        let slope = |east: f64, north: f64| east * 0.1 - north * 0.05;
        let triangles = light(&tile(), &lit(230, 120, 0, 0), slope);
        assert_eq!(triangles.len(), 2 * 6 * PARTS * 6, "a line and a glow");
        let (line, glow) = triangles.split_at(6 * PARTS * 6);
        for vertex in &triangles {
            let [east, north, height] = vertex.position.map(f64::from);
            assert!((height - (slope(east, north) + LIFT_METRES)).abs() < 1e-3);
            assert!(from_middle(vertex) <= 10.0 + 1e-3, "on the tile");
        }
        assert!(line.iter().all(|vertex| vertex.colour[3] == 230));
        // the line reaches the corners, and nothing of the light is nearer the middle than the glow's width
        let outermost = line.iter().map(from_middle).fold(0.0, f64::max);
        assert!((outermost - 10.0).abs() < 1e-3);
        let innermost = triangles.iter().map(from_middle).fold(f64::MAX, f64::min);
        let apothem = 10.0 * (std::f64::consts::PI / 6.0).cos();
        assert!((innermost - apothem * 0.6).abs() < 1e-3, "{innermost}");
        assert_eq!(line[0].colour, premultiplied([255, 250, 230], 230));
        // the glow is at its strongest against the line and nothing at its inside, in the mist's colour
        for vertex in glow {
            let alpha = vertex.colour[3];
            assert!(alpha == 120 || alpha == 0);
            assert_eq!(vertex.colour, premultiplied([120, 220, 215], alpha));
        }
        assert!(glow.iter().any(|vertex| vertex.colour[3] == 0));
    }

    #[test]
    fn the_veil_stands_on_the_sides_strongest_at_its_foot_and_nothing_at_its_top() {
        let flat = |_: f64, _: f64| 2.0;
        let triangles = light(&tile(), &lit(0, 0, 90, 0), flat);
        assert_eq!(
            triangles.len(),
            6 * PARTS * (VEIL_ROWS.len() - 1) * 6,
            "the veil alone"
        );
        let apothem = 10.0 * (std::f64::consts::PI / 6.0).cos();
        for vertex in &triangles {
            assert!(from_middle(vertex) >= apothem - 1e-3, "on a side");
            let share = (f64::from(vertex.position[2]) - 2.0 - LIFT_METRES) / 3.0;
            assert!((-1e-3..=1.0 + 1e-3).contains(&share), "{share}");
            let alpha = (90.0 * (1.0 - share).max(0.0).powf(VEIL_FADE)).round();
            assert!((f64::from(vertex.colour[3]) - alpha).abs() <= 1.0);
        }
        assert!(triangles.iter().any(|vertex| vertex.colour[3] == 90));
        assert!(triangles.iter().any(|vertex| vertex.colour[3] == 0));
    }

    #[test]
    fn the_rays_are_thin_stand_on_the_sides_and_are_of_many_heights() {
        let flat = |_: f64, _: f64| 0.0;
        let triangles = light(&tile(), &lit(0, 0, 0, 200), flat);
        assert_eq!(triangles.len(), 6 * RAYS_PER_SIDE * 6);
        let apothem = 10.0 * (std::f64::consts::PI / 6.0).cos();
        let mut heights = Vec::new();
        for ray in triangles.chunks(6) {
            for vertex in ray {
                let from_middle = from_middle(vertex);
                assert!(
                    (apothem - 1e-3..=10.0 + 1e-3).contains(&from_middle),
                    "on a side"
                );
            }
            // the foot's two points are a ray's width apart, lit; the top's are not lit
            let (near, far, top) = (ray[0], ray[1], ray[2]);
            let width = f64::from(near.position[0] - far.position[0])
                .hypot(f64::from(near.position[1] - far.position[1]));
            assert!((width - 2.0 * RAY_HALF_METRES).abs() < 1e-3, "{width}");
            assert_eq!((near.colour[3], top.colour[3]), (200, 0));
            heights.push(f64::from(top.position[2]) - LIFT_METRES);
        }
        let (lowest, highest) = heights
            .iter()
            .fold((f64::MAX, 0.0_f64), |(low, high), height| {
                (low.min(*height), high.max(*height))
            });
        assert!(lowest >= 3.0 * RAY_HEIGHTS.0 - 1e-3 && highest <= 3.0 * RAY_HEIGHTS.1 + 1e-3);
        assert!(
            highest - lowest > 1.0,
            "of many heights: {lowest} to {highest}"
        );
        // the same tile is lit the same each time
        assert_eq!(triangles, light(&tile(), &lit(0, 0, 0, 200), flat));
    }

    #[test]
    fn the_weaker_light_is_the_same_triangles_at_a_share_of_their_strength() {
        let flat = |_: f64, _: f64| 0.0;
        let whole = light(&tile(), &lit(230, 120, 90, 200), flat);
        let third = weaker(&whole, 1.0 / 3.0);
        assert_eq!(whole.len(), third.len());
        for (whole, third) in whole.iter().zip(&third) {
            assert_eq!(whole.position, third.position);
            for (whole, third) in whole.colour.iter().zip(third.colour) {
                assert!((f64::from(*whole) / 3.0 - f64::from(third)).abs() <= 0.5);
            }
        }
        assert_eq!(weaker(&whole, 1.0), whole);
        assert!(weaker(&whole, 0.0).is_empty());
    }

    #[test]
    fn a_part_with_no_alpha_or_no_size_has_no_triangles() {
        let flat = |_: f64, _: f64| 0.0;
        assert!(light(&tile(), &lit(0, 0, 0, 0), flat).is_empty());
        let no_size = Light {
            line_width: 0.0,
            glow_width: 0.0,
            veil_metres: 0.0,
            ..lit(230, 120, 90, 200)
        };
        assert!(light(&tile(), &no_size, flat).is_empty());
    }
}
