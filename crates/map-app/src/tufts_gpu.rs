//! The frame's small plants, worked out on the GPU before they are drawn: what a tuft is (its place, size, colour and
//! the light on it) is asked once for each in a compute pass (`make_tufts` in `plants.wgsl`), into one buffer, and
//! each of its points reads it there. Asked again at every one of a strip's nine points, it was most of a frame.
//!
//! What to make is a list of jobs, each a run of a block's tufts for one workgroup (`jobs_of`, pure).

use bytemuck::{Pod, Zeroable};

use crate::plants;

/// The tufts one workgroup makes.
pub const TUFTS_IN_A_JOB: u32 = 64;

/// The bytes of a tuft (`Tuft` in `plants.wgsl`; a test holds them the same).
const TUFT_BYTES: u64 = 64;

/// `Job` of `plants.wgsl`.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Pod, Zeroable)]
struct Job {
    first: u32,
    into: u32,
    count: u32,
    far: u32,
}

/// A chunk's first job is where a dynamic offset can point: a multiple of 256 bytes, this many jobs.
const JOBS_ALIGNED: usize = 256 / std::mem::size_of::<Job>();

/// Where a block's tufts are among the frame's.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Made {
    pub first: u32,
    pub count: u32,
    pub as_triangles: bool,
}

/// Adds the jobs that make a chunk's `blocks` to `jobs`, the frame's tufts being `tufts` so far and at most `most`: which
/// of the jobs are the chunk's, and where each block's tufts will be. A block there is no room for is left out.
fn jobs_of(
    jobs: &mut Vec<Job>,
    tufts: &mut u32,
    most: u32,
    blocks: &[plants::Block],
) -> (std::ops::Range<u32>, Vec<Made>) {
    jobs.resize(jobs.len().next_multiple_of(JOBS_ALIGNED), Job::zeroed());
    let first_job = jobs.len() as u32;
    let mut made = Vec::with_capacity(blocks.len());
    for block in blocks {
        if block.tufts > most - *tufts {
            continue;
        }
        let first = block.index * plants::tufts_in_a_block();
        for from in (0..block.tufts).step_by(TUFTS_IN_A_JOB as usize) {
            jobs.push(Job {
                first: first + from,
                into: *tufts + from,
                count: (block.tufts - from).min(TUFTS_IN_A_JOB),
                far: u32::from(block.as_triangles),
            });
        }
        made.push(Made {
            first: *tufts,
            count: block.tufts,
            as_triangles: block.as_triangles,
        });
        *tufts += block.tufts;
    }
    (first_job..jobs.len() as u32, made)
}

/// The buffers of a frame's tufts, kept and grown.
struct Buffers {
    jobs: wgpu::Buffer,
    tufts: wgpu::Buffer,
    make_group: wgpu::BindGroup,
    draw_group: wgpu::BindGroup,
}

pub struct TuftsGpu {
    pipeline: wgpu::ComputePipeline,
    pipeline_layout: wgpu::PipelineLayout,
    make_layout: wgpu::BindGroupLayout,
    /// The group the plants are drawn with: the frame's tufts, to read.
    pub draw_layout: wgpu::BindGroupLayout,
    buffers: Option<Buffers>,
}

fn storage(
    binding: u32,
    visibility: wgpu::ShaderStages,
    read_only: bool,
    dynamic: bool,
) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility,
        ty: wgpu::BindingType::Buffer {
            ty: wgpu::BufferBindingType::Storage { read_only },
            has_dynamic_offset: dynamic,
            min_binding_size: None,
        },
        count: None,
    }
}

impl TuftsGpu {
    /// `view_layout` is the frame's own group (1) and `field_layout` a chunk's field (2).
    pub fn new(
        device: &wgpu::Device,
        shader: &wgpu::ShaderModule,
        view_layout: &wgpu::BindGroupLayout,
        field_layout: &wgpu::BindGroupLayout,
    ) -> TuftsGpu {
        let make_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("tufts to make"),
            entries: &[
                storage(0, wgpu::ShaderStages::COMPUTE, true, true),
                storage(1, wgpu::ShaderStages::COMPUTE, false, false),
            ],
        });
        let draw_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("tufts"),
            entries: &[storage(2, wgpu::ShaderStages::VERTEX, true, false)],
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("make tufts"),
            bind_group_layouts: &[
                None,
                Some(view_layout),
                Some(field_layout),
                Some(&make_layout),
            ],
            immediate_size: 0,
        });
        TuftsGpu {
            pipeline: Self::pipeline(device, shader, &pipeline_layout),
            pipeline_layout,
            make_layout,
            draw_layout,
            buffers: None,
        }
    }

    fn pipeline(
        device: &wgpu::Device,
        shader: &wgpu::ShaderModule,
        layout: &wgpu::PipelineLayout,
    ) -> wgpu::ComputePipeline {
        device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
            label: Some("make tufts"),
            layout: Some(layout),
            module: shader,
            entry_point: Some("make_tufts"),
            compilation_options: wgpu::PipelineCompilationOptions::default(),
            cache: None,
        })
    }

    /// The pipeline of another text of the shader, for the bench's reload.
    pub fn rebuilt(
        &self,
        device: &wgpu::Device,
        shader: &wgpu::ShaderModule,
    ) -> wgpu::ComputePipeline {
        Self::pipeline(device, shader, &self.pipeline_layout)
    }

    pub fn replace(&mut self, pipeline: wgpu::ComputePipeline) {
        self.pipeline = pipeline;
    }

    pub fn bytes(&self) -> u64 {
        self.buffers
            .as_ref()
            .map_or(0, |held| held.jobs.size() + held.tufts.size())
    }

    /// The group to draw the frame's tufts with, once a frame has made any.
    pub fn draw_group(&self) -> Option<&wgpu::BindGroup> {
        self.buffers.as_ref().map(|held| &held.draw_group)
    }

    /// Records the making of the tufts of every chunk that draws plants (its field's group and its blocks), and says
    /// for each chunk where its blocks' tufts are.
    pub fn make(
        &mut self,
        gpu: &crate::gpu::Gpu,
        encoder: &mut wgpu::CommandEncoder,
        timestamps: Option<wgpu::ComputePassTimestampWrites<'_>>,
        view_group: &wgpu::BindGroup,
        chunks: &[(&wgpu::BindGroup, &[plants::Block])],
    ) -> Vec<Vec<Made>> {
        let device = &gpu.device;
        let limits = device.limits();
        let most = limits
            .max_storage_buffer_binding_size
            .min(limits.max_buffer_size)
            / TUFT_BYTES;
        let most = u32::try_from(most).unwrap_or(u32::MAX);
        let (mut jobs, mut tufts) = (Vec::new(), 0);
        let of_chunks: Vec<_> = chunks
            .iter()
            .map(|(_, blocks)| jobs_of(&mut jobs, &mut tufts, most, blocks))
            .collect();
        if tufts > 0 {
            let job_bytes = std::mem::size_of_val(jobs.as_slice()) as u64;
            self.make_room(
                device,
                job_bytes,
                u64::from(tufts) * TUFT_BYTES,
                u64::from(most) * TUFT_BYTES,
            );
        }
        if let Some(held) = self.buffers.as_ref().filter(|_| tufts > 0) {
            gpu.queue
                .write_buffer(&held.jobs, 0, bytemuck::cast_slice(&jobs));
            let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
                label: Some("make tufts"),
                timestamp_writes: timestamps,
            });
            pass.set_pipeline(&self.pipeline);
            pass.set_bind_group(1, view_group, &[]);
            for ((field, _), (range, _)) in chunks.iter().zip(&of_chunks) {
                if !range.is_empty() {
                    pass.set_bind_group(2, *field, &[]);
                    let offset = range.start * std::mem::size_of::<Job>() as u32;
                    pass.set_bind_group(3, &held.make_group, &[offset]);
                    pass.dispatch_workgroups(range.len() as u32, 1, 1);
                }
            }
        }
        of_chunks.into_iter().map(|(_, made)| made).collect()
    }

    /// Buffers of at least these sizes, with a quarter to spare when they grow.
    fn make_room(&mut self, device: &wgpu::Device, job_bytes: u64, tuft_bytes: u64, most: u64) {
        let job_window = u64::from(plants::BLOCKS_ACROSS as u32).pow(2)
            * u64::from(plants::tufts_in_a_block().div_ceil(TUFTS_IN_A_JOB))
            * std::mem::size_of::<Job>() as u64;
        // a chunk's jobs are seen through a window that starts at its own: the last one's must fit too
        let job_bytes = job_bytes + job_window;
        if self
            .buffers
            .as_ref()
            .is_some_and(|held| held.jobs.size() >= job_bytes && held.tufts.size() >= tuft_bytes)
        {
            return;
        }
        let buffer = |label, size: u64, usage| {
            device.create_buffer(&wgpu::BufferDescriptor {
                label: Some(label),
                size,
                usage: wgpu::BufferUsages::STORAGE | usage,
                mapped_at_creation: false,
            })
        };
        let jobs = buffer(
            "tufts to make",
            (job_bytes * 5 / 4).next_multiple_of(256),
            wgpu::BufferUsages::COPY_DST,
        );
        let tufts = buffer(
            "tufts",
            (tuft_bytes * 5 / 4).next_multiple_of(256).min(most),
            wgpu::BufferUsages::empty(),
        );
        self.buffers = Some(Buffers {
            make_group: device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("tufts to make"),
                layout: &self.make_layout,
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                            buffer: &jobs,
                            offset: 0,
                            size: wgpu::BufferSize::new(job_window),
                        }),
                    },
                    wgpu::BindGroupEntry {
                        binding: 1,
                        resource: tufts.as_entire_binding(),
                    },
                ],
            }),
            draw_group: device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("tufts"),
                layout: &self.draw_layout,
                entries: &[wgpu::BindGroupEntry {
                    binding: 2,
                    resource: tufts.as_entire_binding(),
                }],
            }),
            jobs,
            tufts,
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn block(index: u32, tufts: u32) -> plants::Block {
        plants::Block {
            index,
            tufts,
            as_triangles: index % 2 == 1,
        }
    }

    #[test]
    fn every_tuft_asked_for_is_made_once_and_lies_where_its_block_says() {
        let (mut jobs, mut tufts) = (Vec::new(), 0);
        let chunks = [vec![block(0, 100), block(3, 64)], vec![block(7, 1)]];
        let mut wanted = Vec::new();
        for blocks in &chunks {
            let (range, made) = jobs_of(&mut jobs, &mut tufts, 1000, blocks);
            assert!((range.start as usize).is_multiple_of(JOBS_ALIGNED));
            assert_eq!(made.len(), blocks.len());
            for (block, made) in blocks.iter().zip(made) {
                assert_eq!(made.as_triangles, block.as_triangles);
                let first = block.index * plants::tufts_in_a_block();
                wanted.extend((0..made.count).map(|tuft| (made.first + tuft, first + tuft)));
            }
        }
        let lies: Vec<(u32, u32)> = jobs
            .iter()
            .flat_map(|job| (0..job.count).map(|tuft| (job.into + tuft, job.first + tuft)))
            .collect();
        assert_eq!(lies, wanted);
        assert_eq!(tufts, 165);
    }

    #[test]
    fn a_block_there_is_no_room_for_is_left_out_and_the_rest_are_made() {
        let (mut jobs, mut tufts) = (Vec::new(), 0);
        let blocks = [block(0, 60), block(1, 60), block(2, 40)];
        let (_, made) = jobs_of(&mut jobs, &mut tufts, 100, &blocks);
        assert_eq!(
            made.iter().map(|made| made.count).collect::<Vec<_>>(),
            [60, 40]
        );
        assert_eq!(tufts, 100);
    }

    #[test]
    fn a_tuft_and_a_job_have_the_bytes_the_shader_gives_them() {
        let module =
            crate::shaders::check(&crate::shaders::ShaderId::Plants.shader().compiled_in())
                .unwrap_or_else(|why| panic!("{why}"));
        let bytes = |name: &str| {
            module
                .types
                .iter()
                .find_map(|(_, held)| match held.inner {
                    wgpu::naga::TypeInner::Struct { span, .. }
                        if held.name.as_deref() == Some(name) =>
                    {
                        Some(u64::from(span))
                    }
                    _ => None,
                })
                .unwrap_or_else(|| panic!("no {name}"))
        };
        assert_eq!(bytes("Tuft"), TUFT_BYTES);
        assert_eq!(bytes("Job"), std::mem::size_of::<Job>() as u64);
    }
}
