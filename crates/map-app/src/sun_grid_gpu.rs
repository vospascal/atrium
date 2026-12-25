//! The grid of what casts a shadow, on the GPU (`sun_grid.rs` plans it, `passes.wgsl` fills and reads it): the casters,
//! the cells and their lists, made again each frame in three short compute steps, since a tree sways and the view
//! changes which trees are asked for.

use crate::pass_timer::PassTimer;
use crate::sun_grid::{Caster, Grid, Listing};

/// The invocations of a workgroup (`count_casters` in `passes.wgsl`).
const IN_A_GROUP: u32 = 64;

/// The bindings of the casters, the cells and the lists in `passes.wgsl`.
const BINDINGS: [u32; 3] = [12, 13, 14];

/// Their entries in a pass's layout.
pub fn entries(visibility: wgpu::ShaderStages) -> [wgpu::BindGroupLayoutEntry; 3] {
    BINDINGS.map(|binding| wgpu::BindGroupLayoutEntry {
        binding,
        visibility,
        ty: wgpu::BindingType::Buffer {
            ty: wgpu::BufferBindingType::Storage {
                read_only: visibility != wgpu::ShaderStages::COMPUTE,
            },
            has_dynamic_offset: false,
            min_binding_size: None,
        },
        count: None,
    })
}

struct Buffers {
    casters: wgpu::Buffer,
    cells: wgpu::Buffer,
    listed: wgpu::Buffer,
}

impl Buffers {
    fn sizes(&self) -> [u64; 3] {
        [&self.casters, &self.cells, &self.listed].map(wgpu::Buffer::size)
    }
}

pub struct SunGridGpu {
    count: wgpu::ComputePipeline,
    give: wgpu::ComputePipeline,
    list: wgpu::ComputePipeline,
    /// Kept and grown.
    buffers: Option<Buffers>,
    /// The frame's grid, if anything casts in it.
    held: Option<Grid>,
}

impl SunGridGpu {
    /// The steps of `module` (`passes.wgsl`) on `layout`, which has the pass's uniform, the clouds' noise and the
    /// grid's `entries`.
    pub fn new(
        device: &wgpu::Device,
        module: &wgpu::ShaderModule,
        layout: &wgpu::BindGroupLayout,
    ) -> SunGridGpu {
        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("pass sun grid"),
            bind_group_layouts: &[Some(layout)],
            immediate_size: 0,
        });
        let step = |entry: &str| {
            device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
                label: Some(entry),
                layout: Some(&layout),
                module,
                entry_point: Some(entry),
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                cache: None,
            })
        };
        SunGridGpu {
            count: step("count_casters"),
            give: step("give_places"),
            list: step("list_casters"),
            buffers: None,
            held: None,
        }
    }

    /// Whether anything casts in the frame.
    pub fn any(&self) -> bool {
        self.held.is_some()
    }

    pub fn bytes(&self) -> u64 {
        self.buffers
            .as_ref()
            .map_or(0, |buffers| buffers.sizes().into_iter().sum())
    }

    /// Gives the GPU a frame's casters and the grid they are to be listed in, or that nothing casts.
    pub fn hold(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, listing: Option<&Listing>) {
        self.held = listing.map(|listing| listing.grid);
        let Some(listing) = listing else {
            return;
        };
        let word = std::mem::size_of::<u32>() as u64;
        let head = std::mem::size_of::<Grid>() as u64;
        let needed = [
            head + std::mem::size_of_val(listing.casters.as_slice()) as u64,
            word * (1 + 2 * u64::from(listing.grid.columns * listing.grid.rows)),
            word * u64::from(listing.places),
        ];
        let held = self.buffers.as_ref().map_or([0; 3], Buffers::sizes);
        if (0..3).any(|which| held[which] < needed[which]) {
            // to a power of two, so a walk past a few more trees does not make buffers each frame
            let buffer = |label, which: usize| {
                device.create_buffer(&wgpu::BufferDescriptor {
                    label: Some(label),
                    size: needed[which].next_power_of_two().max(4096).max(held[which]),
                    usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
                    mapped_at_creation: false,
                })
            };
            self.buffers = Some(Buffers {
                casters: buffer("shadow casters", 0),
                cells: buffer("shadow cells", 1),
                listed: buffer("shadow lists", 2),
            });
        }
        if let Some(buffers) = &self.buffers {
            queue.write_buffer(&buffers.casters, 0, bytemuck::bytes_of(&listing.grid));
            queue.write_buffer(
                &buffers.casters,
                head,
                bytemuck::cast_slice::<Caster, u8>(&listing.casters),
            );
        }
    }

    /// The buffers for a pass's group, at the bindings of `entries`.
    pub fn bound(&self) -> Option<[wgpu::BindGroupEntry<'_>; 3]> {
        let buffers = self.buffers.as_ref()?;
        let [casters, cells, listed] = BINDINGS;
        Some(
            [
                (casters, &buffers.casters),
                (cells, &buffers.cells),
                (listed, &buffers.listed),
            ]
            .map(|(binding, buffer)| wgpu::BindGroupEntry {
                binding,
                resource: buffer.as_entire_binding(),
            }),
        )
    }

    /// Records the making of the lists, with `group` bound.
    pub fn make(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        group: &wgpu::BindGroup,
        timer: Option<&mut PassTimer>,
    ) {
        let (Some(grid), Some(buffers)) = (self.held, &self.buffers) else {
            return;
        };
        encoder.clear_buffer(&buffers.cells, 0, None);
        let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
            label: Some("pass sun grid"),
            timestamp_writes: timer.and_then(|timer| timer.writes_compute("pass sun grid")),
        });
        pass.set_bind_group(0, group, &[]);
        for (step, invocations) in [
            (&self.count, grid.casters),
            (&self.give, grid.columns * grid.rows),
            (&self.list, grid.casters),
        ] {
            pass.set_pipeline(step);
            pass.dispatch_workgroups(invocations.div_ceil(IN_A_GROUP), 1, 1);
        }
    }
}
