//! The running engine: scene, audio output, and the rings and slot that connect
//! a UI to the audio thread.
//!
//! This file holds the object, how it starts, and what every edit shares.
//! What a caller can ask is a [`crate::Command`], executed by
//! `crate::commands`; the exported methods here only read. The modules are
//! grouped by what they play or report.
//!
//! Every edit is two halves. A command body records what was asked in the
//! scene file and calls a `play_` helper; each `play_` helper changes what is
//! heard and what `scene()` reports, and leaves the scene file to its caller.
//! Undo puts back a whole earlier version of the file at once and calls the
//! same helpers.

mod analysis;
mod audition;
pub(crate) mod device;
mod edits;
mod kind;
pub(crate) mod lab;
pub(crate) mod layers;
mod level_meters;
mod listener;
mod loudness;
mod place;
mod receiver;
pub(crate) mod shape;
mod sounds;
mod speaker_test;
#[cfg(test)]
pub(crate) mod test_support;
#[cfg(test)]
mod tests;
mod transport;
pub(crate) mod undo;
mod weather;

use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex, MutexGuard};

use atrium::audio::distance::DistanceModel;
use atrium::audio::stepped_output::SteppedOutput;
use atrium::config::{BuildResult, LayerVoices, NoFreeLayerVoice, SceneConfig, SoundBuilder};
use atrium::engine::newest_value::{newest_value, Reader};
use atrium::head_tracking::{HeadTracking, Placement, Pose};
use atrium::plan::Planner;
use atrium_core::commands::Command;
use atrium_core::telemetry::{TelemetryFrame, MAX_SOURCES};
use atrium_world::{Entity, EntityId, Place};

use crate::api::{EngineError, Position, SceneDescription, SourceDescription};
use crate::listening_setup::ListeningSetup;
use crate::output::{playable_outputs, Output};
use crate::ui_control::UiControl;

use analysis::Analysis;
pub use device::OutputDevice;
use device::{Driving, OutputThread, RunningOutput};
use edits::Edits;
use undo::{SceneTrack, Version};

/// Commands the audio thread can fall behind by before new ones are refused.
const COMMAND_CAPACITY: usize = 256;
/// Sound changes the audio thread can fall behind by: room for the worst one
/// command, an undo that takes every voice's sound out and puts another in
/// its place (two edits a voice), and the audition voice. A stepped engine
/// empties the ring only when it is advanced, so anything smaller would
/// refuse that undo there as it would on a device whose thread had stalled.
const EDIT_CAPACITY: usize = 2 * MAX_SOURCES + 1;
/// The rates a stepped engine renders at (Hz).
const MIN_SAMPLE_RATE: u32 = 8_000;
const MAX_SAMPLE_RATE: u32 = 384_000;
/// The largest block a stepped engine renders in one call (frames): the
/// audio buffers are reserved for callbacks up to this size.
const MAX_BLOCK_FRAMES: usize = 8192;
/// The voice an auditioned preset plays from: the last one, so a scene's own
/// sounds, which fill voices from the first, reach it last.
pub(crate) const AUDITION_SLOT: usize = MAX_SOURCES - 1;

/// Whatever serves the session from outside while it plays (the control
/// channel), kept so that it ends when the session does. It is held as
/// whatever it is, since the module that serves depends on the session, and
/// the session may not depend on that module back.
pub(crate) struct Serving {
    pub(crate) port: u16,
    pub(crate) _server: Box<dyn Send>,
}

/// A loaded scene playing on the default output device, or, for a program
/// that wants no device (the tests, a command line), stepped by the caller
/// with [`Engine::stepped`] and [`Engine::advance`].
///
/// On the device, audio plays from construction until the object is destroyed
/// (Kotlin `close()`). Telemetry is pulled, not pushed: the UI asks for the newest
/// frame when it draws, so nothing calls into Kotlin from an engine thread.
///
/// What is built from the scene's place (the audio thread's scene, the rings
/// to it, the plan, the way a sound is built) is replaced whole when the
/// place changes (`Command::ScenePlace`), so those fields are each behind a lock of
/// their own; the object, its scene file and its history stay.
#[derive(uniffi::Object)]
pub struct Engine {
    /// The scene as it is now, as a UI shows it and as a file saves it.
    pub(crate) scene: Mutex<Live>,
    /// What this scene can play on the opened device.
    pub(crate) outputs: Mutex<Vec<Output>>,
    /// What the output is: its device, rate and channels.
    pub(crate) device: Mutex<OutputDevice>,
    /// Shared with head tracking, which steers the listener from its own
    /// thread; a new place puts a new ring in it.
    pub(crate) commands: Arc<Mutex<rtrb::Producer<Command>>>,
    /// The newest frame the audio thread left, read when telemetry is asked
    /// for.
    telemetry: Mutex<Reader<TelemetryFrame>>,
    /// The ballistics of how loudly each sound reaches the listener, fed as
    /// telemetry is drained.
    level_meters: Mutex<level_meters::LevelMeters>,
    /// What the output plays, measured as it plays.
    pub(crate) analysis: Mutex<Analysis>,
    /// Where the scene puts the listener and which way it faces. Head
    /// tracking turns from it, and it moves when the listener is moved.
    pub(crate) placement: Placement,
    /// The running tracker, if any.
    pub(crate) head_tracking: Mutex<Option<HeadTracking>>,
    /// Builds one more sound for this scene, as its own sounds were built.
    sounds: Mutex<SoundBuilder>,
    /// How the scene's sounds fade with distance; fixed for its lifetime,
    /// since the scene file's distance model is not the place's.
    distance: DistanceModel,
    /// The session's plan: what every voice with takes will do, decided
    /// ahead. Handed out as an `Arc`, so a call keeps the plan it started
    /// with while a new place replaces it.
    pub(crate) planner: Mutex<Arc<Planner>>,
    /// Whether the scene was last paused; the audio thread keeps its own.
    pub(crate) paused: AtomicBool,
    pub(crate) edits: Mutex<Edits>,
    /// The generator lab's session.
    pub(crate) lab: Mutex<lab::Lab>,
    /// The scene's undo and redo, and the version last saved.
    pub(crate) track: Mutex<SceneTrack>,
    /// Whether the scene differs from the version last saved, kept up to date
    /// by every command that can change it, so asking is cheap.
    pub(crate) unsaved: AtomicBool,
    /// Held for the whole of a command that can change a document, so one
    /// finishes and is put in its history before the next starts. Commands
    /// that change nothing a history keeps do not take it.
    pub(crate) execution: Mutex<()>,
    /// The control channel, while it is on.
    pub(crate) control: Mutex<Option<Serving>>,
    /// Where the control channel sends `ui.*` requests: the app's handler.
    pub(crate) ui_control: Mutex<Option<Arc<dyn UiControl>>>,
    /// How the sound is produced, kept when the scene is built again.
    driving: Driving,
    /// The listener's setup, applied to every scene built (`output.listen`);
    /// none plays the scene file's own speakers.
    pub(crate) setup: Mutex<Option<ListeningSetup>>,
    /// The receiver on the network it plays on instead of the sound device,
    /// found when it was chosen (`output.listen`'s `play_on`).
    pub(crate) receiver: Mutex<Option<atrium_stream::Receiver>>,
    /// Why the receiver asked for at the start is not played on: it did not
    /// answer, so the scene plays on this computer instead.
    receiver_failure: Mutex<Option<String>>,
    /// Dropped last; dropping it stops the audio.
    output: Mutex<RunningOutput>,
}

#[uniffi::export]
impl Engine {
    /// Load the scene at `scene_path` and start playing it on `setup` (none:
    /// the scene file's own speakers), on the receiver `play_on` names (none:
    /// the default device). A receiver that does not answer is given up for
    /// the default device, and [`Engine::receiver_failure`] says why. Paths
    /// inside the scene file resolve against the process working directory.
    #[uniffi::constructor]
    pub fn new(
        scene_path: String,
        setup: Option<ListeningSetup>,
        play_on: Option<String>,
    ) -> Result<Arc<Self>, EngineError> {
        let document = SceneConfig::load(&scene_path)
            .map_err(|error| EngineError::Scene(error.to_string()))?;
        Self::start_on(document, Driving::Device, setup, play_on)
    }

    /// Start an empty scene of `kind` on `setup` and `play_on`, as
    /// [`Engine::new`] does, with no file yet: no
    /// sounds, the listener in the middle; a nature scene in the meadow, a
    /// listening session in the dry space. `Command::ScenePlace` gives it
    /// another place. It is not unsaved until something in it changes: there
    /// is nothing to lose yet.
    #[uniffi::constructor]
    pub fn new_scene(
        kind: crate::api::SceneKind,
        setup: Option<ListeningSetup>,
        play_on: Option<String>,
    ) -> Result<Arc<Self>, EngineError> {
        Self::start_on(
            SceneConfig::empty(kind.into()),
            Driving::Device,
            setup,
            play_on,
        )
    }

    /// Why the receiver this engine was asked to play on is not played on
    /// (it did not answer, so the scene plays on this computer), or none.
    pub fn receiver_failure(&self) -> Option<String> {
        lock(&self.receiver_failure).clone()
    }

    /// The scene as it is now: as built, with every level set since.
    /// Each sound says whether the listener muted it.
    pub fn scene(&self) -> SceneDescription {
        let live = lock(&self.scene);
        let mut description = live.description.clone();
        for source in &mut description.sources {
            source.muted = live.muted.contains(&source.id);
        }
        description
    }
}

impl Engine {
    /// Play `document`, a scene file already read and prepared by the caller
    /// (for headphones, say: `SceneConfig::for_headphones`), on the default
    /// sound device. [`Engine::new`] is this for a scene file as it is. Rust
    /// only: the app plays scenes as they are.
    pub fn on_device(document: SceneConfig) -> Result<Arc<Self>, EngineError> {
        Self::start(document, Driving::Device)
    }

    /// Play `document`, a scene file already read and prepared by the caller
    /// (its output, its seed), with no sound device: time stands still until
    /// [`Engine::advance`] renders some, at `sample_rate` Hz in blocks of
    /// `block_frames`, on the scene layout's channels. What is rendered is what
    /// the device would play, sample for sample. Rust only: the app plays on
    /// the device.
    ///
    /// A rate from 8000 to 384000 Hz and a block of 1 to 8192 frames are
    /// accepted: the engine's buffers are reserved for callbacks up to that
    /// size before audio runs.
    pub fn stepped(
        document: SceneConfig,
        sample_rate: u32,
        block_frames: usize,
    ) -> Result<Arc<Self>, EngineError> {
        if !(MIN_SAMPLE_RATE..=MAX_SAMPLE_RATE).contains(&sample_rate) {
            return Err(EngineError::Audio(format!(
                "sample rate must be {MIN_SAMPLE_RATE} to {MAX_SAMPLE_RATE} Hz, not {sample_rate}"
            )));
        }
        if !(1..=MAX_BLOCK_FRAMES).contains(&block_frames) {
            return Err(EngineError::Audio(format!(
                "block must be 1 to {MAX_BLOCK_FRAMES} frames, not {block_frames}"
            )));
        }
        Self::start(
            document,
            Driving::Stepped {
                sample_rate,
                block_frames,
            },
        )
    }

    /// Build `document` and start playing it, driven as `driving` says.
    pub(crate) fn start(document: SceneConfig, driving: Driving) -> Result<Arc<Self>, EngineError> {
        Self::start_on(document, driving, None, None)
    }

    /// Build `document` for `setup` (its speakers, not the file's) and start
    /// playing it on the receiver `play_on` names, driven as `driving` says.
    /// A receiver that cannot be found or does not take the stream is given
    /// up for the device, with the reason kept: a scene that will not start
    /// because the television is off would be worse than one on the laptop.
    fn start_on(
        document: SceneConfig,
        driving: Driving,
        setup: Option<ListeningSetup>,
        play_on: Option<String>,
    ) -> Result<Arc<Self>, EngineError> {
        if let Some(setup) = &setup {
            setup.check().map_err(EngineError::Audio)?;
        }
        let start = |receiver: Option<&atrium_stream::Receiver>| {
            let played = played_on(&document, setup.as_ref(), receiver);
            let built = driving.build(played.clone(), receiver)?;
            Playing::start(built, &played, &[], driving, receiver)
        };
        let (playing, receiver, receiver_failure) =
            match play_on.as_deref().map(crate::receivers::find) {
                None => (start(None)?, None, None),
                Some(Err(reason)) => (start(None)?, None, Some(reason)),
                Some(Ok(receiver)) => match start(Some(&receiver)) {
                    Ok(playing) => (playing, Some(receiver), None),
                    Err(error) => {
                        let reason = format!("{} did not take the sound: {error}", receiver.name);
                        (start(None)?, None, Some(reason))
                    }
                },
            };
        let live = Live {
            description: playing.description,
            layer_voices: playing.layer_voices,
            document,
            muted: Default::default(),
            probe: atrium_core::probe::Probe::WHOLE,
            volume: None,
            output: None,
        };
        let track = SceneTrack::new(Some(Version::of(&live)));

        Ok(Arc::new(Self {
            scene: Mutex::new(live),
            outputs: Mutex::new(playing.outputs),
            device: Mutex::new(playing.device),
            commands: Arc::new(Mutex::new(playing.commands)),
            telemetry: Mutex::new(playing.telemetry),
            level_meters: Mutex::new(Default::default()),
            analysis: Mutex::new(playing.analysis),
            placement: Placement::new(playing.listener),
            head_tracking: Mutex::new(None),
            sounds: Mutex::new(playing.sounds),
            distance: playing.distance,
            planner: Mutex::new(playing.planner),
            paused: AtomicBool::new(false),
            edits: Mutex::new(playing.edits),
            lab: Mutex::new(lab::Lab::new(playing.sample_rate)),
            track: Mutex::new(track),
            unsaved: AtomicBool::new(false),
            execution: Mutex::new(()),
            control: Mutex::new(None),
            ui_control: Mutex::new(None),
            driving,
            setup: Mutex::new(setup),
            receiver: Mutex::new(receiver),
            receiver_failure: Mutex::new(receiver_failure),
            output: Mutex::new(playing.output),
        }))
    }

    /// The session's plan as it is now.
    pub(crate) fn planner(&self) -> Arc<Planner> {
        lock(&self.planner).clone()
    }

    /// What builds one more sound for this scene, in its place as it is now.
    pub(crate) fn sounds(&self) -> SoundBuilder {
        lock(&self.sounds).clone()
    }

    /// Where `position` is in the scene file, to the centimetre: plenty for
    /// a place, and it keeps a saved file short.
    pub(crate) fn place_rounded(&self, position: Position) -> Place {
        let place = self.sounds().place_at(position.into());
        Place {
            x: rounded(place.x, 100.0),
            y: rounded(place.y, 100.0),
            z: rounded(place.z, 100.0),
        }
    }

    pub(crate) fn command(&self, command: Command) -> Result<(), EngineError> {
        lock(&self.commands)
            .push(command)
            .map_err(|_| EngineError::CommandQueueFull)
    }
}

/// A built scene playing on the output, and the rings to it: what a scene
/// starts with, and what a new place builds again.
struct Playing {
    output: RunningOutput,
    /// The rate the output renders at (Hz).
    sample_rate: u32,
    commands: rtrb::Producer<Command>,
    telemetry: Reader<TelemetryFrame>,
    edits: Edits,
    analysis: Analysis,
    outputs: Vec<Output>,
    device: OutputDevice,
    planner: Arc<Planner>,
    sounds: SoundBuilder,
    distance: DistanceModel,
    description: SceneDescription,
    /// The layer voices its sounds' placed layers hold.
    layer_voices: LayerVoices,
    /// Where the scene puts the listener in the world of its place.
    listener: Pose,
}

impl Playing {
    /// Wire `built`, the scene `document` built (as `driving` builds it, for
    /// `receiver` if there is one), to new rings and start it on the output:
    /// the sound device, the caller, or the receiver. The audio thread takes
    /// `first` before it renders anything.
    fn start(
        mut built: BuildResult,
        document: &SceneConfig,
        first: &[Command],
        driving: Driving,
        receiver: Option<&atrium_stream::Receiver>,
    ) -> Result<Self, EngineError> {
        let (telemetry_publisher, telemetry) = newest_value(TelemetryFrame::default());
        built.scene.speaker_test = speaker_test::speaker_test(&document.assets);
        built.scene.telemetry_out = Some(telemetry_publisher);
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
        // The device opens with the layout's channels or fewer; a stepped
        // output has exactly the layout's.
        let (tap, tap_reader) =
            atrium::engine::tap::output_tap(layout_channels, Analysis::tap_frames());
        built.scene.output_tap = Some(tap);
        let clock = built.scene.clock.clone();
        let distance = built.scene.distance_model;
        let listener = Pose {
            position: built.scene.listener.position,
            yaw: built.scene.listener.yaw,
        };
        let planner = Arc::new(built.planner);
        let (output, sample_rate, device_channels, device_name) = match (driving, receiver) {
            (Driving::Device, Some(receiver)) => {
                let output = receiver::ReceiverThread::start(
                    receiver,
                    document,
                    built.scene,
                    planner.clone(),
                    command_consumer,
                )?;
                let device_name = format!("{} (AirPlay)", output.name);
                (
                    RunningOutput::Receiver { _stream: output },
                    receiver::ReceiverThread::sample_rate(receiver),
                    layout_channels,
                    device_name,
                )
            }
            (Driving::Device, None) => {
                let output = OutputThread::start(built.scene, command_consumer)?;
                let (sample_rate, device_channels) = (output.sample_rate, output.device_channels);
                let device_name = output.device_name.clone();
                (
                    RunningOutput::Device { _stream: output },
                    sample_rate,
                    device_channels,
                    device_name,
                )
            }
            (
                Driving::Stepped {
                    sample_rate,
                    block_frames,
                },
                _,
            ) => {
                let output = Box::new(SteppedOutput::new(
                    built.scene,
                    planner.clone(),
                    command_consumer,
                    sample_rate,
                ));
                let device_channels = output.channels();
                (
                    RunningOutput::Stepped {
                        output,
                        sample_rate,
                        block_frames,
                    },
                    sample_rate,
                    device_channels,
                    "stepped (no sound device)".to_owned(),
                )
            }
        };
        let analysis = Analysis::new(
            tap_reader,
            clock,
            sample_rate,
            device_channels,
            document.normalization.full_scale_db_spl(),
        );
        let device = OutputDevice {
            name: device_name,
            sample_rate,
            channels: device_channels,
            stepped: matches!(driving, Driving::Stepped { .. }),
            channel_labels: built.channel_labels,
            stages: built.pipeline_post,
        };
        Ok(Self {
            outputs: playable_outputs(layout_channels, device_channels),
            device,
            output,
            sample_rate,
            commands,
            telemetry,
            edits: Edits::new(to_audio, retired),
            analysis,
            planner,
            sounds: built.sounds,
            distance,
            layer_voices: LayerVoices::of(&built.description),
            description: built.description.into(),
            listener,
        })
    }
}

/// The sound playing from `slot`, if the scene has one there.
pub(crate) fn sound_in(
    description: &mut SceneDescription,
    slot: u16,
) -> Option<&mut SourceDescription> {
    description
        .sources
        .iter_mut()
        .find(|source| source.slot == slot)
}

/// The scene twice over: as a UI shows it, and as a scene file saves it.
/// Both change together, under one lock, so they cannot disagree.
pub(crate) struct Live {
    pub(crate) description: SceneDescription,
    /// Which layer of which sound holds each of the scene's layer voices:
    /// the one place the main thread asks which are free. Kept with the
    /// description, under its lock, and changed with it by every call that
    /// places a layer, builds a sound or takes one out.
    pub(crate) layer_voices: LayerVoices,
    /// The scene file as loaded, with every edit since.
    pub(crate) document: SceneConfig,
    /// The sounds the listener silenced, by id, so a sound built again, put
    /// back by an undo or moved to another voice by a new place stays silent.
    /// They belong to the listener, not the scene, and are never saved.
    pub(crate) muted: std::collections::BTreeSet<String>,
    /// Which parts of the render the listener is hearing: everything, unless
    /// they are listening to one alone. Theirs too, and never saved.
    pub(crate) probe: atrium_core::probe::Probe,
    /// The volume the listener set, if they set one; the scene's own until
    /// then. Kept, like the output, so a new place plays as loud.
    pub(crate) volume: Option<f32>,
    /// The output the listener chose, if they chose one.
    pub(crate) output: Option<Output>,
}

impl Live {
    /// The lowest voice no sound plays from, or `EngineError::NoFreeVoice`.
    /// The audition voice is the last, so a scene of sixteen sounds has
    /// none.
    pub(crate) fn free_voice(&self) -> Result<usize, EngineError> {
        (0..MAX_SOURCES)
            .find(|slot| {
                self.description
                    .sources
                    .iter()
                    .all(|source| source.slot as usize != *slot)
            })
            .ok_or(EngineError::NoFreeVoice)
    }

    /// Whether a copy of the sound `id` can be added: a voice is free, and
    /// so are as many layer voices as the sound's layers placed apart need.
    /// The same rule the builder applies when the copy is built
    /// (`LayerVoices::places_for`), asked without building.
    pub(crate) fn copy_fits(&self, id: &str) -> Result<(), EngineError> {
        let slot = self.slot_of(id)?;
        let copy_slot = self.free_voice()?;
        let placed: Vec<(usize, atrium_core::types::Vec3)> = self
            .description
            .sources
            .iter()
            .find(|source| source.slot == slot)
            .map(|source| {
                source
                    .layers
                    .iter()
                    .enumerate()
                    .filter_map(|(index, layer)| {
                        let offset = layer.offset?;
                        Some((
                            index,
                            atrium_core::types::Vec3::new(offset.x, offset.y, offset.z),
                        ))
                    })
                    .collect()
            })
            .unwrap_or_default();
        self.layer_voices
            .places_for(copy_slot as u16, &placed)
            .map(drop)
            .map_err(|_| EngineError::NoFreeLayerVoice)
    }

    /// The voice the sound `id` plays from, or a refusal that names the
    /// scene's sounds.
    pub(crate) fn slot_of(&self, id: &str) -> Result<u16, EngineError> {
        self.description
            .sources
            .iter()
            .find(|source| source.id == id)
            .map(|source| source.slot)
            .ok_or_else(|| {
                let known: Vec<&str> = self
                    .description
                    .sources
                    .iter()
                    .map(|source| source.id.as_str())
                    .collect();
                EngineError::Refused(if known.is_empty() {
                    format!("there is no sound `{id}`: the scene has no sounds")
                } else {
                    format!(
                        "there is no sound `{id}` in the scene; its sounds are {}",
                        known.join(", ")
                    )
                })
            })
    }

    /// The entity playing from `slot`, to record a change to it.
    pub(crate) fn entity_in(&mut self, slot: u16) -> Option<&mut Entity> {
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
pub(crate) fn build_failed(error: Box<dyn std::error::Error>) -> EngineError {
    if error.downcast_ref::<NoFreeLayerVoice>().is_some() {
        EngineError::NoFreeLayerVoice
    } else {
        EngineError::Scene(error.to_string())
    }
}

/// Whether every coordinate of `position` is a number.
pub(crate) fn finite(position: Position) -> bool {
    position.x.is_finite() && position.y.is_finite() && position.z.is_finite()
}

/// `value` rounded to steps of `1 / per_unit`.
pub(crate) fn rounded(value: f32, per_unit: f32) -> f32 {
    (value * per_unit).round() / per_unit
}

/// A poisoned lock only means another call panicked mid-push; the ring itself
/// is still consistent, so keep using it.
pub(crate) fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

/// `document` as it plays on `setup` (the scene file's own speakers with
/// none), sent to `receiver` (this computer with none): a receiver's music
/// input takes two channels, so a larger speaker layout plays as its pair.
pub(crate) fn played_on(
    document: &SceneConfig,
    setup: Option<&ListeningSetup>,
    receiver: Option<&atrium_stream::Receiver>,
) -> SceneConfig {
    let mut played = document.clone();
    if let Some(setup) = setup {
        let only_stereo = receiver.is_some_and(|receiver| !receiver::takes_surround(receiver));
        setup.apply_to(&mut played, only_stereo);
    }
    played
}
