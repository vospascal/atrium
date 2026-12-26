//! `world`: the wind, the clock, the living water, the small plants, the hour of the day and what is
//! drawn by its size, read or set.

use serde::Deserialize;
use serde_json::{json, Value};

use super::{read, ToolError};
use crate::by_size::{Quality, Steps};
use crate::control::world::{StateChange, World};
use crate::debug_view::DebugView;
use crate::layers::{Layer, Switches};
use crate::passes::DepthOfField;
use crate::weather::{forecast, Pins, Quantity, LAST_DAY, MOST_TOLD_SECONDS};

#[derive(Deserialize, Default)]
#[serde(deny_unknown_fields)]
pub(super) struct Arguments {
    /// What to let go of the weather: a value's name, a list of them, or `all`. (The values to hold, each by its own
    /// name, are read before the rest: `pins_of`.)
    release: Option<Value>,
    weather_seed: Option<u64>,
    weather_day: Option<u32>,
    /// How many hours of the weather to come to answer with.
    forecast: Option<u32>,
    /// How many seconds of a thunderstorm's lightning to come to answer with.
    lightning: Option<f64>,
    time: Option<f64>,
    paused: Option<bool>,
    rate: Option<f64>,
    living_water: Option<bool>,
    debug: Option<String>,
    dof: Option<String>,
    ao: Option<bool>,
    look: Option<serde_json::Map<String, Value>>,
    /// A layer by its name (`layers.rs`): its switches, under any of them also given.
    layer: Option<String>,
    /// `low`, `medium` or `high` (`by_size::Quality`): its steps, under any `sizes` also given.
    quality: Option<String>,
    sizes: Option<Sizes>,
    ground_paint: Option<bool>,
    plants: Option<bool>,
    trees: Option<bool>,
    timber: Option<bool>,
    birds: Option<bool>,
    animals: Option<bool>,
    /// Whether the map is heard, in a window.
    sound: Option<bool>,
    sound_on: Option<String>,
    /// An hour from 0 up to 24, or `"drawn"` for the drawing's own light.
    hour: Option<Value>,
    /// Hours after high water, from 0 up to a tide's 12.42.
    tide: Option<f64>,
    /// Hours to move the day's clock: the hour and the tide together.
    advance: Option<f64>,
    /// Whether the day's clock runs (in the window).
    day_playing: Option<bool>,
    /// Seconds of the day a real second: 60, 600 or 3600.
    day_speed: Option<f64>,
    /// The share of the window's pixels each way the world is drawn at (`Draw::WorldScale`).
    world_scale: Option<f64>,
    /// Whether the window's frames wait for the screen's refresh.
    vsync: Option<bool>,
}

/// The steps of `by_size.rs` to set, in pixels; what is left out stays.
#[derive(Deserialize, Default)]
#[serde(deny_unknown_fields)]
struct Sizes {
    thing: Option<f64>,
    line: Option<f64>,
    curve: Option<f64>,
    plant: Option<f64>,
    leaves: Option<f64>,
    detail_from: Option<f64>,
    detail_full: Option<f64>,
}

/// The most hours `forecast` answers with.
pub(super) const MOST_FORECAST_HOURS: u32 = 240;

/// Takes the values of the weather out of a call's arguments (`Quantity::name`), which are to be held.
fn pins_of(arguments: &mut Value) -> Result<Pins, String> {
    let Some(arguments) = arguments.as_object_mut() else {
        return Ok(Pins::default());
    };
    let mut pins = Pins::default();
    for quantity in Quantity::ALL {
        if let Some(value) = arguments.remove(quantity.name()) {
            let value = value
                .as_f64()
                .ok_or_else(|| format!("{} is a number, not {value}", quantity.name()))?;
            pins = pins.with(quantity, value)?;
        }
    }
    Ok(pins)
}

/// The values `release` names.
fn released(release: &Value) -> Result<Vec<Quantity>, String> {
    let named = |name: &Value| {
        name.as_str()
            .and_then(Quantity::from_name)
            .ok_or_else(|| format!("`release` is all or of {}, not {name}", Quantity::names()))
    };
    match release {
        Value::String(word) if word == "all" => Ok(Quantity::ALL.to_vec()),
        Value::Array(names) => names.iter().map(named).collect(),
        name => Ok(vec![named(name)?]),
    }
}

/// The change `arguments` ask for besides `pins`, on top of the steps the world has.
fn change_of(arguments: &Arguments, pins: Pins, steps: Steps) -> Result<StateChange, String> {
    let layer = arguments
        .layer
        .as_deref()
        .map(|name| {
            Layer::from_name(name)
                .ok_or_else(|| format!("`layer` is one of {}, not `{name}`", Layer::names()))
        })
        .transpose()?
        .map_or_else(StateChange::default, Layer::change);
    let quality = arguments
        .quality
        .as_deref()
        .map(|name| {
            Quality::from_name(name)
                .ok_or_else(|| format!("`quality` is one of {}, not `{name}`", Quality::names()))
        })
        .transpose()?;
    let steps = quality.map_or(steps, Quality::steps);
    let sound_on = arguments
        .sound_on
        .as_deref()
        .map(super::sound::output_named)
        .transpose()?;
    let sizes = arguments
        .sizes
        .as_ref()
        .map(|sizes| {
            let wanted = Steps {
                thing: sizes.thing.unwrap_or(steps.thing),
                line: sizes.line.unwrap_or(steps.line),
                curve: sizes.curve.unwrap_or(steps.curve),
                plant: sizes.plant.unwrap_or(steps.plant),
                leaves: sizes.leaves.unwrap_or(steps.leaves),
                detail_from: sizes.detail_from.unwrap_or(steps.detail_from),
                detail_full: sizes.detail_full.unwrap_or(steps.detail_full),
            };
            wanted.refusal().map_or(Ok(wanted), Err)
        })
        .transpose()?
        .or(quality.map(Quality::steps));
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
    let hour = match &arguments.hour {
        None => None,
        Some(Value::String(word)) if word == "drawn" => Some(None),
        Some(value) => {
            let hour = value.as_f64().ok_or_else(|| {
                format!("hour is a number from 0 up to 24 or \"drawn\", not {value}")
            })?;
            crate::sun::refusal(hour).map_or(Ok(Some(Some(hour))), Err)?
        }
    };
    if let Some(why) = arguments.tide.and_then(crate::tide::refusal) {
        return Err(why);
    }
    if let Some(why) = arguments.advance.and_then(crate::daytime::advance_refusal) {
        return Err(why);
    }
    if let Some(why) = arguments.day_speed.and_then(crate::daytime::speed_refusal) {
        return Err(why);
    }
    if let Some(why) = arguments
        .world_scale
        .and_then(crate::scene::world_scale_refusal)
    {
        return Err(why);
    }
    if let Some(day) = arguments.weather_day.filter(|day| *day > LAST_DAY) {
        return Err(format!("weather_day is from 0 to {LAST_DAY}, not {day}"));
    }
    if let Some(hours) = arguments
        .forecast
        .filter(|hours| !(1..=MOST_FORECAST_HOURS).contains(hours))
    {
        return Err(format!(
            "forecast is from 1 to {MOST_FORECAST_HOURS} hours, not {hours}"
        ));
    }
    if let Some(seconds) = arguments
        .lightning
        .filter(|seconds| !(1.0..=MOST_TOLD_SECONDS).contains(seconds))
    {
        return Err(format!(
            "lightning is from 1 to {MOST_TOLD_SECONDS} seconds, not {seconds}"
        ));
    }
    Ok(StateChange {
        pins,
        release: arguments
            .release
            .as_ref()
            .map_or(Ok(Vec::new()), released)?,
        weather_seed: arguments.weather_seed,
        weather_day: arguments.weather_day,
        time: arguments.time,
        paused: arguments.paused,
        rate: arguments.rate,
        living_water: arguments.living_water.or(layer.living_water),
        debug: debug.or(layer.debug),
        dof,
        ao: arguments.ao.or(layer.ao),
        look: arguments.look.clone(),
        sizes,
        ground_paint: arguments.ground_paint.or(layer.ground_paint),
        plants: arguments.plants.or(layer.plants),
        trees: arguments.trees.or(layer.trees),
        timber: arguments.timber.or(layer.timber),
        birds: arguments.birds.or(layer.birds),
        sound: arguments.sound,
        sound_on,
        animals: arguments.animals.or(layer.animals),
        hour,
        tide: arguments.tide,
        advance: arguments.advance,
        day_playing: arguments.day_playing,
        day_speed: arguments.day_speed,
        world_scale: arguments.world_scale,
        vsync: arguments.vsync,
    })
}

pub(super) fn run(world: &mut dyn World, arguments: Value) -> Result<Value, ToolError> {
    let mut arguments = arguments;
    let pins = pins_of(&mut arguments).map_err(ToolError::InvalidParams)?;
    let arguments: Arguments = read(arguments)?;
    let state = world.state();
    let change = change_of(&arguments, pins, state.sizes).map_err(ToolError::InvalidParams)?;
    if change != StateChange::default() {
        world.change_state(&change)?;
    }
    let state = world.state();
    let quality = Quality::of(&state.sizes).map(Quality::name);
    let layer = Layer::of(&Switches {
        debug: state.debug,
        ground_paint: state.ground_paint,
        living_water: state.living_water,
        plants: state.plants,
        occlusion: state.ao,
        trees: state.trees,
    })
    .name();
    let mut answer =
        json!({"world": world.kind(), "state": state, "quality": quality, "layer": layer});
    if let Some(hours) = arguments.forecast {
        let weather = &state.weather;
        answer["forecast"] = json!(forecast(
            weather.moment(),
            hours,
            weather.pins(),
            weather.over()
        ));
    }
    if let Some(span) = arguments.lightning {
        let camera = world
            .camera()
            .ok_or_else(|| "the map is not laid out yet".to_string())?;
        let listener = [camera.east, camera.north];
        answer["lightning"] = json!(state.weather.lightning(state.time.value, span, listener));
    }
    if state.debug != DebugView::Off {
        answer["legend"] = json!(state.debug.legend());
    }
    Ok(answer)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What a call of `arguments` changes.
    fn asked(mut arguments: Value, steps: Steps) -> Result<StateChange, String> {
        let pins = pins_of(&mut arguments)?;
        let arguments: Arguments = read(arguments).map_err(|why| format!("{why:?}"))?;
        change_of(&arguments, pins, steps)
    }

    #[test]
    fn the_weather_s_values_are_held_by_name_and_a_wrong_one_is_refused() {
        let change = asked(json!({"wind_speed": 8, "fog_depth": 12}), Steps::USUAL).unwrap();
        assert_eq!(change.pins.to_string(), "wind_speed=8,fog_depth=12");
        for wrong in [
            json!({"wind_speed": 99}),
            json!({"rain": 1000}),
            json!({"dew": "wet"}),
            json!({"weather_day": 1000000}),
            json!({"forecast": 0}),
            json!({"lightning": 0}),
            json!({"thunder": 2}),
        ] {
            assert!(asked(wrong.clone(), Steps::USUAL).is_err(), "{wrong}");
        }
        assert_eq!(
            asked(json!({}), Steps::USUAL).unwrap(),
            StateChange::default()
        );
    }

    #[test]
    fn what_is_held_is_let_go_by_name_or_all_at_once() {
        let release = |value: Value| asked(json!({"release": value}), Steps::USUAL);
        assert_eq!(release(json!("all")).unwrap().release, Quantity::ALL);
        assert_eq!(release(json!("rain")).unwrap().release, [Quantity::Rain]);
        assert_eq!(
            release(json!(["rain", "dew"])).unwrap().release,
            [Quantity::Rain, Quantity::Dew]
        );
        assert!(release(json!(["snow"]))
            .unwrap_err()
            .contains("wind_speed, "));
    }

    #[test]
    fn a_step_of_the_sizes_keeps_the_others_and_one_out_of_range_is_refused() {
        let arguments: Arguments = read(json!({"sizes": {"thing": 3}})).unwrap();
        assert_eq!(
            change_of(&arguments, Pins::default(), Steps::USUAL)
                .unwrap()
                .sizes,
            Some(Steps {
                thing: 3.0,
                ..Steps::USUAL
            })
        );
        let arguments: Arguments = read(json!({"sizes": {"line": -1}})).unwrap();
        assert!(change_of(&arguments, Pins::default(), Steps::USUAL).is_err());
        assert!(read::<Arguments>(json!({"sizes": {"size": 1}})).is_err());
    }

    #[test]
    fn a_layer_sets_its_switches_and_one_given_with_it_goes_on_top() {
        let arguments: Arguments = read(json!({"layer": "drawing", "plants": true})).unwrap();
        let change = change_of(&arguments, Pins::default(), Steps::USUAL).unwrap();
        assert_eq!(
            (
                change.ground_paint,
                change.living_water,
                change.plants,
                change.ao,
                change.debug,
                change.trees
            ),
            (
                Some(false),
                Some(false),
                Some(true),
                Some(false),
                Some(DebugView::Off),
                Some(false)
            )
        );
        let arguments: Arguments = read(json!({"layer": "satellite"})).unwrap();
        let refused = change_of(&arguments, Pins::default(), Steps::USUAL).unwrap_err();
        assert!(
            refused.contains("look, ground, drawing, depth"),
            "{refused}"
        );
    }

    #[test]
    fn a_quality_sets_its_steps_and_sizes_given_with_it_go_on_top() {
        let arguments: Arguments = read(json!({"quality": "high"})).unwrap();
        assert_eq!(
            change_of(&arguments, Pins::default(), Steps::USUAL)
                .unwrap()
                .sizes,
            Some(Quality::High.steps())
        );
        let arguments: Arguments =
            read(json!({"quality": "medium", "sizes": {"thing": 3}})).unwrap();
        assert_eq!(
            change_of(&arguments, Pins::default(), Steps::ALL_IN_FULL)
                .unwrap()
                .sizes,
            Some(Steps {
                thing: 3.0,
                ..Quality::Medium.steps()
            })
        );
        let arguments: Arguments = read(json!({"quality": "ultra"})).unwrap();
        let refused = change_of(&arguments, Pins::default(), Steps::USUAL).unwrap_err();
        assert!(refused.contains("low, medium, high"), "{refused}");
    }
}
