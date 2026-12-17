//! `view`: the camera, read or set, and the scale the screen shows of it.

use serde::Deserialize;
use serde_json::{json, Value};

use super::{read, rounded, ToolError};
use crate::camera::{CameraView, MOST_TILT_DEGREES, MOST_WALK_TILT_DEGREES, WALK_TILT_DEGREES};
use crate::control::world::World;
use crate::scale_bar::Step;

#[derive(Deserialize, Default)]
#[serde(deny_unknown_fields)]
pub(super) struct Arguments {
    east: Option<f64>,
    north: Option<f64>,
    metres: Option<f64>,
    tilt: Option<f64>,
    turn: Option<f64>,
    /// A person standing at `east`, `north` (true), or the camera looking at it from a distance.
    walk: Option<bool>,
    /// `in` or `out`: a step of the zoom, as the + and the - of the scale make it.
    zoom: Option<String>,
}

impl Arguments {
    /// Whether the camera is set to something, the zoom's step apart.
    fn is_empty(&self) -> bool {
        self.east.is_none()
            && self.north.is_none()
            && self.metres.is_none()
            && self.tilt.is_none()
            && self.turn.is_none()
            && self.walk.is_none()
    }
}

/// `current` with what `arguments` give in its place, if that is a camera.
fn merged(current: CameraView, arguments: &Arguments) -> Result<CameraView, String> {
    let walking = arguments.walk.unwrap_or(current.walking);
    // a walk begins looking a little below level, and a view from a walk at the lowest tilt it has
    let tilt = match (current.walking, walking) {
        (false, true) => WALK_TILT_DEGREES,
        (true, false) => current.tilt_degrees.min(MOST_TILT_DEGREES),
        _ => current.tilt_degrees,
    };
    let view = CameraView {
        east: arguments.east.unwrap_or(current.east),
        north: arguments.north.unwrap_or(current.north),
        metres_across: arguments.metres.unwrap_or(current.metres_across),
        tilt_degrees: arguments.tilt.unwrap_or(tilt),
        turn_degrees: arguments.turn.unwrap_or(current.turn_degrees),
        walking,
    };
    valid(view)?;
    Ok(view)
}

/// Whether `view` is a camera the app can have.
pub(super) fn valid(view: CameraView) -> Result<(), String> {
    let finite = [
        view.east,
        view.north,
        view.metres_across,
        view.tilt_degrees,
        view.turn_degrees,
    ]
    .into_iter()
    .all(f64::is_finite);
    if !finite {
        return Err("a camera is numbers, not NaN or infinity".into());
    }
    if view.metres_across <= 0.0 {
        return Err(format!(
            "metres is ground across the screen and more than 0, not {}",
            view.metres_across
        ));
    }
    let most_tilt = if view.walking {
        MOST_WALK_TILT_DEGREES
    } else {
        MOST_TILT_DEGREES
    };
    if !(0.0..=most_tilt).contains(&view.tilt_degrees) {
        return Err(format!(
            "tilt is from 0 to {MOST_TILT_DEGREES} degrees ({MOST_WALK_TILT_DEGREES} walking), not {}",
            view.tilt_degrees
        ));
    }
    Ok(())
}

pub(super) fn camera_json(view: CameraView) -> Value {
    json!({
        "east": rounded(view.east),
        "north": rounded(view.north),
        "metres": rounded(view.metres_across),
        "tilt": rounded(view.tilt_degrees),
        "turn": rounded(view.turn_degrees),
        "walk": view.walking,
    })
}

pub(super) fn run(world: &mut dyn World, arguments: Value) -> Result<Value, ToolError> {
    let arguments: Arguments = read(arguments)?;
    let current = world.camera().ok_or_else(|| {
        ToolError::failed("there is no camera yet: the map is not laid out; try again in a moment")
    })?;
    let step = arguments
        .zoom
        .as_deref()
        .map(|name| {
            Step::from_name(name).ok_or_else(|| {
                ToolError::InvalidParams(format!("zoom is `in`, `out` or `whole`, not `{name}`"))
            })
        })
        .transpose()?;
    if !arguments.is_empty() {
        let wanted = merged(current, &arguments).map_err(ToolError::InvalidParams)?;
        world.set_camera(wanted)?;
    }
    if let Some(step) = step {
        world.zoom(step)?;
    }
    let now = world.camera().unwrap_or(current);
    let (width, height) = world.size();
    let above_ground = world.eye_above_ground();
    let scale = world.scale().map(|bar| {
        json!({
            "says": bar.label(),
            "metres": rounded(bar.metres),
            "pixels": rounded(bar.pixels),
            "eye_above_ground": above_ground.map(rounded),
        })
    });
    let steps = world.state().sizes;
    let detail = world
        .metres_per_pixel()
        .map(|footprint| steps.detail_sizes(footprint));
    Ok(json!({
        "camera": camera_json(now),
        "scale": scale,
        "drawn": {"trees": world.trees_counted(), "plants": world.plants_counted(), "detail": detail},
        "size": {"width": width, "height": height},
        "world": world.kind(),
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn looking() -> CameraView {
        CameraView {
            east: 10.0,
            north: -20.0,
            metres_across: 100.0,
            tilt_degrees: 50.0,
            turn_degrees: 0.0,
            walking: false,
        }
    }

    #[test]
    fn what_is_given_replaces_and_what_is_left_out_stays() {
        let arguments: Arguments = read(json!({"tilt": 30, "turn": 90})).unwrap();
        let view = merged(looking(), &arguments).unwrap();
        assert_eq!(
            (
                view.east,
                view.metres_across,
                view.tilt_degrees,
                view.turn_degrees
            ),
            (10.0, 100.0, 30.0, 90.0)
        );
    }

    #[test]
    fn a_walk_starts_looking_a_little_below_level_and_may_look_up_and_a_view_from_it_comes_down() {
        let arguments: Arguments = read(json!({"walk": true})).unwrap();
        let walk = merged(looking(), &arguments).unwrap();
        assert!(walk.walking);
        assert_eq!(walk.tilt_degrees, WALK_TILT_DEGREES);
        let arguments: Arguments = read(json!({"tilt": 110})).unwrap();
        assert_eq!(merged(walk, &arguments).unwrap().tilt_degrees, 110.0);
        let arguments: Arguments = read(json!({"walk": false})).unwrap();
        let back = merged(walk, &arguments).unwrap();
        assert!(!back.walking);
        assert_eq!(back.tilt_degrees, MOST_TILT_DEGREES);
    }

    #[test]
    fn a_camera_the_app_cannot_have_is_refused() {
        for arguments in [
            json!({"tilt": 80}),
            json!({"tilt": -1}),
            json!({"metres": 0}),
            json!({"metres": -5}),
        ] {
            let arguments: Arguments = read(arguments).unwrap();
            assert!(merged(looking(), &arguments).is_err());
        }
        assert!(
            read::<Arguments>(json!({"height": 2})).is_err(),
            "an unknown field is an error"
        );
    }
}
