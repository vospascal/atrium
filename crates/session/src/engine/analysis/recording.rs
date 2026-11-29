//! Every block the output plays, kept from the moment it is asked for: what a
//! capture records.
//!
//! The samples come from the output tap, the same copy of each finished
//! block that the live analysis reads, so nothing is added to the audio
//! thread: it writes the tap as it always did and this reads it on the
//! caller's thread. The tap has one reader, so the recording is fed from
//! `Analysis::drain`, the one place blocks are taken, and every block goes to
//! the recording whether or not the analysis wants it (a seek makes the
//! analysis skip earlier blocks; a recording keeps them).

use atrium::engine::tap::TapBlock;

use super::super::{lock, Engine};
use crate::api::EngineError;

/// The blocks played since a recording began.
pub(super) struct Recording {
    id: u64,
    channels: usize,
    samples: Vec<f32>,
    /// Where the next block should start on the audio clock if none was
    /// dropped. A paused scene's clock stands still, so a block that starts
    /// before it is not a gap.
    next_clock_sample: Option<u64>,
    dropped_frames: u64,
}

impl Recording {
    pub(super) fn new(id: u64, channels: usize, expected_frames: usize) -> Self {
        Self {
            id,
            channels,
            samples: Vec::with_capacity(expected_frames * channels),
            next_clock_sample: None,
            dropped_frames: 0,
        }
    }

    pub(super) fn id(&self) -> u64 {
        self.id
    }

    pub(super) fn frames(&self) -> usize {
        self.samples.len() / self.channels
    }

    /// Keep one block, noting the frames the tap dropped before it: a gap on
    /// the clock between where the last block ended and where this starts.
    pub(super) fn push(&mut self, block: TapBlock, samples: &[f32]) {
        if block.channels != self.channels {
            return;
        }
        if let Some(expected) = self.next_clock_sample {
            self.dropped_frames += block.clock_sample.saturating_sub(expected);
        }
        self.next_clock_sample = Some(block.clock_sample + block.frames as u64);
        self.samples.extend_from_slice(samples);
    }

    pub(super) fn finish(self) -> Recorded {
        Recorded {
            samples: self.samples,
            channels: self.channels,
            dropped_frames: self.dropped_frames,
        }
    }
}

/// What a recording heard.
pub(crate) struct Recorded {
    /// Interleaved, `channels` to a frame, as the output played.
    pub(crate) samples: Vec<f32>,
    pub(crate) channels: usize,
    /// Frames the tap had to drop because nothing read it in time; 0 when
    /// the recording is whole.
    pub(crate) dropped_frames: u64,
}

impl Engine {
    /// Begin recording what the output plays from now on, expecting about
    /// `expected_frames` of it. What played before is not in it. Refused
    /// while another recording runs. Returns the recording's number.
    pub(crate) fn start_recording(&self, expected_frames: usize) -> Result<u64, EngineError> {
        lock(&self.analysis).start_recording(expected_frames)
    }

    /// How many frames recording `id` holds, after taking in what the tap
    /// holds now. An error if it is no longer running: a new place builds
    /// the output again, and a recording does not survive that.
    pub(crate) fn recorded_frames(&self, id: u64) -> Result<usize, EngineError> {
        lock(&self.analysis).recorded_frames(id)
    }

    /// End recording `id` and hand over what it heard.
    pub(crate) fn finish_recording(&self, id: u64) -> Result<Recorded, EngineError> {
        lock(&self.analysis).finish_recording(id)
    }

    /// Stop recording `id` and keep nothing. Does nothing if it is not the
    /// one running.
    pub(crate) fn abandon_recording(&self, id: u64) {
        let _ = lock(&self.analysis).finish_recording(id);
    }

    /// The output's rate (Hz) and channels per frame, as the tap carries them.
    pub(crate) fn output_format(&self) -> (u32, usize) {
        lock(&self.analysis).format()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn block(clock_sample: u64, frames: usize) -> TapBlock {
        TapBlock {
            clock_sample,
            frames,
            channels: 2,
        }
    }

    /// Blocks join in order; a jump forward on the clock is frames dropped,
    /// a block that starts at or before where the last ended (a paused
    /// clock) is not, and a block of another shape is not this stream's.
    #[test]
    fn a_recording_counts_the_frames_the_tap_dropped() {
        let mut recording = Recording::new(1, 2, 0);
        recording.push(block(1000, 4), &[0.0; 8]);
        recording.push(block(1004, 4), &[0.0; 8]);
        assert_eq!(recording.frames(), 8);
        // 100 frames never arrived.
        recording.push(block(1108, 4), &[0.0; 8]);
        // The clock stood still: the same start again.
        recording.push(block(1112, 4), &[0.0; 8]);
        recording.push(block(1112, 4), &[0.0; 8]);
        recording.push(
            TapBlock {
                clock_sample: 9999,
                frames: 3,
                channels: 6,
            },
            &[0.0; 18],
        );
        let recorded = recording.finish();
        assert_eq!(recorded.samples.len(), 2 * 20);
        assert_eq!(recorded.dropped_frames, 100);
    }
}
