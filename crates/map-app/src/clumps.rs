//! A raised bog's sphagnum standing up in clumps: round domes of moss, each a copy of one shape (`SHAPE`) set where
//! a lattice puts it, as wide and tall as its own number says. The ground's shader paints the same domes' light and
//! shade over the moss (`moss_dome` in `water.wgsl`, from the constants here), so a clump drawn as a shape and its
//! paint are one: the shape gives it its outline against what is behind it, the paint the light on it where the
//! ground is too coarse to carry it (a sample a metre).
//!
//! Sizes (Pascal 2026-12-15, after pictures of a moss carpet and a stylised moss): "15~35/45" cm of height, the width
//! bigger, "clumps & mats are bigger": a clump is 1 to 3 m across, most a few to 15 cm tall and a few up to 45 cm,
//! and a quarter of the places have none.

use crate::ground::Ground;
use atrium_tiles::{Heights, Piece};

/// The lattice the clumps are set on, a clump a cell: this many metres a cell.
pub const DOME_ACROSS: f64 = 1.6;
/// A clump's radius, a share of a cell between these two, from its own number.
pub const DOME_SMALLEST: f64 = 0.3;
pub const DOME_LARGEST: f64 = 0.95;
/// The share of the lattice's cells with no clump: there the moss lies flat between them, so the clumps do not read
/// as a pattern (Pascal 2026-12-15: "they're like all the same, I'd rather see some bigger and smaller").
pub const DOME_EMPTY: f64 = 0.25;
/// A clump's height at its top, in metres, whatever its width: `DOME_LOWEST` plus `DOME_HIGHEST - DOME_LOWEST` times its
/// own number to the power `DOME_HEIGHT_SKEW`, so most clumps are low and few reach the most (Pascal 2026-12-15: "why
/// not some that go like 10cm ... some go max, most not").
pub const DOME_LOWEST: f64 = 0.06;
pub const DOME_HIGHEST: f64 = 0.45;
pub const DOME_HEIGHT_SKEW: f64 = 3.0;
/// The lattice is turned against the world's axes by this rotation (its columns, as WGSL's `mat2x2` takes them),
/// so no row of clumps lies along a hex side, and moved this many cells.
pub const TURN: [[f64; 2]; 2] = [[0.6, -0.8], [0.8, 0.6]];
pub const SHIFT: f64 = 57.0;
/// Where a clump's middle lies in its cell: this far in from either side, so with the largest radius no clump
/// reaches past the next cell and the shader need only look at a cell and the eight round it.
pub const MIDDLE_IN: f64 = 0.3;

/// The rings and sides of the shape a clump is drawn as, and how far its skirt goes into the ground under its edge,
/// in metres, so a clump on a slope or over a hollow of the mesh does not stand on air.
const RINGS: usize = 5;
const SIDES: usize = 40;
const SKIRT_SINK: f32 = 0.12;

/// A point of the clump shape: east and north on a circle of radius 1, the share of the clump's top height it stands
/// at, and metres more (the skirt's sink, negative).
pub type ShapePoint = [f32; 4];

/// A clump: its middle east and north, the ground's height under it, its radius and the height of its top, in metres,
/// and the turns of its outline's three waves (`outline`), in radians.
pub type Clump = [f32; 8];

/// How deep a clump's outline is lobed: it is no circle but bulges and bays, as a cushion of moss grows (Pascal
/// 2026-12-15: "why are they always circle or oval, why not more like shapes like that", with a blob of four or five
/// lobes; deeper lobes weighted to three and five bulges were "not better"). Its radius towards an angle is `outline` of it: waves of 2, 3 and 5 to a turn weighted `LOBE_WEIGHTS`, at
/// the clump's own turns, so its radius runs from 1 down to (1 - depth) / (1 + depth) of the clump's. By eye.
pub const LOBE_DEPTH: f64 = 0.4;
pub const LOBE_WEIGHTS: [f64; 3] = [0.5, 0.3, 0.2];
const LOBE_WAVES: [f64; 3] = [2.0, 3.0, 5.0];

/// A clump's radius towards `angle` (radians from east), as a share of its radius, for its outline's `turns`.
pub fn outline(angle: f64, turns: [f64; 3]) -> f64 {
    let waves: f64 = (0..3)
        .map(|wave| LOBE_WEIGHTS[wave] * (LOBE_WAVES[wave] * angle + turns[wave]).cos())
        .sum();
    (1.0 + LOBE_DEPTH * waves) / (1.0 + LOBE_DEPTH)
}

/// How high a point is up a clump, as a share of its top, `inside` being 1 less the square of its distance over the
/// radius: round over the top, rising from the hollow at its edge (`moss_dome` in `water.wgsl`).
fn profile(inside: f64) -> f64 {
    inside * (2.0 - inside)
}

/// The shape every clump is a copy of, and the triangles of it (counter-clockwise from above).
pub fn shape() -> (Vec<ShapePoint>, Vec<u16>) {
    let mut points = vec![[0.0, 0.0, 1.0, 0.0]];
    for ring in 1..=RINGS {
        let distance = ring as f64 / RINGS as f64;
        for side in 0..SIDES {
            let angle = std::f64::consts::TAU * side as f64 / SIDES as f64;
            points.push([
                (distance * angle.cos()) as f32,
                (distance * angle.sin()) as f32,
                profile(1.0 - distance * distance) as f32,
                0.0,
            ]);
        }
    }
    // the skirt: under the edge, down into the ground
    for side in 0..SIDES {
        let angle = std::f64::consts::TAU * side as f64 / SIDES as f64;
        points.push([angle.cos() as f32, angle.sin() as f32, 0.0, -SKIRT_SINK]);
    }
    let ring_start = |ring: usize| (1 + (ring - 1) * SIDES) as u16;
    let mut triangles = Vec::new();
    for side in 0..SIDES {
        let next = (side + 1) % SIDES;
        triangles.extend([0, ring_start(1) + side as u16, ring_start(1) + next as u16]);
    }
    for ring in 1..=RINGS {
        let (inner, outer) = (ring_start(ring), ring_start(ring + 1));
        for side in 0..SIDES {
            let next = (side + 1) % SIDES;
            let (a, b) = (inner + side as u16, inner + next as u16);
            let (c, d) = (outer + side as u16, outer + next as u16);
            triangles.extend([a, c, d, a, d, b]);
        }
    }
    (points, triangles)
}

/// A number from 0 to 1 belonging to a cell and a salt (`moss_hash` in `water.wgsl`, bit for bit).
fn hash(cell: (i32, i32), salt: u32) -> f64 {
    let mut value = (cell.0 as u32).wrapping_mul(1_597_334_677)
        ^ (cell.1 as u32).wrapping_mul(3_812_015_801)
        ^ salt.wrapping_mul(2_798_796_415);
    value = (value ^ (value >> 16)).wrapping_mul(2_246_822_519);
    value = (value ^ (value >> 13)).wrapping_mul(3_266_489_917);
    value ^= value >> 16;
    f64::from(value >> 8) / 16_777_216.0
}

/// The lattice's point for a place of the world, in cells.
fn to_lattice(east: f64, north: f64) -> (f64, f64) {
    let (x, y) = (east / DOME_ACROSS, north / DOME_ACROSS);
    (
        TURN[0][0] * x + TURN[1][0] * y + SHIFT,
        TURN[0][1] * x + TURN[1][1] * y + SHIFT,
    )
}

/// The place of the world of a lattice point: the turn's transpose undoes it.
fn to_world(at: (f64, f64)) -> (f64, f64) {
    let (a, b) = (at.0 - SHIFT, at.1 - SHIFT);
    (
        DOME_ACROSS * (TURN[0][0] * a + TURN[0][1] * b),
        DOME_ACROSS * (TURN[1][0] * a + TURN[1][1] * b),
    )
}

/// A clump's middle in the world, its radius and height in metres, and its outline's turns.
type Shaped = ((f64, f64), f64, f64, [f64; 3]);

/// The clump of a lattice cell, if it has one: its middle in the world, its radius and its height, in metres.
fn clump_of(cell: (i32, i32)) -> Option<Shaped> {
    if hash(cell, 828) < DOME_EMPTY {
        return None;
    }
    let middle = (
        f64::from(cell.0) + MIDDLE_IN + (1.0 - 2.0 * MIDDLE_IN) * hash(cell, 824),
        f64::from(cell.1) + MIDDLE_IN + (1.0 - 2.0 * MIDDLE_IN) * hash(cell, 825),
    );
    let radius = DOME_SMALLEST + (DOME_LARGEST - DOME_SMALLEST) * hash(cell, 826);
    let top = DOME_LOWEST + (DOME_HIGHEST - DOME_LOWEST) * hash(cell, 829).powf(DOME_HEIGHT_SKEW);
    let turns = [830, 831, 832].map(|salt| std::f64::consts::TAU * hash(cell, salt));
    Some((to_world(middle), radius * DOME_ACROSS, top, turns))
}

/// The clumps whose middles lie in `piece` and that stand wholly on its moss: at their middle and at four points of
/// their edge the ground is sphagnum (so none hangs over a pool, a path or another kind's ground). A clump stands on
/// the lowest sample round its middle.
pub fn clumps(piece: Piece, ground: &Ground) -> Vec<Clump> {
    let (west, north) = piece.corner();
    let (east, south) = (west + Piece::SIDE, north - Piece::SIDE);
    let corners =
        [(west, north), (east, north), (west, south), (east, south)].map(|(e, n)| to_lattice(e, n));
    let lowest = |pick: fn(&(f64, f64)) -> f64| {
        corners
            .iter()
            .map(pick)
            .fold(f64::INFINITY, f64::min)
            .floor() as i32
    };
    let highest = |pick: fn(&(f64, f64)) -> f64| {
        corners
            .iter()
            .map(pick)
            .fold(f64::NEG_INFINITY, f64::max)
            .ceil() as i32
    };
    let sample = |at_east: f64, at_north: f64| {
        let column = ((at_east - west) / Heights::STEP).round();
        let row = ((north - at_north) / Heights::STEP).round();
        (column >= 0.0 && row >= 0.0).then_some((column as usize, row as usize))
    };
    let mut clumps = Vec::new();
    for x in lowest(|at| at.0)..=highest(|at| at.0) {
        for y in lowest(|at| at.1)..=highest(|at| at.1) {
            let Some(((middle_east, middle_north), radius, top, turns)) = clump_of((x, y)) else {
                continue;
            };
            let in_piece = (west..east).contains(&middle_east)
                && south < middle_north
                && middle_north <= north;
            if !in_piece {
                continue;
            }
            let reach = 0.9 * radius;
            let on_moss = [
                (0.0, 0.0),
                (reach, 0.0),
                (-reach, 0.0),
                (0.0, reach),
                (0.0, -reach),
            ]
            .iter()
            .all(|(along_east, along_north)| {
                sample(middle_east + along_east, middle_north + along_north)
                    .is_some_and(|(column, row)| ground.moss(column, row))
            });
            if !on_moss {
                continue;
            }
            let column = ((middle_east - west) / Heights::STEP).floor() as usize;
            let row = ((north - middle_north) / Heights::STEP).floor() as usize;
            let base = [(0, 0), (1, 0), (0, 1), (1, 1)]
                .iter()
                .filter_map(|(across, down)| ground.at(column + across, row + down))
                .fold(f32::INFINITY, f32::min);
            if base.is_finite() {
                clumps.push([
                    middle_east as f32,
                    middle_north as f32,
                    base,
                    radius as f32,
                    top as f32,
                    turns[0] as f32,
                    turns[1] as f32,
                    turns[2] as f32,
                ]);
            }
        }
    }
    clumps
}

/// The height of the top of `clumps` over a point, in metres, or `None` where none of them is over it.
pub fn surface(clumps: &[Clump], east: f64, north: f64) -> Option<f64> {
    clumps
        .iter()
        .filter_map(|clump| {
            let [middle_east, middle_north, base, radius, top, first, second, third] =
                clump.map(f64::from);
            let (along, down) = (east - middle_east, north - middle_north);
            let reach = radius * outline(down.atan2(along), [first, second, third]);
            let inside = 1.0 - (along * along + down * down) / reach.powi(2);
            (inside > 0.0).then(|| base + top * profile(inside))
        })
        .reduce(f64::max)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_surface_is_the_clumps_top_at_its_middle_its_base_at_its_edge_and_none_outside() {
        // with its turns all 0 the outline reaches its full radius due east
        let clumps = [[10.0, 20.0, 1.0, 2.0, 0.3, 0.0, 0.0, 0.0]];
        assert!((surface(&clumps, 10.0, 20.0).unwrap() - 1.3).abs() < 1e-6);
        assert!((surface(&clumps, 11.999, 20.0).unwrap() - 1.0).abs() < 1e-3);
        assert_eq!(surface(&clumps, 12.5, 20.0), None);
    }

    #[test]
    fn an_outline_reaches_at_most_the_radius_and_bays_in_to_a_share_of_it() {
        for cell in 0..200 {
            let turns = [830, 831, 832].map(|salt| std::f64::consts::TAU * hash((cell, 7), salt));
            let reach: Vec<f64> = (0..360)
                .map(|degree| outline(f64::from(degree).to_radians(), turns))
                .collect();
            let lowest = reach.iter().copied().fold(f64::MAX, f64::min);
            let highest = reach.iter().copied().fold(0.0, f64::max);
            assert!(highest <= 1.0 + 1e-12);
            assert!(lowest >= (1.0 - LOBE_DEPTH) / (1.0 + LOBE_DEPTH) - 1e-12);
            assert!(
                highest - lowest > 0.1,
                "{cell}: {lowest} to {highest}, nearly round"
            );
        }
    }

    #[test]
    fn the_lattice_and_back_is_the_same_place() {
        for (east, north) in [(0.0, 0.0), (130.5, -77.25), (-4000.0, 9001.0)] {
            let back = to_world(to_lattice(east, north));
            assert!(
                (back.0 - east).abs() < 1e-9 && (back.1 - north).abs() < 1e-9,
                "{back:?}"
            );
        }
    }

    #[test]
    fn a_clump_is_1_to_3_metres_across_most_are_low_few_are_45_centimetres_and_a_quarter_of_the_cells_have_none(
    ) {
        let (mut empty, mut low, mut high, mut all) = (0, 0, 0, 0);
        for x in -20..20 {
            for y in -20..20 {
                let Some((_, radius, top, _)) = clump_of((x, y)) else {
                    empty += 1;
                    continue;
                };
                all += 1;
                assert!((0.96..=3.04).contains(&(2.0 * radius)), "{radius}");
                assert!((DOME_LOWEST..=DOME_HIGHEST).contains(&top), "{top}");
                low += usize::from(top < 0.15);
                high += usize::from(top > 0.35);
            }
        }
        assert!((300..500).contains(&empty), "{empty} of 1600 empty");
        // a number cubed is under 0.23 (a top under 15 cm) for 61 % of clumps, over 0.74 (35 cm) for 10 %
        assert!(low * 2 > all, "{low} of {all} low");
        assert!(high * 20 < all * 3 && high > 0, "{high} of {all} high");
    }

    #[test]
    fn no_clump_reaches_past_the_cells_round_its_own() {
        // the shader looks at a cell and its eight neighbours; a clump's reach past its cell is under one cell
        assert!(MIDDLE_IN - DOME_LARGEST > -1.0);
        assert!(1.0 - MIDDLE_IN + DOME_LARGEST < 2.0);
    }

    #[test]
    fn the_hash_is_the_shaders() {
        // moss_hash(vec2<i32>(3, -7), 824u), worked by hand with the same steps in u32
        let mut value = 3u32.wrapping_mul(1_597_334_677)
            ^ (-7i32 as u32).wrapping_mul(3_812_015_801)
            ^ 824u32.wrapping_mul(2_798_796_415);
        value = (value ^ (value >> 16)).wrapping_mul(2_246_822_519);
        value = (value ^ (value >> 13)).wrapping_mul(3_266_489_917);
        value ^= value >> 16;
        assert_eq!(hash((3, -7), 824), f64::from(value >> 8) / 16_777_216.0);
        assert!((0.0..1.0).contains(&hash((3, -7), 824)));
    }

    #[test]
    fn the_shape_is_closed_round_and_its_top_is_the_clumps_top() {
        let (points, triangles) = shape();
        assert_eq!(points.len(), 1 + (RINGS + 1) * SIDES);
        assert!(triangles
            .iter()
            .all(|&index| (index as usize) < points.len()));
        assert_eq!(points[0][2], 1.0);
        // the outer ring stands at the ground, the skirt under it
        let edge = &points[1 + (RINGS - 1) * SIDES];
        assert!(edge[2].abs() < 1e-6);
        assert!(points.last().unwrap()[3] < 0.0);
    }
}
