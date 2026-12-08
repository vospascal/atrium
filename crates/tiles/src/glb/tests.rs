//! Tests of the file: the container, that every accessor lies where it says,
//! that nothing is NaN, the names, the axes, and that the same layout is the
//! same bytes.

use std::collections::BTreeSet;
use std::sync::OnceLock;

use super::reader::{read, Glb, Json};
use super::*;
use crate::api::TileMap;
use crate::fixtures;

const HILLS: &str = "\
he  he+ he+ he  wo  wo  pa
 he  he+ he+ wo+ wo  pa  pa
he  he  he  he- po  pa  pa-
 sa  sa+ sa+ he  pa  pa  pa
sa  sa+ sa  he  pa+ pa  pa
";

/// The hills layout, and its file, made once for all the tests that read it (the layout and the
/// model are the ones the other tests share, see `fixtures`).
fn hills() -> &'static (&'static Layout, Vec<u8>) {
    static HILLS_FILE: OnceLock<(&'static Layout, Vec<u8>)> = OnceLock::new();
    HILLS_FILE.get_or_init(|| {
        (
            fixtures::laid_out(HILLS, 1),
            encode(fixtures::modelled(HILLS, 1)),
        )
    })
}

/// The floats of an accessor, as many as `count` times its components.
fn floats(file: &Glb, accessor: usize) -> Vec<f32> {
    let accessor = file.json.get("accessors").at(accessor);
    assert_eq!(accessor.get("componentType").index(), 5126);
    let view = file
        .json
        .get("bufferViews")
        .at(accessor.get("bufferView").index());
    let start = view.get("byteOffset").index();
    let components = match accessor.get("type").text() {
        "VEC3" => 3,
        "VEC2" => 2,
        other => panic!("{other}"),
    };
    let count = accessor.get("count").index() * components;
    file.binary[start..start + count * 4]
        .chunks(4)
        .map(|bytes| f32::from_le_bytes(bytes.try_into().unwrap()))
        .collect()
}

fn indices(file: &Glb, accessor: usize) -> Vec<u32> {
    let accessor = file.json.get("accessors").at(accessor);
    assert_eq!(accessor.get("componentType").index(), 5125);
    assert_eq!(accessor.get("type").text(), "SCALAR");
    let view = file
        .json
        .get("bufferViews")
        .at(accessor.get("bufferView").index());
    let start = view.get("byteOffset").index();
    let count = accessor.get("count").index();
    file.binary[start..start + count * 4]
        .chunks(4)
        .map(|bytes| u32::from_le_bytes(bytes.try_into().unwrap()))
        .collect()
}

fn names(array: &Json) -> BTreeSet<String> {
    array
        .items()
        .iter()
        .map(|item| item.get("name").text().to_owned())
        .collect()
}

#[test]
fn the_header_and_the_chunks_are_what_the_format_says() {
    let (_, bytes) = hills();
    let file = read(bytes);
    assert_eq!(&bytes[..4], b"glTF");
    assert_eq!(file.version, 2);
    assert_eq!(file.declared_length as usize, bytes.len());
    // Both chunks, each a multiple of four, and nothing after them.
    assert_eq!(file.json_chunk_length % 4, 0);
    assert_eq!(file.binary_chunk_length % 4, 0);
    assert_eq!(
        12 + 8 + file.json_chunk_length + 8 + file.binary_chunk_length,
        bytes.len()
    );
    // The JSON is padded with spaces, and is the document.
    assert!(file.json_text.trim_end().ends_with('}'));
    assert_eq!(file.json.get("asset").get("version").text(), "2.0");
    assert_eq!(
        file.json.get("asset").get("generator").text(),
        "atrium-tiles"
    );
    // The binary chunk is the buffer, padded with zeros.
    let length = file.json.get("buffers").at(0).get("byteLength").index();
    assert!(file.binary.len() >= length && file.binary.len() < length + 4);
    assert!(file.binary[length..].iter().all(|byte| *byte == 0));
}

#[test]
fn every_accessor_lies_inside_its_view_and_every_view_inside_the_buffer_aligned_to_four_bytes() {
    let (_, bytes) = hills();
    let file = read(bytes);
    let buffer_length = file.json.get("buffers").at(0).get("byteLength").index();
    for view in file.json.get("bufferViews").items() {
        assert_eq!(view.get("buffer").index(), 0);
        let (start, length) = (
            view.get("byteOffset").index(),
            view.get("byteLength").index(),
        );
        assert_eq!(start % 4, 0);
        assert!(start + length <= buffer_length);
    }
    for accessor in file.json.get("accessors").items() {
        let view = file
            .json
            .get("bufferViews")
            .at(accessor.get("bufferView").index());
        let components = match accessor.get("type").text() {
            "VEC3" => 3,
            "VEC2" => 2,
            "SCALAR" => 1,
            other => panic!("{other}"),
        };
        assert!(matches!(accessor.get("componentType").index(), 5126 | 5125));
        let used = accessor.get("count").index() * components * 4;
        let offset = accessor.find("byteOffset").map_or(0, Json::index);
        assert!(offset + used <= view.get("byteLength").index());
    }
}

#[test]
fn every_index_is_below_the_count_of_its_positions_and_min_and_max_are_the_data() {
    let (_, bytes) = hills();
    let file = read(bytes);
    let mut checked = 0;
    for mesh in file.json.get("meshes").items() {
        let primitive = mesh.get("primitives").at(0);
        assert_eq!(primitive.get("mode").index(), 4);
        let attributes = primitive.get("attributes");
        let position = attributes.get("POSITION").index();
        let count = file.json.get("accessors").at(position).get("count").index();
        for name in ["NORMAL", "TEXCOORD_0"] {
            let other = attributes.get(name).index();
            assert_eq!(
                file.json.get("accessors").at(other).get("count").index(),
                count
            );
        }
        let triangles = indices(&file, primitive.get("indices").index());
        assert_eq!(triangles.len() % 3, 0);
        assert!(
            triangles.iter().all(|index| (*index as usize) < count),
            "{}",
            mesh.get("name").text()
        );
        checked += triangles.len();
    }
    assert!(checked > 100_000);
    for accessor in file.json.get("accessors").items() {
        let Some(min) = accessor.find("min") else {
            continue;
        };
        let max = accessor.get("max");
        assert_eq!(accessor.get("type").text(), "VEC3");
        let index = file
            .json
            .get("accessors")
            .items()
            .iter()
            .position(|each| each == accessor)
            .unwrap();
        let data = floats(&file, index);
        for axis in 0..3 {
            let column = data.iter().skip(axis).step_by(3);
            let low = column.clone().copied().fold(f32::INFINITY, f32::min);
            let high = column.copied().fold(f32::NEG_INFINITY, f32::max);
            assert_eq!(min.at(axis).single(), low);
            assert_eq!(max.at(axis).single(), high);
        }
    }
}

#[test]
fn nothing_in_the_file_is_nan_or_infinite() {
    let (_, bytes) = hills();
    let file = read(bytes);
    assert!(!file.json_text.contains("NaN") && !file.json_text.contains("inf"));
    let mut count = 0;
    for (index, accessor) in file.json.get("accessors").items().iter().enumerate() {
        if accessor.get("componentType").index() == 5126 {
            let data = floats(&file, index);
            assert!(
                data.iter().all(|value| value.is_finite()),
                "accessor {index}"
            );
            count += data.len();
        }
    }
    assert!(count > 100_000);
    // Every number of the document, read by the parser, is finite (it refuses others).
}

#[test]
fn the_nodes_meshes_and_materials_are_the_ones_the_model_names() {
    let (layout, bytes) = hills();
    let file = read(bytes);
    let nodes = file.json.get("nodes");
    let root = nodes.at(0);
    assert_eq!(root.get("name").text(), "tiles");
    assert_eq!(file.json.get("scene").index(), 0);
    assert_eq!(file.json.get("scenes").at(0).get("nodes").at(0).index(), 0);
    let child_names: Vec<&str> = root
        .get("children")
        .items()
        .iter()
        .map(|child| nodes.at(child.index()).get("name").text())
        .collect();
    assert_eq!(child_names.last(), Some(&"trees"));
    for expected in [
        "ground.heath",
        "ground.wood",
        "ground.pasture",
        "ground.sand",
        "water",
        "path",
    ] {
        assert!(
            child_names.contains(&expected),
            "{expected} in {child_names:?}"
        );
    }
    assert!(child_names
        .iter()
        .all(|name| name.starts_with("ground.") || ["water", "path", "trees"].contains(name)));
    // Meshes are named for what they hold; the materials for the kinds and the rest.
    let meshes = names(file.json.get("meshes"));
    let materials = names(file.json.get("materials"));
    for name in &meshes {
        assert!(
            name.starts_with("ground.")
                || ["water", "path", "tree.trunk"].contains(&name.as_str())
                || name.starts_with("tree.crown."),
            "{name}"
        );
    }
    for name in &materials {
        assert!(
            name.starts_with("ground.")
                || ["water", "path", "tree.trunk"].contains(&name.as_str())
                || name.starts_with("tree.crown."),
            "{name}"
        );
    }
    // Every mesh is made of the material of its own name, so the two lists are the same.
    assert_eq!(meshes, materials);
    // Water blends, the rest do not, and nothing is double-sided.
    for material in file.json.get("materials").items() {
        let name = material.get("name").text();
        assert_eq!(material.find("alphaMode").is_some(), name == "water");
        assert_eq!(material.get("doubleSided"), &Json::Bool(false));
    }
    // The trees: one node each with the tree's numbers in its extras, a trunk and a crown.
    let trees = nodes.at(root.get("children").items().last().unwrap().index());
    assert_eq!(trees.get("children").items().len(), layout.trees.len());
    for (node_index, tree) in trees.get("children").items().iter().zip(&layout.trees) {
        let node = nodes.at(node_index.index());
        let name = node.get("name").text();
        assert!(name.starts_with("tree."), "{name}");
        let extras = node.get("extras");
        assert_eq!(
            name,
            format!(
                "tree.{}.{}",
                extras.get("kind").text(),
                extras.get("class").text()
            )
        );
        assert_eq!(extras.get("radius").number(), tree.radius);
        assert_eq!(extras.get("height").number(), tree.height);
        let kids: Vec<&str> = node
            .get("children")
            .items()
            .iter()
            .map(|kid| nodes.at(kid.index()).get("name").text())
            .collect();
        assert_eq!(kids, ["trunk", "crown"]);
    }
    // The scene says what it is.
    let extras = file.json.get("scenes").at(0).get("extras");
    assert_eq!(extras.get("summary").text(), layout.summary());
    assert_eq!(extras.get("spacing").number(), 29.44);
}

#[test]
fn a_point_at_map_x_y_z_is_at_gltf_x_z_minus_y_and_the_triangles_still_wind_counter_clockwise() {
    let (_, bytes) = hills();
    let file = read(bytes);
    let model = fixtures::modelled(HILLS, 1);
    let ground = &model.vertex_sets[0];
    // The first ground mesh's positions are the model's, with the axes changed.
    let primitive = file.json.get("meshes").at(0).get("primitives").at(0);
    let accessor = primitive.get("attributes").get("POSITION").index();
    let positions = floats(&file, accessor);
    assert_eq!(positions.len(), ground.positions.len() * 3);
    for (index, point) in ground.positions.iter().enumerate().step_by(331) {
        let found = &positions[index * 3..index * 3 + 3];
        assert_eq!(found, [point[0] as f32, point[2] as f32, -point[1] as f32]);
    }
    // North, the model's +y, is glTF's -z; the normals are turned the same way.
    let normals = floats(&file, primitive.get("attributes").get("NORMAL").index());
    for (index, normal) in ground.normals.iter().enumerate().step_by(331) {
        let found = &normals[index * 3..index * 3 + 3];
        assert_eq!(found[1], normal[2] as f32);
        assert!(found[1] > 0.0, "a normal that points down");
    }
    // Counter-clockwise from +y: the cross product of two edges points up in y.
    for mesh in file.json.get("meshes").items().iter().take(4) {
        let primitive = mesh.get("primitives").at(0);
        let set = floats(&file, primitive.get("attributes").get("POSITION").index());
        let triangles = indices(&file, primitive.get("indices").index());
        for triangle in triangles.chunks(3).step_by(97) {
            let corner = |at: usize| {
                let start = triangle[at] as usize * 3;
                [set[start], set[start + 1], set[start + 2]]
            };
            let (a, b, c) = (corner(0), corner(1), corner(2));
            let (first, second) = ([b[0] - a[0], b[2] - a[2]], [c[0] - a[0], c[2] - a[2]]);
            // y of the cross product of the edges, with y up.
            let up = first[1] * second[0] - first[0] * second[1];
            assert!(
                up > 0.0,
                "{} triangle winds clockwise from above",
                mesh.get("name").text()
            );
        }
    }
}

#[test]
fn a_tree_node_is_placed_at_its_foot_with_its_scale_in_gltf_axes() {
    let (layout, bytes) = hills();
    let file = read(bytes);
    let nodes = file.json.get("nodes");
    let root = nodes.at(0);
    let trees = nodes.at(root.get("children").items().last().unwrap().index());
    let tree = &layout.trees[0];
    let node = nodes.at(trees.get("children").at(0).index());
    let translation = node.get("translation");
    let ground = layout.surface.height_near(tree.point);
    assert_eq!(translation.at(0).single(), tree.point.x as f32);
    assert_eq!(translation.at(1).single(), ground as f32);
    assert_eq!(translation.at(2).single(), -tree.point.y as f32);
    let crown = nodes.at(node.get("children").at(1).index());
    // The crown is flattened in height, which is glTF's y.
    assert_eq!(crown.get("scale").at(0).single(), tree.radius as f32);
    assert_eq!(
        crown.get("scale").at(1).single(),
        (0.8 * tree.radius) as f32
    );
    assert_eq!(crown.get("scale").at(2).single(), tree.radius as f32);
    let top = ground + crown.get("translation").at(1).number() + crown.get("scale").at(1).number();
    assert!((top - (ground + tree.height)).abs() < 1e-4);
}

#[test]
fn the_same_layout_encoded_twice_is_the_same_bytes_and_glb_is_the_encoding_of_the_model() {
    let layout = Layout::new(&TileMap::parse("pa pa po\n wo di pa\n").unwrap(), 3);
    let first = layout.glb();
    assert_eq!(first, layout.glb());
    assert_eq!(first, encode(&Model::new(&layout)));
    let again = Layout::new(&TileMap::parse("pa pa po\n wo di pa\n").unwrap(), 3);
    assert_eq!(first, again.glb());
    assert_ne!(
        first,
        Layout::new(&TileMap::parse("pa pa po\n wo di pa\n").unwrap(), 4).glb()
    );
}

#[test]
fn a_map_with_no_trees_and_no_water_still_makes_a_file_that_reads() {
    let layout = Layout::new(&TileMap::parse("pa pa\n").unwrap(), 1);
    let bytes = layout.glb();
    let file = read(&bytes);
    assert_eq!(file.declared_length as usize, bytes.len());
    assert!(file.json.get("accessors").items().len() >= 4);
    let nodes = file.json.get("nodes");
    let trees = nodes
        .items()
        .iter()
        .find(|node| node.get("name").text() == "trees")
        .unwrap();
    assert!(trees.find("children").is_none());
    assert!(!names(file.json.get("meshes")).contains("water"));
}

#[test]
fn the_water_has_a_flow_attribute_in_map_axes_and_nothing_else_does() {
    let layout = Layout::new(&TileMap::parse("st st st la\n").unwrap(), 2);
    let bytes = layout.glb();
    let file = read(&bytes);
    let model = Model::new(&layout);
    let sheet = model
        .parts
        .iter()
        .find(|part| part.name == "water")
        .expect("water");
    let vertices = &model.vertex_sets[sheet.vertices];
    let mut with_flow = 0;
    for mesh in file.json.get("meshes").items() {
        let attributes = mesh.get("primitives").at(0).get("attributes");
        let Some(flow) = attributes.find("_FLOW") else {
            continue;
        };
        with_flow += 1;
        assert_eq!(mesh.get("name").text(), "water");
        let accessor = file.json.get("accessors").at(flow.index());
        assert_eq!(accessor.get("type").text(), "VEC2");
        assert_eq!(accessor.get("componentType").index(), 5126);
        assert_eq!(
            accessor.get("count").index(),
            file.json
                .get("accessors")
                .at(attributes.get("POSITION").index())
                .get("count")
                .index()
        );
        assert_eq!(accessor.get("count").index(), vertices.positions.len());
        // The values are the model's, east and north, in the map's axes.
        let values = floats(&file, flow.index());
        let mut moving = 0;
        for (index, wanted) in vertices.flows.iter().enumerate() {
            assert_eq!(values[index * 2], wanted[0] as f32);
            assert_eq!(values[index * 2 + 1], wanted[1] as f32);
            moving += usize::from(wanted[0] != 0.0 || wanted[1] != 0.0);
        }
        assert!(moving > 10, "{moving}");
    }
    assert_eq!(with_flow, 1, "only the water has a flow");
    let extras = file.json.get("scenes").at(0).get("extras");
    assert!(extras.get("flow").text().contains("_FLOW"));
    assert!(extras.get("flow").text().contains("east, north"));
}

#[test]
fn a_map_with_no_water_has_no_flow_attribute_and_does_not_mention_one() {
    let layout = Layout::new(&TileMap::parse("pa pa pa\n pa pa pa\n").unwrap(), 1);
    let bytes = layout.glb();
    let file = read(&bytes);
    assert!(!file.json_text.contains("_FLOW"));
}
