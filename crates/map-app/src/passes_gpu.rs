//! The passes over the finished frame on the GPU (`passes.rs` decides, `passes.wgsl` is the shader).
//!
//! The renderer draws the frame with 4x MSAA as before; when a pass is on it resolves the colour into a texture of
//! its own (`PassGpu::scene`) instead of the target and keeps the depth (store, not discard), and then this
//! records the passes after it, each a full-screen triangle:
//!
//! 1. the MSAA depth to a distance in metres (R32Float, the nearest of the samples), before the plants are drawn;
//! 2. if there is a sun: the trees' shadows into a mask (Rg8Unorm), each pixel asking the casters its way to the sun
//!    passes near (`sun_grid.rs`), and into the same mask the animals', their own bodies left out, and the ground's, from
//!    the field `ground_shadow.rs` makes;
//! 3. if occlusion is on: the horizon-based occlusion at half resolution, with the depth of the pixel of its block it
//!    stands for (Rg32Float), so the blur reads one texel where it worked out the block again;
//! 4. if occlusion is on: its depth-aware blur at half resolution, across into a second texture and down back again;
//! 5. if occlusion or shadows are: the blurred occlusion, brought to each pixel against its depth, and the shadows laid
//!    over the colour, into a second colour texture, or into the target if depth of field is off;
//! 6. if depth of field is on: the blur, into the target.
//!
//! With both off none of this exists in the frame: the renderer resolves to the target as it always did, and the
//! textures here are not made until a pass is first asked for.

use std::sync::Arc;

use crate::fog_field::FogField;
use crate::ground_shadow::GroundShadow;
use crate::pass_timer::PassTimer;
use crate::passes::{self, PassPlan, PassUniform};
use crate::renderer::CloudMap;
use crate::shadow_bar::Bar;
use crate::shadow_count::{self, ShadowCount};
use crate::sun_grid::{self, Listing, Sought};
use crate::sun_grid_gpu::{self, SunGridGpu};
use crate::trees::TreeInstance;
use crate::veil_gpu::VeilGpu;

/// The textures that depend on the target's size.
struct Textures {
    size: (u32, u32),
    /// The frame's colour, resolved from the samples.
    scene_view: wgpu::TextureView,
    /// The colour after occlusion, when depth of field follows it.
    shaded_view: wgpu::TextureView,
    view_depth: wgpu::TextureView,
    occlusion: wgpu::TextureView,
    /// The occlusion blurred across, which the blur down reads.
    occlusion_across: wgpu::TextureView,
    /// How much of each pixel is in a tree's shadow.
    shadow_mask: wgpu::TextureView,
}

pub struct PassGpu {
    format: wgpu::TextureFormat,
    uniform: wgpu::Buffer,
    depth_layout: wgpu::BindGroupLayout,
    occlusion_layout: wgpu::BindGroupLayout,
    occlusion_blur_layout: wgpu::BindGroupLayout,
    compose_layout: wgpu::BindGroupLayout,
    cloud_map: wgpu::TextureView,
    cloud_sampler: wgpu::Sampler,
    wet_map: wgpu::TextureView,
    /// What the compose pass is given in the samples' depth's place when it does not read it.
    no_depth: wgpu::TextureView,
    blur_layout: wgpu::BindGroupLayout,
    shadow_layout: wgpu::BindGroupLayout,
    trees_layout: wgpu::BindGroupLayout,
    grid_layout: wgpu::BindGroupLayout,
    shadow_pipeline: wgpu::RenderPipeline,
    /// What casts the trees' shadows, listed as the sun sees it (`sun_grid.rs`).
    sun_grid: SunGridGpu,
    /// The trees' shadows counted (`shadow_count.rs`): how many casters each pixel asked.
    count_pipeline: wgpu::RenderPipeline,
    count: Option<ShadowCount>,
    animal_shadow_pipeline: wgpu::RenderPipeline,
    ground_layout: wgpu::BindGroupLayout,
    ground_pipeline: wgpu::RenderPipeline,
    /// The field of the ground's shadow the GPU holds, and which revision of it.
    ground: Option<GroundTexture>,
    /// The crowns' shade on the dew as it is held, by the map it was made from; and a texel of none.
    dew_shade: Option<(Arc<crate::dew_shade::ShadeMap>, wgpu::TextureView)>,
    no_dew_shade: wgpu::TextureView,
    /// The ground the fog lies on, its revision and size; one texel of nothing until there is a fog.
    fog: FogTexture,
    depth_pipeline: wgpu::RenderPipeline,
    occlusion_pipeline: wgpu::RenderPipeline,
    occlusion_across_pipeline: wgpu::RenderPipeline,
    occlusion_down_pipeline: wgpu::RenderPipeline,
    /// The compose pass without and with the veils of showers, and of each without and with dew.
    compose_pipelines: [[wgpu::RenderPipeline; 2]; 2],
    veils: VeilGpu,
    /// The channel of a flash of lightning, over the composed picture.
    bolt_pipeline: wgpu::RenderPipeline,
    rain_pipeline: wgpu::RenderPipeline,
    blur_pipeline: wgpu::RenderPipeline,
    textures: Option<Textures>,
    /// The look the buffer holds after the uniform.
    look_written: Option<std::sync::Arc<crate::look::Look>>,
}

const DEPTH_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::R32Float;
const OCCLUSION_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rg32Float;
pub(crate) const SHADOW_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rg8Unorm;
/// The ground's shadow's field: two words a texel (`GroundShadow::bytes`).
const GROUND_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rg32Uint;

/// The fog's ground (`fog_field.rs`): four numbers a texel.
const FOG_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;

struct FogTexture {
    revision: u64,
    size: (u32, u32),
    texture: wgpu::Texture,
    view: wgpu::TextureView,
}

impl FogTexture {
    fn new(device: &wgpu::Device, size: (u32, u32)) -> FogTexture {
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("pass fog's ground"),
            size: wgpu::Extent3d {
                width: size.0,
                height: size.1,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: FOG_FORMAT,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });
        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        FogTexture {
            revision: 0,
            size,
            texture,
            view,
        }
    }
}

/// The field of the ground's shadow on the GPU.
struct GroundTexture {
    revision: u64,
    size: (u32, u32),
    texture: wgpu::Texture,
    view: wgpu::TextureView,
}

/// A texture of words the shader loads texel by texel, for a pass's group.
fn words_entry(binding: u32) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::FRAGMENT,
        ty: wgpu::BindingType::Texture {
            sample_type: wgpu::TextureSampleType::Uint,
            view_dimension: wgpu::TextureViewDimension::D2,
            multisampled: false,
        },
        count: None,
    }
}

fn uniform_entry(binding: u32) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
        ty: wgpu::BindingType::Buffer {
            ty: wgpu::BufferBindingType::Uniform,
            has_dynamic_offset: false,
            min_binding_size: None,
        },
        count: None,
    }
}

fn texture_entry(binding: u32, depth_samples: bool) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::FRAGMENT,
        ty: wgpu::BindingType::Texture {
            sample_type: if depth_samples {
                wgpu::TextureSampleType::Depth
            } else {
                wgpu::TextureSampleType::Float { filterable: false }
            },
            view_dimension: wgpu::TextureViewDimension::D2,
            multisampled: depth_samples,
        },
        count: None,
    }
}

/// A texture read between its texels.
fn smooth_entry(binding: u32, visibility: wgpu::ShaderStages) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility,
        ty: wgpu::BindingType::Texture {
            sample_type: wgpu::TextureSampleType::Float { filterable: true },
            view_dimension: wgpu::TextureViewDimension::D2,
            multisampled: false,
        },
        count: None,
    }
}

fn sampler_entry(binding: u32) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
        ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
        count: None,
    }
}

impl PassGpu {
    /// The passes of `shader` (`passes::shader_text`, or its files as they are on disk now).
    pub fn new(
        device: &wgpu::Device,
        shader: &str,
        format: wgpu::TextureFormat,
        clouds: &CloudMap,
        wet_ground: &wgpu::Texture,
    ) -> PassGpu {
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("passes"),
            source: wgpu::ShaderSource::Wgsl(shader.into()),
        });
        let layout = |label: &str, entries: &[wgpu::BindGroupLayoutEntry]| {
            device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some(label),
                entries,
            })
        };
        let depth_layout = layout("pass depth", &[uniform_entry(0), texture_entry(2, true)]);
        let occlusion_layout = layout(
            "pass occlusion",
            &[uniform_entry(0), texture_entry(3, false)],
        );
        let occlusion_blur_layout = layout(
            "pass occlusion blur",
            &[uniform_entry(0), texture_entry(4, false)],
        );
        let compose_layout = layout(
            "pass compose",
            &[
                uniform_entry(0),
                texture_entry(1, false),
                texture_entry(3, false),
                texture_entry(4, false),
                texture_entry(5, false),
                // the ground the fog lies on
                smooth_entry(10, wgpu::ShaderStages::VERTEX_FRAGMENT),
                texture_entry(2, true),
                // the clouds' noise (`cloud.wgsl`), read between its texels
                smooth_entry(7, wgpu::ShaderStages::VERTEX_FRAGMENT),
                // the crowns' shade on the dew, read between its places
                smooth_entry(9, wgpu::ShaderStages::FRAGMENT),
                // the water on the ground
                smooth_entry(11, wgpu::ShaderStages::FRAGMENT),
                VeilGpu::read_entry(),
                sampler_entry(8),
            ],
        );
        let shadow_layout = layout("pass shadows", &[uniform_entry(0), texture_entry(3, false)]);
        let [casters, cells, listed, bars] = sun_grid_gpu::entries(wgpu::ShaderStages::FRAGMENT);
        let trees_layout = layout(
            "pass trees' shadows",
            &[
                uniform_entry(0),
                texture_entry(3, false),
                casters,
                cells,
                listed,
                bars,
            ],
        );
        // what a compute step is given: the uniform, and the clouds' noise that a shower's cells are read from
        let compute = wgpu::ShaderStages::COMPUTE;
        let given = [uniform_entry(0), smooth_entry(7, compute), sampler_entry(8)].map(|entry| {
            wgpu::BindGroupLayoutEntry {
                visibility: compute,
                ..entry
            }
        });
        let grid_layout = {
            let [casters, cells, listed, bars] = sun_grid_gpu::entries(compute);
            // (a tree sways in the gust ahead of a shower)
            let [uniform, clouds, sampler] = given;
            layout(
                "pass sun grid",
                &[uniform, clouds, sampler, casters, cells, listed, bars],
            )
        };
        let ground_layout = layout(
            "pass ground's shadow",
            &[uniform_entry(0), texture_entry(3, false), words_entry(6)],
        );
        let blur_layout = layout(
            "pass blur",
            &[
                uniform_entry(0),
                texture_entry(1, false),
                texture_entry(3, false),
            ],
        );
        let pipeline = |label: &str,
                        layout: &wgpu::BindGroupLayout,
                        [vertex, fragment]: [&str; 2],
                        target: wgpu::TextureFormat,
                        blend: Option<wgpu::BlendState>| {
            let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some(label),
                bind_group_layouts: &[Some(layout)],
                immediate_size: 0,
            });
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(label),
                layout: Some(&pipeline_layout),
                vertex: wgpu::VertexState {
                    module: &module,
                    entry_point: Some(vertex),
                    compilation_options: wgpu::PipelineCompilationOptions::default(),
                    buffers: &[],
                },
                primitive: wgpu::PrimitiveState::default(),
                depth_stencil: None,
                multisample: wgpu::MultisampleState::default(),
                fragment: Some(wgpu::FragmentState {
                    module: &module,
                    entry_point: Some(fragment),
                    compilation_options: wgpu::PipelineCompilationOptions::default(),
                    targets: &[Some(wgpu::ColorTargetState {
                        format: target,
                        blend,
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                }),
                multiview_mask: None,
                cache: None,
            })
        };
        let greatest = wgpu::BlendComponent {
            src_factor: wgpu::BlendFactor::One,
            dst_factor: wgpu::BlendFactor::One,
            operation: wgpu::BlendOperation::Max,
        };
        let animal_shadow_pipeline = {
            let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("pass animal shadows"),
                bind_group_layouts: &[Some(&shadow_layout)],
                immediate_size: 0,
            });
            let greatest = wgpu::BlendComponent {
                src_factor: wgpu::BlendFactor::One,
                dst_factor: wgpu::BlendFactor::One,
                operation: wgpu::BlendOperation::Max,
            };
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some("pass animal shadows"),
                layout: Some(&pipeline_layout),
                vertex: wgpu::VertexState {
                    module: &module,
                    entry_point: Some("vs_animal_shadow"),
                    compilation_options: wgpu::PipelineCompilationOptions::default(),
                    buffers: &[Some(wgpu::VertexBufferLayout {
                        array_stride: std::mem::size_of::<crate::animals::Shadow>() as u64,
                        step_mode: wgpu::VertexStepMode::Instance,
                        attributes: &wgpu::vertex_attr_array![
                            0 => Float32x3,
                            1 => Float32,
                            2 => Float32x2,
                            3 => Float32,
                            4 => Float32
                        ],
                    })],
                },
                // the far sides of each box: a pixel once, and a box the camera is in is still drawn
                primitive: wgpu::PrimitiveState {
                    cull_mode: Some(wgpu::Face::Front),
                    ..wgpu::PrimitiveState::default()
                },
                depth_stencil: None,
                multisample: wgpu::MultisampleState::default(),
                fragment: Some(wgpu::FragmentState {
                    module: &module,
                    entry_point: Some("fs_animal_shadow"),
                    compilation_options: wgpu::PipelineCompilationOptions::default(),
                    targets: &[Some(wgpu::ColorTargetState {
                        format: SHADOW_FORMAT,
                        blend: Some(wgpu::BlendState {
                            color: greatest,
                            alpha: greatest,
                        }),
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                }),
                multiview_mask: None,
                cache: None,
            })
        };
        // the ground's over the whole frame, into the same mask by the greatest
        let ground_pipeline = {
            let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("pass ground's shadow"),
                bind_group_layouts: &[Some(&ground_layout)],
                immediate_size: 0,
            });
            let greatest = wgpu::BlendComponent {
                src_factor: wgpu::BlendFactor::One,
                dst_factor: wgpu::BlendFactor::One,
                operation: wgpu::BlendOperation::Max,
            };
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some("pass ground's shadow"),
                layout: Some(&pipeline_layout),
                vertex: wgpu::VertexState {
                    module: &module,
                    entry_point: Some("vs_full"),
                    compilation_options: wgpu::PipelineCompilationOptions::default(),
                    buffers: &[],
                },
                primitive: wgpu::PrimitiveState::default(),
                depth_stencil: None,
                multisample: wgpu::MultisampleState::default(),
                fragment: Some(wgpu::FragmentState {
                    module: &module,
                    entry_point: Some("fs_ground_shadow"),
                    compilation_options: wgpu::PipelineCompilationOptions::default(),
                    targets: &[Some(wgpu::ColorTargetState {
                        format: SHADOW_FORMAT,
                        blend: Some(wgpu::BlendState {
                            color: greatest,
                            alpha: greatest,
                        }),
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                }),
                multiview_mask: None,
                cache: None,
            })
        };
        PassGpu {
            format,
            uniform: device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("pass uniform"),
                size: (std::mem::size_of::<PassUniform>() + passes::look_vecs() * 16) as u64,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            }),
            depth_pipeline: pipeline(
                "pass depth",
                &depth_layout,
                ["vs_full", "fs_linear"],
                DEPTH_FORMAT,
                None,
            ),
            occlusion_pipeline: pipeline(
                "pass occlusion",
                &occlusion_layout,
                ["vs_full", "fs_occlusion"],
                OCCLUSION_FORMAT,
                None,
            ),
            occlusion_across_pipeline: pipeline(
                "pass occlusion across",
                &occlusion_blur_layout,
                ["vs_full", "fs_occlusion_across"],
                OCCLUSION_FORMAT,
                None,
            ),
            occlusion_down_pipeline: pipeline(
                "pass occlusion down",
                &occlusion_blur_layout,
                ["vs_full", "fs_occlusion_down"],
                OCCLUSION_FORMAT,
                None,
            ),
            compose_pipelines: [
                ["fs_compose", "fs_compose_dew"],
                ["fs_compose_showers", "fs_compose_showers_and_dew"],
            ]
            .map(|with_dew| {
                with_dew.map(|entry| {
                    let entries = ["vs_full", entry];
                    pipeline("pass compose", &compose_layout, entries, format, None)
                })
            }),
            veils: VeilGpu::new(device, &module, given),
            bolt_pipeline: pipeline(
                "pass bolt",
                &compose_layout,
                ["vs_bolt", "fs_bolt"],
                format,
                Some(wgpu::BlendState {
                    alpha: wgpu::BlendComponent::OVER,
                    ..wgpu::BlendState::ALPHA_BLENDING
                }),
            ),
            rain_pipeline: pipeline(
                "pass rain",
                &compose_layout,
                ["vs_rain", "fs_rain"],
                format,
                Some(wgpu::BlendState {
                    alpha: wgpu::BlendComponent::OVER,
                    ..wgpu::BlendState::ALPHA_BLENDING
                }),
            ),
            blur_pipeline: pipeline(
                "pass blur",
                &blur_layout,
                ["vs_full", "fs_blur"],
                format,
                None,
            ),
            shadow_pipeline: pipeline(
                "pass trees' shadows",
                &trees_layout,
                ["vs_full", "fs_shadow"],
                SHADOW_FORMAT,
                Some(wgpu::BlendState {
                    color: greatest,
                    alpha: greatest,
                }),
            ),
            count_pipeline: pipeline(
                "shadows counted",
                &trees_layout,
                ["vs_full", "fs_shadow_count"],
                shadow_count::FORMAT,
                None,
            ),
            count: None,
            sun_grid: SunGridGpu::new(device, &module, &grid_layout),
            trees_layout,
            grid_layout,
            animal_shadow_pipeline,
            shadow_layout,
            ground_pipeline,
            ground_layout,
            ground: None,
            dew_shade: None,
            no_dew_shade: Self::shade_texture(device, (1, 1))
                .create_view(&wgpu::TextureViewDescriptor::default()),
            fog: FogTexture::new(device, (1, 1)),
            depth_layout,
            occlusion_layout,
            occlusion_blur_layout,
            compose_layout,
            no_depth: device
                .create_texture(&wgpu::TextureDescriptor {
                    label: Some("pass no depth"),
                    size: wgpu::Extent3d {
                        width: 1,
                        height: 1,
                        depth_or_array_layers: 1,
                    },
                    mip_level_count: 1,
                    sample_count: 4,
                    dimension: wgpu::TextureDimension::D2,
                    format: wgpu::TextureFormat::Depth32Float,
                    usage: wgpu::TextureUsages::TEXTURE_BINDING
                        | wgpu::TextureUsages::RENDER_ATTACHMENT,
                    view_formats: &[],
                    texture_binding_view_dimension: None,
                })
                .create_view(&wgpu::TextureViewDescriptor::default()),
            cloud_map: clouds.view.clone(),
            cloud_sampler: clouds.sampler.clone(),
            wet_map: wet_ground.create_view(&wgpu::TextureViewDescriptor::default()),
            blur_layout,
            textures: None,
            look_written: None,
        }
    }

    fn texture(
        device: &wgpu::Device,
        label: &str,
        size: (u32, u32),
        format: wgpu::TextureFormat,
    ) -> wgpu::Texture {
        device.create_texture(&wgpu::TextureDescriptor {
            label: Some(label),
            size: wgpu::Extent3d {
                width: size.0.max(1),
                height: size.1.max(1),
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
            texture_binding_view_dimension: None,
        })
    }

    /// What the textures hold, in bytes: of the frame's size two of colour and one of depth, four
    /// bytes a pixel each, the shadows', one, and the occlusion's two, eight bytes for each of a
    /// quarter of the pixels; and the ground's shadow's field, eight bytes a texel.
    pub fn bytes(&self) -> u64 {
        let frame = self.textures.as_ref().map_or(0, |held| {
            let pixels = u64::from(held.size.0) * u64::from(held.size.1);
            pixels * 13 + pixels * 4
        });
        let ground = self.ground.as_ref().map_or(0, |held| {
            u64::from(held.size.0) * u64::from(held.size.1) * 8
        });
        let shade = self
            .dew_shade
            .as_ref()
            .map_or(0, |(map, _)| map.share.len() as u64);
        let fog = u64::from(self.fog.size.0) * u64::from(self.fog.size.1) * 16;
        frame + ground + fog + shade + self.sun_grid.bytes() + self.veils.bytes()
    }

    fn shade_texture(device: &wgpu::Device, size: (u32, u32)) -> wgpu::Texture {
        device.create_texture(&wgpu::TextureDescriptor {
            label: Some("pass dew shade"),
            size: wgpu::Extent3d {
                width: size.0,
                height: size.1,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::R8Unorm,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
            texture_binding_view_dimension: None,
        })
    }

    /// Makes the GPU hold the crowns' shade of `map`: nothing if it does.
    pub fn hold_dew_shade(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        map: Option<&Arc<crate::dew_shade::ShadeMap>>,
    ) {
        let Some(map) = map else {
            self.dew_shade = None;
            return;
        };
        if self
            .dew_shade
            .as_ref()
            .is_some_and(|(held, _)| Arc::ptr_eq(held, map))
        {
            return;
        }
        // the next quarter hour's is written into the texture of the one before, when it is of its size
        let held = self
            .dew_shade
            .take()
            .filter(|(held, _)| (held.across, held.down) == (map.across, map.down));
        let texture = held.map_or_else(
            || Self::shade_texture(device, (map.across, map.down)),
            |(_, view)| view.texture().clone(),
        );
        queue.write_texture(
            texture.as_image_copy(),
            &map.share,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(map.across),
                rows_per_image: Some(map.down),
            },
            texture.size(),
        );
        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        self.dew_shade = Some((map.clone(), view));
    }

    /// Makes the GPU hold `field`: nothing if it does, the texels that changed if it holds the revision before, or
    /// the whole field in a texture of its size.
    pub fn hold_ground(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        field: &GroundShadow,
    ) {
        let size = field.size();
        let part = match &self.ground {
            Some(held) if held.revision == field.revision() => return,
            Some(held) if held.size == size => field.changed_since(held.revision).cloned(),
            _ => None,
        };
        if part.is_none() && self.ground.as_ref().is_none_or(|held| held.size != size) {
            let texture = device.create_texture(&wgpu::TextureDescriptor {
                label: Some("pass ground's shadow"),
                size: wgpu::Extent3d {
                    width: size.0,
                    height: size.1,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: GROUND_FORMAT,
                usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
                view_formats: &[],
                texture_binding_view_dimension: None,
            });
            let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
            self.ground = Some(GroundTexture {
                revision: 0,
                size,
                texture,
                view,
            });
        }
        let held = self
            .ground
            .as_mut()
            .unwrap_or_else(|| unreachable!("made just above"));
        // a whole field that the worker has staged is only copied, on the GPU
        if let Some(buffer) = part.is_none().then(|| field.take_staged()).flatten() {
            let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("ground's shadow"),
            });
            encoder.copy_buffer_to_texture(
                wgpu::TexelCopyBufferInfo {
                    buffer: &buffer,
                    layout: wgpu::TexelCopyBufferLayout {
                        offset: 0,
                        bytes_per_row: Some(
                            (size.0 * 8).next_multiple_of(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT),
                        ),
                        rows_per_image: Some(size.1),
                    },
                },
                held.texture.as_image_copy(),
                held.texture.size(),
            );
            queue.submit([encoder.finish()]);
            held.revision = field.revision();
            return;
        }
        let (columns, rows) = match &part {
            Some(texels) => (texels.columns.clone(), texels.rows.clone()),
            None => (0..size.0 as usize, 0..size.1 as usize),
        };
        if !columns.is_empty() && !rows.is_empty() {
            const TEXEL_BYTES: usize = 8;
            queue.write_texture(
                wgpu::TexelCopyTextureInfo {
                    texture: &held.texture,
                    mip_level: 0,
                    origin: wgpu::Origin3d {
                        x: columns.start as u32,
                        y: rows.start as u32,
                        z: 0,
                    },
                    aspect: wgpu::TextureAspect::All,
                },
                &field.bytes()[(rows.start * size.0 as usize + columns.start) * TEXEL_BYTES..],
                wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(size.0 * TEXEL_BYTES as u32),
                    rows_per_image: Some(rows.len() as u32),
                },
                wgpu::Extent3d {
                    width: columns.len() as u32,
                    height: rows.len() as u32,
                    depth_or_array_layers: 1,
                },
            );
        }
        held.revision = field.revision();
    }

    /// Makes the GPU hold `field`: nothing if it does.
    pub fn hold_fog(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, field: &FogField) {
        if self.fog.revision == field.revision() {
            return;
        }
        let size = field.size();
        if self.fog.size != size {
            self.fog = FogTexture::new(device, size);
        }
        queue.write_texture(
            self.fog.texture.as_image_copy(),
            field.bytes(),
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(size.0 * 8),
                rows_per_image: Some(size.1),
            },
            wgpu::Extent3d {
                width: size.0,
                height: size.1,
                depth_or_array_layers: 1,
            },
        );
        self.fog.revision = field.revision();
    }

    /// The texture the frame's colour is resolved into for a pass to read, made (or made again) for `size`.
    pub fn scene(&mut self, device: &wgpu::Device, size: (u32, u32)) -> &wgpu::TextureView {
        if self.textures.as_ref().is_none_or(|held| held.size != size) {
            let scene = Self::texture(device, "pass scene", size, self.format);
            let shaded = Self::texture(device, "pass shaded", size, self.format);
            let view = |texture: &wgpu::Texture| {
                texture.create_view(&wgpu::TextureViewDescriptor::default())
            };
            let view_depth = view(&Self::texture(device, "pass depth", size, DEPTH_FORMAT));
            let half = (size.0.div_ceil(2), size.1.div_ceil(2));
            let occlusion = view(&Self::texture(
                device,
                "pass occlusion",
                half,
                OCCLUSION_FORMAT,
            ));
            let occlusion_across = view(&Self::texture(
                device,
                "pass occlusion across",
                half,
                OCCLUSION_FORMAT,
            ));
            let shadow_mask = view(&Self::texture(device, "pass shadows", size, SHADOW_FORMAT));
            self.textures = Some(Textures {
                size,
                scene_view: view(&scene),
                shaded_view: view(&shaded),
                view_depth,
                occlusion,
                occlusion_across,
                shadow_mask,
            });
        }
        &self
            .textures
            .as_ref()
            .unwrap_or_else(|| unreachable!("made just above"))
            .scene_view
    }

    /// The texture the frame's colour goes into: the one `scene` made.
    pub fn scene_target(&self) -> &wgpu::TextureView {
        &self
            .textures
            .as_ref()
            .expect("`scene` was asked for before the frame was drawn")
            .scene_view
    }

    /// Writes what the passes of `plan` are given: the view and, when it changed, the look.
    pub fn write(&mut self, queue: &wgpu::Queue, plan: &PassPlan) {
        queue.write_buffer(&self.uniform, 0, bytemuck::bytes_of(&plan.uniform));
        if self.look_written.as_ref() != Some(&plan.look) {
            queue.write_buffer(
                &self.uniform,
                std::mem::size_of::<PassUniform>() as u64,
                bytemuck::cast_slice(&plan.look.words()),
            );
            self.look_written = Some(plan.look.clone());
        }
    }

    /// Records the reading of the samples' `depth` as it is at this point of the frame, as distances in
    /// metres: every pass reads that, so what is drawn into the frame after this (the plants) is in the
    /// colour and is not a thing with a depth of its own to a pass.
    pub fn read_depth(
        &self,
        device: &wgpu::Device,
        encoder: &mut wgpu::CommandEncoder,
        depth: &wgpu::TextureView,
        timer: Option<&mut PassTimer>,
    ) {
        let Some(textures) = &self.textures else {
            return;
        };
        full_screen(
            encoder,
            timer,
            "pass depth",
            &self.depth_pipeline,
            &self.group(device, &self.depth_layout, &[(2, depth)]),
            &textures.view_depth,
        );
    }

    /// Gives the GPU what casts a shadow in a frame of `plan`: `casters`, the trees and the landmarks asked for, and
    /// `bars`, the timber and the birds.
    pub fn hold_casters(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        plan: &PassPlan,
        casters: &[TreeInstance],
        bars: &[Bar],
    ) {
        let place = |[east, north, up, _]: [f32; 4]| [east, north, up];
        // (as `cover_reach` in `passes.wgsl` has it)
        let covers = if plan.uniform.seconds[1] > 0.5 {
            Some(sun_grid::WET_COVERS)
        } else {
            plan.dew.then_some(sun_grid::DEW_COVERS)
        };
        let listing = Listing::of(
            casters,
            bars,
            &Sought {
                towards: place(plan.uniform.sun),
                covers: covers.map(|[_, none]| none),
                eye: place(plan.uniform.position),
                forward: place(plan.uniform.forward),
                pixel: place(plan.uniform.right)
                    .map(|part| part * part)
                    .iter()
                    .sum::<f32>()
                    .sqrt(),
            },
        );
        self.sun_grid.hold(device, queue, listing.as_ref());
    }

    /// Records the shadows into the mask, from the depth `read_depth` took: the animals', kept off their bodies, those of
    /// what `hold_casters` was given, and the ground's when `ground` (the field `hold_ground` was given).
    pub fn draw_shadows(
        &self,
        device: &wgpu::Device,
        encoder: &mut wgpu::CommandEncoder,
        animals: Option<crate::animals::Bodies>,
        ground: bool,
        mut timer: Option<&mut PassTimer>,
    ) {
        let Some(textures) = &self.textures else {
            return;
        };
        let group = |layout, entries: &[wgpu::BindGroupEntry]| {
            device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("pass shadows"),
                layout,
                entries,
            })
        };
        let uniform = wgpu::BindGroupEntry {
            binding: 0,
            resource: self.uniform.as_entire_binding(),
        };
        let depth = wgpu::BindGroupEntry {
            binding: 3,
            resource: wgpu::BindingResource::TextureView(&textures.view_depth),
        };
        let trees = self.sun_grid.bound().filter(|_| self.sun_grid.any()).map(
            |[casters, cells, listed, bars]| {
                let [uniform_given, clouds, sampler] = self.given();
                let making = group(
                    &self.grid_layout,
                    &[
                        uniform_given,
                        clouds,
                        sampler,
                        casters.clone(),
                        cells.clone(),
                        listed.clone(),
                        bars.clone(),
                    ],
                );
                self.sun_grid.make(encoder, &making, timer.as_deref_mut());
                group(
                    &self.trees_layout,
                    &[uniform.clone(), depth.clone(), casters, cells, listed, bars],
                )
            },
        );
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("pass shadows"),
            timestamp_writes: timer.and_then(|timer| timer.writes("pass shadows")),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &textures.shadow_mask,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                    store: wgpu::StoreOp::Store,
                },
            })],
            ..wgpu::RenderPassDescriptor::default()
        });
        // first, for the animals' bodies are taken out of their own shadows and not of the others
        if let Some(bodies) = animals {
            if let Some((instances, count)) = bodies.painter.shadows() {
                pass.set_pipeline(&self.animal_shadow_pipeline);
                pass.set_bind_group(0, &group(&self.shadow_layout, &[uniform, depth]), &[]);
                pass.set_vertex_buffer(0, instances.slice(..));
                pass.draw(0..36, 0..count);
                bodies.painter.draw_unshaded(device, &mut pass, &bodies);
            }
        }
        if let Some(trees) = &trees {
            pass.set_pipeline(&self.shadow_pipeline);
            pass.set_bind_group(0, trees, &[]);
            pass.draw(0..3, 0..1);
        }
        if let Some(field) = self.ground.as_ref().filter(|_| ground) {
            let bind = self.group(
                device,
                &self.ground_layout,
                &[(3, &textures.view_depth), (6, &field.view)],
            );
            pass.set_pipeline(&self.ground_pipeline);
            pass.set_bind_group(0, &bind, &[]);
            pass.draw(0..3, 0..1);
        }
        drop(pass);
        if let (Some(count), Some(trees)) = (&self.count, &trees) {
            full_screen(
                encoder,
                None,
                "shadows counted",
                &self.count_pipeline,
                trees,
                &count.view,
            );
        }
    }

    /// Has the trees' shadows counted from the next frame, or no longer (`shadow_count.rs`).
    pub fn count_shadows(&mut self, device: &wgpu::Device, on: bool) {
        self.count = self
            .textures
            .as_ref()
            .filter(|_| on)
            .map(|textures| ShadowCount::new(device, textures.size));
    }

    /// How many casters a pixel of the last frame asked for its shadow, in the mean; none when not counted.
    pub fn shadows_a_pixel(
        &self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
    ) -> Result<Option<f64>, String> {
        self.count
            .as_ref()
            .map(|count| count.a_pixel(device, queue))
            .transpose()
    }

    /// Records the passes of `plan` after the frame's own, reading the colour in `scene` and the depth
    /// `read_depth` took, ending in `target`; `rain` is the streaks to draw, if the plan draws them.
    #[allow(clippy::too_many_arguments)]
    pub fn record(
        &self,
        device: &wgpu::Device,
        encoder: &mut wgpu::CommandEncoder,
        target: &wgpu::TextureView,
        depth: &wgpu::TextureView,
        plan: &PassPlan,
        rain: &[std::ops::Range<u32>],
        mut timer: Option<&mut PassTimer>,
    ) {
        let Some(textures) = &self.textures else {
            return;
        };
        // what the depth of field reads: the colour as the frame has it, or shaded if occlusion or shadows are on
        let mut colour = &textures.scene_view;
        if plan.occlusion {
            full_screen(
                encoder,
                timer.as_deref_mut(),
                "pass occlusion",
                &self.occlusion_pipeline,
                &self.group(device, &self.occlusion_layout, &[(3, &textures.view_depth)]),
                &textures.occlusion,
            );
            full_screen(
                encoder,
                timer.as_deref_mut(),
                "pass occlusion across",
                &self.occlusion_across_pipeline,
                &self.group(
                    device,
                    &self.occlusion_blur_layout,
                    &[(4, &textures.occlusion)],
                ),
                &textures.occlusion_across,
            );
            full_screen(
                encoder,
                timer.as_deref_mut(),
                "pass occlusion down",
                &self.occlusion_down_pipeline,
                &self.group(
                    device,
                    &self.occlusion_blur_layout,
                    &[(4, &textures.occlusion_across)],
                ),
                &textures.occlusion,
            );
        }
        if plan.composes() {
            let into = if plan.depth_of_field {
                &textures.shaded_view
            } else {
                target
            };
            if plan.veils {
                self.veils
                    .make(device, encoder, self.given(), timer.as_deref_mut());
            }
            let pipeline = &self.compose_pipelines[usize::from(plan.veils)][usize::from(plan.dew)];
            // (a view of what a pass is given has no rain before it)
            let mut over: Vec<Over> = rain
                .iter()
                .filter(|_| plan.draws_the_rain() && plan.uniform.ao[1] == 0.0)
                .map(|streaks| (&self.rain_pipeline, 6, streaks.clone()))
                .collect();
            if plan.bolt {
                over.push((&self.bolt_pipeline, passes::BOLT_VERTICES, 0..1));
            }
            over_the_frame(
                encoder,
                timer.as_deref_mut(),
                "pass compose",
                pipeline,
                &self.compose_group(
                    device,
                    textures,
                    // the plants' depth is kept only where the air is measured to it
                    if plan.air_to_plants {
                        depth
                    } else {
                        &self.no_depth
                    },
                ),
                into,
                &over,
            );
            colour = &textures.shaded_view;
        }
        if plan.depth_of_field {
            full_screen(
                encoder,
                timer,
                "pass blur",
                &self.blur_pipeline,
                &self.group(
                    device,
                    &self.blur_layout,
                    &[(1, colour), (3, &textures.view_depth)],
                ),
                target,
            );
        }
    }

    /// What a compute step is given: the uniform and the clouds' noise.
    fn given(&self) -> [wgpu::BindGroupEntry<'_>; 3] {
        [
            wgpu::BindGroupEntry {
                binding: 0,
                resource: self.uniform.as_entire_binding(),
            },
            wgpu::BindGroupEntry {
                binding: 7,
                resource: wgpu::BindingResource::TextureView(&self.cloud_map),
            },
            wgpu::BindGroupEntry {
                binding: 8,
                resource: wgpu::BindingResource::Sampler(&self.cloud_sampler),
            },
        ]
    }

    /// The compose pass's: the frame's textures and the clouds' noise.
    fn compose_group(
        &self,
        device: &wgpu::Device,
        textures: &Textures,
        samples: &wgpu::TextureView,
    ) -> wgpu::BindGroup {
        fn view(binding: u32, view: &wgpu::TextureView) -> wgpu::BindGroupEntry<'_> {
            wgpu::BindGroupEntry {
                binding,
                resource: wgpu::BindingResource::TextureView(view),
            }
        }
        device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("pass compose"),
            layout: &self.compose_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: self.uniform.as_entire_binding(),
                },
                view(1, &textures.scene_view),
                view(3, &textures.view_depth),
                view(4, &textures.occlusion),
                view(5, &textures.shadow_mask),
                view(10, &self.fog.view),
                view(2, samples),
                view(7, &self.cloud_map),
                view(11, &self.wet_map),
                self.veils.read(),
                view(
                    9,
                    self.dew_shade
                        .as_ref()
                        .map_or(&self.no_dew_shade, |(_, held)| held),
                ),
                wgpu::BindGroupEntry {
                    binding: 8,
                    resource: wgpu::BindingResource::Sampler(&self.cloud_sampler),
                },
            ],
        })
    }

    /// The uniform and the textures a pass reads, at their bindings.
    fn group(
        &self,
        device: &wgpu::Device,
        layout: &wgpu::BindGroupLayout,
        entries: &[(u32, &wgpu::TextureView)],
    ) -> wgpu::BindGroup {
        let mut all = vec![wgpu::BindGroupEntry {
            binding: 0,
            resource: self.uniform.as_entire_binding(),
        }];
        all.extend(entries.iter().map(|(binding, view)| wgpu::BindGroupEntry {
            binding: *binding,
            resource: wgpu::BindingResource::TextureView(view),
        }));
        device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("pass"),
            layout,
            entries: &all,
        })
    }
}

/// One pass: a triangle over the whole of `into`.
fn full_screen(
    encoder: &mut wgpu::CommandEncoder,
    timer: Option<&mut PassTimer>,
    label: &'static str,
    pipeline: &wgpu::RenderPipeline,
    bind: &wgpu::BindGroup,
    into: &wgpu::TextureView,
) {
    over_the_frame(encoder, timer, label, pipeline, bind, into, &[]);
}

/// What is drawn over the frame in the pass that finishes it: with what, how many vertices, and which instances.
type Over<'a> = (&'a wgpu::RenderPipeline, u32, std::ops::Range<u32>);

/// One pass over the whole of `into`, and what is drawn `over` it with the same things bound.
#[allow(clippy::too_many_arguments)]
fn over_the_frame(
    encoder: &mut wgpu::CommandEncoder,
    timer: Option<&mut PassTimer>,
    label: &'static str,
    pipeline: &wgpu::RenderPipeline,
    bind: &wgpu::BindGroup,
    into: &wgpu::TextureView,
    over: &[Over],
) {
    let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
        label: Some(label),
        timestamp_writes: timer.and_then(|timer| timer.writes(label)),
        color_attachments: &[Some(wgpu::RenderPassColorAttachment {
            view: into,
            depth_slice: None,
            resolve_target: None,
            ops: wgpu::Operations {
                load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                store: wgpu::StoreOp::Store,
            },
        })],
        ..wgpu::RenderPassDescriptor::default()
    });
    pass.set_pipeline(pipeline);
    pass.set_bind_group(0, bind, &[]);
    pass.draw(0..3, 0..1);
    for (pipeline, vertices, instances) in over {
        pass.set_pipeline(pipeline);
        pass.draw(0..*vertices, instances.clone());
    }
}

#[cfg(test)]
mod tests {
    /// The tests that draw with a GPU: `cargo test -p atrium-map -- --ignored gpu::` runs only these.
    mod gpu {
        use crate::bench::show::Show;
        use crate::bench::{headless_or_loud_skip, scenario, scenarios_directory};
        use crate::debug_view::DebugView;
        use crate::image::Image;
        use crate::passes::{DepthOfField, Passes};

        const SIZE: (u32, u32) = (1000, 640);

        fn shown(name: &str) -> Option<(Show, scenario::Scenario)> {
            let mut show = headless_or_loud_skip(SIZE)?;
            let scenario = scenario::load_all(&scenarios_directory())
                .unwrap()
                .into_iter()
                .find(|scenario| scenario.name == name)
                .unwrap_or_else(|| panic!("no scenario {name}"));
            show.load(&scenario).unwrap();
            Some((show, scenario))
        }

        fn draw(
            show: &mut Show,
            scenario: &scenario::Scenario,
            passes: Passes,
            debug: DebugView,
        ) -> Image {
            show.set_passes(passes);
            show.set_debug(debug);
            show.picture(scenario.times[0], scenario.wind).unwrap()
        }

        fn grey(image: &Image, x: u32, y: u32) -> f32 {
            let at = ((y * image.width + x) * 4) as usize;
            let [red, green, blue] = [0, 1, 2].map(|channel| f32::from(image.pixels[at + channel]));
            0.299 * red + 0.587 * green + 0.114 * blue
        }

        /// The mean of the grey steps between neighbours in a rectangle: what is sharp has more.
        fn contrast(image: &Image, left: u32, top: u32, right: u32, bottom: u32) -> f32 {
            let mut total = 0.0;
            let mut count = 0.0;
            for y in top..bottom {
                for x in left..right {
                    total += (grey(image, x + 1, y) - grey(image, x, y)).abs()
                        + (grey(image, x, y + 1) - grey(image, x, y)).abs();
                    count += 1.0;
                }
            }
            total / count
        }

        fn darkest(image: &Image, left: u32, top: u32, right: u32, bottom: u32) -> f32 {
            (top..bottom)
                .flat_map(|y| (left..right).map(move |x| (x, y)))
                .map(|(x, y)| grey(image, x, y))
                .fold(f32::MAX, f32::min)
        }

        const OFF: Passes = Passes::NONE;

        #[test]
        #[ignore = "needs a GPU adapter: cargo test -p atrium-map -- --ignored gpu::"]
        fn passes_off_draw_what_they_always_drew_and_a_pass_leaves_nothing_behind() {
            let Some((mut show, scenario)) = shown("pond-tiles") else {
                return;
            };
            let before = draw(&mut show, &scenario, OFF, DebugView::Off);
            let tilted = Passes {
                dof: DepthOfField::TiltShift,
                occlusion: true,
            };
            let with = draw(&mut show, &scenario, tilted, DebugView::Off);
            assert_ne!(before.pixels, with.pixels, "the passes do something");
            let after = draw(&mut show, &scenario, OFF, DebugView::Off);
            assert_eq!(
                before.pixels, after.pixels,
                "off is the same bytes after a pass was on"
            );
            // a scenario that has passes of its own does not leave them to the next one
            let with_passes = scenario::load_all(&scenarios_directory())
                .unwrap()
                .into_iter()
                .find(|scenario| scenario.name == "dof-close-and-tilted-tiles")
                .unwrap();
            show.load(&with_passes).unwrap();
            show.load(&scenario).unwrap();
            let next = show.picture(scenario.times[0], scenario.wind).unwrap();
            assert_eq!(
                before.pixels, next.pixels,
                "the passes of the one before are not on"
            );
        }

        #[test]
        #[ignore = "needs a GPU adapter: cargo test -p atrium-map -- --ignored gpu::"]
        fn the_focus_stays_sharp_and_what_is_far_goes_soft() {
            let Some((mut show, scenario)) = shown("dof-close-and-tilted-tiles") else {
                return;
            };
            let off = draw(&mut show, &scenario, OFF, DebugView::Off);
            let tilt = Passes {
                dof: DepthOfField::TiltShift,
                occlusion: false,
            };
            let on = draw(&mut show, &scenario, tilt, DebugView::Off);
            // the middle rows are at the focus; the field far at the top left is the far; the tall crowns of the wood are about as near as the focus
            let focus = (
                contrast(&on, 300, 290, 700, 350),
                contrast(&off, 300, 290, 700, 350),
            );
            let far = (
                contrast(&on, 0, 60, 260, 200),
                contrast(&off, 0, 60, 260, 200),
            );
            assert!(
                focus.0 >= 0.95 * focus.1,
                "the focus keeps its contrast: {focus:?}"
            );
            assert!(far.0 <= 0.75 * far.1, "the far loses its contrast: {far:?}");
        }

        /// The sun's hour of the scenario's frame: the `H` key from the drawing's light to it.
        fn at_hour(show: &mut Show, hour: f64) {
            while show.hour_stepped(false) != Some(hour) {}
        }

        /// The mean grey of a rectangle.
        fn mean(image: &Image, left: u32, top: u32, right: u32, bottom: u32) -> f32 {
            let mut total = 0.0;
            for y in top..bottom {
                for x in left..right {
                    total += grey(image, x, y);
                }
            }
            total / ((right - left) * (bottom - top)) as f32
        }

        /// A flash gives the land round it light, and the picture does not go white; before it and after it there
        /// is nothing of it, at any rate of frames, and with `lightning` at 0 there is never any.
        #[test]
        #[ignore = "needs a GPU adapter: cargo test -p atrium-map -- --ignored gpu::"]
        fn a_flash_lights_the_land_round_it_and_never_turns_the_picture_white() {
            let Some((mut show, scenario)) = shown("thunderstorm-at-dusk-tiles") else {
                return;
            };
            let struck = scenario.times[0];
            let mut at = |seconds: f32| show.picture(seconds, scenario.wind).unwrap();
            let [before, lit, after] = [struck - 1.0, struck, struck + 0.6].map(&mut at);
            let whole = |image: &Image| mean(image, 0, 0, image.width, image.height);
            let [dark, light, again] = [&before, &lit, &after].map(whole);
            println!("the mean grey {dark:.1} before, {light:.1} in the flash, {again:.1} after");
            assert!(light > dark + 3.0 && (again - dark).abs() < 1.0);
            let white = (0..lit.height)
                .flat_map(|y| (0..lit.width).map(move |x| (x, y)))
                .filter(|(x, y)| grey(&lit, *x, *y) > 215.0)
                .count();
            // the channel alone
            assert!(
                (white as f32) < 0.01 * (lit.width * lit.height) as f32,
                "{white}"
            );
            assert!(white > 20, "{white}");
        }

        /// The trees' shadows lie away from the sun: of two hours as far from noon, the sun is as high and as
        /// bright and only on the other side, so what is east of a wood is darker in the afternoon than in the
        /// morning.
        #[test]
        #[ignore = "needs a GPU adapter: cargo test -p atrium-map -- --ignored gpu::"]
        fn the_trees_shadows_lie_away_from_the_sun() {
            let Some((mut show, scenario)) = shown("ao-trees-on-a-dike-tiles") else {
                return;
            };
            assert!(!show.plants_toggled(), "the grass is off");
            at_hour(&mut show, 8.0);
            let morning = draw(&mut show, &scenario, OFF, DebugView::Off);
            at_hour(&mut show, 16.0);
            let afternoon = draw(&mut show, &scenario, OFF, DebugView::Off);
            // the open pasture east of the wood
            let east = (
                mean(&morning, 130, 200, 280, 380),
                mean(&afternoon, 130, 200, 280, 380),
            );
            assert!(east.1 < east.0 - 2.0, "east of the wood: {east:?}");
        }

        /// A field of tufts is its ground to a pass: what the occlusion and the depth of field are given
        /// (their own views) is the same bytes with the plants and without them, and the plants are drawn.
        #[test]
        #[ignore = "needs a GPU adapter: cargo test -p atrium-map -- --ignored gpu::"]
        fn the_ground_s_shadow_lies_away_from_the_sun_on_the_sea() {
            let Some((mut show, scenario)) = shown("chalk-cliff-tiles") else {
                return;
            };
            at_hour(&mut show, 9.0);
            let morning = draw(&mut show, &scenario, OFF, DebugView::Off);
            at_hour(&mut show, 15.0);
            let afternoon = draw(&mut show, &scenario, OFF, DebugView::Off);
            // the sea west of the headland: in its shadow with the sun in the east, in the sun with it in the south
            // west, about as high
            let sea = (
                mean(&morning, 180, 300, 300, 345),
                mean(&afternoon, 180, 300, 300, 345),
            );
            assert!(sea.0 < sea.1 - 8.0, "the sea west of the headland: {sea:?}");
        }

        #[test]
        #[ignore = "needs a GPU adapter: cargo test -p atrium-map -- --ignored gpu::"]
        fn no_plant_is_in_the_depth_a_pass_reads() {
            let Some((mut show, scenario)) = shown("meadow-hay-and-pasture-tiles") else {
                return;
            };
            let both = Passes {
                dof: DepthOfField::Mild,
                occlusion: true,
            };
            let with = [DebugView::Occlusion, DebugView::Circle, DebugView::Off]
                .map(|view| draw(&mut show, &scenario, both, view));
            assert!(!show.plants_toggled(), "the plants are off");
            let without = [DebugView::Occlusion, DebugView::Circle, DebugView::Off]
                .map(|view| draw(&mut show, &scenario, both, view));
            assert_eq!(
                with[0].pixels, without[0].pixels,
                "the occlusion is of the ground"
            );
            assert_eq!(
                with[1].pixels, without[1].pixels,
                "the circle of confusion is of the ground"
            );
            assert_ne!(
                with[2].pixels, without[2].pixels,
                "the plants are in the picture"
            );
            // and the open meadow is open: the occlusion leaves the middle of it as it is
            let open = darkest(&with[0], 200, 250, 600, 450);
            assert!(open > 250.0, "the meadow's occlusion term: {open}");
        }

        #[test]
        #[ignore = "needs a GPU adapter: cargo test -p atrium-map -- --ignored gpu::"]
        fn the_occlusion_darkens_the_feet_of_trees_and_leaves_an_open_field_alone() {
            let Some((mut show, scenario)) = shown("ao-trees-on-a-dike-tiles") else {
                return;
            };
            let ao = Passes {
                dof: DepthOfField::Off,
                occlusion: true,
            };
            let term = draw(&mut show, &scenario, OFF, DebugView::Occlusion);
            let off = draw(&mut show, &scenario, OFF, DebugView::Off);
            let on = draw(&mut show, &scenario, ao, DebugView::Off);
            // the open pasture between the wood and the dike: the term is 1 and the picture the same within 2 steps
            let field = (150, 170, 250, 260);
            assert!(darkest(&term, field.0, field.1, field.2, field.3) >= 0.99 * 255.0);
            for y in field.1..field.3 {
                for x in field.0..field.2 {
                    assert!(
                        (grey(&on, x, y) - grey(&off, x, y)).abs() <= 2.0,
                        "({x}, {y})"
                    );
                }
            }
            // the wood at the left edge is shaded at the feet of its trees, and the picture is darker there
            assert!(darkest(&term, 0, 100, 120, 330) <= 0.85 * 255.0);
            let darker = (0..330u32)
                .flat_map(|y| (0..120u32).map(move |x| (x, y)))
                .filter(|(x, y)| grey(&off, *x, *y) - grey(&on, *x, *y) >= 8.0)
                .count();
            assert!(
                darker > 30,
                "{darker} pixels of the wood are darker by 8 steps"
            );
        }
    }
}
