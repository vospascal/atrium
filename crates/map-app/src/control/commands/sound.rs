//! `sound`: what is heard where the listener is, as a list, and with `seconds` or `path` what would
//! be played there, rendered for headphones or the 5.1 with no sound device and measured.

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

use serde::Deserialize;
use serde_json::{json, Value};

use super::{read, ToolError};
use crate::control::roots::Roots;
use crate::control::world::World;
use crate::sound::{self, Kind, Output, RenderRequest, Surroundings};

/// How long a render is when only its file is asked for.
const RENDER_SECONDS: f64 = 10.0;
/// The longest a tool renders: a call is answered within a minute.
pub(super) const MOST_SECONDS: f64 = 120.0;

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
    /// How many hours of the day go by in those seconds.
    hours: Option<u32>,
    /// The one kind of bed or voice to play.
    only: Option<String>,
    /// What it is rendered for: headphones, or the 5.1.
    on: Option<String>,
    /// The WAV file to write, under the write root.
    path: Option<String>,
}

/// The output called `name`, or which there are.
pub(super) fn output_named(name: &str) -> Result<Output, String> {
    Output::named(name).ok_or_else(|| {
        format!(
            "the sound is on one of {}, not `{name}`",
            Output::names().join(", ")
        )
    })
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
    let playing = world.state().sound;
    let at = arguments
        .at
        .map_or((view.east, view.north), |[east, north]| (east, north));
    let facing_degrees = arguments.facing.unwrap_or(view.turn_degrees);
    if let Some(height) = arguments.waves {
        if !(0.0..=10.0).contains(&height) {
            return Err(ToolError::failed("waves is from 0 to 10 metres"));
        }
    }
    let only = arguments
        .only
        .map(|name| {
            Kind::named(&name).ok_or_else(|| {
                ToolError::failed(format!("only is one of {}", Kind::names().join(", ")))
            })
        })
        .transpose()?;
    let output = arguments
        .on
        .as_deref()
        .map(output_named)
        .transpose()
        .map_err(ToolError::failed)?;
    let sky = world.sky();
    let creatures = world.creatures(at.0, at.1);
    let map = Arc::new(world.map().clone());
    let plays = arguments.seconds.is_some() || arguments.path.is_some();
    if !plays && (arguments.hours.is_some() || only.is_some() || output.is_some()) {
        return Err(ToolError::failed(
            "hours, only and on are of a render: say seconds or path too",
        ));
    }
    let mut answer = if plays {
        static MADE: AtomicUsize = AtomicUsize::new(0);
        let seconds = arguments.seconds.unwrap_or(RENDER_SECONDS);
        if seconds > MOST_SECONDS {
            return Err(ToolError::failed(format!(
                "seconds is at most {MOST_SECONDS}; atrium-map --sound-render makes longer ones"
            )));
        }
        let path = arguments
            .path
            .unwrap_or_else(|| format!("sound/sound-{}.wav", MADE.fetch_add(1, Ordering::Relaxed)));
        let request = RenderRequest {
            wav: roots.write_path(&path)?,
            seconds,
            hours: arguments.hours.unwrap_or(0),
            at,
            facing_degrees,
            wave_height: arguments.waves,
            only,
            output: output.unwrap_or_default(),
        };
        sound::render(&map, sky, &creatures, &request)?
    } else {
        let mut around =
            Surroundings::new(map, world.revision(), at, facing_degrees, &sky, &creatures);
        if let Some(height) = arguments.waves {
            around.wave_height = height;
        }
        let (beds, voices) = sound::heard(&around);
        json!({
            "beds": sound::beds_said(&beds),
            "voices": sound::voices_said(&voices),
            "silent": sound::silent_said(&around),
            "nearest": sound::nearest_said(&around),
            "air": sound::air_said(around.air),
            "facing_degrees": around.facing_degrees,
            "wave_height_metres": around.wave_height,
        })
    };
    if let Value::Object(object) = &mut answer {
        object.insert("playing".into(), playing.into());
        object.insert("at".into(), json!([at.0, at.1]));
        object.insert("world".into(), world.kind().into());
    }
    Ok(answer)
}
