//! A path: a ribbon as wide as the path that follows the ground, one for each path of the layout.
//!
//! The path's line is cut every `SPACING` metres, and at each point two edge
//! points sit half a width either side, across the line's direction, so the
//! ribbon is exactly as wide as the path in plan wherever it bends. Each edge
//! lies `LIFT` over the ground under it, so it is never under it, and its
//! normal is the ground's. "The ground" is the higher of the surface and of what
//! the ground's lattice draws there: the lattice is linear between its vertices,
//! half a metre apart, so on the sharp lip of a ditch bank it is up to some
//! centimetres over the true surface, and a ribbon lifted from the surface alone
//! has the bank poking through it. Where the ground under the line's middle is under the
//! water (a bridge over a ditch) the ribbon holds the height of the banks
//! across the gap (`bridge`), and where an edge is still over higher ground it
//! is lifted to that.

use crate::layout::{Layout, Path};
use crate::point::Point;

use super::bridge;
use super::lattice::Lattice;
use super::materials::{matte, Materials};
use super::parts::{Part, Vertices};
use super::resample;
use super::slope::height_and_normal;

/// How far the ribbon is cut along the path, in metres.
pub(super) const SPACING: f64 = 0.5;
/// How far over the ground an edge of the ribbon lies, in metres.
pub(super) const LIFT: f64 = 0.04;
/// How far past the water the ribbon stays level with the banks, in metres:
/// a ditch's bank runs about as far as the ground is high.
pub(super) const BRIDGE_MARGIN: f64 = 2.0;
/// How rough the path is: a track of earth.
const ROUGHNESS: f64 = 1.0;

/// The ribbon of `path`, as a part over a vertex set of its own, or `None` for a path with no length.
pub(super) fn ribbon(
    path: &Path,
    layout: &Layout,
    lattice: &Lattice,
    ground_vertices: &Vertices,
    materials: &mut Materials,
    set: usize,
) -> Option<(Part, Vertices)> {
    let centres = resample::every(&path.line, SPACING);
    if centres.len() < 2 {
        return None;
    }
    let mut along = vec![0.0];
    for pair in centres.windows(2) {
        along.push(along[along.len() - 1] + pair[0].distance(pair[1]));
    }
    let drawn: Vec<f64> = ground_vertices
        .positions
        .iter()
        .map(|position| position[2])
        .collect();
    // The ground at a point: the surface's height, or the lattice's if that is higher.
    let ground_at = |point: Point, surface: f64| {
        lattice
            .interpolate(&drawn, point)
            .map_or(surface, |drawn| drawn.max(surface))
    };
    // The ground under the middle, and the level of the ribbon there where it is dry
    // (the surface is under the water, the water is not drawn over it).
    let surfaces: Vec<f64> = centres
        .iter()
        .map(|centre| layout.surface.height_near(*centre))
        .collect();
    let wet: Vec<usize> = (0..centres.len())
        .filter(|index| surfaces[*index] < 0.0)
        .collect();
    let dry: Vec<Option<f64>> = (0..centres.len())
        .map(|index| {
            let bridged = wet
                .iter()
                .any(|other| (along[*other] - along[index]).abs() <= BRIDGE_MARGIN);
            (!bridged).then(|| ground_at(centres[index], surfaces[index]) + LIFT)
        })
        .collect();
    let levels = bridge::levels(&dry, &along);

    let mut vertices = Vertices::default();
    for (index, centre) in centres.iter().enumerate() {
        let before = centres[index.saturating_sub(1)];
        let after = centres[(index + 1).min(centres.len() - 1)];
        let direction = after - before;
        let length = direction.length();
        let direction = direction * (1.0 / length);
        let left = Point::new(-direction.y, direction.x);
        // The right edge first, so that `u` runs across from right to left.
        for (side, across) in [(-1.0, 0.0), (1.0, path.width())] {
            let edge = *centre + left * (side * path.width() / 2.0);
            let (height, normal) = height_and_normal(&layout.surface, edge);
            let on_ground = ground_at(edge, height) + LIFT;
            let (level, normal) = if dry[index].is_none() && levels[index] > on_ground {
                (levels[index], [0.0, 0.0, 1.0])
            } else {
                (on_ground, normal)
            };
            vertices.positions.push([edge.x, edge.y, level]);
            vertices.normals.push(normal);
            vertices.uvs.push([across, along[index]]);
        }
    }
    let mut indices = Vec::new();
    for index in 0..centres.len() as u32 - 1 {
        let (right, left) = (2 * index, 2 * index + 1);
        let (next_right, next_left) = (right + 2, left + 2);
        indices.extend_from_slice(&[right, next_right, next_left, right, next_left, left]);
    }
    Some((
        Part {
            name: "path".to_owned(),
            vertices: set,
            indices,
            material: materials.id(matte("path", crate::svg::PATH_FILL, ROUGHNESS)),
        },
        vertices,
    ))
}
