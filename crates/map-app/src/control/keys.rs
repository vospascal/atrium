//! What the keys do to the world, written as the changes the `world` tool makes, so that a key and the
//! tool are one implementation: the key asks `World::change_state` for what the tool asks it for.

use atrium_tiles::{Coast, Start, TileMap};

use crate::by_size::{Quality, Steps};
use crate::control::world::{Spawn, StateChange, World};
use crate::debug_view::DebugView;
use crate::layers::Layer;
use crate::passes::DepthOfField;
use crate::weather::{Pins, Quantity, Weather};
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
        pins: Pins::default().with_wind(wind),
        ..StateChange::default()
    })
}

/// `K`: the cloud cover is held at the next, or with shift the one before. Returns the weather now.
pub fn step_weather(world: &mut dyn World, back: bool) -> Result<Weather, String> {
    let cover = world.state().weather.now().next_cover(back);
    world.change_state(&StateChange {
        pins: Pins::default().with(Quantity::CloudCover, cover)?,
        ..StateChange::default()
    })?;
    Ok(*world.state().weather.now())
}

/// `Z`: a thunderstorm is held over the map, or the one that is held is let go. Returns the weather now.
pub fn toggle_thunderstorm(world: &mut dyn World) -> Result<Weather, String> {
    let held = world.state().weather.pins().get(Quantity::Thunder);
    let change = if held.is_some_and(|held| held > 0.0) {
        StateChange {
            release: vec![Quantity::Thunder, Quantity::StormFront, Quantity::StormFrom],
            ..StateChange::default()
        }
    } else {
        StateChange {
            pins: Pins::default().with(Quantity::Thunder, 1.0)?,
            ..StateChange::default()
        }
    };
    world.change_state(&change)?;
    Ok(*world.state().weather.now())
}

/// `X`: everything that is held of the weather is let go, and it follows the day again. Returns the weather now.
pub fn release_weather(world: &mut dyn World) -> Result<Weather, String> {
    world.change_state(&StateChange {
        release: Quantity::ALL.to_vec(),
        ..StateChange::default()
    })?;
    Ok(*world.state().weather.now())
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

/// Shift+`G`: the ground's painting on and off, the generator's bare drawing without it. Returns whether it is painted now.
pub fn toggle_ground_paint(world: &mut dyn World) -> Result<bool, String> {
    let on = !world.state().ground_paint;
    world.change_state(&StateChange {
        ground_paint: Some(on),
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

/// `J`: the timber (fences, gates, stiles and bridges) on and off. Returns whether it is drawn now.
pub fn toggle_timber(world: &mut dyn World) -> Result<bool, String> {
    let on = !world.state().timber;
    world.change_state(&StateChange {
        timber: Some(on),
        ..StateChange::default()
    })?;
    Ok(on)
}

/// `B`: the birds of the sky on and off. Returns whether they come now.
pub fn toggle_birds(world: &mut dyn World) -> Result<bool, String> {
    let on = !world.state().birds;
    world.change_state(&StateChange {
        birds: Some(on),
        ..StateChange::default()
    })?;
    Ok(on)
}

/// `Y`: the sound of the map on and off. Returns whether it is heard now.
pub fn toggle_sound(world: &mut dyn World) -> Result<bool, String> {
    let on = !world.state().sound;
    world.change_state(&StateChange {
        sound: Some(on),
        ..StateChange::default()
    })?;
    Ok(on)
}

/// `Shift+Y`: the sound on the other output. Returns which it is now.
pub fn next_sound_output(world: &mut dyn World) -> Result<crate::sound::Output, String> {
    let output = world.state().sound_on.next();
    world.change_state(&StateChange {
        sound_on: Some(output),
        ..StateChange::default()
    })?;
    Ok(output)
}

/// `A`: the animals of the map on and off. Returns whether they are drawn now.
pub fn toggle_animals(world: &mut dyn World) -> Result<bool, String> {
    let on = !world.state().animals;
    world.change_state(&StateChange {
        animals: Some(on),
        ..StateChange::default()
    })?;
    Ok(on)
}

/// `N`: the next of the things that can come to life comes now, in the middle of the view (`turn` counts the
/// times the key was pressed, so with more than one thing they come in turn). Returns its name and for how
/// many seconds it stays.
pub fn spawn_in_turn(world: &mut dyn World, turn: usize) -> Result<(&'static str, f64), String> {
    let what = crate::birds::Species::ALL[turn % crate::birds::Species::ALL.len()];
    let called = world.spawn(&Spawn {
        what,
        at: None,
        size: None,
    })?;
    Ok((what.name(), called.lasts))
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

/// The days since a storm `S` steps through: nothing said (the beach as the generator makes it, which is that of
/// five to fourteen days), the first day after a storm, four weeks (the bar welding on) and eight weeks (welded).
pub const STORM_STEPS: [Option<u32>; 4] = [None, Some(1), Some(28), Some(56)];

/// `S`: the next of `STORM_STEPS` for the days since a storm the map says, the first again after the last (from
/// days that are none of them, the first day after a storm); with shift, nothing said again. An edit of the map,
/// as the `storm` tool makes it. Returns the days the map says now.
pub fn step_storm(world: &mut dyn World, back_to_none: bool) -> Result<Option<u32>, String> {
    let now = world.map().days_since_storm();
    let next = if back_to_none {
        None
    } else {
        STORM_STEPS
            .iter()
            .position(|step| *step == now)
            .map_or(STORM_STEPS[1], |at| {
                STORM_STEPS[(at + 1) % STORM_STEPS.len()]
            })
    };
    world.set_days_since_storm(next)?;
    Ok(next)
}

/// What `M` and `C` step through: the start map the map is made from, and its seed or its coast. Nothing a hand
/// has changed is lost to a key: a map that differs from its own start map is refused, as the `start` tool
/// refuses without `discard`.
fn start_stepped(
    world: &mut dyn World,
    step: impl FnOnce(Start, (usize, usize), u64) -> (Start, u64),
) -> Result<(Start, u64), String> {
    let source = world.source();
    let (start, size, seed) = match source.blank {
        Some(_) => return Err("the map is not a start map: no key changes it".into()),
        None => (source.start, source.start_size, source.seed),
    };
    if *world.map() != TileMap::started(&start, seed) {
        return Err("the map has changes of its own: another start map would lose them".into());
    }
    let (start, seed) = step(start, size, seed);
    world.start_again(start, size, seed)?;
    Ok((start, seed))
}

/// `M`: the next seed of the start map, the same size and coast; with shift the seed before, not under 1.
/// Returns the seed now.
pub fn step_seed(world: &mut dyn World, back: bool) -> Result<u64, String> {
    start_stepped(world, |start, _, seed| {
        let seed = if back {
            seed.saturating_sub(1).max(1)
        } else {
            seed + 1
        };
        (start, seed)
    })
    .map(|(_, seed)| seed)
}

/// `C`: the start map of the next coast, in the order of `Coast::ALL` and the first again after the last, the
/// same size and seed. Returns the coast now.
pub fn step_coast(world: &mut dyn World) -> Result<Coast, String> {
    start_stepped(world, |start, _, seed| {
        let coasts = Coast::ALL;
        let at = coasts.iter().position(|coast| *coast == start.coast());
        let next = coasts[at.map_or(0, |at| (at + 1) % coasts.len())];
        (start.with_coast(next), seed)
    })
    .map(|(start, _)| start.coast())
}

/// `H`: the day's clock on to the next whole hour, the sun and the tide together (`daytime.rs`), from
/// noon when the light was the drawing's own; with shift, the drawing's own light again. Returns the
/// hour now, if the light is the sun's.
pub fn step_hour(world: &mut dyn World, back_to_drawn: bool) -> Result<Option<f64>, String> {
    let change = if back_to_drawn {
        StateChange {
            hour: Some(None),
            ..StateChange::default()
        }
    } else {
        let hours = world
            .state()
            .hour
            .map_or(0.0, |hour| hour.floor() + 1.0 - hour);
        StateChange {
            advance: Some(hours),
            ..StateChange::default()
        }
    };
    world.change_state(&change)?;
    Ok(world.state().hour)
}

/// The day's panel's slider: the day's clock moved to `hour` of the day, the tide with it by the same
/// hours (from noon when the light was the drawing's own).
pub fn set_day_hour(world: &mut dyn World, hour: f64) -> Result<(), String> {
    let from = world.state().hour.unwrap_or(crate::daytime::FROM_DRAWN);
    world.change_state(&StateChange {
        advance: Some(hour - from),
        ..StateChange::default()
    })
}

/// `T`: the day's clock runs or stands; with shift, its next speed. Returns the clock now.
pub fn toggle_day(world: &mut dyn World, next_speed: bool) -> Result<crate::daytime::Day, String> {
    let day = world.state().day;
    let change = if next_speed {
        StateChange {
            day_speed: Some(day.next_speed()),
            ..StateChange::default()
        }
    } else {
        StateChange {
            day_playing: Some(!day.playing),
            // from the drawing's own light the clock starts at noon
            advance: Some(0.0),
            ..StateChange::default()
        }
    };
    world.change_state(&change)?;
    Ok(world.state().day)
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

/// The shares of the pixels each way `R` steps the world through: every pixel, a retina screen's 1.5 a point,
/// and its one a point.
pub const WORLD_SCALES: [f64; 3] = [1.0, 0.75, crate::scene::WORLD_SCALE_LEAST];

/// The share the window starts at: 1.5 pixels a point on a screen of more (a retina's two), every pixel on
/// one of fewer. At two a point the world is four times a point's work for what is hardly seen sharper
/// (Pascal: "54 fps way to slow", fullscreen at 3456 by 1960); at 1.5 it is 2.25 times.
pub fn starting_world_scale(scale_factor: f64) -> f64 {
    (1.5 / scale_factor).clamp(crate::scene::WORLD_SCALE_LEAST, 1.0)
}

/// `R`: the next of `WORLD_SCALES` after the one the world is drawn at, or the first.
pub fn step_world_scale(world: &mut dyn World) -> Result<f64, String> {
    let now = world.state().world_scale;
    let next = WORLD_SCALES
        .iter()
        .position(|scale| (scale - now).abs() < 1e-9)
        .map_or(WORLD_SCALES[0], |at| {
            WORLD_SCALES[(at + 1) % WORLD_SCALES.len()]
        });
    world.change_state(&StateChange {
        world_scale: Some(next),
        ..StateChange::default()
    })?;
    Ok(next)
}

/// `U`: vsync off and on. Returns whether it is on now.
pub fn toggle_vsync(world: &mut dyn World) -> Result<bool, String> {
    let on = !world.state().vsync.unwrap_or(true);
    world.change_state(&StateChange {
        vsync: Some(on),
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
