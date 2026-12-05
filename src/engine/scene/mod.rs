//! `AudioScene`: everything the audio thread owns, and what it does with it
//! once per buffer.
//!
//! - `commands`: the one `match` over `Command`, drained at the top of a callback
//! - `channels`: channel modes and the fit to the output device
//! - `reset`: back to the state the scene was built with
//! - `step`: loops brought onto one playhead
//! - `edits`: sounds swapped into and out of the fixed pool
//! - `layer_voices`: which layer of which sound each layer voice plays
//! - `render`: one buffer of audio
//! - `device_level`: the listener's device's calibration gain and limiter
//! - `speaker_test`: a test sound from one loudspeaker alone
//!
//! Nothing in here allocates, frees or takes a lock.

mod channels;
mod commands;
mod device_level;
mod edits;
mod layer_voices;
mod render;
mod reset;
mod speaker_test;
mod step;

use crate::audio::atmosphere::AtmosphericParams;
use crate::audio::distance::DistanceModel;
use crate::audio::spectral_profile::BARK_BANDS;
use crate::engine::edit::{Retired, SceneEdit};
#[cfg(feature = "memprof")]
use crate::engine::memprof::MemProfiler;
use crate::engine::tap::OutputTap;
use crate::pipeline::environment::Environment;
use crate::pipeline::mix_stage::MixContext;
use crate::pipeline::perceptual::{PerceptualLayer, SourcePerceptualState};
use crate::pipeline::RenderPipeline;
use atrium_core::layer_place::LayerVoiceOwner;
use atrium_core::listener::Listener;
use atrium_core::probe::Probe;
use atrium_core::source::SoundSource;
use atrium_core::speaker::{ChannelMode, RenderMode, SpeakerLayout};
use atrium_core::telemetry::{TelemetryFrame, LAYER_VOICES};
use atrium_core::types::Vec3;
pub use device_level::DeviceLevel;
pub use speaker_test::{prepare_call, SpeakerTest};

/// Snapshot of per-source initial state for scene reset.
#[derive(Clone, Copy)]
pub struct InitialSourceState {
    pub position: Vec3,
    pub orbit_radius: f32,
    pub orbit_speed: f32,
}

/// How long pausing and resuming fade (s): long enough not to click.
pub const PAUSE_FADE_SECONDS: f32 = 0.05;

/// The complete audio state owned by the audio thread.
/// Updated by draining commands from the ring buffer.
/// Never shared with the control thread directly.
pub struct AudioScene {
    pub listener: Listener,
    pub sources: Vec<Box<dyn SoundSource>>,
    /// The virtual acoustic space: bounds, surfaces, ground and air.
    pub environment: Environment,
    pub master_gain: f32,
    /// Whether the scene is paused: its clock stands still and it is silent.
    pub paused: bool,
    /// How far the sound is faded in, 0 (paused, silent) to 1, moving toward
    /// `paused` over [`PAUSE_FADE_SECONDS`].
    pub pause_gain: f32,
    pub sample_rate: f32,
    pub distance_model: DistanceModel,
    pub speaker_layout: SpeakerLayout,
    /// Where the newest telemetry frame is left for the control thread: each
    /// one replaces the last, so a reader that does not come finds the
    /// current frame whenever it does.
    pub telemetry_out: Option<crate::engine::newest_value::Publisher<TelemetryFrame>>,
    /// A copy of every finished block, for measuring what is heard while it
    /// plays (`crate::engine::tap`).
    pub output_tap: Option<OutputTap>,
    /// The session's clock, counted here in output samples and read by the
    /// planner.
    pub clock: std::sync::Arc<crate::plan::Clock>,
    /// Utterances the session's plan hands over, a fraction of a second
    /// ahead of when they are due.
    pub plan_in: Option<rtrb::Consumer<crate::plan::Scheduled>>,
    /// Consumer for live source-pool edits (add/remove) from the control thread.
    pub scene_edits: Option<rtrb::Consumer<SceneEdit>>,
    /// Producer that ships displaced source boxes back to the control thread to
    /// be dropped there (deallocation is not real-time safe).
    pub retired_out: Option<rtrb::Producer<Retired>>,
    /// Callback counter for throttling telemetry (~15 Hz).
    pub telemetry_counter: u32,
    /// Push telemetry every N callbacks.
    pub telemetry_interval: u32,
    /// Audio-thread allocation profiler (bytes/allocs per stage).
    #[cfg(feature = "memprof")]
    pub memprof: MemProfiler,
    // ── Initial state for scene reset ──
    pub initial_listener_pos: Vec3,
    pub initial_listener_yaw: f32,
    pub initial_master_gain: f32,
    pub initial_source_states: Vec<InitialSourceState>,
    pub initial_atmosphere: AtmosphericParams,
    pub initial_render_mode: RenderMode,
    // ── Composable pipeline ──
    /// All 5 pipelines (WorldLocked, Vbap, Hrtf, Dbap, Ambisonics), pre-allocated.
    pub pipelines: [RenderPipeline; 5],
    /// Which pipeline is active.
    pub active_pipeline: RenderMode,
    /// Current speaker configuration (tracked for telemetry).
    pub active_channel_mode: ChannelMode,
    /// Channel mode and channel mask from before the first `SetChannelMode`,
    /// so `ResetScene` can restore them. `None` while they are unchanged.
    pub startup_channels: Option<(ChannelMode, [bool; atrium_core::speaker::MAX_CHANNELS])>,
    /// How many channels the output device opened with. `None` until the
    /// device is open. A speaker on a channel the device does not have can
    /// never be heard, so no channel mode may switch it on.
    pub output_channels: Option<usize>,
    /// Bypass soft clipping and gain clamping for acoustic measurement.
    pub measurement_mode: bool,
    /// The listener's device's calibration gain and limiter, after
    /// everything else and after the output tap: it belongs to the device,
    /// not the scene, so `ResetScene` leaves it and what is measured from
    /// the tap stays in the scene's calibration.
    pub device_level: DeviceLevel,
    /// Which parts of the render reach the output: everything, unless
    /// someone is listening to one alone.
    pub probe: Probe,
    /// The test sound from one loudspeaker alone, mixed after
    /// `device_level`.
    pub speaker_test: SpeakerTest,
    // ── Perceptual masking layer ──
    /// Per-source spectral profiles (24 Bark bands, dB relative to RMS).
    pub spectral_profiles: Vec<[f32; BARK_BANDS]>,
    /// Per-source base amplitudes (sone-based gain, before spatial attenuation).
    pub source_amplitudes: Vec<f32>,
    /// Perceptual scoring layer (masking + salience analysis).
    pub perceptual_layer: PerceptualLayer,
    /// Reusable buffer for per-source perceptual states (avoids per-frame allocation).
    pub perceptual_states: Vec<SourcePerceptualState>,
    // ── Layers placed apart ──
    /// Which layer of which source each of the scene's layer voices plays,
    /// kept until the layer has faded back into its sound. The main thread
    /// chooses the voice (`atrium_core::layer_place::lowest_free_layer_voice`);
    /// this only keeps what `Command::SetSourceLayerPlace` says.
    pub(crate) layer_voices: [Option<LayerVoiceOwner>; LAYER_VOICES],
    /// The layer voices and offsets the scene was built with, for
    /// `ResetScene` to put back.
    pub(crate) built_layer_places: [Option<(LayerVoiceOwner, Vec3)>; LAYER_VOICES],
}

impl AudioScene {
    /// Prepare the scene for an output that renders `channels` channels at
    /// `sample_rate` Hz: what an output does when it opens, whatever drives
    /// it. The rate is set, the speakers the output lacks are switched off,
    /// the pipelines are initialised for it, and the clock learns the rate, so
    /// a planner stepped by hand can turn scene time into samples before the
    /// first block. Call it once, before the first block is rendered.
    pub fn prepare_for_output(&mut self, sample_rate: f32, channels: usize) {
        self.sample_rate = sample_rate;
        self.fit_to_output_device(channels);
        self.init_pipelines();
        self.clock.open(sample_rate);
    }

    /// Initialize pipelines with environment geometry and sample rate.
    /// Must be called after sample_rate is set and before the audio callback starts.
    pub fn init_pipelines(&mut self) {
        // One perceptual state per source slot is pushed every callback; make
        // room now so the audio thread never grows the list.
        self.perceptual_states.reserve(self.sources.len());
        let total_channels = self.speaker_layout.total_channels();
        for pipeline in self.pipelines.iter_mut() {
            let render_channels = if pipeline.render_channels > 0 {
                pipeline.render_channels
            } else {
                total_channels
            };
            let mix_ctx = MixContext {
                listener: &self.listener,
                layout: &self.speaker_layout,
                sample_rate: self.sample_rate,
                channels: total_channels,
                environment: &self.environment,
                master_gain: self.master_gain,
                render_channels,
                reverb_input: None,
                measurement_mode: self.measurement_mode,
            };
            pipeline.init(&mix_ctx);
            pipeline.ensure_topology(self.sources.len(), &self.speaker_layout, self.sample_rate);
            pipeline.prepare_sources(&self.sources);
        }
    }

    /// Collect mix stage names from the active pipeline (for TUI display).
    pub fn mix_stage_names(&self) -> Vec<String> {
        self.pipelines[self.active_pipeline.index()]
            .mix_stages
            .iter()
            .map(|s| s.name().to_string())
            .collect()
    }
}
