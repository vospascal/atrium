//! The tools: each a command with one implementation, written against `World` and reached from the
//! window's control channel, from a headless world and from MCP.
//!
//! A tool's arguments are a type serde reads (an unknown field is an error, so no argument is accepted
//! that the schema does not list) and a JSON Schema written beside it; `dispatch.rs` is the one
//! exhaustive `match` (name, description, schema, which function runs), and the bodies are one file
//! each. The tests hold every schema to its example.

mod bench;
mod choose;
mod dispatch;
mod drag;
mod erase_way;
mod map;
mod paint;
mod pointer;
mod probe;
mod screenshot;
mod sound;
mod spawn;
mod start;
mod stats;
mod storm;
mod view;
mod way;
mod world_state;

use serde::de::DeserializeOwned;
use serde_json::{json, Value};

use super::roots::Roots;
use super::world::World;

/// Every tool.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tool {
    View,
    Screenshot,
    Probe,
    Pointer,
    World,
    Map,
    Paint,
    Undo,
    Way,
    EraseWay,
    Storm,
    Start,
    Choose,
    Drag,
    Stats,
    Spawn,
    Sound,
    Bench,
}

impl Tool {
    /// In the order `tools/list` gives them.
    pub const ALL: [Tool; 18] = [
        Tool::View,
        Tool::Screenshot,
        Tool::Probe,
        Tool::Pointer,
        Tool::World,
        Tool::Map,
        Tool::Paint,
        Tool::Undo,
        Tool::Way,
        Tool::EraseWay,
        Tool::Storm,
        Tool::Start,
        Tool::Choose,
        Tool::Drag,
        Tool::Stats,
        Tool::Spawn,
        Tool::Sound,
        Tool::Bench,
    ];

    pub fn from_name(name: &str) -> Option<Tool> {
        Tool::ALL.into_iter().find(|tool| tool.name() == name)
    }

    /// Whether the tool acts on a world. `bench` does not: it draws the shader bench's scenarios, which
    /// are small scenes of their own, so it runs in the process that is asked and is never sent to a window.
    pub fn needs_world(self) -> bool {
        self != Tool::Bench
    }
}

/// Why a tool did not answer.
#[derive(Debug, Clone, PartialEq)]
pub enum ToolError {
    /// The arguments are not the tool's: JSON-RPC `-32602`.
    InvalidParams(String),
    /// The tool could not do what was asked, and says why: a result with `isError`, which the agent reads.
    Failed(String),
}

impl ToolError {
    pub fn failed(message: impl Into<String>) -> ToolError {
        ToolError::Failed(message.into())
    }

    pub fn message(&self) -> &str {
        match self {
            ToolError::InvalidParams(message) | ToolError::Failed(message) => message,
        }
    }
}

impl From<String> for ToolError {
    fn from(message: String) -> ToolError {
        ToolError::Failed(message)
    }
}

/// Run `tool` with `arguments` on `world`.
pub fn call(
    tool: Tool,
    world: &mut dyn World,
    roots: &Roots,
    arguments: Value,
) -> Result<Value, ToolError> {
    dispatch::call(tool, Some(world), roots, arguments)
}

/// Run a tool that needs no world (`bench`).
pub fn call_without_world(tool: Tool, roots: &Roots, arguments: Value) -> Result<Value, ToolError> {
    dispatch::call(tool, None, roots, arguments)
}

pub use dispatch::{description, example, schema, title};

/// `value` read as the arguments of a tool. An absent object is an empty one.
fn read<T: DeserializeOwned>(value: Value) -> Result<T, ToolError> {
    let value = if value.is_null() { json!({}) } else { value };
    serde_json::from_value(value).map_err(|why| ToolError::InvalidParams(why.to_string()))
}

/// The number as the answer says it: rounded to millimetres, so a camera read back is not a column of
/// digits.
fn rounded(value: f64) -> f64 {
    (value * 1000.0).round() / 1000.0
}
