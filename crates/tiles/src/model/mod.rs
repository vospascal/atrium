//! A layout made into a model: named parts of triangles (positions, normals,
//! texture coordinates, a material) and placed copies of shared parts (the
//! trees), in the map's own coordinates: x east, y north, z up, metres, the
//! water at 0. Pure geometry; nothing here knows how it is written out
//! (`crate::glb` does that, and owns the change of axes).
//!
//! What it builds, one file for each:
//!
//! - `lattice`: the welded triangle lattice over every hex;
//! - `ground` (with `slope`): the lattice lifted to the surface, one part per
//!   kind of ground, all over the same vertices;
//! - `water`: one flat sheet that reaches past every shore, with the flow of
//!   the water at each of its vertices (`crate::flow`);
//! - `ribbon` (with `resample` and `bridge`): each path, following the ground
//!   and holding its level across water;
//! - `trees` (with `solids`): placed copies of a crown and a trunk;
//! - `materials` and `colour`: the plain colours of all of it.
//!
//! Not built yet, and listed in the README as the next things it needs:
//! hedges, fences, scrub and the other things that stand on borders, reeds,
//! gates and bridges, the perched pools of bogs and damp meadows, and the cut
//! soil face along the rim.

mod bridge;
mod colour;
mod ground;
mod lattice;
mod materials;
mod parts;
mod resample;
mod ribbon;
mod slope;
mod solids;
#[cfg(test)]
mod tests;
mod trees;
mod water;

use crate::hex::{Hex, SPACING};
use crate::layout::Layout;

use lattice::Lattice;
use materials::Materials;
pub(crate) use parts::{Material, Part, PlacedTree, Placing, Shared, Vertices};

/// A layout made into geometry.
#[derive(Debug)]
pub(crate) struct Model {
    /// The layout's summary line, so that a file says what it is.
    pub(crate) summary: String,
    /// The distance between the centres of neighbouring hexes, in metres.
    pub(crate) spacing: f64,
    pub(crate) materials: Vec<Material>,
    /// The sets of vertices the parts and the shared parts index.
    pub(crate) vertex_sets: Vec<Vertices>,
    /// The ground (one part per kind, over one set), the water and the path.
    pub(crate) parts: Vec<Part>,
    /// The crown and the trunk, when there are trees.
    pub(crate) shared: Vec<Shared>,
    pub(crate) trees: Vec<PlacedTree>,
}

impl Model {
    pub(crate) fn new(layout: &Layout) -> Model {
        let mut materials = Materials::default();
        let mut vertex_sets = Vec::new();
        let mut parts = Vec::new();

        let hexes: Vec<Hex> = layout.hexes.iter().map(|(hex, _)| *hex).collect();
        let lattice = Lattice::new(&hexes);
        let ground_set = vertex_sets.len();
        vertex_sets.push(ground::vertices(layout, &lattice));
        parts.extend(ground::parts(layout, &lattice, ground_set, &mut materials));
        let sheet = water::sheet(
            &lattice,
            &vertex_sets[ground_set],
            layout,
            &mut materials,
            vertex_sets.len(),
        );
        if let Some((part, vertices)) = sheet {
            parts.push(part);
            vertex_sets.push(vertices);
        }
        for path in &layout.paths {
            let ribbon = ribbon::ribbon(
                path,
                layout,
                &lattice,
                &vertex_sets[ground_set],
                &mut materials,
                vertex_sets.len(),
            );
            if let Some((part, vertices)) = ribbon {
                parts.push(part);
                vertex_sets.push(vertices);
            }
        }

        let mut shared = Vec::new();
        let mut trees = Vec::new();
        if !layout.trees.is_empty() {
            // The crown is shared part 0 and the trunk 1.
            for (vertices, indices) in [solids::crown(), solids::trunk()] {
                shared.push(Shared {
                    vertices: vertex_sets.len(),
                    indices,
                });
                vertex_sets.push(vertices);
            }
            trees = trees::place(layout, &mut materials, 0, 1);
        }

        Model {
            summary: layout.summary(),
            spacing: SPACING,
            materials: materials.into_list(),
            vertex_sets,
            parts,
            shared,
            trees,
        }
    }
}
