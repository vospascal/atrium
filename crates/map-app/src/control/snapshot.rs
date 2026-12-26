//! The snapshot: a picture, the numbers it was drawn with and the one command that draws it again.
//! This is what the `P` key does in the window. The command is built by a pure function and tested
//! to read back as the same camera, wind and time.

use std::path::{Path, PathBuf};

use atrium_tiles::Coast;

use crate::by_size::{Quality, Steps};
use crate::camera::CameraView;
use crate::control::roots::Roots;
use crate::control::world::{ShotRequest, World, WorldState};
use crate::debug_view::DebugView;
use crate::requests::MapSource;

pub struct Snapshot {
    pub picture: PathBuf,
    pub sidecar: PathBuf,
    /// The command that draws the same picture again.
    pub command: String,
}

/// Where the map the picture is of comes from, as options of the command line.
pub struct MapOptions {
    /// `--start 30x26 --seed 1` (with `--coast chalk` for a coast that is not the default one),
    /// `--blank wood --seed 1` or `--file path`.
    pub options: String,
}

impl MapOptions {
    /// A map read from a file, as it is; or, if it has been edited since it began, from `edited`, a file
    /// of its text written for the purpose, since the edits are in no other place.
    pub fn of(source: &MapSource, revision: u64, edited: Option<&Path>) -> MapOptions {
        let options = match (edited, &source.file) {
            (Some(file), _) if revision > 0 => format!("--file {}", file.display()),
            (_, Some(file)) => format!("--file {}", file.display()),
            _ => match source.blank {
                Some(kind) => format!("--blank {} --seed {}", kind.name(), source.seed),
                None => {
                    let (columns, rows) = source.start_size;
                    let coast = match source.start.coast() {
                        Coast::Dutch => String::new(),
                        other => format!(" --coast {}", other.name()),
                    };
                    format!("--start {columns}x{rows}{coast} --seed {}", source.seed)
                }
            },
        };
        MapOptions { options }
    }
}

/// The command that draws the picture again: the same size, camera, wind, weather and time.
pub fn redraw_command(
    map: &MapOptions,
    output: &Path,
    size: (u32, u32),
    scale_factor: f64,
    camera: CameraView,
    state: &WorldState,
) -> String {
    let mut command = format!(
        "atrium-map --picture {} --size {}x{} --view {},{},{} --tilt {} --turn {} --time {} --wind {},{}",
        output.display(),
        size.0,
        size.1,
        camera.east,
        camera.north,
        camera.metres_across,
        camera.tilt_degrees,
        camera.turn_degrees,
        state.time.value,
        state.wind.speed,
        state.wind.from,
    );
    if camera.walking {
        command = command.replacen(
            &format!(
                "--view {},{},{}",
                camera.east, camera.north, camera.metres_across
            ),
            &format!("--walk {},{}", camera.east, camera.north),
            1,
        );
    }
    if scale_factor != 1.0 {
        command.push_str(&format!(" --scale {scale_factor}"));
    }
    let weather = state.weather.now();
    if !weather.is_clear() {
        command.push_str(&format!(
            " --weather {},{},{}",
            weather.cover(),
            weather.rain(),
            weather.wetness()
        ));
    }
    let others = weather.others_held();
    if !others.is_empty() {
        command.push_str(&format!(" --pin {others}"));
    }
    if !state.living_water {
        command.push_str(" --no-water");
    }
    if state.debug != DebugView::Off {
        command.push_str(&format!(" --debug {}", state.debug.name()));
    }
    // both passes are always said: what a picture starts with is not what this window has
    command.push_str(&format!(
        " --dof {} --ao {}",
        state.dof.name(),
        if state.ao { "on" } else { "off" }
    ));
    if !state.ground_paint {
        command.push_str(" --no-ground-paint");
    }
    if !state.plants {
        command.push_str(" --no-plants");
    }
    if !state.trees {
        command.push_str(" --no-trees");
    }
    if !state.animals {
        command.push_str(" --no-animals");
    }
    if !state.timber {
        command.push_str(" --no-timber");
    }
    if !state.birds {
        command.push_str(" --no-birds");
    }
    if let Some(hour) = state.hour {
        command.push_str(&format!(" --hour {hour}"));
    }
    if state.world_scale != 1.0 {
        command.push_str(&format!(" --world-scale {}", state.world_scale));
    }
    if state.tide != 0.0 {
        command.push_str(&format!(" --tide {}", state.tide));
    }
    if let Some(quality) = Quality::of(&state.sizes) {
        if state.sizes != Steps::USUAL {
            command.push_str(&format!(" --quality {}", quality.name()));
        }
    } else {
        let Steps {
            thing,
            line,
            curve,
            plant,
            leaves,
            detail_from,
            detail_full,
        } = state.sizes;
        command.push_str(&format!(
            " --by-size {thing},{line},{curve},{detail_from},{detail_full},{plant},{leaves}"
        ));
    }
    command.push(' ');
    command.push_str(&map.options);
    command
}

/// Takes the picture the world shows now and writes it, with its sidecar, under the write root.
pub fn take(world: &mut dyn World, roots: &Roots) -> Result<Snapshot, String> {
    let shot = world.screenshot(&ShotRequest::default())?;
    let camera = shot
        .camera
        .ok_or("there is no camera yet: the map is not laid out")?;
    let picture = roots.named_file("snapshots", "snapshot", "png")?;
    shot.image.write_png(&picture)?;
    let edited = if world.revision() > 0 {
        let file = picture.with_extension("map");
        std::fs::write(&file, world.map().to_string())
            .map_err(|why| format!("{} does not write: {why}", file.display()))?;
        Some(file)
    } else {
        None
    };
    let map = MapOptions::of(world.source(), world.revision(), edited.as_deref());
    let redrawn = picture.with_file_name(format!(
        "{}-redrawn.png",
        picture
            .file_stem()
            .and_then(|stem| stem.to_str())
            .unwrap_or("snapshot")
    ));
    let command = redraw_command(
        &map,
        &redrawn,
        (shot.image.width, shot.image.height),
        shot.scale_factor,
        camera,
        &shot.state,
    );
    let sidecar = picture.with_extension("txt");
    let line = format!(
        "camera east={} north={} metres={} tilt={} turn={} | wind {} m/s from {} | time {} s{} | {}x{}\n{command}\n",
        camera.east,
        camera.north,
        camera.metres_across,
        camera.tilt_degrees,
        camera.turn_degrees,
        shot.state.wind.speed,
        shot.state.wind.from,
        shot.state.time.value,
        if shot.state.time.paused { " (paused)" } else { "" },
        shot.image.width,
        shot.image.height,
    );
    std::fs::write(&sidecar, line)
        .map_err(|why| format!("{} does not write: {why}", sidecar.display()))?;
    Ok(Snapshot {
        picture,
        sidecar,
        command,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::command_line::{self, Command};
    use crate::control::world::{TimeState, WindState};
    use crate::passes::DepthOfField;
    use crate::weather::{Moment, Pins, Quantity, Running};

    #[test]
    fn the_command_reads_back_as_the_same_picture_request() {
        // a foggy dawn worked out for its day, with some of it held
        let moment = Moment::parse("1,8,4.5").unwrap();
        let pins = Pins::parse("wind_speed=2,cloud_cover=0.5,wetness=1,dew=0.1").unwrap();
        let state = WorldState {
            weather: Running::asked_for(1, Some(moment), &pins),
            wind: WindState {
                speed: 8.0,
                from: 270.0,
            },
            time: TimeState {
                value: 12.5,
                paused: true,
                rate: 1.0,
            },
            living_water: true,
            debug: DebugView::Flow,
            dof: DepthOfField::TiltShift,
            ao: true,
            look: serde_json::Value::Null,
            sizes: Steps {
                thing: 2.0,
                line: 0.5,
                curve: 0.0,
                plant: 6.0,
                leaves: 40.0,
                detail_from: 1.5,
                detail_full: 4.0,
            },
            plants: false,
            trees: false,
            timber: false,
            ground_paint: false,
            birds: false,
            animals: false,
            sound: false,
            sound_on: crate::sound::Output::Headphones,
            hour: Some(19.5),
            tide: 3.0,
            tide_fall: crate::tide::fall(3.0),
            world_scale: 0.75,
            vsync: None,
            day: crate::daytime::Day::default(),
            frames: None,
        };
        let camera = CameraView {
            east: 334.0,
            north: -345.0,
            metres_across: 120.0,
            tilt_degrees: 55.0,
            turn_degrees: 90.0,
            walking: false,
        };
        let source = MapSource {
            start: atrium_tiles::Start::new(30, 26).unwrap(),
            start_size: (30, 26),
            file: None,
            blank: None,
            seed: 1,
        };
        let map = MapOptions::of(&source, 0, None);
        let command = redraw_command(
            &map,
            Path::new("again.png"),
            (1440, 900),
            2.0,
            camera,
            &state,
        );
        let words = command.split_whitespace().skip(1).map(str::to_owned);
        let Ok(Command::Picture {
            source: read,
            picture,
            ..
        }) = command_line::parse(words)
        else {
            panic!("the command does not read: {command}");
        };
        assert_eq!((read.start_size, read.seed), ((30, 26), 1));
        assert_eq!(
            (picture.width, picture.height, picture.scale_factor),
            (1440, 900, 2.0)
        );
        let view = picture.view.unwrap();
        assert_eq!(
            (view.east, view.north, view.metres_across),
            (334.0, -345.0, 120.0)
        );
        assert_eq!(
            picture.debug,
            DebugView::Flow,
            "the view that was on is on again"
        );
        assert_eq!(picture.steps, state.sizes, "and the steps of what is drawn");
        assert_eq!(
            picture
                .pins
                .under(&Pins::default().with_wind(state.weather.now().wind()))
                .still(),
            *state.weather.now(),
            "and the whole weather"
        );
        assert!(
            !picture.ground_paint
                && !picture.plants
                && !picture.trees
                && !picture.birds
                && !picture.animals,
            "and what was off is off"
        );
        assert_eq!(
            picture.world_scale, 0.75,
            "and the share of the pixels the world has"
        );
        let high = WorldState {
            sizes: Quality::High.steps(),
            ..state.clone()
        };
        let again = redraw_command(
            &map,
            Path::new("again.png"),
            (1440, 900),
            2.0,
            camera,
            &high,
        );
        assert!(again.contains(" --quality high"), "{again}");
        let Ok(Command::Picture {
            picture: high_picture,
            ..
        }) = command_line::parse(again.split_whitespace().skip(1).map(str::to_owned))
        else {
            panic!("the command does not read: {again}");
        };
        assert_eq!(high_picture.steps, high.sizes, "a quality by its name");
        assert_eq!(
            (picture.passes.dof, picture.passes.occlusion),
            (DepthOfField::TiltShift, true),
            "the passes that were on are on again"
        );
        assert_eq!(
            (picture.tilt, picture.turn, picture.seconds),
            (Some(55.0), Some(90.0), 12.5)
        );
        assert_eq!(
            (
                picture.pins.get(Quantity::WindSpeed),
                picture.pins.get(Quantity::WindFrom)
            ),
            (Some(8.0), Some(270.0))
        );
        assert!(picture.living_water);
        assert_eq!(
            (picture.plants, picture.hour),
            (false, Some(19.5)),
            "the plants that were off are off, and the hour is the hour"
        );
        // a pass that was off is said as off: a picture starts with the occlusion on
        let off = WorldState {
            dof: DepthOfField::Off,
            ao: false,
            ..state
        };
        let command = redraw_command(&map, Path::new("again.png"), (1440, 900), 2.0, camera, &off);
        let words = command.split_whitespace().skip(1).map(str::to_owned);
        let Ok(Command::Picture { picture, .. }) = command_line::parse(words) else {
            panic!("the command does not read: {command}");
        };
        assert_eq!(
            (picture.passes.dof, picture.passes.occlusion),
            (DepthOfField::Off, false),
            "the passes that were off are off again"
        );
    }

    #[test]
    fn an_edited_map_is_drawn_again_from_its_own_file() {
        let source = MapSource {
            start: atrium_tiles::Start::new(20, 16).unwrap(),
            start_size: (20, 16),
            file: None,
            blank: None,
            seed: 3,
        };
        let options = MapOptions::of(&source, 2, Some(Path::new("/x/edited.map"))).options;
        assert_eq!(options, "--file /x/edited.map");
        assert_eq!(
            MapOptions::of(&source, 0, Some(Path::new("/x/edited.map"))).options,
            "--start 20x16 --seed 3"
        );
        let chalk = MapSource {
            start: source.start.with_coast(Coast::Chalk),
            ..source
        };
        assert_eq!(
            MapOptions::of(&chalk, 0, None).options,
            "--start 20x16 --coast chalk --seed 3"
        );
    }
}
