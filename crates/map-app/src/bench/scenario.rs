//! A scenario: one small file that says what the bench shows, with what scene, from where, in
//! which wind, at which times, and the sketch it is judged against. Plain text, `key: value`
//! a line (`#` begins a comment line), read here and nowhere else, so that adding a scenario is
//! adding a file.
//!
//! ```text
//! shows:  Sea on a faked 1:50 beach to 6 m, a fresh breeze
//! scene:  faked
//! area:   -384,-128,128,128
//! shape:  beach shore=0 land=20
//! camera: view=-60,0,160 tilt=60 turn=0
//! wind:   8,225
//! times:  0, 1.5
//! passes: dof=tilt ao=on
//! quality: low
//! layer:  drawing
//! sketch: docs/sketches/dutch-3d-layouts-poldermolen-and-dunes.png crop=0.52,0.53,0.95,0.66
//! ```
//!
//! A scene is `tiles` (a tiny map in the generator's own text, after `map:`, each line indented
//! two spaces, run through the generator as the app does) or `faked` (shapes, `bench/shape.rs`, and
//! no generator). A faked scene may stand trees on its ground, one `tree:` line each
//! (`tree: at=40,-64 radius=4.5 height=12 colour=5f7a3a`); with trees and no shapes its ground is a
//! plain grey floor, to see a shader of what stands alone.

use std::path::{Path, PathBuf};

use atrium_tiles::{Growth, Species, StandingTree};

use crate::animals::{Placed, Walk};
use crate::bench::shape::Shape;
use crate::birds::{Bird, Species as BirdSpecies};
use crate::by_size::Quality;
use crate::layers::Layer;
use crate::passes::{DepthOfField, Passes};
use crate::weather::{weather_at, Moment, Pins, Quantity, Weather, A_USUAL_MAP};
use crate::wind::Wind;

/// Where the bench looks from, as `--view`, `--tilt` and `--turn` say it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Camera {
    pub east: f64,
    pub north: f64,
    pub metres_across: f64,
    pub tilt_degrees: f64,
    pub turn_degrees: f64,
    /// A person standing at `east`, `north` (`walk=east,north`), as `--walk` has it.
    pub walking: bool,
}

/// The part of a sketch a scenario is judged against: a picture under `docs/sketches` and the
/// rectangle of it, as fractions of its width and height (left, top, right, bottom).
#[derive(Debug, Clone, PartialEq)]
pub struct Sketch {
    pub path: PathBuf,
    pub crop: [f64; 4],
}

#[derive(Debug, Clone, PartialEq)]
pub enum Scene {
    /// A tiny map in the generator's text, laid out and drawn by the generator.
    Tiles { map: String, seed: u64 },
    /// Shapes over an area of ground (west, south, east, north in metres), no generator, and trees
    /// placed by hand; with trees and no shapes the ground is a plain grey floor, to judge what stands
    /// on it alone.
    Faked {
        area: [f64; 4],
        shapes: Vec<Shape>,
        trees: Vec<StandingTree>,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub struct Scenario {
    /// The file's name without its extension.
    pub name: String,
    /// What it shows, one line.
    pub shows: String,
    pub scene: Scene,
    pub camera: Camera,
    pub wind: Wind,
    /// `None` keeps the person's weather (clear, unless the `K` key said otherwise).
    pub weather: Option<Weather>,
    /// The time its weather, its wind and its light are worked out for (`weather-at:`), with what of the weather it
    /// holds (`wind:`, `weather:`, `pins:`).
    pub weather_at: Option<Moment>,
    pub pins: Pins,
    /// The hour of the day it is lit by the sun of (`hour:`, `sun.rs`); the drawing's own light without.
    pub hour: Option<f64>,
    /// The tide in hours after high water (`tide:`, `tide.rs`); high water without.
    pub tide: Option<f64>,
    /// The times it is drawn at, in seconds: the first is the one on the sheet.
    pub times: Vec<f32>,
    /// The birds put over it by hand (`bird:` lines, `birds.rs`), where the times put them.
    pub birds: Vec<Bird>,
    /// Whether the birds of the sky come into its view (`birds: on`, `birds/sky.rs`), as they do in the map's
    /// window; a scenario that does not say has none.
    pub sky_birds: bool,
    /// Whether the map's animals are drawn (`animals: on`, `animals`); a scenario that does not say has none.
    pub animals: bool,
    /// The animals put down by hand (`animal:` lines).
    pub placed_animals: Vec<Placed>,
    /// A walker the animals notice (`walker:`), who sets out at 0 seconds or later; the weather breaks at 0 too.
    pub walker: Option<Walk>,
    /// The one species that comes by the clock (`birds: buzzard`); each as the ground says for `birds: on`.
    pub only_bird: Option<BirdSpecies>,
    pub sketch: Option<Sketch>,
    /// The passes over the frame the scenario is judged with (`passes:`), off unless it says.
    pub passes: Passes,
    /// The quality it is drawn at (`quality:`, `by_size::Quality`), high unless it says: the bench
    /// judges a look in full, and its pictures are so small that at low every tree in them would
    /// have the far form's leaves.
    pub quality: Quality,
    /// The layer it shows (`layer:`, `layers.rs`), whose switches are set; what the bench has on without.
    pub layer: Option<Layer>,
}

/// The extension of a scenario file.
pub const EXTENSION: &str = "scenario";

/// A scenario from its file's `name` and `text`. Every error says the line it is on.
pub fn parse(name: &str, text: &str) -> Result<Scenario, String> {
    let fail = |line: usize, why: String| format!("{name}.{EXTENSION}:{line}: {why}");
    let mut shows = None;
    let mut kind: Option<(usize, String)> = None;
    let mut map: Option<String> = None;
    let mut seed = 1u64;
    let mut area = None;
    let mut birds = Vec::new();
    let mut sky_birds = false;
    let mut animals = false;
    let mut placed_animals = Vec::new();
    let mut walker = None;
    let mut only_bird = None;
    let mut shapes = Vec::new();
    let mut trees = Vec::new();
    let mut camera = None;
    let mut wind = None;
    let mut weather = None;
    let mut held = None;
    let mut weather_at = None;
    let mut hour = None;
    let mut tide = None;
    let mut times = None;
    let mut sketch = None;
    let mut passes = None;
    let mut quality = None;
    let mut layer = None;
    let mut in_map = false;
    for (index, raw) in text.lines().enumerate() {
        let line_number = index + 1;
        if in_map {
            if let Some(row) = raw.strip_prefix("  ") {
                map.get_or_insert_with(String::new).push_str(row);
                map.get_or_insert_with(String::new).push('\n');
                continue;
            }
            if raw.trim().is_empty() {
                continue;
            }
            in_map = false;
        }
        let line = raw.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let (key, value) = line
            .split_once(':')
            .map(|(key, value)| (key.trim(), value.trim()))
            .ok_or_else(|| fail(line_number, format!("`{line}` is not `key: value`")))?;
        let once = |present: bool| {
            if present {
                Err(fail(line_number, format!("`{key}` is given twice")))
            } else {
                Ok(())
            }
        };
        match key {
            "shows" => {
                once(shows.is_some())?;
                shows = Some(value.to_string());
            }
            "scene" => {
                once(kind.is_some())?;
                kind = Some((line_number, value.to_string()));
            }
            "map" => {
                once(map.is_some())?;
                in_map = true;
                map = Some(String::new());
            }
            "seed" => {
                seed = value
                    .parse()
                    .map_err(|_| fail(line_number, format!("seed wants a whole number, not `{value}`")))?;
            }
            "area" => {
                once(area.is_some())?;
                let numbers = numbers::<4>(value).map_err(|why| fail(line_number, format!("area: {why}")))?;
                if numbers[0] >= numbers[2] || numbers[1] >= numbers[3] {
                    return Err(fail(line_number, "area is west,south,east,north with west < east and south < north".into()));
                }
                area = Some(numbers);
            }
            "shape" => {
                shapes.push(Shape::parse(value).map_err(|why| fail(line_number, why))?);
            }
            "tree" => {
                trees.push(parse_tree(value).map_err(|why| fail(line_number, why))?);
            }
            "birds" => {
                (sky_birds, only_bird) = match (value, BirdSpecies::named(value)) {
                    ("on", _) => (true, None),
                    ("off", _) => (false, None),
                    (_, Some(species)) => (true, Some(species)),
                    (other, None) => {
                        return Err(fail(
                            line_number,
                            format!("birds is on, off or a species ({}), not `{other}`", BirdSpecies::names()),
                        ))
                    }
                };
            }
            "animals" => {
                animals = match value {
                    "on" => true,
                    "off" => false,
                    other => {
                        return Err(fail(
                            line_number,
                            format!("animals is on or off, not `{other}`"),
                        ))
                    }
                };
            }
            "animal" => {
                placed_animals
                    .push(Placed::parse(value).map_err(|why| fail(line_number, why))?);
            }
            "walker" => {
                once(walker.is_some())?;
                walker = Some(Walk::parse(value).map_err(|why| fail(line_number, why))?);
            }
            "bird" => {
                birds.push(Bird::parse(value).map_err(|why| fail(line_number, why))?);
            }
            "camera" => {
                once(camera.is_some())?;
                camera = Some(parse_camera(value).map_err(|why| fail(line_number, why))?);
            }
            "wind" => {
                once(wind.is_some())?;
                wind = Some(Wind::parse(value).map_err(|why| fail(line_number, why))?);
            }
            "weather" => {
                once(weather.is_some())?;
                weather = Some(Pins::parse_sky(value).map_err(|why| fail(line_number, why))?);
            }
            "pins" => {
                once(held.is_some())?;
                held = Some(Pins::parse(value).map_err(|why| fail(line_number, why))?);
            }
            "weather-at" => {
                once(weather_at.is_some())?;
                if hour.is_some() {
                    return Err(fail(line_number, "`weather-at` says the hour, and `hour` is given".into()));
                }
                weather_at = Some(Moment::parse(value).map_err(|why| fail(line_number, why))?);
            }
            "hour" => {
                if weather_at.is_some() {
                    return Err(fail(line_number, "`weather-at` said the hour".into()));
                }
                once(hour.is_some())?;
                let asked: f64 = value.parse().map_err(|_| {
                    fail(line_number, format!("an hour is a number from 0 up to 24, not `{value}`"))
                })?;
                if let Some(why) = crate::sun::refusal(asked) {
                    return Err(fail(line_number, why));
                }
                hour = Some(asked);
            }
            "layer" => {
                once(layer.is_some())?;
                layer = Some(Layer::from_name(value).ok_or_else(|| {
                    fail(line_number, format!("layer is one of {}, not `{value}`", Layer::names()))
                })?);
            }
            "tide" => {
                once(tide.is_some())?;
                let asked: f64 = value.parse().map_err(|_| {
                    fail(line_number, format!("a tide is a number of hours after high water, not `{value}`"))
                })?;
                if let Some(why) = crate::tide::refusal(asked) {
                    return Err(fail(line_number, why));
                }
                tide = Some(asked);
            }
            "times" => {
                once(times.is_some())?;
                let mut list = Vec::new();
                for word in value.split(',') {
                    let time: f32 = word.trim().parse().map_err(|_| {
                        fail(line_number, format!("times are seconds from 0, not `{}`", word.trim()))
                    })?;
                    if !time.is_finite() || time < 0.0 {
                        return Err(fail(line_number, format!("times are seconds from 0, not `{time}`")));
                    }
                    list.push(time);
                }
                times = Some(list);
            }
            "passes" => {
                once(passes.is_some())?;
                passes = Some(parse_passes(value).map_err(|why| fail(line_number, why))?);
            }
            "quality" => {
                once(quality.is_some())?;
                quality = Some(Quality::from_name(value).ok_or_else(|| {
                    fail(line_number, format!("quality is one of {}, not `{value}`", Quality::names()))
                })?);
            }
            "sketch" => {
                once(sketch.is_some())?;
                sketch = Some(parse_sketch(value).map_err(|why| fail(line_number, why))?);
            }
            other => {
                return Err(fail(
                    line_number,
                    format!("`{other}` is not a key (shows, scene, map, seed, area, shape, tree, bird, birds, animal, animals, walker, camera, wind, weather, weather-at, pins, hour, tide, times, passes, quality, layer, sketch)"),
                ))
            }
        }
    }
    let missing = |key: &str| format!("{name}.{EXTENSION}: it has no `{key}:`");
    let scene = match kind {
        Some((_, kind)) if kind == "tiles" => {
            if !shapes.is_empty() || !trees.is_empty() || area.is_some() {
                return Err(format!(
                    "{name}.{EXTENSION}: a `tiles` scene has a `map:` and no shapes, trees or area"
                ));
            }
            let map = map
                .filter(|map| !map.trim().is_empty())
                .ok_or_else(|| missing("map"))?;
            Scene::Tiles { map, seed }
        }
        Some((_, kind)) if kind == "faked" => {
            if map.is_some() {
                return Err(format!(
                    "{name}.{EXTENSION}: a `faked` scene has shapes and an area, not a map"
                ));
            }
            if shapes.is_empty() && trees.is_empty() {
                return Err(missing("shape"));
            }
            Scene::Faked {
                area: area.ok_or_else(|| missing("area"))?,
                shapes,
                trees,
            }
        }
        Some((line, kind)) => {
            return Err(fail(
                line,
                format!("a scene is `tiles` or `faked`, not `{kind}`"),
            ))
        }
        None => return Err(missing("scene")),
    };
    let times = times.unwrap_or_else(|| vec![0.0]);
    if times.is_empty() {
        return Err(missing("times"));
    }
    let sky = weather;
    let mut pins = sky.unwrap_or_default().under(&held.unwrap_or_default());
    let still = (sky.is_some() || held.is_some()).then(|| pins.still());
    if let Some(wind) = wind {
        pins = pins.with_wind(wind);
    }
    let scenario = Scenario {
        name: name.to_string(),
        shows: shows.ok_or_else(|| missing("shows"))?,
        scene,
        camera: camera.ok_or_else(|| missing("camera"))?,
        wind: wind.unwrap_or_default(),
        weather: still,
        weather_at,
        pins,
        hour,
        tide,
        times,
        birds,
        sky_birds,
        animals,
        placed_animals,
        walker,
        only_bird,
        sketch,
        passes: passes.unwrap_or(Passes::NONE),
        quality: quality.unwrap_or(Quality::High),
        layer,
    };
    Ok(match weather_at {
        Some(moment) => scenario.at(moment),
        None => scenario,
    })
}

/// The colour of a trunk in the generator's drawing (its `TRUNK`), which a tree placed by hand has.
const TRUNK: [u8; 3] = [123, 98, 68];

/// `at=east,north radius=3 height=9 colour=5f7a3a growth=pine`: a tree placed by hand (colour and growth
/// may be left out: the drawing's plain tree, a crown). Its line round the crown is its
/// crown's colour at two thirds, as the drawing's are near enough.
fn parse_tree(text: &str) -> Result<StandingTree, String> {
    let (mut at, mut radius, mut height, mut colour) = (None, None, None, [95, 122, 58]);
    let mut growth = Growth::Crown;
    for word in text.split_whitespace() {
        let (key, value) = word
            .split_once('=')
            .ok_or_else(|| format!("`{word}` is not `name=value`"))?;
        let metres = |value: &str| {
            value
                .parse::<f64>()
                .ok()
                .filter(|metres| *metres > 0.0 && metres.is_finite())
                .ok_or_else(|| format!("{key} is metres over 0, not `{value}`"))
        };
        match key {
            "at" => at = Some(numbers::<2>(value).map_err(|why| format!("at: {why}"))?),
            "radius" => radius = Some(metres(value)?),
            "height" => height = Some(metres(value)?),
            "colour" => {
                let channel = |from: usize| {
                    value
                        .get(from..from + 2)
                        .and_then(|pair| u8::from_str_radix(pair, 16).ok())
                };
                colour = match (value.len(), channel(0), channel(2), channel(4)) {
                    (6, Some(red), Some(green), Some(blue)) => [red, green, blue],
                    _ => return Err(format!("colour is six hex digits (5f7a3a), not `{value}`")),
                };
            }
            "growth" => {
                growth = match value {
                    "crown" => Growth::Crown,
                    "pine" => Growth::Pine,
                    "apple" => Growth::Apple,
                    "birch" => Growth::Birch,
                    "alder" => Growth::Alder,
                    other => match Species::named(other) {
                        Some(species) => Growth::Species(species),
                        None => {
                            return Err(format!(
                                "growth is crown, pine, apple, birch, alder or a species \
                                 (oak, beech, ...: `atrium_tiles::Species::name`), not `{value}`"
                            ))
                        }
                    },
                }
            }
            other => {
                return Err(format!(
                    "`{other}` is not at, radius, height, colour or growth"
                ))
            }
        }
    }
    let [east, north] = at.ok_or("a tree needs at=east,north")?;
    let radius = radius.ok_or("a tree needs radius=metres")?;
    let height = height.ok_or("a tree needs height=metres")?;
    if height < radius {
        return Err(format!(
            "a tree of radius {radius} is at least as tall, not {height}"
        ));
    }
    let outline = colour.map(|channel| (f64::from(channel) * 2.0 / 3.0).round() as u8);
    Ok(StandingTree::placed(
        (east, north),
        radius,
        height,
        [colour, outline, TRUNK],
        growth,
    ))
}

/// `dof=tilt ao=on`: the passes a scenario is judged with, each optional.
fn parse_passes(text: &str) -> Result<Passes, String> {
    let mut passes = Passes::NONE;
    for word in text.split_whitespace() {
        match word.split_once('=') {
            Some(("dof", name)) => {
                passes.dof = DepthOfField::from_name(name).ok_or_else(|| {
                    format!("dof is one of {}, not `{name}`", DepthOfField::names())
                })?;
            }
            Some(("ao", "on")) => passes.occlusion = true,
            Some(("ao", "off")) => passes.occlusion = false,
            _ => return Err(format!("passes is `dof=<mode> ao=<on|off>`, not `{word}`")),
        }
    }
    Ok(passes)
}

fn numbers<const N: usize>(text: &str) -> Result<[f64; N], String> {
    let words: Vec<&str> = text.split(',').map(str::trim).collect();
    if words.len() != N {
        return Err(format!(
            "wants {N} numbers with commas between, not `{text}`"
        ));
    }
    let mut numbers = [0.0; N];
    for (slot, word) in numbers.iter_mut().zip(words) {
        *slot = word
            .parse::<f64>()
            .ok()
            .filter(|number| number.is_finite())
            .ok_or_else(|| format!("`{word}` is not a number"))?;
    }
    Ok(numbers)
}

pub fn parse_camera(text: &str) -> Result<Camera, String> {
    let mut view = None;
    let mut walk = None;
    let (mut tilt, mut turn) = (crate::camera::TILTED_DEGREES, 0.0);
    for word in text.split_whitespace() {
        let (key, value) = word
            .split_once('=')
            .ok_or_else(|| format!("`{word}` is not `name=value`"))?;
        match key {
            "view" => view = Some(numbers::<3>(value).map_err(|why| format!("view: {why}"))?),
            "walk" => walk = Some(numbers::<2>(value).map_err(|why| format!("walk: {why}"))?),
            "tilt" => {
                tilt = value
                    .parse()
                    .map_err(|_| format!("tilt is degrees, not `{value}`"))?
            }
            "turn" => {
                turn = value
                    .parse()
                    .map_err(|_| format!("turn is degrees, not `{value}`"))?
            }
            other => return Err(format!("`{other}` is not view, walk, tilt or turn")),
        }
    }
    let walking = walk.is_some();
    let [east, north, metres_across] = match (view, walk) {
        (Some(view), None) => view,
        // the metres across are what a walk shows a little ahead; the walk sets its own
        (None, Some([east, north])) => [east, north, crate::camera::WALK_FOCUS_METRES],
        _ => return Err("the camera needs view=east,north,metres or walk=east,north".into()),
    };
    if metres_across <= 0.0 {
        return Err("the view's metres across must be more than 0".into());
    }
    Ok(Camera {
        east,
        north,
        metres_across,
        tilt_degrees: tilt,
        turn_degrees: turn,
        walking,
    })
}

fn parse_sketch(text: &str) -> Result<Sketch, String> {
    let mut words = text.split_whitespace();
    let path = words
        .next()
        .ok_or("a sketch has a path under docs/sketches")?;
    if !path.starts_with("docs/sketches/") {
        return Err(format!("a sketch is under docs/sketches, not `{path}`"));
    }
    let mut crop = [0.0, 0.0, 1.0, 1.0];
    for word in words {
        let value = word
            .strip_prefix("crop=")
            .ok_or_else(|| format!("`{word}` is not crop=left,top,right,bottom"))?;
        crop = numbers::<4>(value).map_err(|why| format!("crop: {why}"))?;
    }
    let inside = crop.iter().all(|fraction| (0.0..=1.0).contains(fraction));
    if !inside || crop[0] >= crop[2] || crop[1] >= crop[3] {
        return Err(
            "crop is fractions of the sketch, left < right and top < bottom, from 0 to 1".into(),
        );
    }
    Ok(Sketch {
        path: PathBuf::from(path),
        crop,
    })
}

impl Scenario {
    /// The scenario with these values of its weather held besides its own. A rain that is said has its own wet land,
    /// not the scenario's.
    pub fn holding(mut self, pins: &Pins) -> Scenario {
        if pins.is_empty() {
            return self;
        }
        if pins.get(Quantity::Rain).is_some() {
            self.pins.release(&[Quantity::Wetness]);
        }
        self.pins = self.pins.under(pins);
        match self.weather_at {
            Some(moment) => self.at(moment),
            None => {
                let weather = self.pins.still();
                self.wind = weather.wind();
                self.weather = Some(weather);
                self
            }
        }
    }

    /// The scenario in the weather of `moment`, lit by the sun of its hour, with what it holds held.
    pub fn at(mut self, moment: Moment) -> Scenario {
        let weather = weather_at(moment, &self.pins, A_USUAL_MAP);
        self.weather_at = Some(moment);
        self.wind = weather.wind();
        self.weather = Some(weather);
        self.hour = Some(moment.hour);
        self
    }

    /// The scenario seen at another `hour` (the light's, `sun.rs`, and the weather's where it is worked out) and from another `camera` (`view=east,north,metres
    /// tilt=degrees turn=degrees`, as its `camera:` line), where they are given: what a picture or the tools ask for
    /// to look at a scenario at another time of day or closer, without a scenario of its own.
    pub fn seen(mut self, hour: Option<f64>, camera: Option<&str>) -> Result<Scenario, String> {
        if let Some(hour) = hour {
            if let Some(why) = crate::sun::refusal(hour) {
                return Err(why);
            }
            self = match self.weather_at {
                Some(moment) => self.at(Moment { hour, ..moment }),
                None => Scenario {
                    hour: Some(hour),
                    ..self
                },
            };
        }
        if let Some(camera) = camera {
            self.camera = parse_camera(camera)?;
        }
        Ok(self)
    }

    /// The scenario drawn at `quality` where one is given: the window starts at low, the scenarios are judged at high.
    pub fn at_quality(self, quality: Option<Quality>) -> Scenario {
        Scenario {
            quality: quality.unwrap_or(self.quality),
            ..self
        }
    }
}

/// The scenarios of a folder, by file name. A folder with a file that does not read is an error
/// that names the file and the line: nothing is skipped quietly.
pub fn load_all(directory: &Path) -> Result<Vec<Scenario>, String> {
    let mut files: Vec<PathBuf> = std::fs::read_dir(directory)
        .map_err(|why| format!("{} does not read: {why}", directory.display()))?
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .filter(|path| {
            path.extension()
                .is_some_and(|extension| extension == EXTENSION)
        })
        .collect();
    files.sort();
    files
        .iter()
        .map(|path| {
            let name = path
                .file_stem()
                .and_then(|stem| stem.to_str())
                .unwrap_or("?");
            let text = std::fs::read_to_string(path)
                .map_err(|why| format!("{} does not read: {why}", path.display()))?;
            parse(name, &text)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const FAKED: &str = "\
# a comment
shows: A beach
scene: faked
area: -420,-130,130,130
shape: beach shore=0 land=20
shape: pond radius=5 depth=1
camera: view=-60,0,160 tilt=55 turn=10
wind: 8,225
hour: 19.5
times: 0, 1.5
sketch: docs/sketches/a.png crop=0.1,0.2,0.5,0.6
";

    const TILES: &str = "\
shows: Tiles
scene: tiles
seed: 3
map:
  se se sa
   se se sa
camera: view=0,0,100
";

    #[test]
    fn a_scenario_has_the_weather_it_says_or_that_of_the_time_it_says_but_for_what_it_holds() {
        let read = |lines: &str| {
            let text = FAKED
                .replace("hour: 19.5\n", "")
                .replace("wind: 8,225\n", "");
            parse("beach", &format!("{text}{lines}\n"))
        };
        let plain = read("").unwrap();
        assert_eq!((plain.weather, plain.wind), (None, Wind::default()));
        let said = read("weather: 0.5,2\npins: dew=0.1").unwrap();
        let weather = said.weather.unwrap();
        assert_eq!(
            (weather.cover(), weather.rain(), weather.dew()),
            (0.5, 2.0, 0.1)
        );
        // the model's day, with a wind of its own
        let day = read("weather-at: 2,4,10\nwind: 3,90").unwrap();
        let there = day.weather.unwrap();
        assert!(there.rain() > 1.0 && there.humidity() > 0.8, "{there}");
        assert_eq!(
            (day.hour, day.wind),
            (Some(10.0), Wind::new(3.0, 90.0).unwrap())
        );
        let later = day.clone().seen(Some(22.0), None).unwrap();
        assert_eq!(
            later.weather.unwrap().rain(),
            0.0,
            "another hour, its weather"
        );
        // and what is asked for over it: a rain brings its own wet land
        let held = said.holding(&Pins::parse("rain=30,wind_speed=9").unwrap());
        let weather = held.weather.unwrap();
        assert_eq!(
            (weather.cover(), weather.rain(), weather.dew()),
            (0.5, 30.0, 0.1)
        );
        assert_eq!((held.wind.speed(), weather.wetness()), (9.0, 1.0));
        assert!(read("weather-at: 2,4,10\nhour: 3").is_err());
        assert!(read("hour: 3\nweather-at: 2,4,10").is_err());
        assert!(read("pins: warmth=3").is_err());
    }

    #[test]
    fn a_faked_scenario_reads_with_every_part_of_it() {
        let scenario = parse("beach", FAKED).unwrap();
        assert_eq!(scenario.name, "beach");
        assert_eq!(scenario.shows, "A beach");
        let Scene::Faked { area, shapes, .. } = &scenario.scene else {
            panic!("faked")
        };
        assert_eq!(area, &[-420.0, -130.0, 130.0, 130.0]);
        assert_eq!(shapes.len(), 2);
        assert_eq!(
            scenario.camera,
            Camera {
                east: -60.0,
                north: 0.0,
                metres_across: 160.0,
                tilt_degrees: 55.0,
                turn_degrees: 10.0,
                walking: false,
            }
        );
        assert_eq!(scenario.wind, Wind::new(8.0, 225.0).unwrap());
        assert_eq!(scenario.hour, Some(19.5));
        assert_eq!(scenario.times, [0.0, 1.5]);
        let sketch = scenario.sketch.unwrap();
        assert_eq!(sketch.path, PathBuf::from("docs/sketches/a.png"));
        assert_eq!(sketch.crop, [0.1, 0.2, 0.5, 0.6]);
    }

    #[test]
    fn a_tiles_scenario_keeps_its_map_text_with_the_indent_of_its_rows() {
        let scenario = parse("tiles", TILES).unwrap();
        let Scene::Tiles { map, seed } = &scenario.scene else {
            panic!("tiles")
        };
        // two spaces are the file's indent; the space before the second row is the map's own
        assert_eq!(map, "se se sa\n se se sa\n");
        assert_eq!(*seed, 3);
        // no wind says the default wind, no hour the drawing's own light, no times says time 0, no sketch says none
        assert_eq!(scenario.wind, Wind::default());
        assert_eq!(scenario.hour, None);
        assert_eq!(scenario.times, [0.0]);
        assert_eq!(scenario.sketch, None);
        assert!(atrium_tiles::TileMap::parse(map).is_ok());
    }

    #[test]
    fn every_mistake_says_the_file_and_the_line() {
        let cases = [
            ("shows: x\nscene: faked\nbogus: 1\n", ":3:", "not a key"),
            ("shows: x\nshows: y\n", ":2:", "given twice"),
            ("shows: x\nscene: faked\narea: 0,0,1\n", ":3:", "4 numbers"),
            (
                "shows: x\nscene: faked\narea: 5,0,1,1\n",
                ":3:",
                "west < east",
            ),
            (
                "shows: x\nscene: faked\nshape: sandbank\n",
                ":3:",
                "not a shape",
            ),
            ("shows: x\nscene: faked\ncamera: tilt=5\n", ":3:", "view="),
            ("shows: x\nscene: faked\nwind: gale\n", ":3:", "wind"),
            (
                "shows: x\nscene: faked\nhour: 24\n",
                ":3:",
                "from 0 up to 24",
            ),
            ("shows: x\nscene: faked\nhour: late\n", ":3:", "an hour"),
            (
                "shows: x\nscene: faked\ntimes: 0,-1\n",
                ":3:",
                "seconds from 0",
            ),
            (
                "shows: x\nscene: faked\nsketch: elsewhere/a.png\n",
                ":3:",
                "docs/sketches",
            ),
            (
                "shows: x\nscene: faked\nsketch: docs/sketches/a.png crop=0.5,0,0.2,1\n",
                ":3:",
                "left < right",
            ),
            ("shows: x\nscene: sea\n", ":2:", "tiles` or `faked"),
            ("just words\n", ":1:", "key: value"),
        ];
        for (text, line, says) in cases {
            let error = parse("case", text).unwrap_err();
            assert!(error.starts_with("case.scenario"), "{error}");
            assert!(
                error.contains(line) && error.contains(says),
                "{text:?}: {error}"
            );
        }
    }

    #[test]
    fn what_a_scenario_lacks_is_said() {
        for (text, lacks) in [
            (
                "scene: faked\narea: 0,0,1,1\nshape: pond radius=1 depth=1\ncamera: view=0,0,10\n",
                "shows",
            ),
            (
                "shows: x\nscene: faked\nshape: pond radius=1 depth=1\ncamera: view=0,0,10\n",
                "area",
            ),
            (
                "shows: x\nscene: faked\narea: 0,0,1,1\ncamera: view=0,0,10\n",
                "shape",
            ),
            (
                "shows: x\nscene: faked\narea: 0,0,1,1\nshape: pond radius=1 depth=1\n",
                "camera",
            ),
            ("shows: x\nscene: tiles\ncamera: view=0,0,10\n", "map"),
            ("shows: x\ncamera: view=0,0,10\n", "scene"),
        ] {
            let error = parse("case", text).unwrap_err();
            assert!(error.contains(&format!("`{lacks}:`")), "{text:?}: {error}");
        }
        assert!(
            parse("case", &format!("{TILES}shape: pond radius=1 depth=1\n"))
                .unwrap_err()
                .contains("no shapes, trees or area")
        );
    }
}
