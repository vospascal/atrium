//! The tools the server offers: each a thin translation of what an agent
//! asks onto a command, a query, the control channel or the analyser.
//!
//! A tool's arguments are a type, read with serde (an unknown or missing field
//! is `-32602`) and described with the JSON Schema `schemars` derives from
//! the same type, so what `tools/list` says is what `tools/call` reads.
//! `dispatch.rs` has the exhaustive `match`es (name, description, schema,
//! which function runs); the bodies are one file per area.

mod analysis;
mod app;
mod dispatch;
mod engine;
mod recording;

use schemars::JsonSchema;
use serde::de::DeserializeOwned;
use serde_json::{json, Value};

use super::context::{Context, ToolError, ToolOutput};

/// Every tool.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Tool {
    ListCommands,
    OpenScene,
    Execute,
    Batch,
    Query,
    InspectScene,
    Undo,
    Redo,
    Render,
    Capture,
    Analyse,
    Compare,
    Screenshot,
    UiInspect,
    UiClick,
    UiDrag,
    UiKey,
    UiType,
    UiScroll,
}

impl Tool {
    /// In the order `tools/list` gives them.
    pub(super) const ALL: [Tool; 19] = [
        Tool::ListCommands,
        Tool::OpenScene,
        Tool::Execute,
        Tool::Batch,
        Tool::Query,
        Tool::InspectScene,
        Tool::Undo,
        Tool::Redo,
        Tool::Render,
        Tool::Capture,
        Tool::Analyse,
        Tool::Compare,
        Tool::Screenshot,
        Tool::UiInspect,
        Tool::UiClick,
        Tool::UiDrag,
        Tool::UiKey,
        Tool::UiType,
        Tool::UiScroll,
    ];

    pub(super) fn from_name(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|tool| tool.name() == name)
    }

    /// Run the tool with `arguments`, as the agent gave them.
    pub(super) fn call(
        self,
        context: &mut Context,
        arguments: Value,
    ) -> Result<ToolOutput, ToolError> {
        dispatch::call(self, context, arguments)
    }
}

/// The `tools/list` result's tools: name, description and input schema.
pub(super) fn list() -> Vec<Value> {
    Tool::ALL
        .into_iter()
        .map(|tool| {
            json!({
                "name": tool.name(),
                "title": tool.title(),
                "description": tool.description(),
                "inputSchema": dispatch::schema(tool),
            })
        })
        .collect()
}

/// A tool's arguments: a type serde reads and `schemars` describes.
pub(super) trait Arguments: DeserializeOwned + JsonSchema {
    /// What serde and the schema cannot say: a limit, one field or another.
    /// A failure is `-32602`, like any arguments that do not match.
    fn check(&self) -> Result<(), String> {
        Ok(())
    }
}

/// `value` read as the arguments of a tool.
fn read<T: Arguments>(value: Value) -> Result<T, ToolError> {
    // A client may leave the arguments out of a tool that takes none.
    let value = if value.is_null() { json!({}) } else { value };
    let arguments: T = serde_json::from_value(value)
        .map_err(|error| ToolError::InvalidParams(error.to_string()))?;
    arguments.check().map_err(ToolError::InvalidParams)?;
    Ok(arguments)
}

/// The JSON Schema of `T`, as an object a client can read.
fn schema_of<T: JsonSchema>() -> Value {
    serde_json::to_value(schemars::schema_for!(T)).unwrap_or_else(|_| json!({"type": "object"}))
}

/// A tool that takes nothing.
#[derive(serde::Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct NoArguments {}

impl Arguments for NoArguments {}
