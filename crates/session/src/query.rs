//! Everything a session can be asked, as plain data: the JSON index of the
//! read-only methods of [`Engine`].
//!
//! Kotlin calls the typed methods (`Engine::scene`, `Engine::latest_telemetry`
//! and the rest); the command line and agents send a [`Query`] and get the
//! same record back as JSON:
//!
//! ```json
//! {"query": "scene.describe"}
//! {"query": "transport.planned", "params": {"seconds": 30.0}}
//! ```
//!
//! A query id is never a command's id, so an id names one thing. Where a
//! query reads what a command sets, it is named for the thing (`weather.speed`
//! next to the command `scene.weather_speed`).

use serde::Serialize;
use serde_json::Value;

use crate::api::{EngineError, Position};
use crate::command::{Command, Document};
use crate::engine::Engine;

/// Every read-only question about a session. Dotted lower case ids,
/// `<area>.<thing>`, are the names the JSON form uses; a variant is named
/// for the method it calls.
#[derive(Debug, Clone, PartialEq, Serialize, serde::Deserialize, schemars::JsonSchema)]
#[serde(tag = "query", content = "params")]
pub enum Query {
    /// The scene as it is now: its sounds with every level and place set
    /// since, the listener, the room's loudspeakers.
    #[serde(rename = "scene.describe")]
    SceneDescribe,
    /// Whether the scene differs from the version last saved or loaded.
    #[serde(rename = "scene.unsaved")]
    SceneUnsaved,
    /// The steps of `document` that can be undone and redone, by name.
    #[serde(rename = "edit.history")]
    EditHistory { document: Document },
    /// The outputs the scene can play on.
    #[serde(rename = "output.list")]
    OutputList,
    /// Which parts of the render reach the output now.
    #[serde(rename = "output.heard")]
    OutputHeard,
    /// The output itself: the sound device's name, its rate and channels, and
    /// whether this session is stepped by hand with no device.
    #[serde(rename = "output.device")]
    OutputDevice,
    /// The newest telemetry: each sound's place, gain, take and level, each
    /// output channel's peak, and the scene time of the frame. It is the
    /// current frame however long since it was last asked; nothing until the
    /// first frame has been rendered.
    #[serde(rename = "telemetry.latest")]
    TelemetryLatest,
    /// Whether the scene is paused.
    #[serde(rename = "transport.paused")]
    TransportPaused,
    /// Seconds into the scene, as a timeline's playhead shows.
    #[serde(rename = "transport.time")]
    TransportTime,
    /// The takes the plan has decided for the next `seconds`, at most a
    /// minute ahead, by the sound that will utter them.
    #[serde(rename = "transport.planned")]
    TransportPlanned { seconds: f32 },
    /// The scene's weather: its story and the band of each condition.
    /// Nothing for a listening session.
    #[serde(rename = "weather.describe")]
    WeatherDescribe,
    /// The conditions from `from` to `to` seconds around now (negative is
    /// the past), at `steps` evenly spaced moments.
    #[serde(rename = "weather.conditions")]
    WeatherConditions { from: f32, to: f32, steps: u32 },
    /// How many times as fast as the scene the weather runs.
    #[serde(rename = "weather.speed")]
    WeatherSpeed,
    /// How loud the scene is over the ground between `from` and `to`, on
    /// `columns` by `rows` points: all its sounds that are not silenced, or
    /// only the sound `only`.
    #[serde(rename = "loudness.map")]
    LoudnessMap {
        from: Position,
        to: Position,
        columns: u32,
        rows: u32,
        only: Option<String>,
    },
    /// The columns of what was heard, measured since the last time they
    /// were asked, oldest first.
    #[serde(rename = "analysis.columns")]
    AnalysisColumns,
    /// How to read the analysis columns: the spectrum's range and rows, and
    /// the time a column covers.
    #[serde(rename = "analysis.scale")]
    AnalysisScale,
    /// Whether `command` can run now, and if not, why: `{"enabled": true}`, or
    /// `{"enabled": false, "reason": …}` with the text `execute` would refuse
    /// with. Nothing is run and nothing changes.
    #[serde(rename = "command.check")]
    CommandCheck { command: Box<Command> },
    /// The generator lab as it is now.
    #[serde(rename = "lab.state")]
    LabState,
    /// The lab's reference recording, with its waveform; nothing until one is
    /// open.
    #[serde(rename = "lab.recording")]
    LabRecording,
    /// The lab's last seeded run of the working generator, with its waveform
    /// and moves; nothing until one is made.
    #[serde(rename = "lab.run")]
    LabRun,
}

impl Engine {
    /// Answer `query` as JSON: what the typed method it names returns, in the
    /// record's own field names. Rust only; the app calls the typed methods.
    /// A query that asks about a sound the scene does not have is refused.
    pub fn query(&self, query: Query) -> Result<Value, EngineError> {
        match query {
            Query::SceneDescribe => answer(self.scene()),
            Query::SceneUnsaved => answer(self.unsaved()),
            Query::EditHistory { document } => answer(self.history(document)),
            Query::OutputList => answer(self.outputs()),
            Query::OutputHeard => answer(self.probe()),
            Query::OutputDevice => answer(self.output_device()),
            Query::TelemetryLatest => answer(self.latest_telemetry()),
            Query::TransportPaused => answer(self.paused()),
            Query::TransportTime => answer(self.scene_time()),
            Query::TransportPlanned { seconds } => answer(self.planned(seconds)),
            Query::WeatherDescribe => answer(self.weather()),
            Query::WeatherConditions { from, to, steps } => {
                answer(self.conditions(from, to, steps))
            }
            Query::WeatherSpeed => answer(self.weather_speed()),
            Query::LoudnessMap {
                from,
                to,
                columns,
                rows,
                only,
            } => answer(self.loudness(from, to, columns, rows, only)?),
            Query::AnalysisColumns => answer(self.analysis()),
            Query::AnalysisScale => answer(self.analysis_scale()),
            Query::CommandCheck { command } => answer(self.check(&command)),
            Query::LabState => answer(self.lab_state()),
            Query::LabRecording => answer(self.lab_recording()),
            Query::LabRun => answer(self.lab_run()),
        }
    }
}

/// `value` as JSON.
fn answer(value: impl Serialize) -> Result<Value, EngineError> {
    serde_json::to_value(value).map_err(|error| EngineError::Internal(error.to_string()))
}
