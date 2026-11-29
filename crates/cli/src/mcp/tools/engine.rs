//! The tools that drive the session: the catalog, the scene, commands,
//! queries, a script, undo.

use atrium::config::SceneConfig;
use atrium::offline::{Output, RenderSettings};
use atrium_session::{Engine, Step};
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::{json, Map, Value};

use super::Arguments;
use crate::mcp::context::{Context, ToolError, ToolOutput};

/// The most steps one `batch` may hold.
pub(in crate::mcp) const MOST_STEPS: usize = 10_000;

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub(super) struct ListCommandsArguments {
    /// Keep the commands and queries whose id or summary contains this text,
    /// in any case.
    filter: Option<String>,
}

impl Arguments for ListCommandsArguments {}

/// `list_commands`: from the catalog the session crate derives from its own
/// types. A headless server has no engine yet to ask, and the list does not
/// need one; a bridged one asks the app, which may be another build.
pub(super) fn list_commands(
    context: &mut Context,
    arguments: ListCommandsArguments,
) -> Result<ToolOutput, ToolError> {
    let mut catalog = if context.is_bridged() {
        context.call("engine.commands", Value::Null)?
    } else {
        json!({
            "commands": atrium_session::list_commands(),
            "queries": atrium_session::list_queries(),
        })
    };
    if let Some(filter) = arguments.filter.map(|filter| filter.to_lowercase()) {
        let wanted = |entry: &Value| {
            ["id", "summary"].into_iter().any(|key| {
                entry[key]
                    .as_str()
                    .is_some_and(|text| text.to_lowercase().contains(&filter))
            })
        };
        for key in ["commands", "queries"] {
            if let Some(Value::Array(entries)) = catalog.get_mut(key) {
                entries.retain(wanted);
            }
        }
    }
    Ok(ToolOutput::json(&catalog))
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub(super) struct OpenSceneArguments {
    /// The scene file, such as `scenes/frog.yaml`. Relative paths are
    /// relative to the server's working directory, where the scene's own
    /// `assets/` and `environments/` are looked for.
    path: String,
    /// Hear the scene binaurally on two channels, whatever speakers it names.
    /// Default false.
    headphones: Option<bool>,
    /// The session seed every choice follows from. Default: the scene's own
    /// `seed:`, else 1.
    seed: Option<u64>,
}

impl Arguments for OpenSceneArguments {}

/// `open_scene`: build the scene as `atrium-cli run` does, and keep it.
pub(super) fn open_scene(
    context: &mut Context,
    arguments: OpenSceneArguments,
) -> Result<ToolOutput, ToolError> {
    if context.is_bridged() {
        return Err(ToolError::failed(
            "`open_scene` needs a headless session: the app or player this server is bridged to \
             owns its scene. Start the server without --connect to open scenes here",
        ));
    }
    // Checked as given, and loaded as given, as `atrium-cli run` loads it.
    context.roots().read_path(&arguments.path)?;
    let settings = RenderSettings {
        output: if arguments.headphones.unwrap_or(false) {
            Output::Headphones
        } else {
            Output::Scene
        },
        seed: arguments.seed,
        ..RenderSettings::default()
    };
    let config = SceneConfig::load(&arguments.path)
        .map_err(|error| ToolError::failed(format!("{}: {error}", arguments.path)))?;
    let (config, _facts) = settings.prepare_scene(config).map_err(ToolError::failed)?;
    let engine = Engine::stepped(config, settings.sample_rate, settings.block_frames)?;
    context.open(engine);
    let description = context.call(
        "engine.query",
        json!({"query": {"query": "scene.describe"}}),
    )?;
    Ok(ToolOutput::json(&description))
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub(super) struct ExecuteArguments {
    /// The command's id, such as `sound.level`.
    command: String,
    /// The command's parameters, an object; left out for a command that takes
    /// none.
    params: Option<Value>,
    /// A drag's name: commands with the same gesture are one undo step.
    gesture: Option<String>,
}

impl Arguments for ExecuteArguments {}

/// `execute`: one command, held to the roots here as well as by the session.
pub(super) fn execute(
    context: &mut Context,
    arguments: ExecuteArguments,
) -> Result<ToolOutput, ToolError> {
    let command = command_json(&arguments.command, arguments.params);
    let Step::Command(read) = Step::from_json(command.clone()).map_err(ToolError::failed)? else {
        return Err(ToolError::failed("`command` names a command, not a query"));
    };
    context.roots().check(&read)?;
    let outcome = match arguments.gesture {
        Some(gesture) => context.call(
            "engine.execute_merged",
            json!({"command": command, "gesture": gesture}),
        )?,
        None => context.call("engine.execute", json!({"command": command}))?,
    };
    Ok(ToolOutput::json(&outcome))
}

/// `{"command": id, "params": …}`, as a step is written.
fn command_json(id: &str, params: Option<Value>) -> Value {
    let mut step = Map::new();
    step.insert("command".into(), json!(id));
    if let Some(params) = params {
        step.insert("params".into(), params);
    }
    Value::Object(step)
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub(super) struct BatchArguments {
    /// The steps, each `{"command": id, "params": {...}}`,
    /// `{"query": id, "params": {...}}` or `{"advance": seconds}`.
    #[schemars(length(min = 1, max = 10000))]
    steps: Vec<Value>,
}

impl Arguments for BatchArguments {
    fn check(&self) -> Result<(), String> {
        match self.steps.len() {
            0 => Err("steps is empty".into()),
            count if count > MOST_STEPS => Err(format!(
                "steps has {count} entries; a batch holds at most {MOST_STEPS}, and none was run"
            )),
            _ => Ok(()),
        }
    }
}

/// A failure at step `place` (from 1) before anything was run.
fn misread(place: usize, reason: impl ToString) -> ToolError {
    ToolError::Failed(json!({"error": reason.to_string(), "step": place}).to_string())
}

/// `batch`: every step is read, and held to the roots, before the first is
/// taken; then the session's script takes them.
pub(super) fn batch(
    context: &mut Context,
    arguments: BatchArguments,
) -> Result<ToolOutput, ToolError> {
    for (index, step) in arguments.steps.iter().enumerate() {
        let place = index + 1;
        match Step::from_json(step.clone()).map_err(|reason| misread(place, reason))? {
            Step::Command(command) => context
                .roots()
                .check(&command)
                .map_err(|error| misread(place, error))?,
            Step::Advance { .. } if context.is_bridged() => {
                return Err(misread(
                    place,
                    "a bridged session plays in real time and cannot be advanced: only a \
                     headless session has `advance`",
                ));
            }
            Step::Advance { .. } | Step::Query(_) => {}
        }
    }
    let results = context.call("engine.script", json!({"steps": arguments.steps}))?;
    Ok(ToolOutput::json(&json!({"results": results})))
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub(super) struct QueryArguments {
    /// The query's id, such as `scene.describe`.
    query: String,
    /// The query's parameters, an object; left out for a query that takes
    /// none.
    params: Option<Value>,
}

impl Arguments for QueryArguments {}

/// `query`: one read-only query.
pub(super) fn query(
    context: &mut Context,
    arguments: QueryArguments,
) -> Result<ToolOutput, ToolError> {
    let mut query = Map::new();
    query.insert("query".into(), json!(arguments.query));
    if let Some(params) = arguments.params {
        query.insert("params".into(), params);
    }
    let answer = context.call("engine.query", json!({"query": Value::Object(query)}))?;
    Ok(ToolOutput::json(&answer))
}

/// `inspect_scene`: the description, the history and the unsaved state, in one
/// script so that they are of one moment.
pub(super) fn inspect_scene(context: &mut Context) -> Result<ToolOutput, ToolError> {
    let results = context.call(
        "engine.script",
        json!({"steps": [
            {"query": "scene.describe"},
            {"query": "edit.history", "params": {"document": "scene"}},
            {"query": "scene.unsaved"},
        ]}),
    )?;
    Ok(ToolOutput::json(&json!({
        "scene": results[0],
        "history": results[1],
        "unsaved": results[2],
    })))
}

/// Which way along the scene's history.
pub(super) enum Travel {
    Undo,
    Redo,
}

/// `undo` and `redo`: the scene's document, not the lab's.
pub(super) fn travel(context: &mut Context, way: Travel) -> Result<ToolOutput, ToolError> {
    let id = match way {
        Travel::Undo => "edit.undo",
        Travel::Redo => "edit.redo",
    };
    let command = command_json(id, Some(json!({"document": "scene"})));
    let outcome = context.call("engine.execute", json!({"command": command}))?;
    Ok(ToolOutput::json(&outcome))
}
