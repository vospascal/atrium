//! What the keys do to the world, written as the changes the `world` tool makes, so that a key and the
//! tool are one implementation: the key asks `World::change_state` for what the tool asks it for.

use crate::control::world::{StateChange, World};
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
