//! `stats`: what a frame of the view costs and what it draws (`stats.rs`), as the window's stats panel
//! (key `I`) says it; `parts` measures what each part of the frame costs first, `panel` shows or hides
//! the panel in the window.

use serde::Deserialize;
use serde_json::Value;

use super::{read, ToolError};
use crate::control::world::World;

#[derive(Deserialize, Default)]
#[serde(deny_unknown_fields)]
pub(super) struct Arguments {
    /// Measure what each part of the frame costs by leaving it out.
    #[serde(default)]
    parts: bool,
    /// Show the stats panel in the window, or hide it.
    panel: Option<bool>,
}

pub(super) fn run(world: &mut dyn World, arguments: Value) -> Result<Value, ToolError> {
    let arguments: Arguments = read(arguments)?;
    if let Some(on) = arguments.panel {
        world.show_stats(on)?;
    }
    let stats = world.stats(arguments.parts)?;
    let mut answer =
        serde_json::to_value(&stats).map_err(|why| ToolError::failed(why.to_string()))?;
    if let Value::Object(object) = &mut answer {
        object.insert("world".into(), Value::from(world.kind()));
        object.insert("says".into(), Value::from(stats.lines()));
    }
    Ok(answer)
}
