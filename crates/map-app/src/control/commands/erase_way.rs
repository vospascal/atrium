//! `erase_way`: take away a stretch of the drawn ways, or the path the generator makes.

use serde::Deserialize;
use serde_json::{json, Value};

use super::{read, ToolError};
use crate::control::world::{WayErase, World};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Arguments {
    /// The point to erase round, east and north in metres.
    at: Option<[f64; 2]>,
    /// How far from it, in metres.
    radius: Option<f64>,
    /// The path the generator makes, in place of a stretch of the drawn ways.
    generated: Option<bool>,
}

/// What the arguments ask to be erased, or what is wrong with them.
fn erase_of(arguments: &Arguments) -> Result<WayErase, ToolError> {
    match (arguments.at, arguments.radius, arguments.generated) {
        (Some([east, north]), Some(radius), None | Some(false))
            if radius.is_finite() && radius > 0.0 && east.is_finite() && north.is_finite() =>
        {
            Ok(WayErase::Near {
                at: (east, north),
                radius,
            })
        }
        (None, None, Some(true)) => Ok(WayErase::Generated),
        _ => Err(ToolError::InvalidParams(
            "give a point and a radius in metres (`at` [east, north] and a positive `radius`) to erase the drawn ways round it, or `generated` true to erase the path the generator makes, not both"
                .into(),
        )),
    }
}

pub(super) fn run(world: &mut dyn World, arguments: Value) -> Result<Value, ToolError> {
    let erase = erase_of(&read(arguments)?)?;
    let outcome = world.erase_way(erase)?;
    Ok(json!({
        "changed": outcome.changed,
        "revision": outcome.revision,
        "note": outcome.note,
        "ways": world.map().ways().len(),
        "generated_path": world.map().has_generated_path(),
        "world": world.kind(),
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn erase(value: Value) -> Result<WayErase, ToolError> {
        erase_of(&read::<Arguments>(value)?)
    }

    #[test]
    fn what_is_erased_is_the_ways_round_a_point_or_the_generated_path() {
        assert_eq!(
            erase(json!({"at": [12.5, -30.0], "radius": 4})).unwrap(),
            WayErase::Near {
                at: (12.5, -30.0),
                radius: 4.0
            }
        );
        assert_eq!(
            erase(json!({"generated": true})).unwrap(),
            WayErase::Generated
        );
        for wrong in [
            json!({}),
            json!({"at": [1, 2]}),
            json!({"radius": 3}),
            json!({"at": [1, 2], "radius": 0}),
            json!({"at": [1, 2], "radius": -2}),
            json!({"generated": false}),
            json!({"generated": true, "radius": 3}),
            json!({"at": [1, 2], "radius": 3, "generated": true}),
            json!({"at": [1, 2, 3], "radius": 3}),
        ] {
            assert!(
                matches!(erase(wrong.clone()), Err(ToolError::InvalidParams(_))),
                "{wrong}"
            );
        }
    }
}
