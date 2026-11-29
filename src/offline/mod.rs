//! A scene rendered to a file instead of the speakers: exactly what the
//! engine plays, faster than real time, the same on every run.
//!
//! The render drives the scene the way the audio callback does, through the
//! same output as any program that advances a live session by hand
//! (`crate::audio::stepped_output::SteppedOutput`): the scene prepared the way
//! the output device prepares it, and each block rendered as the callback
//! renders one, with `AudioScene::process_commands` and `AudioScene::render`.
//! Nothing here renders sound itself, so a file cannot drift from what is
//! heard.
//!
//! One thing differs from a playing scene, deliberately: the plan is stepped
//! with the blocks (`Planner::stepped`, handed over by the output before each
//! block) instead of run on its own thread against the wall clock. Rendered
//! faster than real time, that thread would fall behind and takes would go
//! missing or arrive late, differently on every run. Stepped, the takes are
//! the ones a threaded planner hands over, and the same seed gives the same
//! file, bit for bit.
//!
//! - `settings`: what to render: how long, from when, for which output; and
//!   `prepare_scene`, which applies the output and the seed to a scene file
//!   whether `Rendering` or a session (`atrium-cli run`) then plays it
//! - `rendering`: the scene prepared and played into frames
//! - `statistics`: peak and RMS per channel
//! - `provenance`: which scene file and which commit made a file
//! - `files`: the WAV and its JSON sidecar, for a render and for a capture of a
//!   live session

mod files;
mod provenance;
mod rendering;
mod settings;
mod statistics;

#[cfg(test)]
mod tests;

pub use files::{write_capture_files, write_files, CaptureFacts, Written};
pub use provenance::Provenance;
pub use rendering::{Rendered, Rendering};
pub use settings::{Output, RenderFacts, RenderSettings};
pub use statistics::ChannelStatistics;
