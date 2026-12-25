//! `bench`: the shader bench's scenarios, drawn in this process. Approving is not here: it is a
//! deliberate command-line act with a reason (`atrium-map --bench-approve`).

use serde::Deserialize;
use serde_json::{json, Value};

use super::screenshot::SIDE_LIMITS;
use super::{read, rounded, ToolError};
use crate::bench::{
    approved, approved_directory, profile, repository_directory, scenario, scenarios_directory,
    sheet, show,
};
use crate::by_size::Quality;
use crate::control::roots::Roots;
use crate::debug_view::DebugView;
use crate::weather::{Pins, Quantity};

#[derive(Deserialize, Debug, PartialEq)]
#[serde(rename_all = "snake_case")]
enum Action {
    List,
    Draw,
    Check,
    Sheet,
    Profile,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Arguments {
    action: Action,
    scenario: Option<String>,
    scenarios: Option<Vec<String>>,
    time: Option<f32>,
    width: Option<u32>,
    height: Option<u32>,
    wind_speed: Option<f64>,
    wind_from: Option<f64>,
    cloud_cover: Option<f64>,
    rain: Option<f64>,
    debug: Option<String>,
    frames: Option<usize>,
    hour: Option<f64>,
    camera: Option<String>,
    quality: Option<String>,
}

impl Arguments {
    fn quality(&self) -> Result<Option<Quality>, ToolError> {
        let Some(name) = self.quality.as_deref() else {
            return Ok(None);
        };
        Quality::from_name(name).map(Some).ok_or_else(|| {
            ToolError::InvalidParams(format!(
                "`quality` is one of {}, not `{name}`",
                Quality::names()
            ))
        })
    }
}

/// The scenarios named, or all of them.
fn chosen(names: &[String]) -> Result<Vec<scenario::Scenario>, ToolError> {
    let all = scenario::load_all(&scenarios_directory())?;
    if names.is_empty() {
        return Ok(all);
    }
    names
        .iter()
        .map(|name| {
            all.iter()
                .find(|scenario| &scenario.name == name)
                .cloned()
                .ok_or_else(|| {
                    let known: Vec<&str> =
                        all.iter().map(|scenario| scenario.name.as_str()).collect();
                    ToolError::failed(format!(
                        "no scenario `{name}`; there are {}",
                        known.join(", ")
                    ))
                })
        })
        .collect()
}

/// The picture's size the arguments ask for (the approved pictures' by default), within the limits.
fn size_of(arguments: &Arguments) -> Result<(u32, u32), ToolError> {
    let size = (
        arguments.width.unwrap_or(approved::SIZE.0),
        arguments.height.unwrap_or(approved::SIZE.1),
    );
    for side in [size.0, size.1] {
        if !(SIDE_LIMITS.0..=SIDE_LIMITS.1).contains(&side) {
            return Err(ToolError::InvalidParams(format!(
                "a side of a picture is from {} to {} pixels, not {side}",
                SIDE_LIMITS.0, SIDE_LIMITS.1
            )));
        }
    }
    Ok(size)
}

pub(super) fn run(roots: &Roots, arguments: Value) -> Result<Value, ToolError> {
    let arguments: Arguments = read(arguments)?;
    match arguments.action {
        Action::List => {
            let scenarios = chosen(&[])?;
            Ok(json!({"scenarios": scenarios.iter().map(|scenario| json!({
                "name": scenario.name,
                "shows": scenario.shows,
                "times": scenario.times,
                "wind": {"speed": scenario.wind.speed(), "from": scenario.wind.bearing_degrees()},
                "sketch": scenario.sketch.as_ref().map(|sketch| sketch.path.display().to_string()),
            })).collect::<Vec<_>>()}))
        }
        Action::Draw => {
            let name = arguments
                .scenario
                .clone()
                .ok_or_else(|| ToolError::InvalidParams("`draw` needs `scenario`".into()))?;
            let scenario = chosen(&[name])?
                .remove(0)
                .seen(arguments.hour, arguments.camera.as_deref())
                .map_err(ToolError::InvalidParams)?
                .at_quality(arguments.quality()?);
            let size = size_of(&arguments)?;
            let mut pins = Pins::default();
            for (quantity, value) in [
                (Quantity::WindSpeed, arguments.wind_speed),
                (Quantity::WindFrom, arguments.wind_from),
                (Quantity::CloudCover, arguments.cloud_cover),
                (Quantity::Rain, arguments.rain),
            ] {
                if let Some(value) = value {
                    pins = pins
                        .with(quantity, value)
                        .map_err(ToolError::InvalidParams)?;
                }
            }
            let scenario = scenario.holding(&pins);
            let wind = scenario.wind;
            let seconds = arguments.time.unwrap_or(scenario.times[0]);
            let path = roots.named_file("bench", &scenario.name, "png")?;
            let debug = match arguments.debug.as_deref() {
                None => DebugView::Off,
                Some(name) => DebugView::from_name(name).ok_or_else(|| {
                    ToolError::InvalidParams(format!(
                        "`debug` is one of {}, not `{name}`",
                        DebugView::names()
                    ))
                })?,
            };
            let mut show = show::Show::headless(size.0, size.1)?;
            show.load(&scenario)?;
            show.set_debug(debug);
            show.picture(seconds, wind)?.write_png(&path)?;
            Ok(json!({
                "path": path, "scenario": scenario.name, "time": seconds,
                "wind": {"speed": wind.speed(), "from": wind.bearing_degrees()},
                "cloud_cover": scenario.weather.unwrap_or_default().cover(),
                "width": size.0, "height": size.1, "debug": debug.name(), "hour": scenario.hour,
            }))
        }
        Action::Check => {
            let scenarios = chosen(arguments.scenarios.as_deref().unwrap_or(&[]))?;
            let mut show = show::Show::headless(approved::SIZE.0, approved::SIZE.1)?;
            let mut pictures = Vec::new();
            for scenario in &scenarios {
                for judged in approved::judge(&mut show, scenario, &approved_directory())? {
                    let (verdict, off, worst) = match judged.comparison {
                        Some(comparison) if comparison.passes() => {
                            ("same", Some(comparison.off), Some(comparison.worst))
                        }
                        Some(comparison) => {
                            ("differs", Some(comparison.off), Some(comparison.worst))
                        }
                        None => ("no approved picture", None, None),
                    };
                    pictures.push(json!({
                        "picture": judged.name, "scenario": scenario.name, "time": judged.seconds,
                        "verdict": verdict, "pixels_off": off, "worst_channel": worst,
                        "off_share": judged.comparison.map(|comparison| rounded(comparison.share * 100.0)),
                    }));
                }
            }
            let failed = pictures
                .iter()
                .filter(|picture| picture["verdict"] != "same")
                .count();
            Ok(
                json!({"checked": pictures.len(), "failed": failed, "pictures": pictures,
                "note": "nothing is written; approve a picture with `atrium-map --bench-approve <name> --reason \"why\"`"}),
            )
        }
        Action::Profile => {
            let quality = arguments.quality()?;
            let scenarios = chosen(arguments.scenarios.as_deref().unwrap_or(&[]))?
                .into_iter()
                .map(|scenario| Ok(scenario.seen(arguments.hour, None)?.at_quality(quality)))
                .collect::<Result<Vec<_>, _>>()
                .map_err(ToolError::InvalidParams)?;
            let size = size_of(&arguments)?;
            let frames = arguments.frames.unwrap_or(15);
            if !(1..=200).contains(&frames) {
                return Err(ToolError::InvalidParams(format!(
                    "`frames` is from 1 to 200, not {frames}"
                )));
            }
            let milliseconds = |time: std::time::Duration| rounded(time.as_secs_f64() * 1000.0);
            let mut show = show::Show::headless(size.0, size.1)?;
            let mut profiles = Vec::new();
            for scenario in &scenarios {
                show.load(scenario)?;
                let (lines, listed, counts) = profile::profile(&mut show, scenario, frames)?;
                let draws = show.draws();
                let passes = profile::pass_times(&mut show.renderer, size, &draws, frames)?;
                let whole = lines[0].frame;
                profiles.push(json!({
                    "scenario": scenario.name,
                    "quality": scenario.quality.name(),
                    "frame_ms": milliseconds(whole),
                    "draw_list_ms": milliseconds(listed),
                    "chunks": counts.chunks, "tufts": counts.tufts, "tufts_seen": counts.tufts_seen, "tufts_seen_a_pixel": counts.tufts_a_pixel(size), "tufts_as_triangles": counts.tufts_as_triangles,
                    "trees_in_full": counts.trees_in_full, "trees_with_few_leaves": counts.trees_with_few_leaves, "trees_as_balls": counts.trees_as_balls,
                    "shadow_casters_asked_a_pixel": counts.casters_asked,
                    "parts": lines[1..].iter().map(|line| json!({
                        "part": line.left_out.map(profile::Part::name),
                        "frame_without_ms": milliseconds(line.frame),
                        "cost_ms": milliseconds(whole.saturating_sub(line.frame)),
                    })).collect::<Vec<_>>(),
                    "gpu_passes": passes.iter().map(|(label, time)| json!({
                        "pass": label, "ms": milliseconds(*time),
                    })).collect::<Vec<_>>(),
                }));
            }
            Ok(
                json!({"width": size.0, "height": size.1, "samples": 4, "frames": frames, "profiles": profiles}),
            )
        }
        Action::Sheet => {
            let scenarios = chosen(arguments.scenarios.as_deref().unwrap_or(&[]))?;
            let output = roots.named_file("bench", "sheet", "png")?;
            let mut show = show::Show::headless(sheet::PICTURE_SIZE.0, sheet::PICTURE_SIZE.1)?;
            let (written, entries) =
                sheet::draw(&mut show, &scenarios, &output, &repository_directory())?;
            Ok(json!({
                "files": written,
                "timings": entries.iter().map(|entry| json!({
                    "scenario": entry.scenario.name,
                    "first_frame_ms": rounded(entry.timing.first_frame.as_secs_f64() * 1000.0),
                    "next_frame_ms": rounded(entry.timing.next_frame.as_secs_f64() * 1000.0),
                })).collect::<Vec<_>>(),
            }))
        }
    }
}
