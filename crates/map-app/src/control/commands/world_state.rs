//! `world`: the wind, the clock and the living water, read or set.

use serde::Deserialize;
use serde_json::{json, Value};

use super::{read, ToolError};
use crate::control::world::{StateChange, World};
use crate::debug_view::DebugView;
use crate::passes::DepthOfField;
use crate::wind::Wind;

#[derive(Deserialize, Default)]
#[serde(deny_unknown_fields)]
pub(super) struct Arguments {
    wind_speed: Option<f64>,
    wind_from: Option<f64>,
    time: Option<f64>,
    paused: Option<bool>,
    rate: Option<f64>,
    living_water: Option<bool>,
    debug: Option<String>,
    dof: Option<String>,
    ao: Option<bool>,
    look: Option<serde_json::Map<String, Value>>,
}

/// The change `arguments` ask for, on top of the wind the world has.
pub(super) fn change_of(arguments: &Arguments, current: Wind) -> Result<StateChange, String> {
    let debug = arguments
        .debug
        .as_deref()
        .map(|name| {
            DebugView::from_name(name)
                .ok_or_else(|| format!("`debug` is one of {}, not `{name}`", DebugView::names()))
        })
        .transpose()?;
    let dof = arguments
        .dof
        .as_deref()
        .map(|name| {
            DepthOfField::from_name(name)
                .ok_or_else(|| format!("`dof` is one of {}, not `{name}`", DepthOfField::names()))
        })
        .transpose()?;
    let wind = if arguments.wind_speed.is_some() || arguments.wind_from.is_some() {
        Some(Wind::new(
            arguments.wind_speed.unwrap_or_else(|| current.speed()),
            arguments
                .wind_from
                .unwrap_or_else(|| current.bearing_degrees()),
        )?)
    } else {
        None
    };
    Ok(StateChange {
        wind,
        time: arguments.time,
        paused: arguments.paused,
        rate: arguments.rate,
        living_water: arguments.living_water,
        debug,
        dof,
        ao: arguments.ao,
        look: arguments.look.clone(),
    })
}

pub(super) fn run(world: &mut dyn World, arguments: Value) -> Result<Value, ToolError> {
    let arguments: Arguments = read(arguments)?;
    let state = world.state();
    let current = Wind::new(state.wind.speed, state.wind.from).map_err(ToolError::failed)?;
    let change = change_of(&arguments, current).map_err(ToolError::InvalidParams)?;
    if change != StateChange::default() {
        world.change_state(&change)?;
    }
    let state = world.state();
    let mut answer = json!({"world": world.kind(), "state": state});
    if state.debug != DebugView::Off {
        answer["legend"] = json!(state.debug.legend());
    }
    Ok(answer)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn half_a_wind_keeps_the_other_half_and_a_wrong_wind_is_refused() {
        let current = Wind::new(4.0, 225.0).unwrap();
        let arguments: Arguments = read(json!({"wind_speed": 8})).unwrap();
        let wind = change_of(&arguments, current).unwrap().wind.unwrap();
        assert_eq!((wind.speed(), wind.bearing_degrees()), (8.0, 225.0));
        let arguments: Arguments = read(json!({"wind_speed": 99})).unwrap();
        assert!(change_of(&arguments, current).is_err());
        let arguments: Arguments = read(json!({})).unwrap();
        assert_eq!(
            change_of(&arguments, current).unwrap(),
            StateChange::default()
        );
    }
}
