//! `way`: draw a path on the map, as the drawing tool does.

use atrium_tiles::{Way, WayKind};
use serde::Deserialize;
use serde_json::{json, Value};

use super::{read, ToolError};
use crate::control::world::World;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Arguments {
    kind: String,
    /// East and north in metres, from one end of the way to the other.
    points: Vec<[f64; 2]>,
}

/// The way the arguments name, or what is wrong with them.
fn way_of(arguments: &Arguments) -> Result<Way, ToolError> {
    let kind = WayKind::from_name(&arguments.kind).ok_or_else(|| {
        ToolError::InvalidParams(format!(
            "`{}` is not a kind of way: footpath or track",
            arguments.kind
        ))
    })?;
    let points: Vec<(f64, f64)> = arguments
        .points
        .iter()
        .map(|[east, north]| (*east, *north))
        .collect();
    Way::new(kind, &points).map_err(|why| ToolError::InvalidParams(why.to_string()))
}

pub(super) fn run(world: &mut dyn World, arguments: Value) -> Result<Value, ToolError> {
    let way = way_of(&read(arguments)?)?;
    let outcome = world.draw_way(way.clone())?;
    Ok(json!({
        "changed": outcome.changed,
        "revision": outcome.revision,
        "note": outcome.note,
        "way": {
            "kind": way.kind().name(),
            "width": way.kind().width(),
            "points": way.points(),
        },
        "ways": world.map().ways().len(),
        "world": world.kind(),
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn way(value: Value) -> Result<Way, ToolError> {
        way_of(&read::<Arguments>(value)?)
    }

    #[test]
    fn a_way_is_a_kind_and_points_in_metres() {
        let drawn = way(json!({"kind": "track", "points": [[1.04, 2.0], [10.0, -3.5]]})).unwrap();
        assert_eq!(drawn.kind(), WayKind::Track);
        assert_eq!(drawn.points(), [(1.0, 2.0), (10.0, -3.5)]);
        for wrong in [
            json!({"kind": "road", "points": [[0, 0], [1, 1]]}),
            json!({"kind": "track", "points": [[0, 0]]}),
            json!({"kind": "track", "points": [[0, 0], [0.01, 0.01]]}),
            json!({"kind": "track", "points": [[0, 0, 1], [1, 1]]}),
            json!({"kind": "track"}),
            json!({"points": [[0, 0], [1, 1]]}),
            json!({"kind": "track", "points": [[0, 0], [1, 1]], "width": 3}),
        ] {
            assert!(
                matches!(way(wrong.clone()), Err(ToolError::InvalidParams(_))),
                "{wrong}"
            );
        }
    }
}
