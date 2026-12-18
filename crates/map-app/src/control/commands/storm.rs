//! `storm`: how many days it is since a storm, which the bar and the muis of a sandy beach follow.

use serde::Deserialize;
use serde_json::{json, Value};

use super::{read, ToolError};
use crate::control::world::World;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Arguments {
    /// The days since a storm to say; a whole number.
    days: Option<u32>,
    /// Say nothing again: the beach as the generator makes it.
    clear: Option<bool>,
}

/// What the arguments ask for: `None` to read, `Some(days)` to say how many, `Some(None)` to say nothing.
fn asked(arguments: &Arguments) -> Result<Option<Option<u32>>, ToolError> {
    match (arguments.days, arguments.clear) {
        (None, None | Some(false)) => Ok(None),
        (Some(days), None | Some(false)) => Ok(Some(Some(days))),
        (None, Some(true)) => Ok(Some(None)),
        (Some(_), Some(true)) => Err(ToolError::InvalidParams(
            "give `days` to say how many days it is since a storm, or `clear` true to say nothing, not both"
                .into(),
        )),
    }
}

pub(super) fn run(world: &mut dyn World, arguments: Value) -> Result<Value, ToolError> {
    let asked = asked(&read(arguments)?)?;
    let outcome = match asked {
        Some(days) => Some(world.set_days_since_storm(days)?),
        None => None,
    };
    Ok(json!({
        "days_since_storm": world.map().days_since_storm(),
        "changed": outcome.as_ref().is_some_and(|outcome| outcome.changed),
        "revision": world.revision(),
        "note": outcome.and_then(|outcome| outcome.note),
        "world": world.kind(),
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ask(value: Value) -> Result<Option<Option<u32>>, ToolError> {
        asked(&read::<Arguments>(value)?)
    }

    #[test]
    fn the_days_are_said_cleared_or_only_read() {
        assert_eq!(ask(json!({})).unwrap(), None);
        assert_eq!(ask(json!({"days": 4})).unwrap(), Some(Some(4)));
        assert_eq!(ask(json!({"days": 0})).unwrap(), Some(Some(0)));
        assert_eq!(ask(json!({"clear": true})).unwrap(), Some(None));
        assert_eq!(ask(json!({"clear": false})).unwrap(), None);
        for wrong in [
            json!({"days": 3, "clear": true}),
            json!({"days": -1}),
            json!({"days": 2.5}),
            json!({"days": "soon"}),
            json!({"weeks": 2}),
        ] {
            assert!(
                matches!(ask(wrong.clone()), Err(ToolError::InvalidParams(_))),
                "{wrong}"
            );
        }
    }
}
