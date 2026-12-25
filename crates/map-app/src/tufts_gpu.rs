//! The frame's small plants, worked out on the GPU before they are drawn: what a tuft is (its place, size, colour and
//! the light on it) is asked once for each in a compute pass (`make_tufts` in `plants.wgsl`), into one buffer, and
//! each of its points reads it there. Asked again at every one of a strip's nine points, it was most of a frame.
//!
//! What to make is a list of jobs, each a run of a block's tufts for one workgroup (`jobs_of`, pure). Two more passes
//! then list the tufts that are seen, in the order they were asked for (`add_up`, `list_tufts`), and how many: a chunk
//! is one draw of its strips and one of its far tufts (`Run`), each as long as the GPU found.

use std::ops::Range;

use bytemuck::{Pod, Zeroable};

use crate::looks::Looks;
use crate::plants::{self, Drawn};
use crate::renderer::looks_constant;

/// The tufts one workgroup makes.
pub const TUFTS_IN_A_JOB: u32 = 64;

/// The jobs `list_tufts` is given a row, since a dispatch may be no longer than 65,535 along one side.
pub const JOBS_IN_A_ROW: u32 = 256;

/// The vertices of a tuft: a strip of seven triangles (`plants.wgsl`), two points a level for four
/// levels and the tip. As a list of triangles it was 21, each point worked out two or three times.
pub const TUFT_VERTICES: u32 = 9;

/// The vertices of a far tuft: one triangle (`vertex_far_tuft` in `plants.wgsl`).
pub const TRIANGLE_VERTICES: u32 = 3;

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
    /// The GPU's own: which are seen, and where in the list they are.
    seen: [u32; 2],
    listed: u32,
    padding: u32,
}

/// `Run` of `plants.wgsl`: the jobs one draw is of, and where its part of the list of seen tufts begins.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Pod, Zeroable)]
struct Run {
    first_job: u32,
    jobs: u32,
    listed: u32,
    far: u32,
}

/// The pipelines that draw a chunk's tufts, one for each way they are drawn (`plants::Drawn`).
pub struct Drawing {
    pub near: wgpu::RenderPipeline,
    pub strips: wgpu::RenderPipeline,
    pub triangles: wgpu::RenderPipeline,
}

/// The bytes of what a run draws, as the GPU writes them for an indirect draw.
const DRAW_BYTES: u64 = std::mem::size_of::<wgpu::util::DrawIndirectArgs>() as u64;

/// A run's part of the list begins where a dynamic offset can point: a multiple of 256 bytes, this many numbers.
const LISTED_ALIGNED: u32 = 256 / std::mem::size_of::<u32>() as u32;

/// A chunk's first job is where a dynamic offset can point: a multiple of 256 bytes, this many jobs.
const JOBS_ALIGNED: usize = 256 / std::mem::size_of::<Job>();

/// The frame's jobs and runs, and how many tufts they are of.
#[derive(Default)]
struct Asked {
    jobs: Vec<Job>,
    runs: Vec<Run>,
    /// How each run is drawn.
    drawn: Vec<Drawn>,
    tufts: u32,
    /// How long the list is with every tuft seen.
    listed: u32,
}

impl Asked {
    /// Adds what makes a chunk's `blocks`, the frame's tufts being at most `most`: which of the jobs are the chunk's, and
    /// its runs, the near tufts first and the far ones last. A block there is no room for is left out.
    fn add(&mut self, most: u32, blocks: &[plants::Block]) -> (Range<u32>, Range<u32>) {
        self.jobs.resize(
            self.jobs.len().next_multiple_of(JOBS_ALIGNED),
            Job::zeroed(),
        );
        let (chunk_job, chunk_run) = (self.jobs.len() as u32, self.runs.len() as u32);
        for drawn in [Drawn::Near, Drawn::Strips, Drawn::Triangles] {
            let far = u32::from(drawn == Drawn::Triangles);
            let (first_job, first_tuft) = (self.jobs.len() as u32, self.tufts);
            for block in blocks.iter().filter(|block| block.drawn == drawn) {
                if block.tufts > most - self.tufts {
                    continue;
                }
                let first = block.index * plants::tufts_in_a_block();
                for from in (0..block.tufts).step_by(TUFTS_IN_A_JOB as usize) {
                    self.jobs.push(Job {
                        first: first + from,
                        into: self.tufts + from,
                        count: (block.tufts - from).min(TUFTS_IN_A_JOB),
                        far,
                        ..Job::zeroed()
                    });
                }
                self.tufts += block.tufts;
            }
            if self.tufts > first_tuft {
                self.runs.push(Run {
                    first_job,
                    jobs: self.jobs.len() as u32 - first_job,
                    listed: self.listed,
                    far,
                });
                self.drawn.push(drawn);
                self.listed += (self.tufts - first_tuft).next_multiple_of(LISTED_ALIGNED);
            }
        }
        (
            chunk_job..self.jobs.len() as u32,
            chunk_run..self.runs.len() as u32,
        )
    }
}

/// The buffers of a frame's tufts, kept and grown.
struct Buffers {
    jobs: wgpu::Buffer,
    tufts: wgpu::Buffer,
    runs: wgpu::Buffer,
    list: wgpu::Buffer,
    draws: wgpu::Buffer,
    make_group: wgpu::BindGroup,
    list_group: wgpu::BindGroup,
    draw_group: wgpu::BindGroup,
}

/// The pipelines that list the tufts that are seen, the same for every form.
pub struct Listing {
    add_up: wgpu::ComputePipeline,
    list: wgpu::ComputePipeline,
}

pub struct TuftsGpu {
    /// The layout of the pipeline that makes them (`make_pipeline`).
    pub make_pipeline_layout: wgpu::PipelineLayout,
    make_layout: wgpu::BindGroupLayout,
    list_pipeline_layout: wgpu::PipelineLayout,
    list_layout: wgpu::BindGroupLayout,
    pub listing: Listing,
    /// The group the plants are drawn with: the frame's tufts and the list of those seen, to read.
    pub draw_layout: wgpu::BindGroupLayout,
    buffers: Option<Buffers>,
    /// The frame's runs, as they were last made, and how each is drawn.
    runs: Vec<Run>,
    drawn: Vec<Drawn>,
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

/// The pipeline that makes the tufts of the forms in `looks` (`looks.rs`).
pub fn make_pipeline(
    device: &wgpu::Device,
    shader: &wgpu::ShaderModule,
    layout: &wgpu::PipelineLayout,
    looks: Looks,
) -> wgpu::ComputePipeline {
    device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
        label: Some("make tufts"),
        layout: Some(layout),
        module: shader,
        entry_point: Some("make_tufts"),
        compilation_options: wgpu::PipelineCompilationOptions {
            constants: &looks_constant(looks),
            ..Default::default()
        },
        cache: None,
    })
}

/// A chunk whose tufts are to be made: the pipeline of its forms, its picture's and its field's group and its blocks.
pub struct Growing<'a> {
    pub pipeline: &'a wgpu::ComputePipeline,
    pub picture: &'a wgpu::BindGroup,
    pub field: &'a wgpu::BindGroup,
    pub blocks: &'a [plants::Block],
}

impl Listing {
    fn new(
        device: &wgpu::Device,
        shader: &wgpu::ShaderModule,
        layout: &wgpu::PipelineLayout,
    ) -> Listing {
        let pipeline = |entry| {
            device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
                label: Some(entry),
                layout: Some(layout),
                module: shader,
                entry_point: Some(entry),
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                cache: None,
            })
        };
        Listing {
            add_up: pipeline("add_up"),
            list: pipeline("list_tufts"),
        }
    }
}

impl TuftsGpu {
    /// `shader` is the plants', `picture_layout` is a chunk's picture (group 0), `view_layout` the frame's own (1) and
    /// `field_layout` a chunk's field (2).
    pub fn new(
        device: &wgpu::Device,
        shader: &wgpu::ShaderModule,
        picture_layout: &wgpu::BindGroupLayout,
        view_layout: &wgpu::BindGroupLayout,
        field_layout: &wgpu::BindGroupLayout,
    ) -> TuftsGpu {
        let make_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("tufts to make"),
            entries: &[
                storage(0, wgpu::ShaderStages::COMPUTE, false, true),
                storage(1, wgpu::ShaderStages::COMPUTE, false, false),
            ],
        });
        let list_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("tufts to list"),
            entries: &[
                storage(0, wgpu::ShaderStages::COMPUTE, false, false),
                storage(2, wgpu::ShaderStages::COMPUTE, true, false),
                storage(3, wgpu::ShaderStages::COMPUTE, false, false),
                storage(4, wgpu::ShaderStages::COMPUTE, false, false),
            ],
        });
        let draw_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("tufts"),
            entries: &[
                storage(2, wgpu::ShaderStages::VERTEX_FRAGMENT, true, false),
                storage(3, wgpu::ShaderStages::VERTEX, true, true),
            ],
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("make tufts"),
            bind_group_layouts: &[
                Some(picture_layout),
                Some(view_layout),
                Some(field_layout),
                Some(&make_layout),
            ],
            immediate_size: 0,
        });
        let list_pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("list tufts"),
            bind_group_layouts: &[None, None, None, Some(&list_layout)],
            immediate_size: 0,
        });
        TuftsGpu {
            make_pipeline_layout: pipeline_layout,
            make_layout,
            listing: Listing::new(device, shader, &list_pipeline_layout),
            list_pipeline_layout,
            list_layout,
            draw_layout,
            buffers: None,
            runs: Vec::new(),
            drawn: Vec::new(),
        }
    }

    /// The listing's pipelines from another text of the plants' shader.
    pub fn listing_of(&self, device: &wgpu::Device, shader: &wgpu::ShaderModule) -> Listing {
        Listing::new(device, shader, &self.list_pipeline_layout)
    }

    pub fn bytes(&self) -> u64 {
        self.buffers.as_ref().map_or(0, |held| {
            [&held.jobs, &held.tufts, &held.runs, &held.list, &held.draws]
                .map(wgpu::Buffer::size)
                .iter()
                .sum()
        })
    }

    /// Draws the tufts of a chunk's `runs` (`make`) that are seen.
    pub fn draw(&self, pass: &mut wgpu::RenderPass<'_>, runs: Range<u32>, drawing: &Drawing) {
        let Some(held) = &self.buffers else {
            return;
        };
        for number in runs {
            let run = &self.runs[number as usize];
            pass.set_pipeline(match self.drawn[number as usize] {
                Drawn::Near => &drawing.near,
                Drawn::Strips => &drawing.strips,
                Drawn::Triangles => &drawing.triangles,
            });
            let listed = run.listed * std::mem::size_of::<u32>() as u32;
            pass.set_bind_group(2, &held.draw_group, &[listed]);
            pass.draw_indirect(&held.draws, u64::from(number) * DRAW_BYTES);
        }
    }

    /// How many tufts the last frame drew, of all it was asked for: read back from the GPU, so only for a profile.
    pub fn seen(&self, gpu: &crate::gpu::Gpu) -> Result<u64, String> {
        let Some(held) = self.buffers.as_ref().filter(|_| !self.runs.is_empty()) else {
            return Ok(0);
        };
        let bytes = self.runs.len() as u64 * DRAW_BYTES;
        let read = gpu.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("tufts drawn"),
            size: bytes,
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let mut encoder = gpu.device.create_command_encoder(&Default::default());
        encoder.copy_buffer_to_buffer(&held.draws, 0, &read, 0, bytes);
        gpu.queue.submit([encoder.finish()]);
        read.slice(..).map_async(wgpu::MapMode::Read, |_| {});
        gpu.device
            .poll(wgpu::PollType::wait_indefinitely())
            .map_err(|why| format!("the tufts drawn could not be read: {why}"))?;
        let mapped = read
            .slice(..)
            .get_mapped_range()
            .map_err(|why| format!("the tufts drawn could not be read: {why}"))?;
        let draws: &[[u32; 4]] = bytemuck::cast_slice(&mapped);
        Ok(self
            .runs
            .iter()
            .zip(draws)
            .map(|(run, [vertices, instances, ..])| {
                u64::from(if run.far == 0 {
                    *instances
                } else {
                    vertices / TRIANGLE_VERTICES
                })
            })
            .sum())
    }

    /// Records the making and listing of the tufts of every chunk that draws plants (`Growing`), and says for each
    /// chunk which runs are its own (`draw`).
    pub fn make(
        &mut self,
        gpu: &crate::gpu::Gpu,
        encoder: &mut wgpu::CommandEncoder,
        timestamps: Option<wgpu::ComputePassTimestampWrites<'_>>,
        view_group: &wgpu::BindGroup,
        chunks: &[Growing],
    ) -> Vec<Range<u32>> {
        let device = &gpu.device;
        let limits = device.limits();
        let most = limits
            .max_storage_buffer_binding_size
            .min(limits.max_buffer_size)
            / TUFT_BYTES;
        let most = u32::try_from(most).unwrap_or(u32::MAX);
        let mut asked = Asked::default();
        let of_chunks: Vec<_> = chunks
            .iter()
            .map(|chunk| asked.add(most, chunk.blocks))
            .collect();
        // whole rows of jobs, the last with jobs of nothing
        let rows = asked.jobs.len().div_ceil(JOBS_IN_A_ROW as usize);
        asked
            .jobs
            .resize(rows * JOBS_IN_A_ROW as usize, Job::zeroed());
        if asked.tufts > 0 {
            self.make_room(device, &asked, u64::from(most) * TUFT_BYTES);
        }
        if let Some(held) = self.buffers.as_ref().filter(|_| asked.tufts > 0) {
            gpu.queue
                .write_buffer(&held.jobs, 0, bytemuck::cast_slice(&asked.jobs));
            gpu.queue
                .write_buffer(&held.runs, 0, bytemuck::cast_slice(&asked.runs));
            let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
                label: Some("make tufts"),
                timestamp_writes: timestamps,
            });
            pass.set_bind_group(1, view_group, &[]);
            for (chunk, (jobs, _)) in chunks.iter().zip(&of_chunks) {
                if !jobs.is_empty() {
                    pass.set_pipeline(chunk.pipeline);
                    pass.set_bind_group(0, chunk.picture, &[]);
                    pass.set_bind_group(2, chunk.field, &[]);
                    let offset = jobs.start * std::mem::size_of::<Job>() as u32;
                    pass.set_bind_group(3, &held.make_group, &[offset]);
                    pass.dispatch_workgroups(jobs.len() as u32, 1, 1);
                }
            }
            pass.set_bind_group(3, &held.list_group, &[]);
            pass.set_pipeline(&self.listing.add_up);
            pass.dispatch_workgroups(asked.runs.len() as u32, 1, 1);
            pass.set_pipeline(&self.listing.list);
            pass.dispatch_workgroups(JOBS_IN_A_ROW, rows as u32, 1);
        }
        self.runs = asked.runs;
        self.drawn = asked.drawn;
        of_chunks.into_iter().map(|(_, runs)| runs).collect()
    }

    /// Buffers with room for what is `asked`, with a quarter to spare when they grow; the tufts' at most `most` bytes.
    fn make_room(&mut self, device: &wgpu::Device, asked: &Asked, most: u64) {
        let blocks = (plants::BLOCKS_ACROSS * plants::BLOCKS_ACROSS) as u64;
        // a chunk's jobs, and a run's part of the list, are seen through a window that starts at its own: the last
        // one's must fit too
        let job_window = blocks
            * u64::from(plants::tufts_in_a_block().div_ceil(TUFTS_IN_A_JOB))
            * std::mem::size_of::<Job>() as u64;
        let list_window =
            blocks * u64::from(plants::tufts_in_a_block()) * std::mem::size_of::<u32>() as u64;
        let job_bytes = std::mem::size_of_val(asked.jobs.as_slice()) as u64 + job_window;
        let tuft_bytes = u64::from(asked.tufts) * TUFT_BYTES;
        let run_bytes = std::mem::size_of_val(asked.runs.as_slice()) as u64;
        let list_bytes = u64::from(asked.listed) * std::mem::size_of::<u32>() as u64 + list_window;
        let draw_bytes = asked.runs.len() as u64 * DRAW_BYTES;
        if self.buffers.as_ref().is_some_and(|held| {
            held.jobs.size() >= job_bytes
                && held.tufts.size() >= tuft_bytes
                && held.runs.size() >= run_bytes
                && held.list.size() >= list_bytes
                && held.draws.size() >= draw_bytes
        }) {
            return;
        }
        let buffer = |label, bytes: u64, usage| {
            device.create_buffer(&wgpu::BufferDescriptor {
                label: Some(label),
                size: (bytes * 5 / 4).next_multiple_of(256).min(most),
                usage: wgpu::BufferUsages::STORAGE | usage,
                mapped_at_creation: false,
            })
        };
        let jobs = buffer("tufts to make", job_bytes, wgpu::BufferUsages::COPY_DST);
        let tufts = buffer("tufts", tuft_bytes, wgpu::BufferUsages::empty());
        let runs = buffer("runs of tufts", run_bytes, wgpu::BufferUsages::COPY_DST);
        let list = buffer("tufts seen", list_bytes, wgpu::BufferUsages::empty());
        let draws = buffer(
            "tufts drawn",
            draw_bytes,
            wgpu::BufferUsages::INDIRECT | wgpu::BufferUsages::COPY_SRC,
        );
        let window = |binding, buffer, size| wgpu::BindGroupEntry {
            binding,
            resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                buffer,
                offset: 0,
                size: wgpu::BufferSize::new(size),
            }),
        };
        fn whole(binding: u32, buffer: &wgpu::Buffer) -> wgpu::BindGroupEntry<'_> {
            wgpu::BindGroupEntry {
                binding,
                resource: buffer.as_entire_binding(),
            }
        }
        let group = |label, layout, entries: &[wgpu::BindGroupEntry]| {
            device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some(label),
                layout,
                entries,
            })
        };
        self.buffers = Some(Buffers {
            make_group: group(
                "tufts to make",
                &self.make_layout,
                &[window(0, &jobs, job_window), whole(1, &tufts)],
            ),
            list_group: group(
                "tufts to list",
                &self.list_layout,
                &[
                    whole(0, &jobs),
                    whole(2, &runs),
                    whole(3, &list),
                    whole(4, &draws),
                ],
            ),
            draw_group: group(
                "tufts",
                &self.draw_layout,
                &[whole(2, &tufts), window(3, &list, list_window)],
            ),
            jobs,
            tufts,
            runs,
            list,
            draws,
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
            drawn: [Drawn::Strips, Drawn::Triangles, Drawn::Near][index as usize % 3],
        }
    }

    #[test]
    fn every_tuft_asked_for_is_made_once_and_a_run_has_the_jobs_of_one_form_of_its_chunk() {
        let mut asked = Asked::default();
        let chunks = [
            vec![block(0, 100), block(3, 64), block(4, 10)],
            vec![block(7, 1)],
        ];
        let mut listed = 0;
        for blocks in &chunks {
            let (jobs, runs) = asked.add(1000, blocks);
            assert!((jobs.start as usize).is_multiple_of(JOBS_ALIGNED));
            let mut made = Vec::new();
            for run in &asked.runs[runs.start as usize..runs.end as usize] {
                assert!(run.listed >= listed && run.listed.is_multiple_of(LISTED_ALIGNED));
                let jobs = &asked.jobs[run.first_job as usize..][..run.jobs as usize];
                assert!(jobs.iter().all(|job| job.far == run.far));
                listed = run.listed + jobs.iter().map(|job| job.count).sum::<u32>();
                made.extend(jobs.iter().flat_map(|job| job.first..job.first + job.count));
            }
            let mut wanted: Vec<u32> = blocks
                .iter()
                .flat_map(|block| {
                    let first = block.index * plants::tufts_in_a_block();
                    first..first + block.tufts
                })
                .collect();
            made.sort_unstable();
            wanted.sort_unstable();
            assert_eq!(made, wanted);
        }
        assert!(asked.listed >= listed);
        assert_eq!(asked.runs.len(), 3);
        // each lies in its own place among the frame's
        let into: Vec<u32> = asked
            .jobs
            .iter()
            .flat_map(|job| job.into..job.into + job.count)
            .collect();
        assert_eq!(into, (0..175).collect::<Vec<_>>());
        assert_eq!(asked.tufts, 175);
    }

    #[test]
    fn a_block_there_is_no_room_for_is_left_out_and_the_rest_are_made() {
        let mut asked = Asked::default();
        asked.add(100, &[block(0, 60), block(2, 60), block(4, 40)]);
        let jobs: Vec<u32> = asked.jobs.iter().map(|job| job.count).collect();
        assert_eq!(jobs, [60, 40]);
        assert_eq!(asked.tufts, 100);
    }

    #[test]
    fn a_tuft_and_a_job_have_the_bytes_the_shader_gives_them() {
        let module =
            crate::shaders::check(&crate::shaders::ShaderId::Plants.shader().compiled_in())
                .unwrap_or_else(|why| panic!("{why}"));
        let bytes = |name: &str| {
            let laid_out = crate::shaders::laid_out(&module, name);
            laid_out[laid_out.len() - 1].1 as u64
        };
        assert_eq!(bytes("Tuft"), TUFT_BYTES);
        assert_eq!(bytes("Job"), std::mem::size_of::<Job>() as u64);
        assert_eq!(bytes("Run"), std::mem::size_of::<Run>() as u64);
    }
}
