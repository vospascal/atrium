//! `probe`: what is at a point of the ground, or under a pixel.

use serde::Deserialize;
use serde_json::{json, Value};

use super::{read, ToolError};
use crate::control::probe::probe;
use crate::control::world::World;

#[derive(Deserialize, Default)]
#[serde(deny_unknown_fields)]
pub(super) struct Arguments {
    east: Option<f64>,
    north: Option<f64>,
    x: Option<f64>,
    y: Option<f64>,
}

/// Where the arguments point: a point of the ground, or a pixel.
#[derive(Debug, PartialEq)]
pub(super) enum Target {
    Ground(f64, f64),
    Pixel(f64, f64),
}

pub(super) fn target_of(arguments: &Arguments) -> Result<Target, String> {
    match (arguments.east, arguments.north, arguments.x, arguments.y) {
        (Some(east), Some(north), None, None) => Ok(Target::Ground(east, north)),
        (None, None, Some(x), Some(y)) => Ok(Target::Pixel(x, y)),
        _ => Err("give a point of the ground (east and north) or a pixel (x and y), not both and not half".into()),
    }
}

pub(super) fn run(world: &mut dyn World, arguments: Value) -> Result<Value, ToolError> {
    let arguments: Arguments = read(arguments)?;
    let target = target_of(&arguments).map_err(ToolError::InvalidParams)?;
    let (east, north, pixel) = match target {
        Target::Ground(east, north) => (east, north, None),
        Target::Pixel(x, y) => {
            let (east, north) = world.pixel_to_ground(x, y).ok_or_else(|| {
                ToolError::failed(format!(
                    "there is no ground under the pixel ({x}, {y}): the sky, the palette or no map yet"
                ))
            })?;
            (east, north, Some((x, y)))
        }
    };
    answer(world, east, north, pixel)
}

/// The probe of a point as the answer says it.
pub(super) fn answer(
    world: &mut dyn World,
    east: f64,
    north: f64,
    pixel: Option<(f64, f64)>,
) -> Result<Value, ToolError> {
    let pieces = world.pieces()?;
    let found = probe(world.map(), &pieces, east, north);
    let mut answer =
        serde_json::to_value(found).map_err(|why| ToolError::failed(why.to_string()))?;
    if let (Some((x, y)), Some(object)) = (pixel, answer.as_object_mut()) {
        object.insert("pixel".into(), json!({"x": x, "y": y}));
    }
    Ok(answer)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_target_is_a_point_or_a_pixel_and_nothing_else() {
        let target = |value| target_of(&read::<Arguments>(value).unwrap());
        assert_eq!(
            target(json!({"east": 1, "north": 2})),
            Ok(Target::Ground(1.0, 2.0))
        );
        assert_eq!(target(json!({"x": 3, "y": 4})), Ok(Target::Pixel(3.0, 4.0)));
        for wrong in [
            json!({}),
            json!({"east": 1}),
            json!({"east": 1, "north": 2, "x": 3, "y": 4}),
            json!({"x": 3}),
        ] {
            assert!(target(wrong).is_err());
        }
    }
}
