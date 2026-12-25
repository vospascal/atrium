//! `sound`: what is heard where the listener is, as a list, and with `seconds` or `path` what would
//! be played there, rendered on headphones with no sound device and measured.

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

use serde::Deserialize;
use serde_json::{json, Value};

use super::{read, ToolError};
use crate::control::roots::Roots;
use crate::control::world::World;
use crate::sound::{self, Surroundings};

/// How long a render is when only its file is asked for.
const RENDER_SECONDS: f64 = 10.0;

#[derive(Deserialize, Default)]
#[serde(deny_unknown_fields)]
pub(super) struct Arguments {
    /// Where the listener is, `[east, north]` in metres; the point the camera looks at if not said.
    at: Option<[f64; 2]>,
    /// The compass bearing the listener faces; the camera's turn if not said.
    facing: Option<f64>,
    /// The sea's significant wave height at the shore, in place of the wind's own.
    waves: Option<f64>,
    seconds: Option<f64>,
    /// The WAV file to write, under the write root.
    path: Option<String>,
}

pub(super) fn run(
    world: &mut dyn World,
    roots: &Roots,
    arguments: Value,
) -> Result<Value, ToolError> {
    let arguments: Arguments = read(arguments)?;
    let view = world
        .camera()
        .ok_or_else(|| ToolError::failed("the map is not laid out yet"))?;
    let state = world.state();
    let wind = state.weather.now().wind();
    let at = arguments
        .at
        .map_or((view.east, view.north), |[east, north]| (east, north));
    let mut around = Surroundings::new(
        Arc::new(world.map().clone()),
        world.revision(),
        at,
        arguments.facing.unwrap_or(view.turn_degrees),
        wind,
        state.weather.now().rain(),
    );
    if let Some(height) = arguments.waves {
        if !(0.0..=10.0).contains(&height) {
            return Err(ToolError::failed("waves is from 0 to 10 metres"));
        }
        around.wave_height = height;
    }
    let mut answer = if arguments.seconds.is_none() && arguments.path.is_none() {
        json!({
            "beds": sound::beds_said(&sound::heard(&around)),
            "nearest": sound::nearest_said(&around),
            "facing_degrees": around.facing_degrees,
            "wave_height_metres": around.wave_height,
        })
    } else {
        static MADE: AtomicUsize = AtomicUsize::new(0);
        let path = arguments
            .path
            .unwrap_or_else(|| format!("sound/sound-{}.wav", MADE.fetch_add(1, Ordering::Relaxed)));
        let wav = roots.write_path(&path)?;
        sound::render(&around, arguments.seconds.unwrap_or(RENDER_SECONDS), &wav)?
    };
    if let Value::Object(object) = &mut answer {
        object.insert("playing".into(), state.sound.into());
        object.insert("at".into(), json!([at.0, at.1]));
        object.insert("world".into(), world.kind().into());
    }
    Ok(answer)
}
