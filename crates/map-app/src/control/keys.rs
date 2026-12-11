//! What the keys do to the world, written as the changes the `world` tool makes, so that a key and the
//! tool are one implementation: the key asks `World::change_state` for what the tool asks it for.

use crate::by_size::Steps;
use crate::control::world::{StateChange, World};
use crate::debug_view::DebugView;
use crate::passes::DepthOfField;
use crate::wind::{Wind, WindStep};

/// `W`: the living water on and off.
pub fn toggle_living_water(world: &mut dyn World) -> Result<(), String> {
    let living = world.state().living_water;
    world.change_state(&StateChange {
        living_water: Some(!living),
        ..StateChange::default()
    })
}

/// `+`, `-`, `,` and `.`: the wind a step stronger, weaker or turned.
pub fn step_wind(world: &mut dyn World, step: WindStep) -> Result<(), String> {
    let state = world.state().wind;
    let wind = Wind::new(state.speed, state.from)?.stepped(step);
    world.change_state(&StateChange {
        wind: Some(wind),
        ..StateChange::default()
    })
}

/// `D`: the next debug view of the water; the last goes back to the look. Returns the view now shown.
pub fn step_debug(world: &mut dyn World) -> Result<DebugView, String> {
    let next = world.state().debug.next();
    world.change_state(&StateChange {
        debug: Some(next),
        ..StateChange::default()
    })?;
    Ok(next)
}

/// `F`: the next depth of field mode (off, mild, tilt, off). Returns the mode now.
pub fn step_dof(world: &mut dyn World) -> Result<DepthOfField, String> {
    let next = world.state().dof.next();
    world.change_state(&StateChange {
        dof: Some(next),
        ..StateChange::default()
    })?;
    Ok(next)
}

/// `O`: the ambient occlusion on and off. Returns whether it is on now.
pub fn toggle_occlusion(world: &mut dyn World) -> Result<bool, String> {
    let on = !world.state().ao;
    world.change_state(&StateChange {
        ao: Some(on),
        ..StateChange::default()
    })?;
    Ok(on)
}

/// `L`: what is drawn by its size on the screen (`by_size.rs`), and everything in full. Returns whether
/// the rule is on now.
pub fn toggle_by_size(world: &mut dyn World) -> Result<bool, String> {
    let on = world.state().sizes == Steps::ALL_IN_FULL;
    world.change_state(&StateChange {
        sizes: Some(if on { Steps::USUAL } else { Steps::ALL_IN_FULL }),
        ..StateChange::default()
    })?;
    Ok(on)
}
