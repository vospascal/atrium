//! `drag`: a mouse button pressed, moved over the window and let go, through the window's own input
//! code, so that what a person does with the pointer can be done without one.

use serde::Deserialize;
use serde_json::{json, Value};

use super::{read, ToolError};
use crate::control::world::{Drag, World};
use crate::gesture::Button;

/// The most pixels one drag goes over: a long drag is a few hundred reports of the pointer.
const MOST_PIXELS: usize = 10_000;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Arguments {
    button: Option<String>,
    /// The window's pixels, physical, from the top left.
    pixels: Vec<[f64; 2]>,
    shift: Option<bool>,
    release: Option<bool>,
}

/// The drag the arguments describe, or what is wrong with them.
fn drag_of(arguments: &Arguments) -> Result<Drag, ToolError> {
    let button = match arguments.button.as_deref() {
        None => None,
        Some("left") => Some(Button::Left),
        Some("middle") => Some(Button::Middle),
        Some("right") => Some(Button::Right),
        Some(other) => {
            return Err(ToolError::InvalidParams(format!(
                "`{other}` is not a button: left, middle or right"
            )));
        }
    };
    if arguments.pixels.is_empty() || arguments.pixels.len() > MOST_PIXELS {
        return Err(ToolError::InvalidParams(format!(
            "give from one to {MOST_PIXELS} pixels, each [x, y]"
        )));
    }
    Ok(Drag {
        button,
        pixels: arguments.pixels.iter().map(|[x, y]| (*x, *y)).collect(),
        shift: arguments.shift.unwrap_or(false),
        release: arguments.release.unwrap_or(true),
    })
}

pub(super) fn run(world: &mut dyn World, arguments: Value) -> Result<Value, ToolError> {
    let drag = drag_of(&read(arguments)?)?;
    let outcome = world.drag(&drag)?;
    Ok(json!({
        "changed": outcome.changed,
        "revision": outcome.revision,
        "note": outcome.note,
        "choice": world.choice().map_or(super::choose::NONE, crate::palette::Choice::label),
        "ways": world.map().ways().len(),
        "generated_path": world.map().has_generated_path(),
        "world": world.kind(),
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn drag(value: Value) -> Result<Drag, ToolError> {
        drag_of(&read::<Arguments>(value)?)
    }

    #[test]
    fn a_drag_is_a_button_and_the_pixels_the_pointer_goes_over() {
        let left = drag(json!({"button": "left", "pixels": [[10, 20], [30.5, 40]]})).unwrap();
        assert_eq!(left.button, Some(Button::Left));
        assert_eq!(left.pixels, [(10.0, 20.0), (30.5, 40.0)]);
        assert!(!left.shift && left.release);
        let held =
            drag(json!({"button": "right", "pixels": [[1, 1]], "shift": true, "release": false}))
                .unwrap();
        assert_eq!(held.button, Some(Button::Right));
        assert!(held.shift && !held.release);
        // no button: the pointer only moves
        assert_eq!(drag(json!({"pixels": [[5, 5]]})).unwrap().button, None);
    }

    #[test]
    fn a_drag_that_is_not_one_is_refused() {
        for wrong in [
            json!({"button": "left"}),
            json!({"button": "left", "pixels": []}),
            json!({"button": "thumb", "pixels": [[1, 1]]}),
            json!({"button": "left", "pixels": [[1]]}),
            json!({"button": "left", "pixels": [[1, 2, 3]]}),
            json!({"button": "left", "pixels": [[1, 1]], "speed": 3}),
        ] {
            assert!(
                matches!(drag(wrong.clone()), Err(ToolError::InvalidParams(_))),
                "{wrong}"
            );
        }
    }
}
