//! The GPU's own time for each render pass of a frame: a timestamp at the start and at the end of each,
//! read back after the frame. Only while profiling (`bench/profile.rs`); a frame without a timer writes
//! none. Needs the device's `TIMESTAMP_QUERY`, which `gpu.rs` asks for where the adapter has it.

use std::time::Duration;

pub struct PassTimer {
    set: wgpu::QuerySet,
    resolved: wgpu::Buffer,
    read: wgpu::Buffer,
    labels: Vec<&'static str>,
    /// Nanoseconds a tick of the timestamps.
    period: f32,
}

impl PassTimer {
    /// The most passes a frame can have timed; one more is not timed.
    const MOST: u32 = 24;

    /// A timer, if the device can write timestamps.
    pub fn new(device: &wgpu::Device, queue: &wgpu::Queue) -> Option<PassTimer> {
        if !device.features().contains(wgpu::Features::TIMESTAMP_QUERY) {
            return None;
        }
        let bytes = u64::from(Self::MOST) * 2 * 8;
        let buffer = |label: &str, usage: wgpu::BufferUsages| {
            device.create_buffer(&wgpu::BufferDescriptor {
                label: Some(label),
                size: bytes,
                usage,
                mapped_at_creation: false,
            })
        };
        Some(PassTimer {
            set: device.create_query_set(&wgpu::QuerySetDescriptor {
                label: Some("pass timer"),
                ty: wgpu::QueryType::Timestamp,
                count: Self::MOST * 2,
            }),
            resolved: buffer(
                "pass timer resolved",
                wgpu::BufferUsages::QUERY_RESOLVE | wgpu::BufferUsages::COPY_SRC,
            ),
            read: buffer(
                "pass timer read",
                wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            ),
            labels: Vec::new(),
            period: queue.get_timestamp_period(),
        })
    }

    /// The timestamps for the next pass, named `label`; none once `MOST` passes are timed.
    pub fn writes(&mut self, label: &'static str) -> Option<wgpu::RenderPassTimestampWrites<'_>> {
        let index = u32::try_from(self.labels.len()).ok()?;
        if index >= Self::MOST {
            return None;
        }
        self.labels.push(label);
        Some(wgpu::RenderPassTimestampWrites {
            query_set: &self.set,
            beginning_of_pass_write_index: Some(index * 2),
            end_of_pass_write_index: Some(index * 2 + 1),
        })
    }

    /// Records the copy of the frame's timestamps to where they are read, at the end of the frame.
    pub fn resolve(&self, encoder: &mut wgpu::CommandEncoder) {
        let count = self.labels.len() as u32 * 2;
        if count == 0 {
            return;
        }
        encoder.resolve_query_set(&self.set, 0..count, &self.resolved, 0);
        encoder.copy_buffer_to_buffer(&self.resolved, 0, &self.read, 0, u64::from(count) * 8);
    }

    /// Each pass of the frame that was submitted and how long the GPU took for it, in order; the timer is
    /// then ready for the next frame.
    pub fn read(&mut self, device: &wgpu::Device) -> Result<Vec<(&'static str, Duration)>, String> {
        let labels = std::mem::take(&mut self.labels);
        if labels.is_empty() {
            return Ok(Vec::new());
        }
        let bytes = labels.len() as u64 * 16;
        let (sender, receiver) = std::sync::mpsc::channel();
        self.read
            .slice(..bytes)
            .map_async(wgpu::MapMode::Read, move |result| {
                let _ = sender.send(result);
            });
        device
            .poll(wgpu::PollType::wait_indefinitely())
            .map_err(|why| format!("the graphics device did not finish: {why}"))?;
        receiver
            .recv()
            .map_err(|why| format!("the pass times were not read: {why}"))?
            .map_err(|why| format!("the pass times were not read: {why}"))?;
        let ticks: Vec<u64> = {
            let mapped = self
                .read
                .slice(..bytes)
                .get_mapped_range()
                .map_err(|why| format!("the pass times were not read: {why}"))?;
            bytemuck::cast_slice(&mapped).to_vec()
        };
        self.read.unmap();
        Ok(labels
            .into_iter()
            .zip(ticks.chunks_exact(2))
            .map(|(label, pair)| {
                let nanoseconds = pair[1].saturating_sub(pair[0]) as f64 * f64::from(self.period);
                (label, Duration::from_nanos(nanoseconds as u64))
            })
            .collect())
    }
}
