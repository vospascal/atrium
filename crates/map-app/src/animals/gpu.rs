//! The animals on the GPU: each species' near and far meshes with their baked poses, made when first seen, and
//! the frame's instances. The renderer makes one, hands it each frame's animals and lets it draw them; a new
//! species needs nothing here.

use bytemuck::Zeroable;

use super::pose::{self, Baked, TEXELS_A_POINT};
use super::species::ALL;
use super::view::{Drawing, Instance, Shadow};
use crate::image::Image;
use crate::renderer::PICTURE_FORMAT;

/// What the painter is told of the frame's pipelines.
pub(crate) struct Target {
    pub format: wgpu::TextureFormat,
    pub depth_format: wgpu::TextureFormat,
    pub samples: u32,
}

struct Mesh {
    poses: wgpu::TextureView,
    uvs: wgpu::Buffer,
    indices: wgpu::Buffer,
    index_count: u32,
    bytes: u64,
}

/// A buffer of instances that grows and is written again each frame.
#[derive(Default)]
struct Instances {
    buffer: Option<wgpu::Buffer>,
    held: u64,
    count: u32,
}

impl Instances {
    fn write(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, bytes: &[u8], count: usize) {
        self.count = count as u32;
        if bytes.is_empty() {
            return;
        }
        if self.buffer.is_none() || self.held < bytes.len() as u64 {
            self.held = (bytes.len() as u64).next_power_of_two();
            self.buffer = Some(device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("animal instances"),
                size: self.held,
                usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            }));
        }
        if let Some(buffer) = &self.buffer {
            queue.write_buffer(buffer, 0, bytes);
        }
    }
}

pub(crate) struct Painter {
    target: Target,
    layout: wgpu::BindGroupLayout,
    pipeline_layout: wgpu::PipelineLayout,
    pipeline: wgpu::RenderPipeline,
    shadow_pipeline: wgpu::RenderPipeline,
    sampler: wgpu::Sampler,
    /// By `species * 2 + far`.
    meshes: Vec<Option<Mesh>>,
    /// By `species * 2 + other coat`: its near and far forms are painted with the same pictures.
    pictures: Vec<Option<Picture>>,
    /// A mesh with a picture, and its instances, by `view::batch`.
    painted: Vec<Option<wgpu::BindGroup>>,
    instances: Vec<Instances>,
    shadows: Instances,
}

impl Painter {
    pub(crate) fn new(
        device: &wgpu::Device,
        view_layout: &wgpu::BindGroupLayout,
        module: &wgpu::ShaderModule,
        target: Target,
    ) -> Painter {
        let texture = |binding, filterable| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
            ty: wgpu::BindingType::Texture {
                sample_type: wgpu::TextureSampleType::Float { filterable },
                view_dimension: wgpu::TextureViewDimension::D2,
                multisampled: false,
            },
            count: None,
        };
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("animal"),
            entries: &[
                texture(0, true),
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
                texture(2, false),
            ],
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("animals"),
            bind_group_layouts: &[Some(&layout), Some(view_layout)],
            immediate_size: 0,
        });
        let (pipeline, shadow_pipeline) = pipelines(device, &pipeline_layout, module, &target);
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("animal pictures"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Linear,
            ..wgpu::SamplerDescriptor::default()
        });
        Painter {
            target,
            layout,
            pipeline_layout,
            pipeline,
            shadow_pipeline,
            sampler,
            meshes: (0..ALL.len() * 2).map(|_| None).collect(),
            pictures: (0..ALL.len() * 2).map(|_| None).collect(),
            painted: (0..ALL.len() * 4).map(|_| None).collect(),
            instances: (0..ALL.len() * 4).map(|_| Instances::default()).collect(),
            shadows: Instances::default(),
        }
    }

    /// The pipelines made again from a new shader, which `keep` puts in place once the device has taken it.
    pub(crate) fn rebuilt(
        &self,
        device: &wgpu::Device,
        module: &wgpu::ShaderModule,
    ) -> (wgpu::RenderPipeline, wgpu::RenderPipeline) {
        pipelines(device, &self.pipeline_layout, module, &self.target)
    }

    pub(crate) fn keep(&mut self, pipelines: (wgpu::RenderPipeline, wgpu::RenderPipeline)) {
        (self.pipeline, self.shadow_pipeline) = pipelines;
    }

    /// Takes a frame's animals: makes the meshes of the species first seen and writes the instances.
    pub(crate) fn prepare(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        drawing: Option<&Drawing>,
    ) {
        let nothing = Drawing::default();
        let drawing = drawing.unwrap_or(&nothing);
        for place in 0..self.instances.len() {
            let batch: &[Instance] = drawing.batches.get(place).map_or(&[], Vec::as_slice);
            if !batch.is_empty() && self.painted[place].is_none() {
                self.painted[place] = Some(self.paint(device, queue, place));
            }
            self.instances[place].write(device, queue, bytemuck::cast_slice(batch), batch.len());
        }
        let shadows: &[Shadow] = &drawing.shadows;
        self.shadows
            .write(device, queue, bytemuck::cast_slice(shadows), shadows.len());
    }

    /// The mesh and the picture of the animals at `place` (`view::batch`), each made if nothing has asked for it yet.
    fn paint(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        place: usize,
    ) -> wgpu::BindGroup {
        let species = ALL[place / 4];
        let own_coat = place / 4 * 2;
        let mesh = self.meshes[place / 2].get_or_insert_with(|| {
            let far = place / 2 % 2 == 1;
            let bytes = if far { species.far } else { species.near };
            let baked = pose::bake(bytes).expect("the built-in animals bake");
            self.pictures[own_coat]
                .get_or_insert_with(|| Picture::new(device, queue, &baked.colour));
            mesh(device, queue, &baked)
        });
        let picture = self.pictures[own_coat + place % 2].get_or_insert_with(|| {
            let coat = species.other_coat.as_ref().expect("an animal of a coat");
            let image = Image::from_png(coat.picture).expect("the built-in coats are pictures");
            Picture::new(device, queue, &image)
        });
        device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("animal"),
            layout: &self.layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(&picture.view),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::Sampler(&self.sampler),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::TextureView(&mesh.poses),
                },
            ],
        })
    }

    /// The shadows `prepare` took, for the passes to draw by the sun (`passes_gpu.rs`): their buffer and how many.
    pub(crate) fn shadows(&self) -> Option<(&wgpu::Buffer, u32)> {
        let count = self.shadows.count;
        self.shadows
            .buffer
            .as_ref()
            .filter(|_| count > 0)
            .map(|buffer| (buffer, count))
    }

    /// Draws what `prepare` took; `drawn` also their shadows, first, as the drawing's own light has them.
    pub(crate) fn draw(
        &self,
        pass: &mut wgpu::RenderPass<'_>,
        view: &wgpu::BindGroup,
        drawn: bool,
    ) {
        // any species' group will do for the shadows, which read none of it
        let Some(any) = self.painted.iter().flatten().next() else {
            return;
        };
        pass.set_bind_group(1, view, &[]);
        if drawn && self.shadows.count > 0 {
            if let Some(buffer) = &self.shadows.buffer {
                pass.set_pipeline(&self.shadow_pipeline);
                pass.set_bind_group(0, any, &[]);
                pass.set_vertex_buffer(0, buffer.slice(..));
                pass.draw(0..6, 0..self.shadows.count);
            }
        }
        pass.set_pipeline(&self.pipeline);
        for (place, instances) in self.instances.iter().enumerate() {
            let (Some(painted), Some(mesh), Some(buffer)) = (
                &self.painted[place],
                &self.meshes[place / 2],
                &instances.buffer,
            ) else {
                continue;
            };
            if instances.count == 0 {
                continue;
            }
            pass.set_bind_group(0, painted, &[]);
            pass.set_vertex_buffer(0, mesh.uvs.slice(..));
            pass.set_vertex_buffer(1, buffer.slice(..));
            pass.set_index_buffer(mesh.indices.slice(..), wgpu::IndexFormat::Uint32);
            pass.draw_indexed(0..mesh.index_count, 0, 0..instances.count);
        }
    }

    /// What it holds of the GPU's memory, in bytes.
    pub(crate) fn bytes(&self) -> u64 {
        let meshes: u64 = self.meshes.iter().flatten().map(|mesh| mesh.bytes).sum();
        let pictures: u64 = self.pictures.iter().flatten().map(|held| held.bytes).sum();
        meshes
            + pictures
            + self.instances.iter().map(|held| held.held).sum::<u64>()
            + self.shadows.held
    }
}

/// What is there, times what the shader says: a shadow.
const MULTIPLY: wgpu::BlendState = wgpu::BlendState {
    color: wgpu::BlendComponent {
        src_factor: wgpu::BlendFactor::Zero,
        dst_factor: wgpu::BlendFactor::Src,
        operation: wgpu::BlendOperation::Add,
    },
    alpha: wgpu::BlendComponent::REPLACE,
};

fn pipelines(
    device: &wgpu::Device,
    layout: &wgpu::PipelineLayout,
    module: &wgpu::ShaderModule,
    target: &Target,
) -> (wgpu::RenderPipeline, wgpu::RenderPipeline) {
    let uvs = wgpu::VertexBufferLayout {
        array_stride: 8,
        step_mode: wgpu::VertexStepMode::Vertex,
        attributes: &wgpu::vertex_attr_array![0 => Float32x2],
    };
    let instances = wgpu::VertexBufferLayout {
        array_stride: std::mem::size_of::<Instance>() as u64,
        step_mode: wgpu::VertexStepMode::Instance,
        attributes: &wgpu::vertex_attr_array![
            1 => Float32x3,
            2 => Float32,
            3 => Uint16x4,
            4 => Unorm8x4,
            5 => Unorm8x4
        ],
    };
    let shadows = wgpu::VertexBufferLayout {
        array_stride: std::mem::size_of::<Shadow>() as u64,
        step_mode: wgpu::VertexStepMode::Instance,
        attributes: &wgpu::vertex_attr_array![
            0 => Float32x3,
            1 => Float32,
            2 => Float32x2,
            3 => Float32,
            4 => Float32
        ],
    };
    let build =
        |label, vertex, buffers: &[Option<wgpu::VertexBufferLayout>], fragment, solid: bool| {
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(label),
                layout: Some(layout),
                vertex: wgpu::VertexState {
                    module,
                    entry_point: Some(vertex),
                    compilation_options: wgpu::PipelineCompilationOptions::default(),
                    buffers,
                },
                primitive: wgpu::PrimitiveState::default(),
                depth_stencil: Some(wgpu::DepthStencilState {
                    format: target.depth_format,
                    depth_write_enabled: Some(solid),
                    depth_compare: Some(wgpu::CompareFunction::Greater),
                    stencil: wgpu::StencilState::default(),
                    bias: wgpu::DepthBiasState::default(),
                }),
                multisample: wgpu::MultisampleState {
                    count: target.samples,
                    alpha_to_coverage_enabled: solid,
                    ..wgpu::MultisampleState::default()
                },
                fragment: Some(wgpu::FragmentState {
                    module,
                    entry_point: Some(fragment),
                    compilation_options: wgpu::PipelineCompilationOptions::default(),
                    targets: &[Some(wgpu::ColorTargetState {
                        format: target.format,
                        blend: (!solid).then_some(MULTIPLY),
                        write_mask: wgpu::ColorWrites::COLOR,
                    })],
                }),
                multiview_mask: None,
                cache: None,
            })
        };
    (
        build(
            "animals",
            "vertex_animal",
            &[Some(uvs), Some(instances)],
            "animal_main",
            true,
        ),
        build(
            "animal shadows",
            "vertex_animal_shadow",
            &[Some(shadows)],
            "animal_shadow_main",
            false,
        ),
    )
}

/// A species' picture on the GPU.
struct Picture {
    view: wgpu::TextureView,
    bytes: u64,
}

impl Picture {
    fn new(device: &wgpu::Device, queue: &wgpu::Queue, picture: &Image) -> Picture {
        let levels = picture.clone().with_levels(usize::MAX);
        let colour = texture(
            device,
            "animal picture",
            (picture.width, picture.height),
            levels.len() as u32,
            PICTURE_FORMAT,
        );
        for (level, image) in levels.iter().enumerate() {
            write(
                queue,
                &colour,
                level as u32,
                &image.pixels,
                (image.width, image.height),
                4,
            );
        }
        Picture {
            view: colour.create_view(&wgpu::TextureViewDescriptor::default()),
            bytes: levels.iter().map(|image| image.pixels.len() as u64).sum(),
        }
    }
}

fn texture(
    device: &wgpu::Device,
    label: &str,
    (width, height): (u32, u32),
    levels: u32,
    format: wgpu::TextureFormat,
) -> wgpu::Texture {
    device.create_texture(&wgpu::TextureDescriptor {
        label: Some(label),
        size: wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
        mip_level_count: levels,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
        texture_binding_view_dimension: None,
    })
}

/// Writes a whole level of a texture, `texel` bytes a texel.
fn write(
    queue: &wgpu::Queue,
    texture: &wgpu::Texture,
    level: u32,
    bytes: &[u8],
    (width, height): (u32, u32),
    texel: u32,
) {
    queue.write_texture(
        wgpu::TexelCopyTextureInfo {
            texture,
            mip_level: level,
            origin: wgpu::Origin3d::ZERO,
            aspect: wgpu::TextureAspect::All,
        },
        bytes,
        wgpu::TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(width * texel),
            rows_per_image: Some(height),
        },
        wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
    );
}

fn mesh(device: &wgpu::Device, queue: &wgpu::Queue, baked: &Baked) -> Mesh {
    let buffer = |contents: &[u8], usage: wgpu::BufferUsages| {
        let buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("animal mesh"),
            size: contents.len().next_multiple_of(4) as u64,
            usage: usage | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        queue.write_buffer(&buffer, 0, contents);
        buffer
    };
    let size = (baked.points() * TEXELS_A_POINT, pose::key_count());
    let poses = texture(
        device,
        "animal poses",
        size,
        1,
        wgpu::TextureFormat::Rgba16Float,
    );
    let halves: Vec<[u16; 4]> = baked.poses.iter().map(|texel| texel.map(half)).collect();
    write(queue, &poses, 0, bytemuck::cast_slice(&halves), size, 8);

    Mesh {
        poses: poses.create_view(&wgpu::TextureViewDescriptor::default()),
        uvs: buffer(bytemuck::cast_slice(&baked.uvs), wgpu::BufferUsages::VERTEX),
        indices: buffer(
            bytemuck::cast_slice(&baked.indices),
            wgpu::BufferUsages::INDEX,
        ),
        index_count: baked.indices.len() as u32,
        bytes: halves.len() as u64 * 8,
    }
}

/// A float as a half float (IEEE 754 binary16), rounded to the nearest; what is past its range is its largest
/// finite value, and what is too small for it is 0.
fn half(value: f32) -> u16 {
    let bits = value.to_bits();
    let sign = ((bits >> 16) & 0x8000) as u16;
    let exponent = ((bits >> 23) & 0xff) as i32 - 127;
    let mantissa = bits & 0x007f_ffff;
    if exponent < -14 {
        return sign;
    }
    if exponent > 15 {
        return sign | 0x7bff;
    }
    let rounded = (mantissa + 0x0000_1000) >> 13;
    // a mantissa that rounds up carries into the exponent, which the sum does
    sign | ((((exponent + 15) as u32) << 10) + rounded).min(0x7bff) as u16
}

impl Default for Instance {
    fn default() -> Instance {
        Instance::zeroed()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn whole(bits: u16) -> f32 {
        let sign = if bits & 0x8000 != 0 { -1.0 } else { 1.0 };
        let exponent = i32::from((bits >> 10) & 0x1f);
        let mantissa = f32::from(bits & 0x3ff) / 1024.0;
        if exponent == 0 {
            return sign * mantissa * 2.0f32.powi(-14);
        }
        sign * (1.0 + mantissa) * 2.0f32.powi(exponent - 15)
    }

    #[test]
    fn a_half_float_holds_a_place_to_a_millimetre() {
        for value in [0.0, 1.0, -1.0, 0.5, 2.4, -1.999_9, 0.001, 3.999_999, 123.4] {
            let back = whole(half(value));
            assert!(
                (back - value).abs() <= value.abs() * 0.001,
                "{value} {back}"
            );
        }
        assert_eq!(half(1.0e9), 0x7bff);
        assert_eq!(half(1.0e-9), 0);
    }
}
