//! Playing on a receiver on the network instead of the sound device: a
//! thread renders the scene a block at a time, as a stepped output does, and
//! hands each to the stream, which holds it to real time.
//!
//! A music input takes two channels (the scene is built for them,
//! `receivers::fit_to_stereo`) as AirPlay audio. A video input (an Apple TV)
//! takes the scene in its own layout as a live Dolby Digital stream. Both
//! play with a lasting pairing made once with a PIN when they ask for one
//! (`receivers::pair_receiver_start`): the Apple TV always does.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::thread::JoinHandle;

use atrium::audio::stepped_output::SteppedOutput;
use atrium::config::SceneConfig;
use atrium::engine::scene::AudioScene;
use atrium::plan::Planner;
use atrium_core::commands::Command;
use atrium_stream::Route;

use crate::api::EngineError;

/// Where the rendered blocks go, and how a block is sent. Both streams are
/// boxed: they are large and unlike in size, and there is one per thread.
enum Sink {
    /// Two channels to a music input, an AirPlay packet at a time.
    Stereo(Box<atrium_stream::Stream>),
    /// The layout's channels to a video input, taken from the engine's
    /// output channels `channels` (`receivers::engine_channels`).
    Surround {
        stream: Box<atrium_stream::SurroundStream>,
        channels: Vec<usize>,
    },
}

impl Sink {
    /// Frames rendered at a time: one AirPlay packet, or 10 ms.
    fn block_frames(&self) -> usize {
        match self {
            Self::Stereo(_) => 352,
            Self::Surround { .. } => 480,
        }
    }

    /// The channels it sends per frame.
    fn width(&self) -> usize {
        match self {
            Self::Stereo(_) => 2,
            Self::Surround { channels, .. } => channels.len(),
        }
    }

    /// Send one rendered block, `frame_width` engine channels a frame,
    /// through `sent` (reused, `width()` channels a frame).
    fn send(&mut self, block: &[f32], frame_width: usize, sent: &mut [f32]) -> Result<(), String> {
        let width = self.width();
        for (frame, out) in block
            .chunks_exact(frame_width)
            .zip(sent.chunks_exact_mut(width))
        {
            match self {
                Self::Stereo(_) => {
                    out[0] = frame[0];
                    out[1] = frame.get(1).copied().unwrap_or(frame[0]);
                }
                Self::Surround { channels, .. } => {
                    for (sample, &channel) in out.iter_mut().zip(channels.iter()) {
                        *sample = frame.get(channel).copied().unwrap_or(0.0);
                    }
                }
            }
        }
        match self {
            Self::Stereo(stream) => stream.write(sent),
            Self::Surround { stream, .. } => stream.write(sent),
        }
    }
}

/// Whether `receiver` is sent the scene in its own layout (a video input)
/// rather than as a stereo pair.
pub(crate) fn takes_surround(receiver: &atrium_stream::Receiver) -> bool {
    matches!(receiver.route, Route::AirPlayVideo)
}

/// The thread that renders for a receiver and sends to it; dropping it
/// stops the stream and says goodbye to the receiver.
pub(crate) struct ReceiverThread {
    /// The receiver's name.
    pub(crate) name: String,
    running: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}

impl ReceiverThread {
    /// The rate `receiver` is sent (Hz).
    pub(crate) fn sample_rate(receiver: &atrium_stream::Receiver) -> u32 {
        if takes_surround(receiver) {
            atrium_stream::SurroundStream::SAMPLE_RATE
        } else {
            atrium_stream::Stream::SAMPLE_RATE
        }
    }

    /// Connect to `receiver`, then play `scene` (built stepped from
    /// `document`) on it from a thread of its own.
    pub(crate) fn start(
        receiver: &atrium_stream::Receiver,
        document: &SceneConfig,
        scene: AudioScene,
        planner: Arc<Planner>,
        commands: rtrb::Consumer<Command>,
    ) -> Result<Self, EngineError> {
        let mut sink = open(receiver, document).map_err(EngineError::Audio)?;
        let mut output = SteppedOutput::new(scene, planner, commands, Self::sample_rate(receiver));
        let frame_width = output.channels();
        let running = Arc::new(AtomicBool::new(true));
        let thread = {
            let running = running.clone();
            std::thread::Builder::new()
                .name("atrium-receiver".into())
                .spawn(move || {
                    let block_frames = sink.block_frames();
                    let mut block = vec![0.0f32; block_frames * frame_width];
                    let mut sent = vec![0.0f32; block_frames * sink.width()];
                    while running.load(Ordering::Relaxed) {
                        output.render(&mut block);
                        if let Err(error) = sink.send(&block, frame_width, &mut sent) {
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

/// The stream to `receiver` for the scene `document`: stereo to a music
/// input, the scene's layout to a paired video input.
fn open(receiver: &atrium_stream::Receiver, document: &SceneConfig) -> Result<Sink, String> {
    match receiver.route {
        Route::AirPlayAudio { needs_pin } => {
            let pairing = if needs_pin {
                Some(kept_pairing(receiver)?)
            } else {
                None
            };
            atrium_stream::Stream::open(receiver, &now_playing(document), pairing.as_ref())
                .map(|stream| Sink::Stereo(Box::new(stream)))
        }
        Route::AirPlayVideo => {
            let credentials = kept_pairing(receiver)?;
            let layout = crate::receivers::surround_layout(document);
            let channels = crate::receivers::engine_channels(layout)
                .ok_or_else(|| format!("the engine does not render {layout}"))?;
            let stream = atrium_stream::SurroundStream::open(
                receiver,
                &credentials,
                layout,
                &now_playing(document),
            )?;
            Ok(Sink::Surround {
                stream: Box::new(stream),
                channels,
            })
        }
        Route::CastAudio | Route::CastGroup | Route::CastVideo => Err(format!(
            "{} is a Cast receiver: not played on yet",
            receiver.name
        )),
    }
}

/// The pairing made once with `receiver`'s PIN and kept for this user.
fn kept_pairing(receiver: &atrium_stream::Receiver) -> Result<atrium_stream::Credentials, String> {
    atrium_stream::Pairings::standard()?
        .get(receiver)?
        .ok_or_else(|| {
            format!(
                "{} is not paired yet: pair it from Play on with its PIN",
                receiver.name
            )
        })
}

/// What the receiver shows while `document` plays: its title, by Atrium,
/// with Atrium's icon. A scene without a title (one never saved from the
/// app) shows "Atrium".
fn now_playing(document: &SceneConfig) -> atrium_stream::NowPlaying {
    atrium_stream::NowPlaying::by_atrium(
        document
            .title
            .clone()
            .unwrap_or_else(|| "Atrium".to_owned()),
    )
}

impl Drop for ReceiverThread {
    fn drop(&mut self) {
        self.running.store(false, Ordering::Relaxed);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_receiver_shows_the_scene_title_or_atrium() {
        let mut document = SceneConfig::empty(atrium::config::SceneKind::Nature);
        assert_eq!(now_playing(&document).title, "Atrium");
        document.title = Some("Meadow Birds".to_owned());
        let shown = now_playing(&document);
        assert_eq!(
            (shown.title.as_str(), shown.artist.as_str()),
            ("Meadow Birds", "Atrium")
        );
        assert!(shown.artwork.is_some(), "with Atrium's icon");
    }
}
