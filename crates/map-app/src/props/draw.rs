//! The GPU's side of the props: each part's triangles once, and a buffer of instances for each chunk drawn.

use std::collections::HashMap;
use std::sync::Arc;

use atrium_tiles::Piece;
use wgpu::util::DeviceExt;

use super::part::PartVertex;
use super::{ChunkProps, Instance, Part};
use crate::scene::Draw;

const PART_ATTRIBUTES: [wgpu::VertexAttribute; 4] = wgpu::vertex_attr_array![
    0 => Float32x3,
    1 => Float32x2,
    2 => Float32x3,
    3 => Float32
];
const INSTANCE_ATTRIBUTES: [wgpu::VertexAttribute; 3] = wgpu::vertex_attr_array![
    4 => Float32x4,
    5 => Float32x4,
    6 => Float32x3
];

/// The two vertex buffers of `vertex_prop` (`props.wgsl`): the part's corners and the instances.
pub fn vertex_layouts() -> [Option<wgpu::VertexBufferLayout<'static>>; 2] {
    [
        Some(wgpu::VertexBufferLayout {
            array_stride: std::mem::size_of::<PartVertex>() as u64,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: &PART_ATTRIBUTES,
        }),
        Some(wgpu::VertexBufferLayout {
            array_stride: std::mem::size_of::<Instance>() as u64,
            step_mode: wgpu::VertexStepMode::Instance,
            attributes: &INSTANCE_ATTRIBUTES,
        }),
    ]
}

pub struct PropsGpu {
    /// The atlas, as a picture is bound.
    atlas: wgpu::BindGroup,
    /// Each part's corners and how many, by the part's place in `Part::ALL`.
    parts: Vec<(wgpu::Buffer, u32)>,
    /// The instances of the chunks that the last frame drew.
    chunks: HashMap<Piece, (Arc<ChunkProps>, wgpu::Buffer)>,
}

impl PropsGpu {
    pub fn new(device: &wgpu::Device, atlas: wgpu::BindGroup) -> PropsGpu {
        let parts = Part::ALL
            .into_iter()
            .map(|part| {
                let vertices = part.vertices();
                let buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                    label: Some("a prop's part"),
                    contents: bytemuck::cast_slice(vertices),
                    usage: wgpu::BufferUsages::VERTEX,
                });
                (buffer, vertices.len() as u32)
            })
            .collect();
        PropsGpu {
            atlas,
            parts,
            chunks: HashMap::new(),
        }
    }

    /// Keeps a buffer for each chunk of `draws`: the one held while its parts are placed the same.
    pub fn keep(&mut self, device: &wgpu::Device, draws: &[Draw]) {
        let mut held = std::mem::take(&mut self.chunks);
        for draw in draws {
            let Draw::Props { piece, props, .. } = draw else {
                continue;
            };
            let kept = held
                .remove(piece)
                .filter(|(of, _)| Arc::ptr_eq(of, props))
                .unwrap_or_else(|| {
                    let buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                        label: Some("a chunk's props"),
                        contents: bytemuck::cast_slice(&props.instances),
                        usage: wgpu::BufferUsages::VERTEX,
                    });
                    (Arc::clone(props), buffer)
                });
            self.chunks.insert(*piece, kept);
        }
    }

    /// Draws the chunk's parts with the pipeline and the view set. `footprint` and `gone` as
    /// `ChunkProps::seen` takes them: a part too small to see is not asked for.
    pub fn draw(&self, pass: &mut wgpu::RenderPass<'_>, piece: Piece, footprint: f64, gone: f64) {
        let Some((props, instances)) = self.chunks.get(&piece) else {
            return;
        };
        pass.set_bind_group(0, &self.atlas, &[]);
        pass.set_vertex_buffer(1, instances.slice(..));
        for (part, range) in &props.parts {
            if super::seen(*part, footprint, gone) {
                let (corners, count) = &self.parts[*part as usize];
                pass.set_vertex_buffer(0, corners.slice(..));
                pass.draw(0..*count, range.clone());
            }
        }
    }

    /// What it holds of the GPU's memory, in bytes.
    pub fn held(&self) -> u64 {
        let parts: u64 = self.parts.iter().map(|(buffer, _)| buffer.size()).sum();
        let chunks: u64 = self.chunks.values().map(|(_, buffer)| buffer.size()).sum();
        parts + chunks
    }
}
