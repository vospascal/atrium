//! The headless session a run steps: the engine, time moving on in blocks,
//! and the frames it rendered.

use std::sync::Arc;

use atrium_session::{Command, Engine, EngineError};

/// A stepped engine and the time it has been moved on by.
pub(super) struct Stepping {
    engine: Arc<Engine>,
    sample_rate: u32,
    block_frames: usize,
    /// The head turning steadily (degrees per second, positive to the left),
    /// or 0.
    turn_degrees_per_second: f64,
    /// The scene's time (s) the turn is counted from, and the frames
    /// rendered since: the head's heading follows the scene's time, so a
    /// run from `--start` faces where a run from 0 faces at that moment.
    turn_origin_seconds: f64,
    since_origin: usize,
    /// What was rendered, if it is wanted.
    frames: Option<Vec<f32>>,
}

impl Stepping {
    /// `engine`, playing from `start` seconds into the scene, with its
    /// frames kept if `keep_frames`.
    pub(super) fn new(
        engine: Arc<Engine>,
        sample_rate: u32,
        block_frames: usize,
        start: f64,
        turn_degrees_per_second: f64,
        keep_frames: bool,
    ) -> Self {
        Self {
            engine,
            sample_rate,
            block_frames,
            turn_degrees_per_second,
            turn_origin_seconds: start,
            since_origin: 0,
            frames: keep_frames.then(Vec::new),
        }
    }

    /// The scene was moved to `seconds`: a steady turn goes on from there.
    pub(super) fn moved_to(&mut self, seconds: f64) {
        self.turn_origin_seconds = seconds;
        self.since_origin = 0;
    }

    /// Move time on `frames` frames, a block at a time. With a head turning,
    /// the head is turned to where it has got to before every block, as the
    /// render has always done it: a tracker's packet at the block's start.
    pub(super) fn advance(&mut self, frames: usize) -> Result<(), EngineError> {
        if self.turn_degrees_per_second == 0.0 {
            self.keep(self.engine.advance_frames(frames));
            self.since_origin += frames;
            return Ok(());
        }
        let mut advanced = 0;
        while advanced < frames {
            let block = self.block_frames.min(frames - advanced);
            let seconds =
                self.turn_origin_seconds + self.since_origin as f64 / self.sample_rate as f64;
            self.engine.execute(Command::ListenerHead {
                yaw_degrees: self.turn_degrees_per_second * seconds,
            })?;
            self.keep(self.engine.advance_frames(block));
            advanced += block;
            self.since_origin += block;
        }
        Ok(())
    }

    fn keep(&mut self, rendered: Vec<f32>) {
        if let Some(frames) = &mut self.frames {
            frames.extend_from_slice(&rendered);
        }
    }

    /// Everything rendered since the start, with its channels.
    pub(super) fn into_frames(self) -> (Vec<f32>, usize) {
        let channels = self.engine.frame_channels();
        (self.frames.unwrap_or_default(), channels)
    }
}
