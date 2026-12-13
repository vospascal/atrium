//! `screenshot`: the frame as a PNG under the write root, with what it was drawn with.

use serde::Deserialize;
use serde_json::{json, Value};

use super::view::{camera_json, valid};
use super::{read, ToolError};
use crate::camera::CameraView;
use crate::control::roots::Roots;
use crate::control::world::{ShotRequest, World};

/// The smallest and largest side of a picture, in pixels.
pub const SIDE_LIMITS: (u32, u32) = (16, 4096);

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct CameraArguments {
    east: f64,
    north: f64,
    metres: f64,
    tilt: f64,
    turn: f64,
    #[serde(default)]
    walk: bool,
}

#[derive(Deserialize, Default)]
#[serde(deny_unknown_fields)]
pub(super) struct Arguments {
    width: Option<u32>,
    height: Option<u32>,
    camera: Option<CameraArguments>,
    path: Option<String>,
}

/// The request the arguments make, if they make a sound one.
pub(super) fn request_of(
    arguments: &Arguments,
    current: (u32, u32),
) -> Result<ShotRequest, String> {
    let size = match (arguments.width, arguments.height) {
        (None, None) => None,
        (width, height) => {
            let (width, height) = (width.unwrap_or(current.0), height.unwrap_or(current.1));
            for side in [width, height] {
                if !(SIDE_LIMITS.0..=SIDE_LIMITS.1).contains(&side) {
                    return Err(format!(
                        "a side of a picture is from {} to {} pixels, not {side}",
                        SIDE_LIMITS.0, SIDE_LIMITS.1
                    ));
                }
            }
            Some((width, height))
        }
    };
    let camera = arguments
        .camera
        .as_ref()
        .map(|camera| {
            let view = CameraView {
                east: camera.east,
                north: camera.north,
                metres_across: camera.metres,
                tilt_degrees: camera.tilt,
                turn_degrees: camera.turn,
                walking: camera.walk,
            };
            valid(view).map(|()| view)
        })
        .transpose()?;
    Ok(ShotRequest { size, camera })
}

pub(super) fn run(
    world: &mut dyn World,
    roots: &Roots,
    arguments: Value,
) -> Result<Value, ToolError> {
    let arguments: Arguments = read(arguments)?;
    let request = request_of(&arguments, world.size()).map_err(ToolError::InvalidParams)?;
    // the file is chosen before the picture is drawn, so a path that is refused costs no frame
    let path = match &arguments.path {
        Some(path) => {
            if !path.to_ascii_lowercase().ends_with(".png") {
                return Err(ToolError::InvalidParams("`path` is a .png file".into()));
            }
            roots.write_path(path)?
        }
        None => roots.named_file("screenshots", "map", "png")?,
    };
    let shot = world.screenshot(&request)?;
    std::fs::write(&path, shot.image.png_bytes()?)
        .map_err(|why| ToolError::failed(format!("{} does not write: {why}", path.display())))?;
    Ok(json!({
        "path": path,
        "width": shot.image.width,
        "height": shot.image.height,
        "scale_factor": shot.scale_factor,
        "camera": shot.camera.map(camera_json),
        "state": shot.state,
        "world": world.kind(),
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_side_is_within_limits_and_a_half_size_keeps_the_other_side() {
        let request = |value| request_of(&read::<Arguments>(value).unwrap(), (1440, 900));
        assert_eq!(request(json!({})).unwrap(), ShotRequest::default());
        assert_eq!(
            request(json!({"width": 800})).unwrap().size,
            Some((800, 900))
        );
        assert!(request(json!({"width": 8})).is_err());
        assert!(request(json!({"height": 5000})).is_err());
        assert!(request(
            json!({"camera": {"east": 1, "north": 2, "metres": 50, "tilt": 90, "turn": 0}})
        )
        .is_err());
        assert!(
            read::<Arguments>(json!({"camera": {"east": 1}})).is_err(),
            "a camera is all five numbers"
        );
    }
}
