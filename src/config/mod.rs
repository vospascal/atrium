//! YAML-driven scene configuration.
//!
//! A scene file (`scenes/*.yaml`) wires together separate config files:
//!   - `environments/*.yaml` — virtual acoustic space (dimensions, wall materials)
//!   - `rooms/*.yaml`        — atrium geometry (physical speaker room)
//!   - `sources/*.yaml`      — sound identity (audio file, SPL, directivity)
//!   - `atmospheres/*.yaml`  — atmospheric absorption conditions
//!
//! The scene itself only adds placement (positions, orbits) and mixing
//! parameters (speakers, normalization, distance model).

mod build;
mod built_source;
mod description;
mod draft;
mod environment;
mod lab;
mod layer_voices;
mod parse;
mod perches;
mod presets;
mod scene;
mod scene_file;
mod sound_builder;
mod source;
mod synth;

#[cfg(test)]
mod build_tests;

pub use build::BuildResult;
pub use description::{
    is_color_code, turned_layer_color, FeatureDescription, LayerDescription, SceneDescription,
    SceneSummary, SoundSummary, SourceDescription, SpeakerDescription, TakeDescription,
};
pub use draft::{draft_preset, Draft};
pub use environment::EnvironmentSummary;
pub use lab::soft_wind_of;
pub use layer_voices::{LayerVoices, NoFreeLayerVoice};
pub use presets::{list_presets, read_preset, PresetSummary};
pub use scene::{
    Atmosphere, AtmosphereConfig, Band, ListenerConfig, SceneConfig, SceneKind, WeatherConfig,
};
pub use scene_file::{saved_by_editor, EDITOR_MARK};
pub use sound_builder::{
    bearing_for_heading, layer_setting, name_and_color, radiation_of, yaw_for_bearing, BuiltSound,
    SoundBuilder,
};
