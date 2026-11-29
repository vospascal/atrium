//! What each method of the control channel does: the one `match` from a
//! method's name to the session call it makes, each call in its own function.

use std::sync::atomic::AtomicBool;
use std::sync::Arc;
use std::time::Duration;

use serde_json::{json, Map, Value};

use super::roots::Roots;
use super::Limits;
use super::{advance, capture};
use crate::api::EngineError;
use crate::catalog::{list_commands, list_queries};
use crate::engine::{lock, Engine};
use crate::step::Step;

/// Why a request failed: words for the reply's `error`, and any fields to
/// send beside it (a failed script says which `step`, from 1, and the
/// `results` of those taken before it).
#[derive(Debug, Clone, PartialEq)]
pub struct RequestFailure {
    pub message: String,
    pub extra: Map<String, Value>,
}

impl std::fmt::Display for RequestFailure {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(&self.message)
    }
}

impl std::error::Error for RequestFailure {}

impl RequestFailure {
    pub(super) fn new(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
            extra: Map::new(),
        }
    }

    fn with(mut self, key: &str, value: Value) -> Self {
        self.extra.insert(key.to_owned(), value);
        self
    }
}

impl From<EngineError> for RequestFailure {
    fn from(error: EngineError) -> Self {
        Self::new(error.to_string())
    }
}

impl From<crate::ui_control::UiError> for RequestFailure {
    fn from(error: crate::ui_control::UiError) -> Self {
        Self::new(error.to_string())
    }
}

impl From<String> for RequestFailure {
    fn from(message: String) -> Self {
        Self::new(message)
    }
}

/// Every method, for the reply to one that is not.
const METHODS: &str = "engine.execute, engine.execute_merged, engine.check, engine.script, \
                       engine.query, engine.commands, capture, ui.*";

/// How long `method` may take: the standard time, and for a capture its own
/// length on top, since it cannot answer sooner.
pub(super) fn allowed_time(method: &str, params: &Value, limits: &Limits) -> Duration {
    let recording = match method {
        "capture" => params
            .get("seconds")
            .and_then(Value::as_f64)
            .filter(|seconds| seconds.is_finite() && *seconds > 0.0)
            .map_or(0.0, |seconds| seconds.min(capture::MOST_SECONDS)),
        _ => 0.0,
    };
    limits.request + Duration::from_secs_f64(recording)
}

/// Do what `method` asks of `engine`. `stopped` is set when the request has
/// run out of time, for the calls that can notice.
pub(super) fn call(
    engine: &Arc<Engine>,
    roots: &Roots,
    method: &str,
    params: Value,
    stopped: &AtomicBool,
) -> Result<Value, RequestFailure> {
    match method {
        "engine.execute" => execute(engine, roots, &params, false),
        "engine.execute_merged" => execute(engine, roots, &params, true),
        "engine.check" => check(engine, roots, &params),
        "engine.script" => script(engine, roots, &params, stopped),
        "engine.query" => query(engine, &params),
        "engine.commands" => Ok(commands()),
        "capture" => capture::capture(engine, roots, &params, stopped),
        method if method.starts_with("ui.") => ui(engine, roots, method, params),
        other => Err(RequestFailure::new(format!(
            "there is no method `{other}`; the methods are {METHODS}"
        ))),
    }
}

/// `params` as an object: absent or `null` is none.
fn fields(params: &Value) -> Result<&Map<String, Value>, RequestFailure> {
    static NONE: std::sync::OnceLock<Map<String, Value>> = std::sync::OnceLock::new();
    match params {
        Value::Object(fields) => Ok(fields),
        Value::Null => Ok(NONE.get_or_init(Map::new)),
        _ => Err(RequestFailure::new("params is a JSON object")),
    }
}

/// The field `name` of `params`, which the method needs.
fn required<'a>(params: &'a Value, name: &str) -> Result<&'a Value, RequestFailure> {
    fields(params)?
        .get(name)
        .ok_or_else(|| RequestFailure::new(format!("params needs `{name}`")))
}

fn to_value(value: impl serde::Serialize) -> Result<Value, RequestFailure> {
    serde_json::to_value(value).map_err(|error| RequestFailure::new(error.to_string()))
}

/// `engine.execute {command}` and `engine.execute_merged {command, gesture}`.
fn execute(
    engine: &Engine,
    roots: &Roots,
    params: &Value,
    merged: bool,
) -> Result<Value, RequestFailure> {
    let command = match Step::from_json(required(params, "command")?.clone())? {
        Step::Command(command) => command,
        _ => {
            return Err(RequestFailure::new(
                "`command` is a command: {\"command\": id, \"params\": …}",
            ))
        }
    };
    roots.check(&command)?;
    let outcome = if merged {
        let gesture = required(params, "gesture")?
            .as_str()
            .ok_or_else(|| RequestFailure::new("`gesture` is a name"))?;
        engine.execute_merged(command, gesture.to_owned())?
    } else {
        engine.execute(command)?
    };
    to_value(outcome)
}

/// `engine.check {command}`: whether the command can run now, and if not
/// why, as `engine.execute` of it would answer: a file outside the roots is
/// refused here as it is there. Nothing is run.
fn check(engine: &Engine, roots: &Roots, params: &Value) -> Result<Value, RequestFailure> {
    let command = match Step::from_json(required(params, "command")?.clone())? {
        Step::Command(command) => command,
        _ => {
            return Err(RequestFailure::new(
                "`command` is a command: {\"command\": id, \"params\": …}",
            ))
        }
    };
    let availability = match roots.check(&command) {
        Ok(()) => engine.check(&command),
        Err(refused) => crate::api::Availability {
            enabled: false,
            reason: Some(refused.to_string()),
        },
    };
    to_value(availability)
}

/// `engine.query {query}`.
fn query(engine: &Engine, params: &Value) -> Result<Value, RequestFailure> {
    let query = match Step::from_json(required(params, "query")?.clone())? {
        Step::Query(query) => query,
        _ => {
            return Err(RequestFailure::new(
                "`query` is a query: {\"query\": id, \"params\": …}",
            ))
        }
    };
    Ok(engine.query(query)?)
}

/// `engine.commands`: every command and query, with its documentation and the
/// JSON Schema of its parameters.
fn commands() -> Value {
    json!({
        "commands": list_commands(),
        "queries": list_queries(),
    })
}

/// `engine.script {steps}`: the steps in order, each read before the first
/// is taken, stopping at the first that fails.
fn script(
    engine: &Engine,
    roots: &Roots,
    params: &Value,
    stopped: &AtomicBool,
) -> Result<Value, RequestFailure> {
    let texts = required(params, "steps")?
        .as_array()
        .ok_or_else(|| RequestFailure::new("`steps` is a list of steps"))?;
    let mut steps = Vec::with_capacity(texts.len());
    for (index, text) in texts.iter().enumerate() {
        let place = index + 1;
        let misread = |reason: String| {
            RequestFailure::new(format!("step {place}: {reason}")).with("step", json!(place))
        };
        let step = Step::from_json(text.clone()).map_err(misread)?;
        match &step {
            Step::Advance { .. } if !engine.is_stepped() => {
                return Err(misread(
                    "this session plays on the sound device in real time, which cannot be \
                     advanced: there is no `advance`"
                        .into(),
                ));
            }
            Step::Command(command) => {
                roots
                    .check(command)
                    .map_err(|error| misread(error.to_string()))?;
            }
            _ => {}
        }
        steps.push(step);
    }
    let mut results = Vec::with_capacity(steps.len());
    for (index, step) in steps.into_iter().enumerate() {
        let place = index + 1;
        let result = match step {
            Step::Command(command) => engine
                .execute(command)
                .map_err(RequestFailure::from)
                .and_then(to_value),
            Step::Query(query) => engine.query(query).map_err(RequestFailure::from),
            Step::Advance { seconds } => {
                let (sample_rate, _) = engine.output_format();
                let frames = if seconds == 0.0 {
                    Ok(0)
                } else {
                    advance::frames_in(seconds, sample_rate)
                };
                frames.and_then(|frames| {
                    advance::advance(engine, frames, stopped)?;
                    Ok(json!({"advanced_seconds": seconds, "frames": frames}))
                })
            }
        };
        match result {
            Ok(result) => results.push(result),
            Err(failed) => {
                return Err(
                    RequestFailure::new(format!("step {place}: {}", failed.message))
                        .with("step", json!(place))
                        .with("results", Value::Array(results)),
                );
            }
        }
    }
    Ok(Value::Array(results))
}

/// `ui.*`: the app's handler. A `path` the request names is checked against the
/// write root first, and the roots go with the request so the app can choose
/// a default inside them.
fn ui(
    engine: &Engine,
    roots: &Roots,
    method: &str,
    params: Value,
) -> Result<Value, RequestFailure> {
    let handler = lock(&engine.ui_control)
        .clone()
        .ok_or_else(|| RequestFailure::new("no UI is attached"))?;
    let mut fields = fields(&params)?.clone();
    if let Some(path) = fields.get("path") {
        let path = path
            .as_str()
            .ok_or_else(|| RequestFailure::new("`path` is a file name"))?;
        let resolved = roots.write_path(path)?;
        fields.insert("path".into(), json!(resolved.to_string_lossy()));
    }
    fields.insert(
        "read_root".into(),
        json!(roots.read_root().to_string_lossy()),
    );
    fields.insert(
        "write_root".into(),
        json!(roots.write_root().to_string_lossy()),
    );
    let answer = handler.handle(method.to_owned(), Value::Object(fields).to_string())?;
    serde_json::from_str(&answer)
        .map_err(|error| RequestFailure::new(format!("the UI's answer is not JSON: {error}")))
}
