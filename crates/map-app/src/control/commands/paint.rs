//! `paint` and `undo`: edits of the map, as a click and Cmd+Z make them.

use atrium_tiles::Place;
use serde::Deserialize;
use serde_json::{json, Value};

use super::{read, ToolError};
use crate::control::world::{EditOutcome, World};
use crate::palette::Choice;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Arguments {
    tool: String,
    row: Option<i32>,
    column: Option<i32>,
    east: Option<f64>,
    north: Option<f64>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct NoArguments {}

/// The place the arguments name: a row and column, or the place that holds a point.
pub(super) fn place_of(arguments: &Arguments) -> Result<Place, String> {
    match (
        arguments.row,
        arguments.column,
        arguments.east,
        arguments.north,
    ) {
        (Some(row), Some(column), None, None) => Ok(Place::new(row, column)),
        (None, None, Some(east), Some(north)) => Ok(Place::at(east, north)),
        _ => Err(
            "give a tile as row and column, or a point as east and north, not both and not half"
                .into(),
        ),
    }
}

pub(super) fn run(world: &mut dyn World, arguments: Value) -> Result<Value, ToolError> {
    let arguments: Arguments = read(arguments)?;
    let place = place_of(&arguments).map_err(ToolError::InvalidParams)?;
    let choice = Choice::from_label(&arguments.tool).ok_or_else(|| {
        ToolError::InvalidParams(format!(
            "`{}` is not a tool or a kind of tile (raise, lower, level, erase, pasture, wood, lake, ...)",
            arguments.tool
        ))
    })?;
    let outcome = world.paint(place, choice)?;
    Ok(edited(world, place, &outcome))
}

pub(super) fn undo(world: &mut dyn World, arguments: Value) -> Result<Value, ToolError> {
    let _: NoArguments = read(arguments)?;
    let outcome = world.undo()?;
    Ok(json!({
        "changed": outcome.changed,
        "revision": outcome.revision,
        "note": outcome.note,
        "world": world.kind(),
    }))
}

fn edited(world: &mut dyn World, place: Place, outcome: &EditOutcome) -> Value {
    let tile = world.map().kind(place).map(|kind| {
        json!({
            "row": place.row(),
            "column": place.column(),
            "kind": kind.name(),
            "lift": world.map().lift(place).map(|lift| format!("{lift:?}").to_lowercase()),
        })
    });
    json!({
        "changed": outcome.changed,
        "revision": outcome.revision,
        "note": outcome.note,
        "tile": tile,
        "world": world.kind(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_tile_is_a_row_and_column_or_a_point() {
        let place = |value| place_of(&read::<Arguments>(value).unwrap());
        assert_eq!(
            place(json!({"tool": "wood", "row": 2, "column": 3})),
            Ok(Place::new(2, 3))
        );
        let centre = Place::new(2, 3).centre();
        assert_eq!(
            place(json!({"tool": "wood", "east": centre.0, "north": centre.1})),
            Ok(Place::new(2, 3))
        );
        assert!(place(json!({"tool": "wood", "row": 2})).is_err());
        assert!(
            read::<Arguments>(json!({"row": 1, "column": 1})).is_err(),
            "a tool is required"
        );
    }
}
