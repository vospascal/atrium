//! The ground: the lattice's vertices lifted to the surface, and its triangles
//! sorted into one part per kind of ground.
//!
//! A vertex's height is the surface's, `height_near` on the rim where the
//! ground under a point is not defined. Its normal is the surface's slope
//! (`slope`). Its texture coordinate is the world position in metres, so a
//! material tiles at real scale. Each triangle belongs to the ground under its
//! centroid; the parts share one set of vertices, so the ground is watertight.
//! Open water is a ground too: its part is the bed under the water.

use std::collections::BTreeMap;

use crate::kinds::{rules, TileKind, FALLBACK_GROUND};
use crate::layout::Layout;
use crate::point::Point;

use super::lattice::Lattice;
use super::materials::{matte, Materials};
use super::parts::{Part, Vertices};
use super::slope::height_and_normal;

/// The vertices of the lattice on the surface of `layout`.
pub(super) fn vertices(layout: &Layout, lattice: &Lattice) -> Vertices {
    let mut vertices = Vertices::default();
    for point in &lattice.points {
        let (height, normal) = height_and_normal(&layout.surface, *point);
        vertices.positions.push([point.x, point.y, height]);
        vertices.normals.push(normal);
        vertices.uvs.push([point.x, point.y]);
    }
    vertices
}

/// The ground under the middle of a triangle.
fn ground_of(layout: &Layout, corners: [Point; 3]) -> TileKind {
    let centroid = (corners[0] + corners[1] + corners[2]) * (1.0 / 3.0);
    // A centroid is inside a hex of the map, which every region covers; the
    // fallback is for the tests to find unused.
    layout.surface.ground(centroid).unwrap_or(FALLBACK_GROUND)
}

/// One part named `ground.<kind>` for each kind that has a triangle, over the
/// vertex set `set`, in the order of `TileKind::ALL`.
pub(super) fn parts(
    layout: &Layout,
    lattice: &Lattice,
    set: usize,
    materials: &mut Materials,
) -> Vec<Part> {
    let mut by_kind: BTreeMap<TileKind, Vec<u32>> = BTreeMap::new();
    for triangle in &lattice.triangles {
        let corners = triangle.map(|index| lattice.points[index as usize]);
        by_kind
            .entry(ground_of(layout, corners))
            .or_default()
            .extend_from_slice(triangle);
    }
    by_kind
        .into_iter()
        .map(|(kind, indices)| {
            let name = format!("ground.{}", kind.name());
            Part {
                material: materials.id(matte(name.clone(), rules(kind).fill, 1.0)),
                name,
                vertices: set,
                indices,
            }
        })
        .collect()
}
