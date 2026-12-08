//! The glTF document of a model: its materials, meshes, nodes and the one
//! scene, and the accessors it needs written into the binary chunk.
//!
//! The nodes are one root, `tiles`, holding a node for each part (the ground
//! kinds, `water`, `path`) and a `trees` node holding a node per tree, each
//! with a trunk and a crown as children. Parts that share vertices (all the
//! ground) share accessors too, and so do the placed copies of one solid.

use std::collections::BTreeMap;

use crate::model::{Material, Model, Part, PlacedTree, Placing};

use super::axes;
use super::binary::Binary;
use super::json::Value;

/// The name of the root node and of the node the trees hang from.
const ROOT: &str = "tiles";
const TREES: &str = "trees";

/// The attribute that carries the flow of the water. A custom attribute's name
/// must start with an underscore.
pub(super) const FLOW: &str = "_FLOW";

/// What the scene says about `_FLOW`, so that a file explains itself.
const FLOW_NOTE: &str = "_FLOW on the water primitive: a VEC2 per vertex, the way the water moves in metres per second, (east, north) in the MAP's axes (x east, y north), not in glTF's (y up)";

/// The accessors of a set of vertices: positions, normals, texture coordinates
/// and, for the water, the flow.
#[derive(Clone, Copy)]
struct Attributes {
    positions: usize,
    normals: usize,
    uvs: usize,
    flow: Option<usize>,
}

/// A node, before it is written: names, what it holds and where it is.
struct Node {
    name: String,
    mesh: Option<usize>,
    translation: Option<[f32; 3]>,
    scale: Option<[f32; 3]>,
    children: Vec<usize>,
    extras: Option<Value>,
}

impl Node {
    fn named(name: impl Into<String>) -> Node {
        Node {
            name: name.into(),
            mesh: None,
            translation: None,
            scale: None,
            children: Vec::new(),
            extras: None,
        }
    }

    fn value(&self) -> Value {
        let mut members = vec![("name", Value::text(self.name.clone()))];
        if let Some(mesh) = self.mesh {
            members.push(("mesh", Value::integer(mesh)));
        }
        if let Some(translation) = self.translation {
            members.push(("translation", Value::singles(&translation)));
        }
        if let Some(scale) = self.scale {
            members.push(("scale", Value::singles(&scale)));
        }
        if !self.children.is_empty() {
            members.push((
                "children",
                Value::Array(
                    self.children
                        .iter()
                        .map(|child| Value::integer(*child))
                        .collect(),
                ),
            ));
        }
        if let Some(extras) = &self.extras {
            members.push(("extras", extras.clone()));
        }
        Value::object_from(members)
    }
}

/// The accessors of each vertex set and shared part, written when first needed.
struct Accessors<'a> {
    model: &'a Model,
    binary: Binary,
    attributes: BTreeMap<usize, Attributes>,
    shared_indices: BTreeMap<usize, usize>,
}

impl Accessors<'_> {
    fn attributes(&mut self, set: usize) -> Attributes {
        if let Some(found) = self.attributes.get(&set) {
            return *found;
        }
        let vertices = &self.model.vertex_sets[set];
        let positions: Vec<[f32; 3]> = vertices
            .positions
            .iter()
            .map(|point| axes::vector(*point))
            .collect();
        let normals: Vec<[f32; 3]> = vertices
            .normals
            .iter()
            .map(|normal| axes::vector(*normal))
            .collect();
        let uvs: Vec<[f32; 2]> = vertices
            .uvs
            .iter()
            .map(|uv| [uv[0] as f32, uv[1] as f32])
            .collect();
        // The flow stays in the map's axes (east, north): it is not a position or
        // a direction in the file's own, and nothing turns it.
        let flows: Vec<[f32; 2]> = vertices
            .flows
            .iter()
            .map(|flow| [flow[0] as f32, flow[1] as f32])
            .collect();
        let made = Attributes {
            positions: self.binary.vec3(&positions, true),
            normals: self.binary.vec3(&normals, false),
            uvs: self.binary.vec2(&uvs),
            flow: (!flows.is_empty()).then(|| self.binary.vec2(&flows)),
        };
        self.attributes.insert(set, made);
        made
    }

    fn shared_indices(&mut self, shared: usize) -> usize {
        if let Some(found) = self.shared_indices.get(&shared) {
            return *found;
        }
        let made = self.binary.indices(&self.model.shared[shared].indices);
        self.shared_indices.insert(shared, made);
        made
    }
}

fn primitive(attributes: Attributes, indices: usize, material: usize) -> Value {
    let mut members = vec![
        ("POSITION", Value::integer(attributes.positions)),
        ("NORMAL", Value::integer(attributes.normals)),
        ("TEXCOORD_0", Value::integer(attributes.uvs)),
    ];
    if let Some(flow) = attributes.flow {
        members.push((FLOW, Value::integer(flow)));
    }
    Value::object([
        ("attributes", Value::object_from(members)),
        ("indices", Value::integer(indices)),
        ("material", Value::integer(material)),
        // Triangles.
        ("mode", Value::Integer(4)),
    ])
}

fn material_value(material: &Material) -> Value {
    let [red, green, blue, alpha] = material.base_colour.map(|channel| channel as f32);
    let mut members = vec![
        ("name", Value::text(material.name.clone())),
        (
            "pbrMetallicRoughness",
            Value::object([
                (
                    "baseColorFactor",
                    Value::singles(&[red, green, blue, alpha]),
                ),
                ("metallicFactor", Value::Double(material.metallic)),
                ("roughnessFactor", Value::Double(material.roughness)),
            ]),
        ),
    ];
    if material.blend {
        members.push(("alphaMode", Value::text("BLEND")));
    }
    members.push(("doubleSided", Value::Bool(false)));
    Value::object_from(members)
}

fn tree_node(tree: &PlacedTree, trunk_mesh: usize, crown_mesh: usize) -> (Node, [Node; 2]) {
    let mut node = Node::named(tree.name.clone());
    node.translation = Some(axes::vector(tree.foot));
    node.extras = Some(Value::object([
        ("kind", Value::text(tree.kind)),
        ("class", Value::text(tree.class)),
        ("radius", Value::Double(tree.radius)),
        ("height", Value::Double(tree.height)),
    ]));
    let placed = |name: &str, placing: &Placing, mesh: usize| {
        let mut child = Node::named(name);
        child.mesh = Some(mesh);
        child.translation = Some(axes::vector(placing.translation));
        child.scale = Some(axes::scale(placing.scale));
        child
    };
    let children = [
        placed("trunk", &tree.trunk, trunk_mesh),
        placed("crown", &tree.crown, crown_mesh),
    ];
    (node, children)
}

/// The JSON of the model's document and the binary chunk its accessors point into.
pub(super) fn document(model: &Model) -> (String, Vec<u8>) {
    let mut accessors = Accessors {
        model,
        binary: Binary::default(),
        attributes: BTreeMap::new(),
        shared_indices: BTreeMap::new(),
    };

    // Meshes: one per part, then one per solid and material a tree uses.
    let mut meshes: Vec<Value> = Vec::new();
    let mut nodes = vec![Node::named(ROOT)];
    for part in &model.parts {
        let Part {
            name,
            vertices,
            indices,
            material,
        } = part;
        let attributes = accessors.attributes(*vertices);
        let index_accessor = accessors.binary.indices(indices);
        meshes.push(Value::object([
            ("name", Value::text(name.clone())),
            (
                "primitives",
                Value::Array(vec![primitive(attributes, index_accessor, *material)]),
            ),
        ]));
        let mut node = Node::named(name.clone());
        node.mesh = Some(meshes.len() - 1);
        nodes.push(node);
        let child = nodes.len() - 1;
        nodes[0].children.push(child);
    }

    nodes.push(Node::named(TREES));
    let trees_node = nodes.len() - 1;
    nodes[0].children.push(trees_node);
    // A solid in a material is a mesh named for the material (`tree.crown.core`).
    let mut tree_meshes: BTreeMap<(usize, usize), usize> = BTreeMap::new();
    let mut mesh_of = |accessors: &mut Accessors, meshes: &mut Vec<Value>, placing: &Placing| {
        *tree_meshes
            .entry((placing.shared, placing.material))
            .or_insert_with(|| {
                let shared = &model.shared[placing.shared];
                let attributes = accessors.attributes(shared.vertices);
                let indices = accessors.shared_indices(placing.shared);
                meshes.push(Value::object([
                    (
                        "name",
                        Value::text(model.materials[placing.material].name.clone()),
                    ),
                    (
                        "primitives",
                        Value::Array(vec![primitive(attributes, indices, placing.material)]),
                    ),
                ]));
                meshes.len() - 1
            })
    };
    for tree in &model.trees {
        let trunk_mesh = mesh_of(&mut accessors, &mut meshes, &tree.trunk);
        let crown_mesh = mesh_of(&mut accessors, &mut meshes, &tree.crown);
        let (mut node, children) = tree_node(tree, trunk_mesh, crown_mesh);
        for child in children {
            nodes.push(child);
            node.children.push(nodes.len() - 1);
        }
        nodes.push(node);
        let index = nodes.len() - 1;
        nodes[trees_node].children.push(index);
    }

    let mut scene_extras = vec![
        ("summary", Value::text(model.summary.clone())),
        ("spacing", Value::Double(model.spacing)),
    ];
    if model.vertex_sets.iter().any(|set| !set.flows.is_empty()) {
        scene_extras.push(("flow", Value::text(FLOW_NOTE)));
    }

    let Accessors { binary, .. } = accessors;
    let document = Value::object([
        (
            "asset",
            Value::object([
                ("version", Value::text("2.0")),
                ("generator", Value::text("atrium-tiles")),
            ]),
        ),
        ("scene", Value::Integer(0)),
        (
            "scenes",
            Value::Array(vec![Value::object([
                ("name", Value::text(ROOT)),
                ("nodes", Value::Array(vec![Value::Integer(0)])),
                ("extras", Value::object_from(scene_extras)),
            ])]),
        ),
        (
            "nodes",
            Value::Array(nodes.iter().map(Node::value).collect()),
        ),
        ("meshes", Value::Array(meshes)),
        (
            "materials",
            Value::Array(model.materials.iter().map(material_value).collect()),
        ),
        ("accessors", Value::Array(binary.accessors)),
        ("bufferViews", Value::Array(binary.views)),
        (
            "buffers",
            Value::Array(vec![Value::object([(
                "byteLength",
                Value::integer(binary.bytes.len()),
            )])]),
        ),
    ]);
    (document.write(), binary.bytes)
}
