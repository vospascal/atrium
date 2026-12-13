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

/// The row the arguments name, or what is wrong with them.
fn choice_of(arguments: &Arguments) -> Result<Choice, ToolError> {
    Choice::from_label(&arguments.choice).ok_or_else(|| {
        ToolError::InvalidParams(format!(
            "`{}` is not a row of the palette: a tool (raise, lower, level, erase, footpath, track, erase path) or a kind of tile (pasture, wood, lake, ...)",
            arguments.choice
        ))
    })
}

pub(super) fn run(world: &mut dyn World, arguments: Value) -> Result<Value, ToolError> {
    let choice = choice_of(&read(arguments)?)?;
    world.choose(choice)?;
    Ok(json!({
        "choice": world.choice().label(),
        "world": world.kind(),
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn choice(value: Value) -> Result<Choice, ToolError> {
        choice_of(&read::<Arguments>(value)?)
    }

    #[test]
    fn a_choice_is_a_row_of_the_palette_by_the_name_on_it() {
        assert_eq!(
            choice(json!({"choice": "footpath"})).unwrap(),
            Choice::Footpath
        );
        assert_eq!(choice(json!({"choice": "track"})).unwrap(), Choice::Track);
        assert_eq!(
            choice(json!({"choice": "erase path"})).unwrap(),
            Choice::ErasePath
        );
        assert_eq!(choice(json!({"choice": "erase"})).unwrap(), Choice::Erase);
        assert!(matches!(
            choice(json!({"choice": "wood"})).unwrap(),
            Choice::Kind(_)
        ));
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
