//! The veils of showers on the GPU (`make_veils` in `passes.wgsl`): how much the rain takes along the way from the eye,
//! added up at the corners of a grid over the frame and at eight distances, held in a picture of three dimensions that
//! a pixel reads once, between its corners and its distances.

use crate::pass_timer::PassTimer;
use crate::passes;

const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;
const TEXEL_BYTES: u64 = 8;

/// The invocations of a workgroup, across and down.
const IN_A_GROUP: u32 = 8;

/// The binding the compose pass reads the picture at, and the one it is written at.
const READ: u32 = 15;
const WRITTEN: u32 = 16;

pub struct VeilGpu {
    layout: wgpu::BindGroupLayout,
    pipeline: wgpu::ComputePipeline,
    view: wgpu::TextureView,
}

impl VeilGpu {
    /// The step of `module` (`passes.wgsl`); `given` are the entries of the passes' uniform, the clouds' noise and its
    /// sampler.
    pub fn new(
        device: &wgpu::Device,
        module: &wgpu::ShaderModule,
        given: [wgpu::BindGroupLayoutEntry; 3],
    ) -> VeilGpu {
        let mut entries = given.to_vec();
        entries.push(wgpu::BindGroupLayoutEntry {
            binding: WRITTEN,
            visibility: wgpu::ShaderStages::COMPUTE,
            ty: wgpu::BindingType::StorageTexture {
                access: wgpu::StorageTextureAccess::WriteOnly,
                format: FORMAT,
                view_dimension: wgpu::TextureViewDimension::D3,
            },
            count: None,
        });
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("pass veils"),
            entries: &entries,
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("pass veils"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let [across, down, distances] = passes::VEIL_CORNERS;
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("pass veils"),
            size: wgpu::Extent3d {
                width: across,
                height: down,
                depth_or_array_layers: distances,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D3,
            format: FORMAT,
            usage: wgpu::TextureUsages::STORAGE_BINDING | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });
        VeilGpu {
            pipeline: device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
                label: Some("make_veils"),
                layout: Some(&pipeline_layout),
                module,
                entry_point: Some("make_veils"),
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                cache: None,
            }),
            layout,
            view: texture.create_view(&wgpu::TextureViewDescriptor::default()),
        }
    }

    pub fn bytes(&self) -> u64 {
        passes::VEIL_CORNERS
            .into_iter()
            .map(u64::from)
            .product::<u64>()
            * TEXEL_BYTES
    }

    /// The picture's entry in the layout of the pass that reads it, and in its group.
    pub fn read_entry() -> wgpu::BindGroupLayoutEntry {
        wgpu::BindGroupLayoutEntry {
            binding: READ,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Texture {
                sample_type: wgpu::TextureSampleType::Float { filterable: true },
                view_dimension: wgpu::TextureViewDimension::D3,
                multisampled: false,
            },
            count: None,
        }
    }

    pub fn read(&self) -> wgpu::BindGroupEntry<'_> {
        wgpu::BindGroupEntry {
            binding: READ,
            resource: wgpu::BindingResource::TextureView(&self.view),
        }
    }

    /// Records the making of a frame's veils from what `new` was `given` the entries of.
    pub fn make(
        &self,
        device: &wgpu::Device,
        encoder: &mut wgpu::CommandEncoder,
        given: [wgpu::BindGroupEntry; 3],
        timer: Option<&mut PassTimer>,
    ) {
        let mut entries = given.to_vec();
        entries.push(wgpu::BindGroupEntry {
            binding: WRITTEN,
            resource: wgpu::BindingResource::TextureView(&self.view),
        });
        let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("pass veils"),
            layout: &self.layout,
            entries: &entries,
        });
        let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
            label: Some("pass veils"),
            timestamp_writes: timer.and_then(|timer| timer.writes_compute("pass veils")),
        });
        pass.set_pipeline(&self.pipeline);
        pass.set_bind_group(0, &group, &[]);
        let [across, down, _] = passes::VEIL_CORNERS;
        pass.dispatch_workgroups(across.div_ceil(IN_A_GROUP), down.div_ceil(IN_A_GROUP), 1);
    }
}
