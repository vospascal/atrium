//! `choose`: a row of the palette, as a click on it chooses it.

use serde::Deserialize;
use serde_json::{json, Value};

use super::{read, ToolError};
use crate::control::world::World;
use crate::palette::Choice;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Arguments {
    choice: String,
}

/// What the tool says and takes for no row chosen.
pub(super) const NONE: &str = "none";

/// The row the arguments name, none of them for `none`, or what is wrong with them.
fn choice_of(arguments: &Arguments) -> Result<Option<Choice>, ToolError> {
    if arguments.choice == NONE {
        return Ok(None);
    }
    Choice::from_label(&arguments.choice).map(Some).ok_or_else(|| {
        ToolError::InvalidParams(format!(
            "`{}` is not a row of the palette: a tool (raise, lower, level, erase, footpath, track, erase path), a kind of tile (pasture, wood, lake, ...), or none",
            arguments.choice
        ))
    })
}

pub(super) fn run(world: &mut dyn World, arguments: Value) -> Result<Value, ToolError> {
    let choice = choice_of(&read(arguments)?)?;
    world.choose(choice)?;
    Ok(json!({
        "choice": world.choice().map_or(NONE, Choice::label),
        "world": world.kind(),
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn choice(value: Value) -> Result<Option<Choice>, ToolError> {
        choice_of(&read::<Arguments>(value)?)
    }

    #[test]
    fn a_choice_is_a_row_of_the_palette_by_the_name_on_it() {
        assert_eq!(
            choice(json!({"choice": "footpath"})).unwrap(),
            Some(Choice::Footpath)
        );
        assert_eq!(
            choice(json!({"choice": "track"})).unwrap(),
            Some(Choice::Track)
        );
        assert_eq!(
            choice(json!({"choice": "erase path"})).unwrap(),
            Some(Choice::ErasePath)
        );
        assert_eq!(
            choice(json!({"choice": "erase"})).unwrap(),
            Some(Choice::Erase)
        );
        assert!(matches!(
            choice(json!({"choice": "wood"})).unwrap(),
            Some(Choice::Kind(_))
        ));
        // and no row at all, as a click on the chosen row does
        assert_eq!(choice(json!({"choice": "none"})).unwrap(), None);
        for wrong in [
            json!({"choice": "road"}),
            json!({"choice": "Footpath"}),
            json!({}),
            json!({"choice": "track", "kind": "wood"}),
        ] {
            assert!(
                matches!(choice(wrong.clone()), Err(ToolError::InvalidParams(_))),
                "{wrong}"
            );
        }
    }
}
