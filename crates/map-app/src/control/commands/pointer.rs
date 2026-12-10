//! `pointer`: what is under the person's pointer, and where they last clicked.

use serde::Deserialize;
use serde_json::{json, Value};

use super::probe::answer;
use super::{read, ToolError};
use crate::control::world::World;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Arguments {}

pub(super) fn run(world: &mut dyn World, arguments: Value) -> Result<Value, ToolError> {
    let _: Arguments = read(arguments)?;
    let pointer = world.pointer();
    let under = match (pointer.pixel, pointer.ground) {
        (Some((x, y)), Some((east, north))) => Some(answer(world, east, north, Some((x, y)))?),
        _ => None,
    };
    let clicked = match pointer.last_click {
        Some((east, north)) => Some(answer(world, east, north, None)?),
        None => None,
    };
    let note = match (world.kind(), pointer.pixel) {
        ("headless", _) => Some("a headless world has no pointer or click"),
        (_, None) => Some("the pointer has not been over the window yet"),
        _ => None,
    };
    Ok(json!({
        "world": world.kind(),
        "pixel": pointer.pixel.map(|(x, y)| json!({"x": x, "y": y})),
        "under_pointer": under,
        "last_click": clicked,
        "note": note,
    }))
}
