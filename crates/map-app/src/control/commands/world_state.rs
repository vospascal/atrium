//! `world`: the wind, the clock, the living water, the small plants, the hour of the day and what is
//! drawn by its size, read or set.

use serde::Deserialize;
use serde_json::{json, Value};

use super::{read, ToolError};
use crate::by_size::{Quality, Steps};
use crate::control::world::{StateChange, World};
use crate::debug_view::DebugView;
use crate::layers::Layer;
use crate::passes::DepthOfField;
use crate::weather::Weather;
use crate::wind::Wind;

#[derive(Deserialize, Default)]
#[serde(deny_unknown_fields)]
pub(super) struct Arguments {
    wind_speed: Option<f64>,
    wind_from: Option<f64>,
    cloud_cover: Option<f64>,
    rain: Option<f64>,
    wetness: Option<f64>,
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
    plants: Option<bool>,
    trees: Option<bool>,
    timber: Option<bool>,
    birds: Option<bool>,
    animals: Option<bool>,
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

/// The change `arguments` ask for, on top of the wind the world has.
pub(super) fn change_of(
    arguments: &Arguments,
    current: Wind,
    sky: Weather,
    steps: Steps,
) -> Result<StateChange, String> {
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
    let weather = if arguments.cloud_cover.is_some()
        || arguments.rain.is_some()
        || arguments.wetness.is_some()
    {
        let weather = Weather::new(
            arguments.cloud_cover.unwrap_or_else(|| sky.cover()),
            arguments.rain.unwrap_or_else(|| sky.rain()),
        )?;
        // the land stays as it is when only the sky is changed; a rain that starts or stops leaves it to the
        // world to say (`StateChange::keeps_ground`)
        let weather = match arguments.wetness {
            Some(wetness) => weather.with_wetness(wetness)?,
            None if arguments.rain.is_none() => weather.with_wetness(sky.wetness())?,
            None => weather,
        };
        Some(weather)
    } else {
        None
    };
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
    Ok(StateChange {
        wind,
        keeps_ground: weather.is_some() && arguments.wetness.is_none(),
        weather,
        time: arguments.time,
        paused: arguments.paused,
        rate: arguments.rate,
        living_water: arguments.living_water.or(layer.living_water),
        debug: debug.or(layer.debug),
        dof,
        ao: arguments.ao.or(layer.ao),
        look: arguments.look.clone(),
        sizes,
        plants: arguments.plants.or(layer.plants),
        trees: arguments.trees.or(layer.trees),
        timber: arguments.timber,
        birds: arguments.birds.or(layer.birds),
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
    let arguments: Arguments = read(arguments)?;
    let state = world.state();
    let current = Wind::new(state.wind.speed, state.wind.from).map_err(ToolError::failed)?;
    let sky = Weather::new(state.weather.cloud_cover, state.weather.rain)
        .and_then(|sky| sky.with_wetness(state.weather.wetness))
        .map_err(ToolError::failed)?;
    let change =
        change_of(&arguments, current, sky, state.sizes).map_err(ToolError::InvalidParams)?;
    if change != StateChange::default() {
        world.change_state(&change)?;
    }
    let state = world.state();
    let quality = Quality::of(&state.sizes).map(Quality::name);
    let layer = Layer::of(
        state.debug,
        state.living_water,
        state.plants,
        state.ao,
        state.trees,
    )
    .name();
    let mut answer =
        json!({"world": world.kind(), "state": state, "quality": quality, "layer": layer});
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
        let wind = change_of(&arguments, current, Weather::default(), Steps::USUAL)
            .unwrap()
            .wind
            .unwrap();
        assert_eq!((wind.speed(), wind.bearing_degrees()), (8.0, 225.0));
        let arguments: Arguments = read(json!({"wind_speed": 99})).unwrap();
        assert!(change_of(&arguments, current, Weather::default(), Steps::USUAL).is_err());
        let arguments: Arguments = read(json!({})).unwrap();
        assert_eq!(
            change_of(&arguments, current, Weather::default(), Steps::USUAL).unwrap(),
            StateChange::default()
        );
    }

    #[test]
    fn half_a_weather_keeps_the_other_half_and_a_wrong_weather_is_refused() {
        let current = Wind::default();
        let sky = Weather::new(0.5, 2.0).unwrap();
        let arguments: Arguments = read(json!({"cloud_cover": 0.25})).unwrap();
        let weather = change_of(&arguments, current, sky, Steps::USUAL)
            .unwrap()
            .weather
            .unwrap();
        assert_eq!((weather.cover(), weather.rain()), (0.25, 2.0));
        let arguments: Arguments = read(json!({"rain": 1000})).unwrap();
        assert!(change_of(&arguments, current, sky, Steps::USUAL).is_err());
    }

    #[test]
    fn a_step_of_the_sizes_keeps_the_others_and_one_out_of_range_is_refused() {
        let current = Wind::new(4.0, 225.0).unwrap();
        let arguments: Arguments = read(json!({"sizes": {"thing": 3}})).unwrap();
        assert_eq!(
            change_of(&arguments, current, Weather::default(), Steps::USUAL)
                .unwrap()
                .sizes,
            Some(Steps {
                thing: 3.0,
                ..Steps::USUAL
            })
        );
        let arguments: Arguments = read(json!({"sizes": {"line": -1}})).unwrap();
        assert!(change_of(&arguments, current, Weather::default(), Steps::USUAL).is_err());
        assert!(read::<Arguments>(json!({"sizes": {"size": 1}})).is_err());
    }

    #[test]
    fn a_layer_sets_its_switches_and_one_given_with_it_goes_on_top() {
        let current = Wind::new(4.0, 225.0).unwrap();
        let arguments: Arguments = read(json!({"layer": "drawing", "plants": true})).unwrap();
        let change = change_of(&arguments, current, Weather::default(), Steps::USUAL).unwrap();
        assert_eq!(
            (
                change.living_water,
                change.plants,
                change.ao,
                change.debug,
                change.trees
            ),
            (
                Some(false),
                Some(true),
                Some(false),
                Some(DebugView::Off),
                Some(false)
            )
        );
        let arguments: Arguments = read(json!({"layer": "satellite"})).unwrap();
        let refused = change_of(&arguments, current, Weather::default(), Steps::USUAL).unwrap_err();
        assert!(refused.contains("look, drawing, depth"), "{refused}");
    }

    #[test]
    fn a_quality_sets_its_steps_and_sizes_given_with_it_go_on_top() {
        let current = Wind::new(4.0, 225.0).unwrap();
        let arguments: Arguments = read(json!({"quality": "high"})).unwrap();
        assert_eq!(
            change_of(&arguments, current, Weather::default(), Steps::USUAL)
                .unwrap()
                .sizes,
            Some(Quality::High.steps())
        );
        let arguments: Arguments =
            read(json!({"quality": "medium", "sizes": {"thing": 3}})).unwrap();
        assert_eq!(
            change_of(&arguments, current, Weather::default(), Steps::ALL_IN_FULL)
                .unwrap()
                .sizes,
            Some(Steps {
                thing: 3.0,
                ..Quality::Medium.steps()
            })
        );
        let arguments: Arguments = read(json!({"quality": "ultra"})).unwrap();
        let refused = change_of(&arguments, current, Weather::default(), Steps::USUAL).unwrap_err();
        assert!(refused.contains("low, medium, high"), "{refused}");
    }
}
