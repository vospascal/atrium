//! Carries out a frame's list of things to draw (`scene.rs`) on the GPU. It
//! decides nothing: which pictures, where and in which order is the list's.

use std::collections::HashMap;
use std::ops::Range;

use bytemuck::{Pod, Zeroable};

use crate::geometry::PixelRect;
use crate::gpu::Gpu;
use crate::image::Image;
use crate::scene::{Corner, Draw, Slot, Surface, Vertex, BACKGROUND};
use atrium_tiles::Piece;

/// Colours are bytes in the sRGB encoding all the way to the screen, so the
/// pictures and the target are not sRGB formats: nothing converts, and a
/// colour from the tiles crate comes out as that colour.
pub const PICTURE_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;

const SLOTS: [Slot; 2] = [Slot::SinglePiece, Slot::Palette];

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct GpuVertex {
    /// Clip space, with w: see `shader.wgsl`.
    position: [f32; 4],
    uv: [f32; 2],
    colour: [u8; 4],
}

struct GpuImage {
    bind_group: wgpu::BindGroup,
    /// Kept so the bind group's view stays valid.
    _texture: wgpu::Texture,
}

/// One run of vertices to draw with one pipeline.
enum Run {
    Picture {
        surface: Surface,
        vertices: Range<u32>,
    },
    Flat {
        vertices: Range<u32>,
    },
}

/// The most the GPU may read along the long way of a picture seen at a slant: the
/// ground far down the screen is blurred across and not along without it.
const ANISOTROPY: u16 = 16;

/// Samples to a pixel of the frame. The ground is drawn as polygons whose edges
/// are not along the pixels once the camera is tilted or turned, and a flat hexagon's
/// edge is a staircase without them; the pictures on the ground are smoothed by
/// their own filtering, and the shared edges of two chunks stay watertight.
const SAMPLES: u32 = 4;

pub struct Renderer {
    gpu: Gpu,
    picture_pipeline: wgpu::RenderPipeline,
    flat_pipeline: wgpu::RenderPipeline,
    picture_layout: wgpu::BindGroupLayout,
    sampler: wgpu::Sampler,
    images: [Option<GpuImage>; 2],
    chunks: HashMap<Piece, GpuImage>,
    /// The chunks' own sharper pictures (`detail.rs`).
    details: HashMap<Piece, GpuImage>,
    vertex_buffer: Option<(wgpu::Buffer, u64)>,
    /// What the frame is drawn into before it is resolved into the target, and its size.
    multisampled: Option<(wgpu::TextureView, u32, u32)>,
    target_format: wgpu::TextureFormat,
}

impl Renderer {
    pub fn new(gpu: Gpu, target_format: wgpu::TextureFormat) -> Renderer {
        let device = &gpu.device;
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("map shader"),
            source: wgpu::ShaderSource::Wgsl(include_str!("shader.wgsl").into()),
        });
        let picture_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("picture"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        });
        let picture_pipeline_layout =
            device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("picture"),
                bind_group_layouts: &[Some(&picture_layout)],
                immediate_size: 0,
            });
        let flat_pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("flat"),
            bind_group_layouts: &[],
            immediate_size: 0,
        });
        let attributes = wgpu::vertex_attr_array![0 => Float32x4, 1 => Float32x2, 2 => Unorm8x4];
        let vertex_layout = wgpu::VertexBufferLayout {
            array_stride: std::mem::size_of::<GpuVertex>() as u64,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: &attributes,
        };
        let pipeline = |label: &str, layout: &wgpu::PipelineLayout, fragment_entry: &str| {
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(label),
                layout: Some(layout),
                vertex: wgpu::VertexState {
                    module: &shader,
                    entry_point: Some("vertex_main"),
                    compilation_options: wgpu::PipelineCompilationOptions::default(),
                    buffers: &[Some(vertex_layout.clone())],
                },
                primitive: wgpu::PrimitiveState::default(),
                depth_stencil: None,
                multisample: wgpu::MultisampleState {
                    count: SAMPLES,
                    ..wgpu::MultisampleState::default()
                },
                fragment: Some(wgpu::FragmentState {
                    module: &shader,
                    entry_point: Some(fragment_entry),
                    compilation_options: wgpu::PipelineCompilationOptions::default(),
                    targets: &[Some(wgpu::ColorTargetState {
                        format: target_format,
                        blend: Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING),
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                }),
                multiview_mask: None,
                cache: None,
            })
        };
        let picture_pipeline = pipeline("pictures", &picture_pipeline_layout, "picture_main");
        let flat_pipeline = pipeline("flat fills", &flat_pipeline_layout, "flat_main");
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("pictures"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Linear,
            anisotropy_clamp: ANISOTROPY,
            ..wgpu::SamplerDescriptor::default()
        });
        Renderer {
            gpu,
            picture_pipeline,
            flat_pipeline,
            picture_layout,
            sampler,
            images: [None, None],
            chunks: HashMap::new(),
            details: HashMap::new(),
            vertex_buffer: None,
            multisampled: None,
            target_format,
        }
    }

    pub fn device(&self) -> &wgpu::Device {
        &self.gpu.device
    }

    pub fn queue(&self) -> &wgpu::Queue {
        &self.gpu.queue
    }

    /// Replaces the picture in a slot. `levels` is the picture and its smaller
    /// versions (`Image::with_levels`), or the picture alone.
    pub fn set_image(&mut self, slot: Slot, levels: &[Image]) {
        self.images[slot_index(slot)] = Some(self.upload_picture(levels));
    }

    /// Replaces a chunk's picture, a chunk's levels (`chunks.rs`).
    pub fn set_chunk(&mut self, key: Piece, levels: &[Image]) {
        let image = self.upload_picture(levels);
        self.chunks.insert(key, image);
    }

    pub fn remove_chunk(&mut self, key: Piece) {
        self.chunks.remove(&key);
    }

    /// Replaces a chunk's sharper picture, with its levels.
    pub fn set_detail(&mut self, key: Piece, levels: &[Image]) {
        let image = self.upload_picture(levels);
        self.details.insert(key, image);
    }

    pub fn remove_detail(&mut self, key: Piece) {
        self.details.remove(&key);
    }

    fn upload_picture(&self, levels: &[Image]) -> GpuImage {
        let base = &levels[0];
        let texture = self.gpu.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("picture"),
            size: wgpu::Extent3d {
                width: base.width,
                height: base.height,
                depth_or_array_layers: 1,
            },
            mip_level_count: levels.len() as u32,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: PICTURE_FORMAT,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });
        for (level, image) in levels.iter().enumerate() {
            self.gpu.queue.write_texture(
                wgpu::TexelCopyTextureInfo {
                    texture: &texture,
                    mip_level: level as u32,
                    origin: wgpu::Origin3d::ZERO,
                    aspect: wgpu::TextureAspect::All,
                },
                &image.pixels,
                wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(image.width * 4),
                    rows_per_image: Some(image.height),
                },
                wgpu::Extent3d {
                    width: image.width,
                    height: image.height,
                    depth_or_array_layers: 1,
                },
            );
        }
        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        let bind_group = self
            .gpu
            .device
            .create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("picture"),
                layout: &self.picture_layout,
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: wgpu::BindingResource::TextureView(&view),
                    },
                    wgpu::BindGroupEntry {
                        binding: 1,
                        resource: wgpu::BindingResource::Sampler(&self.sampler),
                    },
                ],
            });
        GpuImage {
            bind_group,
            _texture: texture,
        }
    }

    /// Draws the list into `target`, which is `width` by `height` pixels.
    pub fn draw(&mut self, target: &wgpu::TextureView, width: u32, height: u32, draws: &[Draw]) {
        let (vertices, runs) = self.vertices_and_runs(width, height, draws);
        if !vertices.is_empty() {
            self.upload(&vertices);
        }
        if self
            .multisampled
            .as_ref()
            .is_none_or(|(_, held_width, held_height)| {
                (*held_width, *held_height) != (width, height)
            })
        {
            let texture = self.gpu.device.create_texture(&wgpu::TextureDescriptor {
                label: Some("frame samples"),
                size: wgpu::Extent3d {
                    width,
                    height,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: SAMPLES,
                dimension: wgpu::TextureDimension::D2,
                format: self.target_format,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
                view_formats: &[],
                texture_binding_view_dimension: None,
            });
            self.multisampled = Some((
                texture.create_view(&wgpu::TextureViewDescriptor::default()),
                width,
                height,
            ));
        }
        let mut encoder = self
            .gpu
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("frame"),
            });
        {
            let [red, green, blue] = BACKGROUND.map(|channel| f64::from(channel) / 255.0);
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("frame"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &self
                        .multisampled
                        .as_ref()
                        .unwrap_or_else(|| unreachable!("made just above"))
                        .0,
                    depth_slice: None,
                    resolve_target: Some(target),
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color {
                            r: red,
                            g: green,
                            b: blue,
                            a: 1.0,
                        }),
                        // only the resolved picture is wanted
                        store: wgpu::StoreOp::Discard,
                    },
                })],
                ..wgpu::RenderPassDescriptor::default()
            });
            if let Some((buffer, _)) = &self.vertex_buffer {
                pass.set_vertex_buffer(0, buffer.slice(..));
            }
            for run in runs {
                match run {
                    Run::Picture { surface, vertices } => {
                        let image = match surface {
                            Surface::Slot(slot) => self.images[slot_index(slot)].as_ref(),
                            Surface::Chunk(key) => self.chunks.get(&key),
                            Surface::Detail(key) => self.details.get(&key),
                        };
                        if let Some(image) = image {
                            pass.set_pipeline(&self.picture_pipeline);
                            pass.set_bind_group(0, &image.bind_group, &[]);
                            pass.draw(vertices, 0..1);
                        }
                    }
                    Run::Flat { vertices } => {
                        pass.set_pipeline(&self.flat_pipeline);
                        pass.draw(vertices, 0..1);
                    }
                }
            }
        }
        self.gpu.queue.submit([encoder.finish()]);
    }

    fn vertices_and_runs(
        &self,
        width: u32,
        height: u32,
        draws: &[Draw],
    ) -> (Vec<GpuVertex>, Vec<Run>) {
        let mut vertices = Vec::new();
        let mut runs = Vec::new();
        for draw in draws {
            let first = vertices.len() as u32;
            match draw {
                Draw::Quad { slot, rect } => {
                    vertices.extend(quad(*rect, [0.0, 0.0, 1.0, 1.0], width, height));
                    runs.push(Run::Picture {
                        surface: Surface::Slot(*slot),
                        vertices: first..first + 6,
                    });
                }
                Draw::Ground { surface, corners } => {
                    let corner = |Corner {
                                      position,
                                      depth,
                                      uv,
                                  }: &Corner| GpuVertex {
                        position: clip(position[0], position[1], *depth, width, height),
                        uv: *uv,
                        colour: [255; 4],
                    };
                    for third in 1..corners.len() - 1 {
                        vertices.extend([
                            corner(&corners[0]),
                            corner(&corners[third]),
                            corner(&corners[third + 1]),
                        ]);
                    }
                    runs.push(Run::Picture {
                        surface: *surface,
                        vertices: first..vertices.len() as u32,
                    });
                }
                Draw::Triangles(triangles) => {
                    vertices.extend(triangles.iter().map(
                        |Vertex {
                             position,
                             depth,
                             colour,
                             alpha,
                         }| GpuVertex {
                            position: clip(position[0], position[1], *depth, width, height),
                            uv: [0.0, 0.0],
                            // the blending is of colours already multiplied by their alpha
                            colour: [
                                premultiplied(colour[0], *alpha),
                                premultiplied(colour[1], *alpha),
                                premultiplied(colour[2], *alpha),
                                *alpha,
                            ],
                        },
                    ));
                    runs.push(Run::Flat {
                        vertices: first..vertices.len() as u32,
                    });
                }
            }
        }
        (vertices, runs)
    }

    fn upload(&mut self, vertices: &[GpuVertex]) {
        let bytes: &[u8] = bytemuck::cast_slice(vertices);
        let needed = bytes.len() as u64;
        if self
            .vertex_buffer
            .as_ref()
            .is_none_or(|(_, size)| *size < needed)
        {
            // doubled, so a frame with a few more hexagons than the last does not make a buffer each time
            let size = needed.next_power_of_two().max(4096);
            self.vertex_buffer = Some((
                self.gpu.device.create_buffer(&wgpu::BufferDescriptor {
                    label: Some("vertices"),
                    size,
                    usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
                    mapped_at_creation: false,
                }),
                size,
            ));
        }
        if let Some((buffer, _)) = &self.vertex_buffer {
            self.gpu.queue.write_buffer(buffer, 0, bytes);
        }
    }
}

fn slot_index(slot: Slot) -> usize {
    SLOTS
        .iter()
        .position(|candidate| *candidate == slot)
        .expect("every slot is listed")
}

fn premultiplied(channel: u8, alpha: u8) -> u8 {
    (u16::from(channel) * u16::from(alpha) / 255) as u8
}

/// A point of the window at `depth` in front of the camera (1 for the window's
/// own things) as the GPU wants it: multiplied by w, which is the depth.
fn clip(x: f32, y: f32, depth: f32, width: u32, height: u32) -> [f32; 4] {
    [
        (x / width as f32 * 2.0 - 1.0) * depth,
        (1.0 - y / height as f32 * 2.0) * depth,
        0.0,
        depth,
    ]
}

/// A rectangle of two triangles showing the part `uv` (left, top, right, bottom,
/// each from 0 to 1) of a picture.
fn quad(rect: PixelRect, uv: [f32; 4], width: u32, height: u32) -> [GpuVertex; 6] {
    let [uv_left, uv_top, uv_right, uv_bottom] = uv;
    let (left, top) = (rect.left as f32, rect.top as f32);
    let (right, bottom) = (
        (rect.left + rect.width) as f32,
        (rect.top + rect.height) as f32,
    );
    let corner = |x: f32, y: f32, u: f32, v: f32| GpuVertex {
        position: clip(x, y, 1.0, width, height),
        uv: [u, v],
        colour: [255; 4],
    };
    [
        corner(left, top, uv_left, uv_top),
        corner(right, top, uv_right, uv_top),
        corner(right, bottom, uv_right, uv_bottom),
        corner(left, top, uv_left, uv_top),
        corner(right, bottom, uv_right, uv_bottom),
        corner(left, bottom, uv_left, uv_bottom),
    ]
}
