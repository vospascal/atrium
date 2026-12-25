//! The GPU's own time for each render pass of a frame: a timestamp at the start and at the end of each,
//! read back after the frame. While profiling (`bench/profile.rs`) the read waits for the frame; live,
//! for the stats panel (`stats.rs`), a frame's timestamps are read when the GPU has them, a frame or
//! two later, and the frames between are not read. A frame without a timer writes none. Needs the
//! device's `TIMESTAMP_QUERY`, which `gpu.rs` asks for where the adapter has it.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;

/// A frame's times read live: each pass's, and the frame's from the first pass's start to the last
/// one's end (passes the GPU timed as 0 left out of that).
#[derive(Debug, Clone, PartialEq)]
pub struct FrameTimes {
    pub passes: Vec<(&'static str, Duration)>,
    pub frame: Duration,
}

/// A frame's timestamps being copied to where they are read, and whether they are there.
struct InFlight {
    labels: Vec<&'static str>,
    ready: Arc<AtomicBool>,
    mapped: bool,
}

pub struct PassTimer {
    set: wgpu::QuerySet,
    resolved: wgpu::Buffer,
    read: wgpu::Buffer,
    labels: Vec<&'static str>,
    /// Nanoseconds a tick of the timestamps.
    period: f32,
    /// Live: the frame whose timestamps are on their way to be read, if one is.
    in_flight: Option<InFlight>,
    live: bool,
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
            in_flight: None,
            live: false,
        })
    }

    /// A timer read live (`take_live`), not waited for.
    pub fn new_live(device: &wgpu::Device, queue: &wgpu::Queue) -> Option<PassTimer> {
        let mut timer = PassTimer::new(device, queue)?;
        timer.live = true;
        Some(timer)
    }

    pub fn is_live(&self) -> bool {
        self.live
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

    /// `writes` for a compute pass.
    pub fn writes_compute(
        &mut self,
        label: &'static str,
    ) -> Option<wgpu::ComputePassTimestampWrites<'_>> {
        self.writes(label)
            .map(|writes| wgpu::ComputePassTimestampWrites {
                query_set: writes.query_set,
                beginning_of_pass_write_index: writes.beginning_of_pass_write_index,
                end_of_pass_write_index: writes.end_of_pass_write_index,
            })
    }

    /// Live, records the copy of the frame's timestamps to where they are read, at the end of the frame, while no
    /// frame's are on their way: then this frame's go, and `submitted` sends them. (`read` records its own.)
    pub fn resolve(&mut self, encoder: &mut wgpu::CommandEncoder) {
        if !self.live {
            return;
        }
        let labels = std::mem::take(&mut self.labels);
        if labels.is_empty() || self.in_flight.is_some() {
            return;
        }
        self.copy(encoder, labels.len());
        self.in_flight = Some(InFlight {
            labels,
            ready: Arc::new(AtomicBool::new(false)),
            mapped: false,
        });
    }

    fn copy(&self, encoder: &mut wgpu::CommandEncoder, passes: usize) {
        let count = passes as u32 * 2;
        encoder.resolve_query_set(&self.set, 0..count, &self.resolved, 0);
        encoder.copy_buffer_to_buffer(&self.resolved, 0, &self.read, 0, u64::from(count) * 8);
    }

    /// Live, after the frame is submitted: asks for its timestamps to be read once the GPU has them.
    pub fn submitted(&mut self) {
        let Some(flight) = self.in_flight.as_mut().filter(|flight| !flight.mapped) else {
            return;
        };
        flight.mapped = true;
        let ready = flight.ready.clone();
        let bytes = flight.labels.len() as u64 * 16;
        self.read
            .slice(..bytes)
            .map_async(wgpu::MapMode::Read, move |result| {
                ready.store(result.is_ok(), Ordering::Release);
            });
    }

    /// Live: the times of the last frame whose timestamps the GPU has given, if they came since the last
    /// call; never waits.
    pub fn take_live(&mut self, device: &wgpu::Device) -> Option<FrameTimes> {
        let _ = device.poll(wgpu::PollType::Poll);
        if !self
            .in_flight
            .as_ref()
            .is_some_and(|flight| flight.ready.load(Ordering::Acquire))
        {
            return None;
        }
        let flight = self.in_flight.take()?;
        let bytes = flight.labels.len() as u64 * 16;
        let ticks: Vec<u64> = {
            let mapped = self.read.slice(..bytes).get_mapped_range().ok()?;
            bytemuck::cast_slice(&mapped).to_vec()
        };
        self.read.unmap();
        Some(frame_times(&flight.labels, &ticks, f64::from(self.period)))
    }

    /// Each pass of the frame that was submitted and how long the GPU took for it, in order; the timer is
    /// then ready for the next frame. The timestamps are copied once the frame is done: copied in the frame's own
    /// commands, those of its last passes, which nothing in it waits for, read as nothing.
    pub fn read(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
    ) -> Result<Vec<(&'static str, Duration)>, String> {
        let labels = std::mem::take(&mut self.labels);
        if labels.is_empty() {
            return Ok(Vec::new());
        }
        device
            .poll(wgpu::PollType::wait_indefinitely())
            .map_err(|why| format!("the graphics device did not finish: {why}"))?;
        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("pass timer"),
        });
        self.copy(&mut encoder, labels.len());
        queue.submit([encoder.finish()]);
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
        Ok(frame_times(&labels, &ticks, f64::from(self.period)).passes)
    }
}

/// Each pass's time from its two timestamps, `period` nanoseconds a tick, as what it adds to the frame: from
/// its start, or the end of the passes that ended before it if later, to its end. This GPU overlaps passes, and
/// a pass timed from start to end held the wait for the one before it: every pass after the trees read nearly
/// the whole frame (Pascal: "occlusion is high now", 8.5 ms of a frame of 15 where turning it off saved 1.3).
/// The frame's is from the earliest start to the latest end of the passes that were timed (a pair of zeros was
/// not), and the passes' own add up to it.
fn frame_times(labels: &[&'static str], ticks: &[u64], period: f64) -> FrameTimes {
    let nanoseconds = |ticks: u64| Duration::from_nanos((ticks as f64 * period) as u64);
    let timed = |pair: &[u64]| pair[0] != 0 && pair[1] > pair[0];
    let pairs: Vec<(&'static str, &[u64])> =
        labels.iter().copied().zip(ticks.chunks_exact(2)).collect();
    // the timed passes by when they end, each from where the ones before it ended
    let mut by_end: Vec<usize> = (0..pairs.len()).filter(|&at| timed(pairs[at].1)).collect();
    by_end.sort_by_key(|&at| pairs[at].1[1]);
    let mut added = vec![Duration::ZERO; pairs.len()];
    let mut ended: Option<u64> = None;
    for at in by_end {
        let [start, end] = [pairs[at].1[0], pairs[at].1[1]];
        let from = ended.map_or(start, |ended| ended.max(start));
        added[at] = nanoseconds(end - from);
        ended = Some(end);
    }
    let passes = pairs
        .iter()
        .zip(added)
        .map(|((label, _), added)| (*label, added))
        .collect();
    let first = pairs
        .iter()
        .filter(|(_, pair)| timed(pair))
        .map(|(_, pair)| pair[0])
        .min();
    let last = pairs
        .iter()
        .filter(|(_, pair)| timed(pair))
        .map(|(_, pair)| pair[1])
        .max();
    let frame = match (first, last) {
        (Some(first), Some(last)) => nanoseconds(last - first),
        _ => Duration::ZERO,
    };
    FrameTimes { passes, frame }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_frame_lasts_from_the_first_timed_start_to_the_last_end_and_each_pass_is_what_it_adds() {
        // two passes that overlap, a third that waits inside the second, and one the GPU did not time
        let times = frame_times(
            &["a", "b", "c", "d"],
            &[100, 400, 300, 700, 350, 750, 0, 0],
            2.0,
        );
        assert_eq!(
            times.passes,
            vec![
                ("a", Duration::from_nanos(600)),
                ("b", Duration::from_nanos(600)),
                ("c", Duration::from_nanos(100)),
                ("d", Duration::ZERO)
            ]
        );
        assert_eq!(times.frame, Duration::from_nanos(1300));
        let added: Duration = times.passes.iter().map(|(_, time)| *time).sum();
        assert_eq!(added, times.frame, "the passes add up to the frame");
        assert_eq!(frame_times(&["a"], &[0, 0], 1.0).frame, Duration::ZERO);
    }
}
