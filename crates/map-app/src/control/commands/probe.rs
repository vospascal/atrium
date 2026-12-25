//! `probe`: what is at a point of the ground, or under a pixel, or at every step of a line over the ground.

use atrium_tiles::{Place, PropKind};
use serde::Deserialize;
use serde_json::{json, Value};

use super::{read, ToolError};
use crate::control::probe::probe;
use crate::control::world::World;
use crate::weather::FallsOn;

#[derive(Deserialize, Default)]
#[serde(deny_unknown_fields)]
pub(super) struct Arguments {
    east: Option<f64>,
    north: Option<f64>,
    x: Option<f64>,
    y: Option<f64>,
    /// The other end of a line from `east`, `north`, and how far apart its points are (a metre if not said).
    to_east: Option<f64>,
    to_north: Option<f64>,
    step: Option<f64>,
}

/// The most points of a line in one answer.
const MOST_POINTS: usize = 2000;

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

/// The points of a line from one point of the ground to another, `step` metres apart, both ends among them.
pub(super) fn line_points(
    from: (f64, f64),
    to: (f64, f64),
    step: f64,
) -> Result<Vec<(f64, f64)>, String> {
    if !(step.is_finite() && step > 0.0) {
        return Err(format!("step must be more than 0 metres, not {step}"));
    }
    let length = (to.0 - from.0).hypot(to.1 - from.1);
    let steps = (length / step).ceil() as usize;
    if steps + 1 > MOST_POINTS {
        return Err(format!(
            "a line of {length:.0} m in steps of {step} m is {} points: at most {MOST_POINTS}",
            steps + 1
        ));
    }
    Ok((0..=steps)
        .map(|index| {
            let share = if steps == 0 {
                0.0
            } else {
                index as f64 / steps as f64
            };
            (
                from.0 + (to.0 - from.0) * share,
                from.1 + (to.1 - from.1) * share,
            )
        })
        .collect())
}

/// What is at every point of a line, a short row each: where, the tile's kind, the ground's height, and for
/// water its kind, depth, share of the sea and speed. One call where a point at a time would be a hundred.
fn line(
    world: &mut dyn World,
    from: (f64, f64),
    to: (f64, f64),
    step: f64,
) -> Result<Value, ToolError> {
    let points = line_points(from, to, step).map_err(ToolError::InvalidParams)?;
    let pieces = world.pieces()?;
    let rows: Vec<Value> = points
        .into_iter()
        .map(|(east, north)| {
            let found = probe(world.map(), &pieces, east, north);
            json!({
                "east": east,
                "north": north,
                "tile": found.tile.map(|tile| tile.kind),
                "ground_height": found.ground_height,
                "water": found.water.as_ref().and_then(|water| water.kind),
                "depth": found.water.as_ref().map(|water| water.depth),
                "sea_share": found.water.as_ref().map(|water| water.sea_share),
                "flow_speed": found.water.as_ref().map(|water| water.flow.speed),
            })
        })
        .collect();
    Ok(json!({"step": step, "points": rows}))
}

pub(super) fn run(world: &mut dyn World, arguments: Value) -> Result<Value, ToolError> {
    let arguments: Arguments = read(arguments)?;
    let target = target_of(&arguments).map_err(ToolError::InvalidParams)?;
    match (arguments.to_east, arguments.to_north, &target) {
        (Some(to_east), Some(to_north), Target::Ground(east, north)) => {
            return line(
                world,
                (*east, *north),
                (to_east, to_north),
                arguments.step.unwrap_or(1.0),
            );
        }
        (None, None, _) if arguments.step.is_none() => {}
        _ => {
            return Err(ToolError::InvalidParams(
                "a line is east, north, to_east and to_north (and a step), all of the ground"
                    .into(),
            ));
        }
    }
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
    let falls_on = FallsOn::of(
        world.map().kind(Place::at(east, north)),
        found.water.is_some(),
        found
            .prop
            .as_ref()
            .is_some_and(|prop| prop.kind == PropKind::Bridge.name()),
    );
    let rain = world.rain_on(east, north, falls_on);
    let mut answer =
        serde_json::to_value(found).map_err(|why| ToolError::failed(why.to_string()))?;
    if let (Some((x, y)), Some(object)) = (pixel, answer.as_object_mut()) {
        object.insert("pixel".into(), json!({"x": x, "y": y}));
    }
    if let Some(object) = answer.as_object_mut() {
        let animal = serde_json::to_value(world.animal_at(east, north))
            .map_err(|why| ToolError::failed(why.to_string()))?;
        object.insert("animal".into(), animal);
        let rain = serde_json::to_value(rain).map_err(|why| ToolError::failed(why.to_string()))?;
        object.insert("rain".into(), rain);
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
        assert!(target(json!({"east": 1, "north": 2, "to_east": 9, "to_north": 2})).is_ok());
        for wrong in [
            json!({}),
            json!({"east": 1}),
            json!({"east": 1, "north": 2, "x": 3, "y": 4}),
            json!({"x": 3}),
        ] {
            assert!(target(wrong).is_err());
        }
    }

    #[test]
    fn a_line_has_both_its_ends_and_points_no_further_apart_than_the_step() {
        let points = line_points((0.0, 0.0), (10.0, 0.0), 2.5).unwrap();
        assert_eq!(points.len(), 5);
        assert_eq!(points[0], (0.0, 0.0));
        assert_eq!(points[4], (10.0, 0.0));
        // a length that is not a whole number of steps is divided evenly, in steps a little shorter
        let slant = line_points((0.0, 0.0), (3.0, -4.0), 2.0).unwrap();
        assert_eq!(slant.len(), 4);
        assert_eq!(slant[3], (3.0, -4.0));
        assert_eq!(
            line_points((5.0, 5.0), (5.0, 5.0), 1.0).unwrap(),
            vec![(5.0, 5.0)]
        );
        assert!(line_points((0.0, 0.0), (1.0, 0.0), 0.0).is_err());
        assert!(line_points((0.0, 0.0), (1.0e6, 0.0), 1.0).is_err());
    }
}
