//! The running engine: scene, audio output, and the two rings that connect a
//! UI to the audio thread.
//!
//! This file holds the object, how it starts, and what every edit shares.
//! The exported methods are grouped by what they change, one module each.
//!
//! Every edit is two halves. A `set_` method records what was asked in the
//! scene file and calls a `play_` helper; each `play_` helper changes what is
//! heard and what `scene()` reports, and leaves the scene file to its caller.
//! Undo puts back a whole earlier version of the file at once and calls the
//! same helpers.

mod analysis;
mod audition;
mod device;
mod edits;
mod kind;
mod lab;
mod layers;
mod listener;
mod loudness;
mod place;
mod rhythm;
mod shape;
mod sounds;
#[cfg(test)]
mod test_support;
#[cfg(test)]
mod tests;
mod transport;
mod undo;
mod weather;

use std::sync::{Arc, Mutex, MutexGuard};

use atrium::audio::distance::DistanceModel;
use atrium::config::{BuildResult, LayerVoices, NoFreeLayerVoice, SceneConfig, SoundBuilder};
use atrium::head_tracking::{HeadTracking, Placement, Pose};
use atrium::plan::Planner;
use atrium_core::commands::Command;
use atrium_core::telemetry::{TelemetryFrame, MAX_SOURCES};
use atrium_world::{Entity, EntityId, Place};

use crate::api::{EngineError, Position, SceneDescription, SourceDescription};
use crate::history::History;
use crate::output::{playable_outputs, Output};

use analysis::Analysis;
use device::OutputThread;
use edits::Edits;

/// Commands the audio thread can fall behind by before new ones are refused.
const COMMAND_CAPACITY: usize = 256;
/// Telemetry frames held for the UI; it only ever reads the newest.
const TELEMETRY_CAPACITY: usize = 4;
/// Sound changes the audio thread can fall behind by. Each is one press in a
/// UI, so a handful is plenty.
const EDIT_CAPACITY: usize = 8;
/// The voice an auditioned preset plays from: the last one, so a scene's own
/// sounds, which fill voices from the first, reach it last.
const AUDITION_SLOT: usize = MAX_SOURCES - 1;

/// A loaded scene playing on the default output device.
///
/// Audio plays from construction until the object is destroyed (Kotlin
/// `close()`). Telemetry is pulled, not pushed: the UI asks for the newest
/// frame when it draws, so nothing calls into Kotlin from an engine thread.
///
/// What is built from the scene's place (the audio thread's scene, the rings
/// to it, the plan, the way a sound is built) is replaced whole when the
/// place changes (`set_place`), so those fields are each behind a lock of
/// their own; the object, its scene file and its history stay.
#[derive(uniffi::Object)]
pub struct Engine {
    /// The scene as it is now, as a UI shows it and as a file saves it.
    scene: Mutex<Live>,
    /// What this scene can play on the opened device.
    outputs: Mutex<Vec<Output>>,
    /// Shared with head tracking, which steers the listener from its own
    /// thread; a new place puts a new ring in it.
    commands: Arc<Mutex<rtrb::Producer<Command>>>,
    telemetry: Mutex<rtrb::Consumer<TelemetryFrame>>,
    /// What the output plays, measured as it plays.
    analysis: Mutex<Analysis>,
    /// Where the scene puts the listener and which way it faces. Head
    /// tracking turns from it, and it moves when the listener is moved.
    placement: Placement,
    /// The running tracker, if any.
    head_tracking: Mutex<Option<HeadTracking>>,
    /// Builds one more sound for this scene, as its own sounds were built.
    sounds: Mutex<SoundBuilder>,
    /// How the scene's sounds fade with distance; fixed for its lifetime,
    /// since the scene file's distance model is not the place's.
    distance: DistanceModel,
    /// The session's plan: what every voice with takes will do, decided
    /// ahead. Handed out as an `Arc`, so a call keeps the plan it started
    /// with while a new place replaces it.
    planner: Mutex<Arc<Planner>>,
    /// Whether the scene was last paused; the audio thread keeps its own.
    paused: std::sync::atomic::AtomicBool,
    edits: Mutex<Edits>,
    /// The generator lab's session.
    lab: Mutex<lab::Lab>,
    /// Earlier and later versions of the scene, for undo and redo.
    history: Mutex<History<undo::Version>>,
    /// Dropped last; dropping it stops the audio.
    output: Mutex<OutputThread>,
}

#[uniffi::export]
impl Engine {
    /// Load the scene at `scene_path` and start playing it. Paths inside the
    /// scene file resolve against the process working directory.
    #[uniffi::constructor]
    pub fn new(scene_path: String) -> Result<Arc<Self>, EngineError> {
        let document = SceneConfig::load(&scene_path)
            .map_err(|error| EngineError::Scene(error.to_string()))?;
        Self::start(document)
    }

    /// Start an empty scene of `kind`, with no file yet: no sounds, the
    /// listener in the middle; a nature scene in the meadow, a listening
    /// session in the dry space. `set_place` gives it another place. Saving
    /// it names its file.
    #[uniffi::constructor]
    pub fn new_scene(kind: crate::api::SceneKind) -> Result<Arc<Self>, EngineError> {
        Self::start(SceneConfig::empty(kind.into()))
    }

    /// The scene as it is now: as built, with every level set since.
    pub fn scene(&self) -> SceneDescription {
        lock(&self.scene).description.clone()
    }

    /// Write the scene as it is now to `path`, under `title`. Every change
    /// made through this object is in it: levels, places, shapes, facings,
    /// sounds added and removed. What belongs to the listener is not: mutes,
    /// volume, output and head tracking.
    ///
    /// A file already at `path` is replaced only if the editor wrote it. A
    /// hand-written scene keeps its comments and is refused, so it is saved
    /// under a new name.
    pub fn save_scene(&self, path: String, title: String) -> Result<(), EngineError> {
        let mut scene = lock(&self.scene);
        let title = title.trim();
        if !title.is_empty() {
            scene.document.title = Some(title.to_owned());
        }
        scene
            .document
            .save(&path)
            .map_err(|error| EngineError::Scene(error.to_string()))
    }
}

impl Engine {
    /// Build `document` and start playing it.
    fn start(document: SceneConfig) -> Result<Arc<Self>, EngineError> {
        let built = document
            .clone()
            .build()
            .map_err(|error| EngineError::Scene(error.to_string()))?;
        let playing = Playing::start(built, &document, &[])?;

        Ok(Arc::new(Self {
            scene: Mutex::new(Live {
                description: playing.description,
                layer_voices: playing.layer_voices,
                document,
                muted: Default::default(),
                probe: atrium_core::probe::Probe::WHOLE,
                volume: None,
                output: None,
            }),
            outputs: Mutex::new(playing.outputs),
            commands: Arc::new(Mutex::new(playing.commands)),
            telemetry: Mutex::new(playing.telemetry),
            analysis: Mutex::new(playing.analysis),
            placement: Placement::new(playing.listener),
            head_tracking: Mutex::new(None),
            sounds: Mutex::new(playing.sounds),
            distance: playing.distance,
            planner: Mutex::new(Arc::new(playing.planner)),
            paused: std::sync::atomic::AtomicBool::new(false),
            edits: Mutex::new(playing.edits),
            lab: Mutex::new(lab::Lab::new(playing.output.sample_rate)),
            history: Mutex::new(History::default()),
            output: Mutex::new(playing.output),
        }))
    }

    /// The session's plan as it is now.
    fn planner(&self) -> Arc<Planner> {
        lock(&self.planner).clone()
    }

    /// What builds one more sound for this scene, in its place as it is now.
    fn sounds(&self) -> SoundBuilder {
        lock(&self.sounds).clone()
    }

    /// Where `position` is in the scene file, to the centimetre: plenty for
    /// a place, and it keeps a saved file short.
    fn place_rounded(&self, position: Position) -> Place {
        let place = self.sounds().place_at(position.into());
        Place {
            x: rounded(place.x, 100.0),
            y: rounded(place.y, 100.0),
            z: rounded(place.z, 100.0),
        }
    }

    fn command(&self, command: Command) -> Result<(), EngineError> {
        lock(&self.commands)
            .push(command)
            .map_err(|_| EngineError::CommandQueueFull)
    }
}

/// A built scene playing on the output device, and the rings to it: what a
/// scene starts with, and what a new place builds again.
struct Playing {
    output: OutputThread,
    commands: rtrb::Producer<Command>,
    telemetry: rtrb::Consumer<TelemetryFrame>,
    edits: Edits,
    analysis: Analysis,
    outputs: Vec<Output>,
    planner: Planner,
    sounds: SoundBuilder,
    distance: DistanceModel,
    description: SceneDescription,
    /// The layer voices its sounds' placed layers hold.
    layer_voices: LayerVoices,
    /// Where the scene puts the listener in the world of its place.
    listener: Pose,
}

impl Playing {
    /// Wire `built`, the scene `document` built, to new rings and start it
    /// on the output device. The audio thread takes `first` before it renders
    /// anything.
    fn start(
        mut built: BuildResult,
        document: &SceneConfig,
        first: &[Command],
    ) -> Result<Self, EngineError> {
        let (telemetry_producer, telemetry) = rtrb::RingBuffer::new(TELEMETRY_CAPACITY);
        built.scene.telemetry_out = Some(telemetry_producer);
        let (mut commands, command_consumer) = rtrb::RingBuffer::new(COMMAND_CAPACITY);
        for command in first {
            commands
                .push(*command)
                .map_err(|_| EngineError::CommandQueueFull)?;
        }
        let (to_audio, edit_consumer) = rtrb::RingBuffer::new(EDIT_CAPACITY);
        let (retired_producer, retired) = rtrb::RingBuffer::new(EDIT_CAPACITY);
        built.scene.scene_edits = Some(edit_consumer);
        built.scene.retired_out = Some(retired_producer);
        let layout_channels = built.scene.speaker_layout.total_channels();
        // The device opens with the layout's channels or fewer.
        let (tap, tap_reader) =
            atrium::engine::tap::output_tap(layout_channels, Analysis::tap_frames());
        built.scene.output_tap = Some(tap);
        let clock = built.scene.clock.clone();
        let distance = built.scene.distance_model;
        let listener = Pose {
            position: built.scene.listener.position,
            yaw: built.scene.listener.yaw,
        };
        let output = OutputThread::start(built.scene, command_consumer)?;
        let analysis = Analysis::new(
            tap_reader,
            clock,
            output.sample_rate,
            output.device_channels,
            document.normalization.full_scale_db_spl(),
        );
        Ok(Self {
            outputs: playable_outputs(layout_channels, output.device_channels),
            output,
            commands,
            telemetry,
            edits: Edits::new(to_audio, retired),
            analysis,
            planner: built.planner,
            sounds: built.sounds,
            distance,
            layer_voices: LayerVoices::of(&built.description),
            description: built.description.into(),
            listener,
        })
    }
}

/// The sound playing from `slot`, if the scene has one there.
fn sound_in(description: &mut SceneDescription, slot: u16) -> Option<&mut SourceDescription> {
    description
        .sources
        .iter_mut()
        .find(|source| source.slot == slot)
}

/// The scene twice over: as a UI shows it, and as a scene file saves it.
/// Both change together, under one lock, so they cannot disagree.
struct Live {
    description: SceneDescription,
    /// Which layer of which sound holds each of the scene's layer voices:
    /// the one place the main thread asks which are free. Kept with the
    /// description, under its lock, and changed with it by every call that
    /// places a layer, builds a sound or takes one out.
    layer_voices: LayerVoices,
    /// The scene file as loaded, with every edit since.
    document: SceneConfig,
    /// The voices the listener silenced, so a sound built again stays silent.
    /// They belong to the listener, not the scene, and are never saved.
    muted: std::collections::BTreeSet<u16>,
    /// Which parts of the render the listener is hearing: everything, unless
    /// they are listening to one alone. Theirs too, and never saved.
    probe: atrium_core::probe::Probe,
    /// The volume the listener set, if they set one; the scene's own until
    /// then. Kept, like the output, so a new place plays as loud.
    volume: Option<f32>,
    /// The output the listener chose, if they chose one.
    output: Option<Output>,
}

impl Live {
    /// The entity playing from `slot`, to record a change to it.
    fn entity_in(&mut self, slot: u16) -> Option<&mut Entity> {
        let id = self
            .description
            .sources
            .iter()
            .find(|source| source.slot == slot)?
            .id
            .clone();
        self.document.sounds.get_mut(&EntityId::new(&id).ok()?)
    }
}

/// What a sound that could not be built says to the app: every layer voice
/// held is an error of its own, so the app can say what to do about it.
fn build_failed(error: Box<dyn std::error::Error>) -> EngineError {
    if error.downcast_ref::<NoFreeLayerVoice>().is_some() {
        EngineError::NoFreeLayerVoice
    } else {
        EngineError::Scene(error.to_string())
    }
}

/// Whether every coordinate of `position` is a number.
fn finite(position: Position) -> bool {
    position.x.is_finite() && position.y.is_finite() && position.z.is_finite()
}

/// `value` rounded to steps of `1 / per_unit`.
fn rounded(value: f32, per_unit: f32) -> f32 {
    (value * per_unit).round() / per_unit
}

/// A poisoned lock only means another call panicked mid-push; the ring itself
/// is still consistent, so keep using it.
fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}
