//! An output with no device: the caller advances time and receives the
//! samples.
//!
//! The sound device calls the audio callback when it needs a buffer. Here the
//! caller is the device: it asks for a block and gets it, as fast as the
//! engine renders. A block is rendered exactly as the callback renders one
//! (`CpalOutput`): the planner hands over everything due to the block's end,
//! the commands are drained, then the scene renders. An offline render and a
//! live session advanced by hand are therefore the same loop, and the same
//! seed, scene and commands give the same samples on every run.

use std::sync::Arc;

use atrium_core::commands::Command;

use crate::engine::scene::AudioScene;
use crate::plan::Planner;

/// A prepared scene and its command ring, rendered a block at a time on the
/// caller's thread. The output has the scene layout's channels: it is never
/// narrower, so no speaker is switched off.
pub struct SteppedOutput {
    scene: AudioScene,
    /// Stepped: the scene's own planner, whose clock the scene advances.
    planner: Arc<Planner>,
    commands: rtrb::Consumer<Command>,
    channels: usize,
}

impl SteppedOutput {
    /// Prepare `scene` for an output at `sample_rate` Hz, as a device does
    /// when it opens, and render it from here on. `planner` is the scene's own,
    /// built with [`SceneConfig::build_stepped`](crate::config::SceneConfig::build_stepped),
    /// and `commands` the ring the caller sends realtime commands into.
    pub fn new(
        mut scene: AudioScene,
        planner: Arc<Planner>,
        commands: rtrb::Consumer<Command>,
        sample_rate: u32,
    ) -> Self {
        let channels = scene.speaker_layout.total_channels();
        scene.prepare_for_output(sample_rate as f32, channels);
        Self {
            scene,
            planner,
            commands,
            channels,
        }
    }

    /// Channels of every frame: the scene layout's.
    pub fn channels(&self) -> usize {
        self.channels
    }

    /// Render the next `buffer.len() / channels()` frames into `buffer`,
    /// interleaved, as one audio callback. The buffer is the caller's, and
    /// the scene renders into it without allocating, as in the callback. (The
    /// planner's hand-over does allocate a little; it is the caller's thread,
    /// not the audio thread's, that pays.)
    pub fn render(&mut self, buffer: &mut [f32]) {
        debug_assert_eq!(buffer.len() % self.channels, 0, "whole frames only");
        let clock = &self.scene.clock;
        let block_end = clock.seconds_at(clock.samples() + (buffer.len() / self.channels) as u64);
        self.planner.hand_over(block_end);
        self.scene.process_commands(&mut self.commands);
        self.scene.render(buffer, self.channels);
    }
}
