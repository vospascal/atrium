//! The map as a slab: along every rim side a wall of soil from the surface down
//! to `SLAB` under the level of the sea, round the sea as well. The top of a wall
//! follows the ground (`Terrain::height`) at every point along the side where the
//! surface bends (a point at least every metre), so the wall meets the surface
//! exactly. Pure: the triangles are a function of the rim
//! and the terrain.

use crate::rim::Side;
use crate::terrain::{Terrain, WorldVertex};

/// The soil of the cut face. This is the generator's own value for the cut face
/// of its tilted view (`SOIL`, `#917a57`, in `crates/tiles/src/svg/palette.rs`),
/// which the crate does not export: if it changes there it must be changed here.
pub const SOIL: [u8; 3] = [0x91, 0x7a, 0x57];

/// How far a wall's top stands above the surface, in metres: a few millimetres, for
/// the rounding of the numbers the GPU is given (a position of a few hundred metres is
/// good to 0.03 mm in f32, a height of 14 m to 0.001 mm), so no hair of the background
/// shows along the rim.
const TOP_OVERLAP: f64 = 0.002;

/// How far the slab goes on down under the level of the sea, in metres: the thick edge of earth every sketch of a tile has
/// (`docs/sketches/campsite-sheep-tile-wide.png`), by eye. Flat land stands a metre or so over the sea, and its wall alone
/// was a thin dark line.
const SLAB: f64 = 1.5;

/// How much darker the soil is at the foot of the slab than under the grass.
const FOOT_SHADE: f64 = 0.75;

/// Where along a side (0 at its start, 1 at its end) the surface bends: where the
/// side crosses a line of the grid of samples (east or north a whole metre) or the
/// diagonal of a cell (east plus north a whole number: the cells of a chunk are
/// split from their north-west to their south-east corner, and the corners of
/// chunks are whole multiples of 128 m, so these lines are the same in every
/// chunk). Between two of them the surface along the side is one straight line, so a
/// wall whose top is taken at each of them and joined by straight lines is on the
/// surface exactly. They are at most a metre apart.
pub fn bends(side: &Side) -> Vec<f64> {
    let (east_change, north_change) = (side.to.0 - side.from.0, side.to.1 - side.from.1);
    let mut along = vec![0.0, 1.0];
    let mut crossings = |start: f64, change: f64| {
        if change.abs() < 1e-12 {
            return;
        }
        let (low, high) = (start.min(start + change), start.max(start + change));
        let mut line = low.floor() + 1.0;
        while line < high {
            along.push((line - start) / change);
            line += 1.0;
        }
    };
    crossings(side.from.0, east_change);
    crossings(side.from.1, north_change);
    crossings(side.from.0 + side.from.1, east_change + north_change);
    along.sort_by(f64::total_cmp);
    along.dedup_by(|later, earlier| *later - *earlier < 1e-9);
    along
}

fn foot_colour() -> [u8; 4] {
    let [red, green, blue] = SOIL.map(|channel| (f64::from(channel) * FOOT_SHADE).round() as u8);
    [red, green, blue, 255]
}

/// The triangles of the walls along `sides`. A stretch of a side whose ends have no
/// height (it is off the chunks that are loaded) is left out.
pub fn triangles(sides: &[Side], terrain: &Terrain) -> Vec<WorldVertex> {
    let colour = [SOIL[0], SOIL[1], SOIL[2], 255];
    let deep = foot_colour();
    let mut vertices = Vec::new();
    for side in sides {
        let along = bends(side);
        let point = |at: f64| {
            (
                side.from.0 + (side.to.0 - side.from.0) * at,
                side.from.1 + (side.to.1 - side.from.1) * at,
            )
        };
        let tops: Vec<Option<f64>> = along
            .iter()
            .map(|at| {
                let (east, north) = point(*at);
                terrain.height(east, north)
            })
            .collect();
        for part in 0..along.len() - 1 {
            let (Some(left), Some(right)) = (tops[part], tops[part + 1]) else {
                continue;
            };
            let (from, to) = (point(along[part]), point(along[part + 1]));
            let corner = |at: (f64, f64), height: f64, colour: [u8; 4]| WorldVertex {
                position: [at.0 as f32, at.1 as f32, height as f32],
                colour,
            };
            let (top_from, top_to) = (
                corner(from, left.max(0.0) + TOP_OVERLAP, colour),
                corner(to, right.max(0.0) + TOP_OVERLAP, colour),
            );
            let (foot_from, foot_to) = (corner(from, -SLAB, deep), corner(to, -SLAB, deep));
            vertices.extend([top_from, foot_from, foot_to, top_from, foot_to, top_to]);
        }
    }
    vertices
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fixtures::{highest_piece, started_terrain};

    fn side_at(east: f64, north: f64, length: f64) -> Side {
        Side {
            kind: atrium_tiles::TileKind::Pasture,
            from: (east, north),
            to: (east + length, north),
        }
    }

    #[test]
    fn without_any_ground_there_are_no_walls() {
        assert!(triangles(&[side_at(10.0, 10.0, 10.0)], &Terrain::new()).is_empty());
    }

    #[test]
    fn the_soil_is_the_generators() {
        assert_eq!(SOIL, [0x91, 0x7a, 0x57]);
    }

    /// A wall stands from the surface down to the slab's foot: its top at every metre along the side
    /// is the lookup's height there.
    #[test]
    fn a_wall_goes_from_the_surface_to_the_slabs_foot_with_its_top_on_the_ground() {
        let terrain = started_terrain();
        let (_, (east, north, top)) = highest_piece();
        assert!(top > 3.0);
        let side = side_at(east - 6.0, north, 12.0);
        let vertices = triangles(&[side], terrain);
        // a quad of two triangles between each two points where the surface bends: at least one a metre
        assert!(
            vertices.len() >= 12 * 6 && vertices.len().is_multiple_of(6),
            "{}",
            vertices.len()
        );
        let mut tops = 0;
        for vertex in &vertices {
            let (at_east, at_north, up) = (
                f64::from(vertex.position[0]),
                f64::from(vertex.position[1]),
                f64::from(vertex.position[2]),
            );
            assert!(
                (at_north - north).abs() < 1e-3,
                "the wall stands on the side"
            );
            if (up + SLAB).abs() < 1e-6 {
                assert_eq!(vertex.colour, foot_colour());
                continue;
            }
            let surface = terrain.height(at_east, at_north).unwrap();
            assert!(
                (up - surface - TOP_OVERLAP).abs() < 1e-3,
                "the top meets the surface: {up} over {surface} at {at_east}"
            );
            tops += 1;
        }
        assert!(tops >= 12 * 2, "{tops} vertices on the top");
    }

    /// Between two points where the surface bends the top is straight and so is the surface: it is
    /// never below it, and never more than the overlap and the rounding above it.
    #[test]
    fn the_wall_top_is_never_below_the_surface_between_its_samples() {
        let terrain = started_terrain();
        let (_, (east, north, _)) = highest_piece();
        let side = side_at(east - 20.0, north - 0.37, 40.0);
        let vertices = triangles(&[side], terrain);
        for quad in vertices.chunks(6) {
            // the top edge runs from the first vertex to the last (see the order of `triangles`)
            let (from, to) = (quad[0].position, quad[5].position);
            for part in 0..=10 {
                let along = f64::from(part) / 10.0;
                let at_east = f64::from(from[0]) + (f64::from(to[0]) - f64::from(from[0])) * along;
                let at_north = f64::from(from[1]) + (f64::from(to[1]) - f64::from(from[1])) * along;
                let top = f64::from(from[2]) + (f64::from(to[2]) - f64::from(from[2])) * along;
                let surface = terrain.height_or_paper(at_east, at_north);
                assert!(top >= surface - 1e-4, "{top} under {surface} at {at_east}");
                assert!(
                    top <= surface + 2.0 * TOP_OVERLAP + 1e-3,
                    "{top} over {surface} at {at_east}"
                );
            }
        }
    }

    #[test]
    fn the_bends_of_a_side_are_where_it_crosses_the_grid_and_the_cells_diagonals() {
        let side = side_at(0.5, 0.25, 3.0);
        let along = bends(&side);
        // east 1, 2, 3 and north never; east plus north: 1, 2, 3 (starts at 0.75, ends 3.75)
        assert_eq!(along.first(), Some(&0.0));
        assert_eq!(along.last(), Some(&1.0));
        let points: Vec<f64> = along.iter().map(|at| 0.5 + 3.0 * at).collect();
        for east in [1.0, 2.0, 3.0] {
            assert!(
                points.iter().any(|point| (point - east).abs() < 1e-9),
                "east {east}"
            );
        }
        for sum in [1.0, 2.0, 3.0] {
            assert!(
                points.iter().any(|point| (point + 0.25 - sum).abs() < 1e-9),
                "sum {sum}"
            );
        }
        assert!(along.windows(2).all(|pair| pair[1] > pair[0]));
        // any direction: at most a metre between
        for (from, to) in [
            ((0.3, 0.2), (7.9, 6.1)),
            ((5.0, 5.0), (5.0, -6.2)),
            ((9.9, 1.1), (1.2, 1.1)),
        ] {
            let side = Side {
                kind: atrium_tiles::TileKind::Pasture,
                from,
                to,
            };
            let length = (to.0 - from.0).hypot(to.1 - from.1);
            let along = bends(&side);
            assert!(along
                .windows(2)
                .all(|pair| (pair[1] - pair[0]) * length <= 1.0 + 1e-9));
        }
    }

    #[test]
    fn round_the_sea_the_slab_goes_on() {
        let terrain = started_terrain();
        // the start map has the sea on its west side: find where the surface is 0 along a line
        let (east, north) = (-30.0, -200.0);
        let found = (0..80).find_map(|step| {
            let at = east + f64::from(step) * 2.0;
            terrain
                .height(at, north)
                .filter(|height| {
                    *height < 0.001
                        && terrain
                            .height(at + 8.0, north)
                            .is_some_and(|there| there < 0.001)
                })
                .map(|_| at)
        });
        let at = found.expect("the sea is at 0");
        let vertices = triangles(&[side_at(at, north, 6.0)], terrain);
        assert!(!vertices.is_empty());
        assert!(vertices.iter().all(|vertex| vertex.position[2] < 0.01));
    }

    #[test]
    fn a_stretch_with_no_height_at_an_end_is_left_out_and_the_rest_stays() {
        let terrain = started_terrain();
        let (_, (east, north, _)) = highest_piece();
        // a side that runs off the loaded chunks: the part off them has no wall
        let far = 100_000.0;
        let long = Side {
            kind: atrium_tiles::TileKind::Pasture,
            from: (east - 3.0, north),
            to: (far, north),
        };
        assert!(
            triangles(&[long], terrain).is_empty()
                || triangles(&[long], terrain).len() < 6 * 100_000
        );
        let short = triangles(&[side_at(east - 3.0, north, 6.0)], terrain);
        assert!(short.len() >= 6 * 6);
    }
}
