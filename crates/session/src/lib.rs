//! The Atrium session: one [`Engine`] object, and the [`Command`]s that act on it.
//!
//! This crate is the whole surface the Kotlin Multiplatform app can reach:
//! [`list_scenes`], [`list_presets`], [`head_trackers`], one [`Engine`] object
//! that reads (its queries) and does one thing, [`Engine::execute`], the
//! records they hand out, and its error. OxiKT generates the Kotlin for
//! desktop JVM and iOS from these declarations; the command line and agents
//! use the same crate as a Rust library.

mod api;
mod command;
mod commands;
mod engine;
mod head_tracking;
mod history;
mod library;
mod output;
mod scenes;

pub use api::{
    AnalysisColumn, AnalysisScale, Band, Bout, Conditions, EditHistory, EmitterKind, EngineError,
    Follow, Gap, LoudnessMap, PlannedTake, Position, Probe, SceneDescription, SceneKind,
    SoundLayer, SourceDescription, SourceSignal, SourceTelemetry, Speaker, Story, Take, Telemetry,
    Weather,
};
pub use command::{Command, Document, Outcome};
pub use engine::lab::records::{
    LabCandidate, LabFader, LabLayer, LabMove, LabNote, LabPassage, LabRecording, LabRun,
    LabSetting, LabSettingKind, LabState, LabTrim, LabWaveform,
};
pub use engine::Engine;
pub use head_tracking::{head_trackers, HeadTracker, HeadTrackingStatus};
pub use library::{list_presets, Preset};
pub use output::{ChannelMode, Output, RenderMode};
pub use scenes::{list_places, list_scenes, PlaceChoice, SceneFile, SoundSummary};

uniffi::setup_scaffolding!();
