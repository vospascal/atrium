//! Playing on a receiver on the network instead of the sound device: a
//! thread renders the scene a packet at a time, as a stepped output does,
//! and hands each to the stream, which holds it to real time. The scene is
//! built for two channels (`receivers::fit_to_stereo`) at the stream's rate.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::thread::JoinHandle;

use atrium::audio::stepped_output::SteppedOutput;
use atrium::engine::scene::AudioScene;
use atrium::plan::Planner;
use atrium_core::commands::Command;

use crate::api::EngineError;

/// Frames rendered at a time: one AirPlay packet.
const BLOCK_FRAMES: usize = 352;

/// The thread that renders for a receiver and sends to it; dropping it
/// stops the stream and says goodbye to the receiver.
pub(crate) struct ReceiverThread {
    /// The receiver's name.
    pub(crate) name: String,
    running: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}

impl ReceiverThread {
    /// The rate a receiver is sent (Hz).
    pub(crate) const SAMPLE_RATE: u32 = atrium_stream::Stream::SAMPLE_RATE;

    /// Pair with `receiver`, then play `scene` (built stepped, for two
    /// channels) on it from a thread of its own.
    pub(crate) fn start(
        receiver: &atrium_stream::Receiver,
        scene: AudioScene,
        planner: Arc<Planner>,
        commands: rtrb::Consumer<Command>,
    ) -> Result<Self, EngineError> {
        let mut stream = atrium_stream::Stream::open(receiver).map_err(EngineError::Audio)?;
        let mut output = SteppedOutput::new(scene, planner, commands, Self::SAMPLE_RATE);
        let channels = output.channels();
        let running = Arc::new(AtomicBool::new(true));
        let thread = {
            let running = running.clone();
            std::thread::Builder::new()
                .name("atrium-receiver".into())
                .spawn(move || {
                    let mut block = vec![0.0f32; BLOCK_FRAMES * channels];
                    let mut stereo = vec![0.0f32; BLOCK_FRAMES * 2];
                    while running.load(Ordering::Relaxed) {
                        output.render(&mut block);
                        for (frame, pair) in
                            block.chunks_exact(channels).zip(stereo.chunks_exact_mut(2))
                        {
                            pair[0] = frame[0];
                            pair[1] = frame.get(1).copied().unwrap_or(frame[0]);
                        }
                        if let Err(error) = stream.write(&stereo) {
                            eprintln!("atrium: the stream to the receiver stopped: {error}");
                            return;
                        }
                    }
                })
                .map_err(|error| EngineError::Audio(error.to_string()))?
        };
        Ok(Self {
            name: receiver.name.clone(),
            running,
            thread: Some(thread),
        })
    }
}

impl Drop for ReceiverThread {
    fn drop(&mut self) {
        self.running.store(false, Ordering::Relaxed);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}
