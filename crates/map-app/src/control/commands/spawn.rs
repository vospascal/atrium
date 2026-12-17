//! `spawn`: something of the world comes to life now because it was asked for, in the middle of the view or
//! at a place. What can come has a name; today the names are the birds' species (`birds::Species`), and
//! whatever is added that lives in the world (another bird, an animal on the ground) adds its name here.

use serde::Deserialize;
use serde_json::{json, Value};

use super::{read, rounded, ToolError};
use crate::birds::Species;
use crate::control::world::{Spawn, World};

/// The most times life size a thing may be drawn (by eye: past this a gull is wider than a tile's field).
pub(super) const LARGEST: f64 = 20.0;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Arguments {
    what: String,
    at: Option<[f64; 2]>,
    size: Option<f64>,
}

/// The names of what can be asked for.
pub(super) fn names() -> Vec<&'static str> {
    Species::ALL.map(Species::name).to_vec()
}

pub(super) fn run(world: &mut dyn World, arguments: Value) -> Result<Value, ToolError> {
    let arguments: Arguments = read(arguments)?;
    let what = Species::named(&arguments.what).ok_or_else(|| {
        ToolError::InvalidParams(format!(
            "what is one of {}, not `{}`",
            names().join(", "),
            arguments.what
        ))
    })?;
    if let Some(size) = arguments.size {
        if !(size > 0.0 && size <= LARGEST) {
            return Err(ToolError::InvalidParams(format!(
                "size is how many times life size, over 0 and at most {LARGEST}, not {size}"
            )));
        }
    }
    if arguments
        .at
        .is_some_and(|at| at.iter().any(|metres| !metres.is_finite()))
    {
        return Err(ToolError::InvalidParams(
            "at is [east, north] in metres".to_string(),
        ));
    }
    let spawned = world.spawn(&Spawn {
        what,
        at: arguments.at,
        size: arguments.size,
    })?;
    Ok(json!({
        "world": world.kind(),
        "what": what.name(),
        "east": rounded(spawned.place[0]),
        "north": rounded(spawned.place[1]),
        "up": rounded(spawned.up),
        "size": spawned.size,
        "seconds": rounded(spawned.lasts),
        "note": spawned.flies_on_at_once.then_some(
            "the view has no room for its circle here, so it flies straight on out of it: zoom out and ask again to see it circle"
        ),
    }))
}
