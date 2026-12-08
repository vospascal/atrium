//! What a model is made of, in the map's own coordinates (x east, y north, z
//! up, metres, the water at 0). Nothing here knows how it is written out.

/// The points of a mesh: a position, a normal and a texture coordinate for
/// each (and, for the water, a flow). Several parts may index one set, which is how the ground is
/// watertight: its kinds are parts that share the lattice's vertices.
#[derive(Debug, Default)]
pub(crate) struct Vertices {
    pub(crate) positions: Vec<[f64; 3]>,
    /// Unit vectors.
    pub(crate) normals: Vec<[f64; 3]>,
    pub(crate) uvs: Vec<[f64; 2]>,
    /// Which way the water moves at each vertex and how fast, `(east, north)`
    /// in metres per second in the map's axes. Empty for every set but the
    /// water's, which has one for each vertex.
    pub(crate) flows: Vec<[f64; 2]>,
}

/// A material: a plain colour and how it reflects.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Material {
    pub(crate) name: String,
    /// Linear red, green, blue and alpha.
    pub(crate) base_colour: [f64; 4],
    pub(crate) roughness: f64,
    pub(crate) metallic: f64,
    /// Whether the alpha blends, as water's does.
    pub(crate) blend: bool,
}

/// A named piece of the model: triangles over a set of vertices, in one
/// material. Triangles wind counter-clockwise seen from above (from +z).
#[derive(Debug)]
pub(crate) struct Part {
    pub(crate) name: String,
    /// Which of the model's vertex sets the indices point into.
    pub(crate) vertices: usize,
    /// Three to a triangle.
    pub(crate) indices: Vec<u32>,
    /// Which of the model's materials it is made of.
    pub(crate) material: usize,
}

/// Geometry that is placed more than once, in no material of its own: a copy
/// brings the material.
#[derive(Debug)]
pub(crate) struct Shared {
    pub(crate) vertices: usize,
    pub(crate) indices: Vec<u32>,
}

/// One placed copy of a shared part: scaled along the map's axes, then moved.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Placing {
    pub(crate) shared: usize,
    pub(crate) material: usize,
    /// Relative to what it is placed in.
    pub(crate) translation: [f64; 3],
    /// Along x, y and z.
    pub(crate) scale: [f64; 3],
}

/// A tree: a placeholder of two copies (a trunk and a crown) that a consumer
/// can find by name and replace, with the numbers it needs to size a real one.
#[derive(Debug)]
pub(crate) struct PlacedTree {
    /// `tree.<kind>.<class>`.
    pub(crate) name: String,
    /// The kind of the ground it stands on, or of the planted line it stands along.
    pub(crate) kind: &'static str,
    /// Scrub, plain, core or row.
    pub(crate) class: &'static str,
    /// The crown's radius and the tree's height, in metres.
    pub(crate) radius: f64,
    pub(crate) height: f64,
    /// Where it stands: its point on the ground.
    pub(crate) foot: [f64; 3],
    /// Both are placed relative to the foot.
    pub(crate) trunk: Placing,
    pub(crate) crown: Placing,
}
