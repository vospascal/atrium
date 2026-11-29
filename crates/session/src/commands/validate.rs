//! What every command checks before it touches anything: numbers are
//! numbers and in their range, texts are not empty or endless, points are in
//! the world. A failed check is `EngineError::Refused`, naming what to fix,
//! so a scene is never half changed by a parameter that was wrong from the
//! start.

use crate::api::{EngineError, Position};

/// The farthest a point can be from the origin (m): a scene is tens of
/// metres across, and beyond this the distance laws overflow.
pub(super) const MOST_DISTANCE: f32 = 10_000.0;
/// The longest a time can be (s): about eleven days. A scene plays for
/// hours.
pub(super) const MOST_SECONDS: f32 = 1_000_000.0;
/// The longest a name, a path or an id can be (characters).
pub(super) const MOST_NAME_CHARS: usize = 512;
/// The longest a path can be (characters).
pub(super) const MOST_PATH_CHARS: usize = 4096;
/// The longest a free text can be (characters): a question, a note, a verdict.
pub(super) const MOST_TEXT_CHARS: usize = 20_000;

/// A refusal with `reason`.
pub(super) fn refuse<T>(reason: impl Into<String>) -> Result<T, EngineError> {
    Err(EngineError::Refused(reason.into()))
}

/// `value`, if it is a number.
pub(super) fn number(field: &str, value: f32) -> Result<f32, EngineError> {
    if value.is_finite() {
        Ok(value)
    } else {
        refuse(format!("`{field}` must be a number, not {value}"))
    }
}

/// `value`, if it is a number from `low` to `high`.
pub(super) fn number_within(
    field: &str,
    value: f32,
    low: f32,
    high: f32,
) -> Result<f32, EngineError> {
    let value = number(field, value)?;
    if (low..=high).contains(&value) {
        Ok(value)
    } else {
        refuse(format!(
            "`{field}` must be from {low} to {high}, not {value}"
        ))
    }
}

/// `point`, if every coordinate is a number within reach of the origin.
pub(super) fn point(field: &str, point: Position) -> Result<Position, EngineError> {
    for (axis, value) in [("x", point.x), ("y", point.y), ("z", point.z)] {
        number_within(
            &format!("{field}.{axis}"),
            value,
            -MOST_DISTANCE,
            MOST_DISTANCE,
        )?;
    }
    Ok(point)
}

/// `direction`, if it has numbers and a horizontal length: only the
/// direction over the ground counts, so one straight up or of no length
/// points nowhere.
pub(super) fn direction(field: &str, direction: Position) -> Result<Position, EngineError> {
    let length = direction.x.hypot(direction.y);
    if !(direction.x.is_finite() && direction.y.is_finite() && length.is_finite()) {
        return refuse(format!("`{field}` must be numbers"));
    }
    if length < 1e-6 {
        return refuse(format!(
            "`{field}` needs a direction over the ground: its x and y cannot both be 0"
        ));
    }
    Ok(direction)
}

/// `text`, if it is not blank and not longer than `most` characters.
pub(super) fn named<'a>(field: &str, text: &'a str, most: usize) -> Result<&'a str, EngineError> {
    if text.trim().is_empty() {
        return refuse(format!("`{field}` cannot be empty"));
    }
    short(field, text, most)
}

/// `text`, if it is not longer than `most` characters; it may be empty.
pub(super) fn short<'a>(field: &str, text: &'a str, most: usize) -> Result<&'a str, EngineError> {
    if text.chars().count() > most {
        return refuse(format!("`{field}` can be at most {most} characters"));
    }
    Ok(text)
}

/// `color`, if it is `#rrggbb`.
pub(super) fn color<'a>(field: &str, color: &'a str) -> Result<&'a str, EngineError> {
    if atrium::config::is_color_code(color) {
        Ok(color)
    } else {
        refuse(format!(
            "`{field}` must be a colour as #rrggbb, not `{}`",
            color.chars().take(40).collect::<String>()
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn checks_name_what_to_fix() {
        fn reason<T: std::fmt::Debug>(result: Result<T, EngineError>) -> String {
            match result {
                Err(EngineError::Refused(reason)) => reason,
                other => panic!("expected a refusal, got {other:?}"),
            }
        }
        assert_eq!(
            reason(number("level_db", f32::NAN)),
            "`level_db` must be a number, not NaN"
        );
        assert!(reason(number_within("size", 2.0, 0.0, 1.0)).contains("from 0 to 1"));
        assert!(reason(point(
            "position",
            Position {
                x: 0.0,
                y: f32::INFINITY,
                z: 0.0
            }
        ))
        .contains("position.y"));
        assert!(reason(direction(
            "facing",
            Position {
                x: 0.0,
                y: 0.0,
                z: 1.0
            }
        ))
        .contains("over the ground"));
        assert!(reason(named("path", "  ", 10)).contains("empty"));
        assert!(reason(short("note", &"x".repeat(11), 10)).contains("at most 10"));
        assert!(reason(color("color", "blue")).contains("#rrggbb"));
        assert!(color("color", "#336699").is_ok());
    }
}
