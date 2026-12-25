//! The Atrium session: one [`Engine`] object, and the [`Command`]s that act on it.
//!
//! This crate is the whole surface the Kotlin Multiplatform app can reach:
//! [`list_scenes`], [`list_presets`], [`head_trackers`], [`network_receivers`], one [`Engine`] object
//! that reads (its queries) and does one thing, [`Engine::execute`], the
//! records they hand out, and its error. OxiKT generates the Kotlin for
//! desktop JVM and iOS from these declarations; the command line and agents
//! use the same crate as a Rust library, with what Kotlin has no use for: a
//! [`Query`] that answers any read as JSON, [`list_commands`] and
//! [`list_queries`] with the JSON Schema of each, and an engine stepped by
//! hand ([`Engine::stepped`]) with no sound device.

mod api;
mod catalog;
mod command;
mod commands;
mod control;
mod engine;
mod head_tracking;
mod history;
mod library;
mod listening_setup;
mod output;
mod query;
mod receivers;
mod scenes;
mod step;
mod ui_control;

pub use api::{
    AnalysisColumn, AnalysisScale, Availability, Band, Bout, Conditions, Cover, Edge, EditHistory,
    EmitterKind, EngineError, FeatureDescription, FeatureKind, FenceStyle, Follow, Gap,
    LoudnessMap, PlannedTake, Position, Probe, SceneDescription, SceneKind, SoundLayer,
    SourceDescription, SourceSignal, SourceTelemetry, Speaker, Story, Take, Telemetry, TreeForm,
    Weather,
};
pub use catalog::{list_commands, list_queries, CommandInfo, QueryInfo};
pub use command::{Command, Document, Outcome};
pub use commands::CommandKind;
pub use control::{RequestFailure, Roots};
pub use engine::lab::records::{
    LabCandidate, LabFader, LabLayer, LabMove, LabNote, LabPassage, LabRecording, LabRun,
    LabSetting, LabSettingKind, LabState, LabTrim, LabWaveform,
};
pub use engine::{Engine, OutputDevice};
pub use head_tracking::{head_trackers, HeadTracker, HeadTrackingStatus};
pub use library::{list_presets, Preset};
pub use listening_setup::{
    automatic_renderer, renderer_refusal, setup_bearings, setup_check, setup_default_speakers,
    setup_for_headphones, setup_for_speakers, setup_speakers, ListeningSetup, OutputMode,
    PlacedSpeaker, Renderer, Room, RoomPoint, SpeakerBearing, SpeakerChannel, SpeakerPlacement,
    LIVING_ROOM,
};
pub use output::{ChannelMode, Output, RenderMode};
pub use query::Query;
pub use receivers::{
    engine_channels, fit_to_stereo, network_receivers, pair_receiver_finish, pair_receiver_start,
    receiver_at_address, receiver_carries, surround_layout, NetworkReceiver, ReceiverLayout,
    ReceiverProtocol, ReceiversError,
};
pub use scenes::{list_places, list_scenes, PlaceChoice, SceneFile, SoundSummary};
pub use step::Step;
pub use ui_control::{UiControl, UiError};

uniffi::setup_scaffolding!();
