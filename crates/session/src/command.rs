//! Every action on a session, as plain data.
//!
//! One enum, one variant per action, each carrying its own named parameters.
//! The Kotlin app gets it as a sealed class and calls `Engine::execute`; the
//! command line and agents send the same thing as JSON:
//!
//! ```json
//! {"command": "sound.level", "params": {"sound": "frog", "level_db": 50.0}}
//! {"command": "transport.pause", "params": {"paused": true}}
//! ```
//!
//! Sounds are named by their `id` (`SourceDescription::id`, the scene file's
//! key), never by their voice, which changes when a place is set or an edit is
//! undone. What each variant does, how it is named in an undo list and
//! whether it can be undone is decided in one place, `commands/dispatch.rs`.
//! The JSON Schema of every command comes from this same definition
//! (`catalog.rs`), so what an agent is told cannot drift from what is read.

use crate::api::Probe;
use crate::api::{Position, SceneKind, Weather};
use crate::engine::lab::records::{LabCandidate, LabFader, LabPassage};
use crate::head_tracking::HeadTracker;
use crate::listening_setup::{ListeningSetup, SpeakerChannel};
use crate::output::Output;

/// Every action on a session. Dotted lower case ids, `<area>.<thing>`, are
/// the names the JSON form uses.
///
/// A variant is named for its id, except where that would be the name of a
/// record (`SceneKindSet`, `LabFaderSet`, `LabSettingSet`): the Kotlin sealed
/// class would then hold a class that shadows the type its own fields, or its
/// callers, need.
#[derive(
    Debug,
    Clone,
    PartialEq,
    serde::Serialize,
    serde::Deserialize,
    schemars::JsonSchema,
    uniffi::Enum,
)]
#[serde(tag = "command", content = "params")]
pub enum Command {
    /// Pause the scene, or play it on: its clock, the plan and the weather
    /// stop where they are and resume from there, faded so nothing clicks.
    #[serde(rename = "transport.pause")]
    TransportPause { paused: bool },
    /// Move the scene to `seconds`, as a playhead is dragged along its
    /// timeline: every sound and the weather are as they would be there.
    #[serde(rename = "transport.seek")]
    TransportSeek { seconds: f32 },
    /// Bring the loops `sounds` onto the playhead of the loop `anchor`, to
    /// the sample. Nothing is saved: it is where the sounds play.
    #[serde(rename = "transport.play_in_step")]
    TransportPlayInStep { anchor: String, sounds: Vec<String> },

    /// Make the scene a nature scene or a listening session.
    #[serde(rename = "scene.kind")]
    SceneKindSet { kind: SceneKind },
    /// Play the scene in `place`, an environment file, or with `None` in the
    /// dry space. The scene is built again there, which takes a moment.
    #[serde(rename = "scene.place")]
    ScenePlace { place: Option<String> },
    /// Let `weather` move the conditions from now on, and keep it with the
    /// scene.
    #[serde(rename = "scene.weather")]
    SceneWeather { weather: Weather },
    /// Let the weather run `speed` times as fast as the scene.
    #[serde(rename = "scene.weather_speed")]
    SceneWeatherSpeed { speed: f32 },
    /// Set the air sound travels through: `temperature_c` in °C and relative
    /// `humidity_pct`; the scene file keeps them as its own.
    #[serde(rename = "scene.atmosphere")]
    SceneAtmosphere {
        temperature_c: f32,
        humidity_pct: f32,
    },
    /// Write the scene to `path` under `title`.
    #[serde(rename = "scene.save")]
    SceneSave { path: String, title: String },

    /// Add a sound made from the preset file `preset`, at `position` or else
    /// just ahead of the listener. `Outcome::created` is its id.
    #[serde(rename = "sound.add")]
    SoundAdd {
        preset: String,
        position: Option<Position>,
    },
    /// Add a copy of `sound`, at `position` or else a metre east of it.
    /// `Outcome::created` is the copy's id.
    #[serde(rename = "sound.duplicate")]
    SoundDuplicate {
        sound: String,
        position: Option<Position>,
    },
    /// Show `sound` as `name`, in `color` (`#rrggbb`) and under `group`.
    #[serde(rename = "sound.identity")]
    SoundIdentity {
        sound: String,
        name: String,
        color: Option<String>,
        group: Option<String>,
    },
    /// Take `sound` out of the scene.
    #[serde(rename = "sound.remove")]
    SoundRemove { sound: String },
    /// Silence `sound`, or let it sound again. The listener's own, like the
    /// volume: not saved, not undone.
    #[serde(rename = "sound.mute")]
    SoundMute { sound: String, muted: bool },

    /// Set the level of `sound`, in dB SPL at its reference distance.
    #[serde(rename = "sound.level")]
    SoundLevel { sound: String, level_db: f32 },
    /// Move `sound` to `position`.
    #[serde(rename = "sound.position")]
    SoundPosition { sound: String, position: Position },
    /// Change how `sound` radiates: `width` degrees wide, `behind` dB heard
    /// straight behind it.
    #[serde(rename = "sound.beam")]
    SoundBeam {
        sound: String,
        width: f32,
        behind: f32,
    },
    /// Make `sound` sound `size` wide, from 0 (a point) to 1 (all around).
    #[serde(rename = "sound.size")]
    SoundSize { sound: String, size: f32 },
    /// Make the ambient `sound` arrive from an arc `degrees` wide.
    #[serde(rename = "sound.arc")]
    SoundArc { sound: String, degrees: f32 },
    /// Make `sound` ambient, heard everywhere, or a point again.
    #[serde(rename = "sound.ambient")]
    SoundAmbient { sound: String, ambient: bool },
    /// Turn `sound` to face along `facing`, a direction over the ground.
    #[serde(rename = "sound.facing")]
    SoundFacing { sound: String, facing: Position },

    /// Mix the layer `layer` of `sound`: `level_db` against the layer as its
    /// generator makes it, heard alone with `solo`, left out with `mute`.
    #[serde(rename = "layer.mix")]
    LayerMix {
        sound: String,
        layer: String,
        level_db: f32,
        solo: bool,
        mute: bool,
    },
    /// Place the layer `layer` of `sound` `place` metres from the sound, or
    /// with `None` take it back to the sound.
    #[serde(rename = "layer.place")]
    LayerPlace {
        sound: String,
        layer: String,
        place: Option<Position>,
    },
    /// Draw the layer `layer` of `sound` in `color` (`#rrggbb`), or with
    /// `None` in the colour its sound's turns to.
    #[serde(rename = "layer.color")]
    LayerColor {
        sound: String,
        layer: String,
        color: Option<String>,
    },

    /// Let `sound` rest between `shortest` and `longest` seconds between
    /// takes; both 0 plays all the time.
    #[serde(rename = "sound.gap")]
    SoundGap {
        sound: String,
        shortest: f32,
        longest: f32,
    },
    /// Let `sound` utter one take `fewest` to `most` times running.
    #[serde(rename = "sound.bout")]
    SoundBout {
        sound: String,
        fewest: u32,
        most: u32,
    },
    /// Choose the take named `take` of `sound` with `chance` next to its
    /// others; 0 is never.
    #[serde(rename = "take.chance")]
    TakeChance {
        sound: String,
        take: String,
        chance: f32,
    },

    /// Move the listener to `position`.
    #[serde(rename = "listener.position")]
    ListenerPosition { position: Position },
    /// Turn the listener to face along `facing`, a direction over the ground.
    #[serde(rename = "listener.facing")]
    ListenerFacing { facing: Position },
    /// Let `tracker` steer the listener, or with `None` stop.
    #[serde(rename = "listener.head_tracker")]
    ListenerHeadTracker { tracker: Option<HeadTracker> },
    /// Turn the listener's head `yaw_degrees` from the way its body faces,
    /// as a head tracker does: positive to the left, as the listener's
    /// heading grows (a tracker's own report has a left turn negative). The
    /// body does not turn and nothing is saved; the next head turn, or a
    /// tracker, replaces it. `f64`, because a steady turn run for minutes
    /// reaches angles an `f32` cannot hold to the precision the ears hear.
    #[serde(rename = "listener.head")]
    ListenerHead { yaw_degrees: f64 },
    /// Take the way the head faces now as straight ahead: the tracker steering
    /// the listener turns from here, so the scene faces the listener the way
    /// it does with no head turn. Refused with no tracker running, or before
    /// it has sent a head turn. Nothing is saved.
    #[serde(rename = "listener.head_centre")]
    ListenerHeadCentre,

    /// Switch to `output`, one of `Engine::outputs`.
    #[serde(rename = "output.select")]
    OutputSelect { output: Output },
    /// Set the master volume, 0 to 1.
    #[serde(rename = "output.volume")]
    OutputVolume { volume: f32 },
    /// Say how loud this device plays digital full scale, in dB SPL where
    /// the listener sits, with the computer's own volume at its top: about
    /// 80 for a laptop's speakers, 100 for headphones. The output is raised
    /// by the scene's full scale less this, so the scene's calibrated levels
    /// are heard at their level, and held under full scale where the device
    /// cannot play them. `None` takes it away. The device's, like the
    /// volume: not saved, not undone, and kept from scene to scene only by
    /// whoever sends it again.
    #[serde(rename = "output.calibration")]
    OutputCalibration { full_scale_db_spl: Option<f32> },
    /// Let only the parts of the render `probe` names reach the output.
    #[serde(rename = "output.probe")]
    OutputProbe { probe: Probe },
    /// Play every scene on the listener's `setup` (headphones, or speakers
    /// where they stand in the room, by its renderer; `None`: the scene
    /// file's own speakers) and send it to the receiver `play_on` names
    /// (`None`: this computer). A music input takes two channels, so a
    /// larger layout plays as its stereo pair; a paired video input takes
    /// the setup's layout. The scene is built again, as for a new place; a
    /// receiver's own volume is left as it is. A receiver that does not
    /// answer is refused and what played plays on. The listener's, like the
    /// volume: not saved in the scene, not undone.
    #[serde(rename = "output.listen")]
    OutputListen {
        setup: Option<ListeningSetup>,
        play_on: Option<String>,
    },
    /// Play the test sound from one speaker alone, to hear that it is where
    /// the setup says: a short bird call, or a soft low pulse from the
    /// subwoofer, the scene ducked meanwhile. Heard while paused too.
    #[serde(rename = "output.test_speaker")]
    OutputTestSpeaker { channel: SpeakerChannel },

    /// Play the preset file `preset` just ahead of the listener to hear it
    /// before placing it, or with `None` stop.
    #[serde(rename = "audition.preset")]
    AuditionPreset { preset: Option<String> },
    /// Play the take named `take` of `sound` once, on its own, or with `None`
    /// stop.
    #[serde(rename = "audition.take")]
    AuditionTake { sound: String, take: Option<String> },

    /// Open the recording `file` as the lab's reference.
    #[serde(rename = "lab.open_recording")]
    LabOpenRecording { file: String },
    /// Run the working generator from `seed`, offline.
    #[serde(rename = "lab.generator_run")]
    LabGeneratorRun { seed: u32 },
    /// Mark `passage` and loop it.
    #[serde(rename = "lab.mark_passage")]
    LabMarkPassage { passage: LabPassage },
    /// Play the passage, the rest of the scene muted, or pause it.
    #[serde(rename = "lab.play")]
    LabPlay { playing: bool },
    /// Repeat the passage, or play it once.
    #[serde(rename = "lab.looping")]
    LabLooping { looping: bool },
    /// Start the passage again from its cues, playing.
    #[serde(rename = "lab.replay")]
    LabReplay,
    /// Hear `candidate`, over a short fade.
    #[serde(rename = "lab.hear")]
    LabHear { candidate: LabCandidate },
    /// Set one strip of the working generator's mixer. The lab's own undo
    /// covers it.
    #[serde(rename = "lab.fader")]
    LabFaderSet { fader: LabFader },
    /// Set the working generator's setting `name` to `value`.
    #[serde(rename = "lab.setting")]
    LabSettingSet { name: String, value: f32 },
    /// Let the generator run on over the rest of the recording, or loop the
    /// marked passage again.
    #[serde(rename = "lab.run_freely")]
    LabRunFreely { run_freely: bool },
    /// Measure every candidate alone and trim the generators to the
    /// reference.
    #[serde(rename = "lab.match_levels")]
    LabMatchLevels,
    /// Keep the trims through edits, or drop a trim an edit makes stale.
    #[serde(rename = "lab.hold_level_match")]
    LabHoldLevelMatch { hold: bool },
    /// Pin `text` to the moment heard now.
    #[serde(rename = "lab.pin_note")]
    LabPinNote { text: String },
    /// What this round listens for.
    #[serde(rename = "lab.question")]
    LabQuestion { question: String },
    /// The round's verdict, in the listener's own words.
    #[serde(rename = "lab.verdict")]
    LabVerdict { verdict: String },
    /// Save the session so it can be reopened.
    #[serde(rename = "lab.save")]
    LabSave,
    /// Open the saved session again.
    #[serde(rename = "lab.reopen")]
    LabReopen,

    /// Take `document` back one step.
    #[serde(rename = "edit.undo")]
    EditUndo { document: Document },
    /// Take again the last step of `document` that was undone.
    #[serde(rename = "edit.redo")]
    EditRedo { document: Document },

    /// Does some of what a command does and then panics, so a test can see
    /// that a panic leaves the scene and what is heard as they were.
    #[cfg(test)]
    #[serde(rename = "test.panic")]
    TestPanic { sound: String, level_db: f32 },
}

/// A document with a history of its own, as two files open in an editor have.
#[derive(
    Debug,
    Clone,
    Copy,
    PartialEq,
    Eq,
    serde::Serialize,
    serde::Deserialize,
    schemars::JsonSchema,
    uniffi::Enum,
)]
#[serde(rename_all = "snake_case")]
pub enum Document {
    /// The scene: its sounds, place, weather, air and listener.
    Scene,
    /// The generator lab's session: its mixer.
    Lab,
}

/// What a command did.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, uniffi::Record)]
pub struct Outcome {
    /// Whether the command changed its document, or, for an undo or redo,
    /// moved it. Always false for what is never in a document: pausing, a
    /// mute, the volume, saving.
    pub changed: bool,
    /// The undo step it was recorded in, or joined (`Engine::execute_merged`);
    /// for an undo or redo the step that was taken back or taken again.
    pub step: Option<String>,
    /// The id of the sound a command created.
    pub created: Option<String>,
}
