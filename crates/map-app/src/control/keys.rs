//! What the keys do to the world, written as the changes the `world` tool makes, so that a key and the
//! tool are one implementation: the key asks `World::change_state` for what the tool asks it for.

use crate::by_size::{Quality, Steps};
use crate::control::world::{StateChange, World};
use crate::debug_view::DebugView;
use crate::layers::Layer;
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

/// `G`: the small plants (the grass and its flowers) on and off. Returns whether they are drawn now.
pub fn toggle_plants(world: &mut dyn World) -> Result<bool, String> {
    let on = !world.state().plants;
    world.change_state(&StateChange {
        plants: Some(on),
        ..StateChange::default()
    })?;
    Ok(on)
}

/// `V`: the tide an hour later, from high water to low water and back; with shift, high water again.
/// Returns the tide now, in hours after high water.
pub fn step_tide(world: &mut dyn World, back_to_high: bool) -> Result<f64, String> {
    let tide = if back_to_high {
        0.0
    } else {
        crate::tide::hour_after(world.state().tide)
    };
    world.change_state(&StateChange {
        tide: Some(tide),
        ..StateChange::default()
    })?;
    Ok(tide)
}

/// `H`: the light of the sun an hour later, from noon when the light was the drawing's own; with
/// shift, the drawing's own light again. Returns the hour now, if the light is the sun's.
pub fn step_hour(world: &mut dyn World, back_to_drawn: bool) -> Result<Option<f64>, String> {
    let hour = crate::sun::hour_after(world.state().hour, back_to_drawn);
    world.change_state(&StateChange {
        hour: Some(hour),
        ..StateChange::default()
    })?;
    Ok(hour)
}

/// A layer chosen in the layers' panel (`layers.rs`): its switches, as the `world` tool sets them.
pub fn choose_layer(world: &mut dyn World, layer: Layer) -> Result<(), String> {
    world.change_state(&layer.change())
}

/// `Q`: the next quality (`by_size::Quality`), low after high; from steps that are none of the three,
/// low. Returns the quality now.
pub fn step_quality(world: &mut dyn World) -> Result<Quality, String> {
    let next = Quality::of(&world.state().sizes).map_or(Quality::Low, Quality::next);
    world.change_state(&StateChange {
        sizes: Some(next.steps()),
        ..StateChange::default()
    })?;
    Ok(next)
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
