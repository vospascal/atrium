//! The water: one flat sheet that reaches past every shore.
//!
//! It is made of the lattice triangles that have a vertex below the water
//! (0 m) and every triangle that shares a vertex with one of those. It lies
//! `SHEET` under 0 and the ground is exactly 0 on every shore, so the depth
//! test cuts the shoreline where the ground crosses the water, and lakes,
//! the sea, ponds, streams, ditches, canals and creeks all come out of this
//! one rule with no outline to triangulate.

use crate::flow::flow_at;
use crate::kinds::{rules, TileKind};
use crate::layout::Layout;

use super::lattice::Lattice;
use super::materials::Materials;
use super::parts::{Material, Part, Vertices};

/// How far under 0 the sheet lies, in metres. The ground is exactly 0 on every
/// shore, and two surfaces at one height flicker where they meet.
pub(super) const SHEET: f64 = -0.02;

/// How clear the water is: this much of the light of what is under it is
/// hidden.
const ALPHA: f64 = 0.85;

/// The triangles of the sheet: those with a vertex under the water, and those
/// that share a vertex with one of them.
fn sheet_triangles(lattice: &Lattice, below: &[bool]) -> Vec<[u32; 3]> {
    let wet = |triangle: &[u32; 3]| triangle.iter().any(|index| below[*index as usize]);
    let mut reached = vec![false; lattice.points.len()];
    for triangle in lattice.triangles.iter().filter(|triangle| wet(triangle)) {
        for index in triangle {
            reached[*index as usize] = true;
        }
    }
    lattice
        .triangles
        .iter()
        .filter(|triangle| triangle.iter().any(|index| reached[*index as usize]))
        .copied()
        .collect()
}

/// The sheet, as a part over a vertex set of its own, or `None` when nothing
/// is under the water. `ground` is the lattice's vertices on the surface; `layout` says which
/// way the water runs, by its lines and its lakes.
pub(super) fn sheet(
    lattice: &Lattice,
    ground: &Vertices,
    layout: &Layout,
    materials: &mut Materials,
    set: usize,
) -> Option<(Part, Vertices)> {
    let below: Vec<bool> = ground
        .positions
        .iter()
        .map(|position| position[2] < 0.0)
        .collect();
    if !below.iter().any(|under| *under) {
        return None;
    }
    let triangles = sheet_triangles(lattice, &below);
    // Only the vertices a triangle of the sheet uses, in the lattice's order.
    let mut renumbered = vec![u32::MAX; lattice.points.len()];
    let mut vertices = Vertices::default();
    for index in triangles
        .iter()
        .flatten()
        .copied()
        .collect::<std::collections::BTreeSet<u32>>()
    {
        renumbered[index as usize] = vertices.positions.len() as u32;
        let point = lattice.points[index as usize];
        vertices.positions.push([point.x, point.y, SHEET]);
        vertices.normals.push([0.0, 0.0, 1.0]);
        vertices.uvs.push([point.x, point.y]);
        vertices.flows.push(flow_at(
            &layout.lines,
            &layout.surface,
            &layout.lakes,
            point,
        ));
    }
    let indices = triangles
        .iter()
        .flatten()
        .map(|index| renumbered[*index as usize])
        .collect();
    let part = Part {
        name: "water".to_owned(),
        vertices: set,
        indices,
        material: materials.id(material()),
    };
    Some((part, vertices))
}

/// Blue-grey, the colour of the lake kind, smooth, and a little see-through.
fn material() -> Material {
    let mut water = super::materials::matte("water", rules(TileKind::Lake).fill, 0.15);
    water.base_colour[3] = ALPHA;
    water.blend = true;
    water
}
