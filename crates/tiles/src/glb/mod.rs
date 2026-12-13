//! A model encoded as glTF 2.0 binary (`.glb`): a 12-byte header, a JSON chunk
//! and a binary chunk, written by hand. The one place that knows glTF's
//! conventions: the change of axes (`axes`), the JSON (`json`), the buffer
//! layout and its alignment (`binary`), the nodes, meshes and materials
//! (`scene`) and the container (`container`).
//!
//! Building the model is `crate::model`'s business and this module never
//! looks at a layout: the geometry is the product, and the file is one way of
//! writing it out.

mod axes;
mod binary;
mod container;
mod json;
#[cfg(test)]
mod reader;
mod scene;
#[cfg(test)]
mod tests;

use crate::layout::Layout;
use crate::model::Model;

/// The model as the bytes of a `.glb` file.
fn encode(model: &Model) -> Vec<u8> {
    let (json, binary) = scene::document(model);
    container::file(&json, &binary)
}

impl Layout {
    /// The layout as a 3D model, the bytes of a glTF binary (`.glb`) file:
    /// the ground over every hex as one welded triangle lattice with a part for
    /// each kind, one flat sheet of water, each path as a ribbon on the ground
    /// and the trees as placed copies of a crown and a trunk, each with its
    /// kind, class and size in its `extras`. Metres, y up, the water at 0. The
    /// same map and seed give the same bytes.
    pub fn glb(&self) -> Vec<u8> {
        encode(&Model::new(self))
    }
}
