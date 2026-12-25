//! A model made in Blender, read from a binary glTF file (`.glb`): its points, its triangles and the
//! picture of its colour. Only what the map app draws is read: the first primitive of the first mesh,
//! its positions, normals and texture coordinates, and the base colour picture, which must be a PNG
//! (`scripts/optimize-model.py` writes it so). The node's transform is not applied: a model is made
//! with its own at rest. Pure: a function of the file's bytes.

use serde_json::Value;

use crate::image::Image;

/// A point of a model, in the model's own axes (glTF's: y up, metres).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ModelPoint {
    pub position: [f32; 3],
    pub normal: [f32; 3],
    pub uv: [f32; 2],
}

/// A point of a model placed in the world, as it is drawn: where it is (east, north, up, in metres),
/// which point of the model's picture is on it, and in its colour how it is lit (`posts.rs`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ModelledVertex {
    pub position: [f32; 3],
    pub uv: [f32; 2],
    pub colour: [u8; 4],
}

#[derive(Debug, Clone)]
pub struct Model {
    pub points: Vec<ModelPoint>,
    pub triangles: Vec<[u32; 3]>,
    pub colour: Image,
}

const MAGIC: &[u8; 4] = b"glTF";
const JSON_CHUNK: u32 = 0x4e4f_534a;
const BINARY_CHUNK: u32 = 0x004e_4942;
const FLOAT: u64 = 5126;
const UNSIGNED_BYTE: u64 = 5121;
const UNSIGNED_SHORT: u64 = 5123;
const UNSIGNED_INT: u64 = 5125;

impl Model {
    /// The model in a `.glb` file's bytes.
    pub fn read(bytes: &[u8]) -> Result<Model, String> {
        Model::from_file(&File::read(bytes)?)
    }

    /// The model in a `.glb` file that is already opened.
    pub(crate) fn from_file(file: &File) -> Result<Model, String> {
        let (points, triangles) = mesh(file)?;
        let primitive = &file.json["meshes"][0]["primitives"][0];

        let material = primitive["material"].as_u64().ok_or("it has no material")?;
        let texture = file.json["materials"][material as usize]["pbrMetallicRoughness"]
            ["baseColorTexture"]["index"]
            .as_u64()
            .ok_or("its material has no colour picture")?;
        let image = file.json["textures"][texture as usize]["source"]
            .as_u64()
            .ok_or("its colour texture has no picture")?;
        let image = &file.json["images"][image as usize];
        if image["mimeType"].as_str() != Some("image/png") {
            return Err("its colour picture is not a PNG".to_owned());
        }
        let colour = Image::from_png(
            file.view(
                image["bufferView"]
                    .as_u64()
                    .ok_or("its picture is not in the file")?,
            )?,
        )?;
        Ok(Model {
            points,
            triangles,
            colour,
        })
    }

    /// The least and the most of the model's positions along each of its axes.
    pub fn bounds(&self) -> ([f32; 3], [f32; 3]) {
        let mut least = [f32::MAX; 3];
        let mut most = [f32::MIN; 3];
        for point in &self.points {
            for axis in 0..3 {
                least[axis] = least[axis].min(point.position[axis]);
                most[axis] = most[axis].max(point.position[axis]);
            }
        }
        (least, most)
    }
}

/// The points and the triangles of the first primitive of a file's first mesh: a model that is painted from a
/// picture of its own (`props`) has no more.
pub(crate) fn mesh(file: &File) -> Result<(Vec<ModelPoint>, Vec<[u32; 3]>), String> {
    let primitive = &file.json["meshes"][0]["primitives"][0];
    let attribute = |name: &str| {
        primitive["attributes"][name]
            .as_u64()
            .ok_or(format!("it has no {name}"))
    };
    let positions = file.floats(attribute("POSITION")?, 3)?;
    let normals = file.floats(attribute("NORMAL")?, 3)?;
    let uvs = file.floats(attribute("TEXCOORD_0")?, 2)?;
    if normals.len() != positions.len() || uvs.len() != positions.len() {
        return Err("its attributes are not as many".to_owned());
    }
    let points = (0..positions.len())
        .map(|index| ModelPoint {
            position: [
                positions[index][0],
                positions[index][1],
                positions[index][2],
            ],
            normal: [normals[index][0], normals[index][1], normals[index][2]],
            uv: [uvs[index][0], uvs[index][1]],
        })
        .collect::<Vec<_>>();
    let indices = file.indices(primitive["indices"].as_u64().ok_or("it has no indices")?)?;
    if indices.len() % 3 != 0 || indices.iter().any(|index| *index as usize >= points.len()) {
        return Err("its triangles are not whole".to_owned());
    }
    let triangles = indices
        .chunks_exact(3)
        .map(|three| [three[0], three[1], three[2]])
        .collect();
    Ok((points, triangles))
}

/// An opened `.glb` file: its JSON and its binary chunk.
pub(crate) struct File<'bytes> {
    pub(crate) json: Value,
    binary: &'bytes [u8],
}

impl<'bytes> File<'bytes> {
    /// The JSON and the binary chunk of a `.glb` file's bytes.
    pub(crate) fn read(bytes: &'bytes [u8]) -> Result<File<'bytes>, String> {
        let word = |at: usize| -> Result<u32, String> {
            bytes
                .get(at..at + 4)
                .map(|four| u32::from_le_bytes([four[0], four[1], four[2], four[3]]))
                .ok_or_else(|| "the file ends early".to_owned())
        };
        if bytes.get(0..4) != Some(MAGIC) || word(4)? != 2 {
            return Err("it is not a binary glTF 2 file".to_owned());
        }
        let (json_length, json_kind) = (word(12)? as usize, word(16)?);
        if json_kind != JSON_CHUNK {
            return Err("its first chunk is not JSON".to_owned());
        }
        let json: Value = serde_json::from_slice(
            bytes
                .get(20..20 + json_length)
                .ok_or("the file ends early")?,
        )
        .map_err(|why| why.to_string())?;
        let binary_at = 20 + json_length;
        let (binary_length, binary_kind) = (word(binary_at)? as usize, word(binary_at + 4)?);
        if binary_kind != BINARY_CHUNK {
            return Err("its second chunk is not binary".to_owned());
        }
        let binary = bytes
            .get(binary_at + 8..binary_at + 8 + binary_length)
            .ok_or("the file ends early")?;
        Ok(File { json, binary })
    }

    /// The bytes of a buffer view.
    fn view(&self, view: u64) -> Result<&[u8], String> {
        let view = &self.json["bufferViews"][view as usize];
        let at = view["byteOffset"].as_u64().unwrap_or(0) as usize;
        let length = view["byteLength"].as_u64().ok_or("a view has no length")? as usize;
        self.binary
            .get(at..at + length)
            .ok_or_else(|| "a view is past the end of the file".to_owned())
    }

    /// An accessor: its bytes from its first element on, how many elements, of what component, and
    /// how far apart the elements are (`stride`, 0 if packed).
    fn accessor(&self, accessor: u64) -> Result<(&[u8], usize, u64, usize), String> {
        let accessor = &self.json["accessors"][accessor as usize];
        let view_index = accessor["bufferView"]
            .as_u64()
            .ok_or("an accessor has no view")?;
        let stride = self.json["bufferViews"][view_index as usize]["byteStride"]
            .as_u64()
            .unwrap_or(0) as usize;
        let view = self.view(view_index)?;
        let at = accessor["byteOffset"].as_u64().unwrap_or(0) as usize;
        let count = accessor["count"]
            .as_u64()
            .ok_or("an accessor has no count")? as usize;
        let component = accessor["componentType"]
            .as_u64()
            .ok_or("an accessor has no component type")?;
        Ok((
            view.get(at..).ok_or("an accessor is past its view")?,
            count,
            component,
            stride,
        ))
    }

    /// An accessor of floats, `width` to an element.
    pub(crate) fn floats(&self, accessor: u64, width: usize) -> Result<Vec<Vec<f32>>, String> {
        let (bytes, count, component, stride) = self.accessor(accessor)?;
        if component != FLOAT {
            return Err("an attribute is not of floats".to_owned());
        }
        let stride = if stride == 0 { width * 4 } else { stride };
        (0..count)
            .map(|element| {
                (0..width)
                    .map(|part| {
                        let at = element * stride + part * 4;
                        bytes
                            .get(at..at + 4)
                            .map(|four| f32::from_le_bytes([four[0], four[1], four[2], four[3]]))
                            .ok_or_else(|| "an attribute is past its view".to_owned())
                    })
                    .collect()
            })
            .collect()
    }

    /// An accessor of unsigned whole numbers of 8 or 16 bits, `width` to an element (the joints a point
    /// follows).
    pub(crate) fn unsigned(&self, accessor: u64, width: usize) -> Result<Vec<Vec<u32>>, String> {
        let (bytes, count, component, stride) = self.accessor(accessor)?;
        let size = match component {
            UNSIGNED_BYTE => 1,
            UNSIGNED_SHORT => 2,
            _ => return Err("an attribute is not of 8 or 16 bits".to_owned()),
        };
        let stride = if stride == 0 { width * size } else { stride };
        (0..count)
            .map(|element| {
                (0..width)
                    .map(|part| {
                        let at = element * stride + part * size;
                        let number = bytes
                            .get(at..at + size)
                            .ok_or("an attribute is past its view")?;
                        Ok(if size == 1 {
                            u32::from(number[0])
                        } else {
                            u32::from(u16::from_le_bytes([number[0], number[1]]))
                        })
                    })
                    .collect()
            })
            .collect()
    }

    /// An accessor of indices, of 16 or 32 bits.
    fn indices(&self, accessor: u64) -> Result<Vec<u32>, String> {
        let (bytes, count, component, _) = self.accessor(accessor)?;
        let size = match component {
            UNSIGNED_SHORT => 2,
            UNSIGNED_INT => 4,
            _ => return Err("the indices are not of 16 or 32 bits".to_owned()),
        };
        (0..count)
            .map(|element| {
                let at = element * size;
                let part = bytes
                    .get(at..at + size)
                    .ok_or("the indices are past their view")?;
                Ok(if size == 2 {
                    u32::from(u16::from_le_bytes([part[0], part[1]]))
                } else {
                    u32::from_le_bytes([part[0], part[1], part[2], part[3]])
                })
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_beach_post_reads_whole() {
        let model = crate::landmarks::model(atrium_tiles::LandmarkKind::BeachPost);
        assert!(
            model.triangles.len() > 300 && model.triangles.len() < 2000,
            "{}",
            model.triangles.len()
        );
        assert_eq!((model.colour.width, model.colour.height), (512, 512));
        let (least, most) = model.bounds();
        // glTF's y is up: the post is long along it and square across
        let (across, up, along) = (most[0] - least[0], most[1] - least[1], most[2] - least[2]);
        assert!(
            up > 8.0 * across && (across - along).abs() < 0.02,
            "{least:?} {most:?}"
        );
        assert!(model
            .points
            .iter()
            .all(|point| point.uv.iter().all(|part| (-0.01..=1.01).contains(part))));
    }

    #[test]
    fn a_file_that_is_not_a_model_is_refused() {
        assert!(Model::read(b"not a model").is_err());
        assert!(Model::read(&[]).is_err());
    }
}
