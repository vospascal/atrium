//! What the tools act on: a world the app shows, which is either the window's (the person's own, driven
//! over the control channel) or a headless one (the command line's own offscreen renderer on a map it is
//! given). The tools are written against this trait once and reached from the window, from the command
//! line and from MCP, so a tool means the same in all three.

use std::sync::Arc;

use atrium_tiles::{Place, Start, TileMap, Way};
use serde::Serialize;

use crate::by_size::Steps;
use crate::camera::CameraView;
use crate::control::survey::Survey;
use crate::debug_view::DebugView;
use crate::gesture::Button;
use crate::image::Image;
use crate::palette::Choice;
use crate::passes::{DepthOfField, Passes};
use crate::requests::MapSource;
use crate::scale_bar::{Bar, Step};
use crate::screen::Screen;
use crate::tree_forms::Counted;
use crate::weather::{FallsOn, Moment, Pins, Quantity, RainOn, Running};

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct WindState {
    /// Metres a second at 10 m.
    pub speed: f64,
    /// The compass direction it comes from, in degrees.
    pub from: f64,
}

/// The weather as an answer says it: every value by its name, the dew point that follows from them, the time it is
/// of, and which values are held.
fn weather_words<S: serde::Serializer>(
    weather: &Running,
    serializer: S,
) -> Result<S::Ok, S::Error> {
    let mut words = serde_json::Map::new();
    for quantity in Quantity::ALL {
        words.insert(quantity.name().into(), weather.now().value(quantity).into());
    }
    words.insert("dew_point".into(), weather.now().dew_point().into());
    let Moment { seed, day, hour } = weather.moment();
    words.insert("seed".into(), seed.into());
    words.insert("day".into(), day.into());
    words.insert("hour".into(), hour.into());
    let held: Vec<&str> = weather
        .pins()
        .held()
        .map(|(quantity, _)| quantity.name())
        .collect();
    words.insert("held".into(), held.into());
    words.serialize(serializer)
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct TimeState {
    /// The living water's clock now, in seconds.
    pub value: f64,
    pub paused: bool,
    /// Seconds of the clock for each second that passes.
    pub rate: f64,
}

/// The state of the world that the water is made from.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct WorldState {
    pub wind: WindState,
    #[serde(serialize_with = "weather_words")]
    pub weather: Running,
    pub time: TimeState,
    pub living_water: bool,
    /// What the water's drawing shows in place of the look (`debug_view.rs`), by name.
    #[serde(serialize_with = "debug_name")]
    pub debug: DebugView,
    /// The depth of field mode (`passes.rs`), by name.
    #[serde(serialize_with = "dof_name")]
    pub dof: DepthOfField,
    /// Whether the ambient occlusion is on.
    pub ao: bool,
    /// Every key of the water's look (water.look) and of the frame's (frame.look) with its value.
    pub look: serde_json::Value,
    /// From what size on the screen, in pixels, a thing, a line of it and its full form are drawn
    /// (`by_size.rs`); all 0 draws everything in full.
    pub sizes: Steps,
    /// Whether the ground is painted over the generator's drawing (`Screen::set_ground_paint`).
    pub ground_paint: bool,
    /// Whether the small plants are drawn (`plants.rs`).
    pub plants: bool,
    /// Whether the trees and their shadows are drawn.
    pub trees: bool,
    /// Whether the timber is drawn: fences, gates, stiles and bridges (`props`).
    pub timber: bool,
    /// Whether birds come into the window while the map is seen from afar (`birds/sky.rs`).
    pub birds: bool,
    /// Whether the map's animals are drawn (`animals`).
    pub animals: bool,
    /// Whether the map is heard (`sound`), which only a window can be.
    pub sound: bool,
    /// What it is heard on, once it is.
    #[serde(serialize_with = "output_name")]
    pub sound_on: crate::sound::Output,
    /// The hour of the day the light is the sun's of (`sun.rs`), local solar time; `null` is the
    /// drawing's own light.
    pub hour: Option<f64>,
    /// The tide, in hours after high water (`tide.rs`): 0 is high water, the drawing's sea.
    pub tide: f64,
    /// The share of the window's pixels each way the world is drawn at, then stretched over them with the
    /// controls drawn sharp after it (`Draw::WorldScale`): 1 is all of them.
    pub world_scale: f64,
    /// Whether the window's frames wait for the screen's refresh; left out headless, which has no screen.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub vsync: Option<bool>,
    /// How far the sea stands below high water at that tide, in metres.
    pub tide_fall: f64,
    /// Whether the day's clock runs and how fast (`daytime.rs`); it moves the hour and the tide
    /// together, and only in the window.
    pub day: crate::daytime::Day,
    /// How fast the window draws (`frame_rate.rs`): the last half second of frames it drew; left out
    /// headless and before the window has drawn half a second of them.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub frames: Option<crate::frame_rate::FrameRate>,
}

fn dof_name<S: serde::Serializer>(mode: &DepthOfField, serializer: S) -> Result<S::Ok, S::Error> {
    serializer.serialize_str(mode.name())
}

fn output_name<S: serde::Serializer>(
    output: &crate::sound::Output,
    serializer: S,
) -> Result<S::Ok, S::Error> {
    serializer.serialize_str(output.name())
}

fn debug_name<S: serde::Serializer>(view: &DebugView, serializer: S) -> Result<S::Ok, S::Error> {
    serializer.serialize_str(view.name())
}

/// What a `world` call changes; what is `None` stays.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct StateChange {
    /// Values of the weather to hold, the wind's among them, and to let go: first these are let go.
    pub pins: Pins,
    pub release: Vec<Quantity>,
    /// The seed the weather is worked out from, and the day of it.
    pub weather_seed: Option<u64>,
    pub weather_day: Option<u32>,
    pub time: Option<f64>,
    pub paused: Option<bool>,
    pub rate: Option<f64>,
    pub living_water: Option<bool>,
    pub debug: Option<DebugView>,
    pub dof: Option<DepthOfField>,
    pub ao: Option<bool>,
    /// Keys of the water's look and the frame's to set (`look.rs`), as the tool was given them.
    pub look: Option<serde_json::Map<String, serde_json::Value>>,
    pub sizes: Option<Steps>,
    pub ground_paint: Option<bool>,
    pub plants: Option<bool>,
    pub trees: Option<bool>,
    pub timber: Option<bool>,
    pub birds: Option<bool>,
    pub animals: Option<bool>,
    /// The sound on or off; a headless world has no device and refuses to turn it on.
    pub sound: Option<bool>,
    /// What the sound is heard on; refused headless as `sound` is.
    pub sound_on: Option<crate::sound::Output>,
    /// An hour to light the map by, or `Some(None)` for the drawing's own light again.
    pub hour: Option<Option<f64>>,
    /// The tide in hours after high water.
    pub tide: Option<f64>,
    /// Hours to move the day's clock, the hour and the tide together, after `hour` and `tide`.
    pub advance: Option<f64>,
    /// Whether the day's clock runs.
    pub day_playing: Option<bool>,
    /// The day's clock's speed, one of `daytime::SPEEDS`.
    pub day_speed: Option<f64>,
    /// The share of the pixels each way the world is drawn at (`Draw::WorldScale`).
    pub world_scale: Option<f64>,
    /// Whether the window's frames wait for the screen's refresh.
    pub vsync: Option<bool>,
}

impl StateChange {
    /// What it changes of what `screen` shows: its layers' switches (`Layer::change`) and the others like them.
    pub fn change_switches(&self, screen: &mut Screen) {
        let mut switch = |to: Option<bool>, set: fn(&mut Screen, bool)| {
            if let Some(on) = to {
                set(screen, on);
            }
        };
        switch(self.ground_paint, Screen::set_ground_paint);
        switch(self.living_water, Screen::set_living);
        switch(self.plants, Screen::set_plants);
        switch(self.trees, Screen::set_trees);
        switch(self.timber, Screen::set_timber);
        switch(self.birds, Screen::set_sky_birds);
        switch(self.animals, Screen::set_animals);
        if let Some(debug) = self.debug {
            screen.set_debug(debug);
        }
        let now = screen.passes();
        screen.set_passes(Passes {
            dof: self.dof.unwrap_or(now.dof),
            occlusion: self.ao.unwrap_or(now.occlusion),
        });
    }

    /// What it changes of the weather of `screen`, once nothing of the change is refused. With `keeps_ground` the land
    /// gets wet and dries from what it is (`Running::pin`).
    pub fn change_weather(&self, screen: &mut Screen, keeps_ground: bool) {
        if self.weather_seed.is_some() || self.weather_day.is_some() {
            let now = screen.running_weather().moment();
            screen.set_weather_day(
                self.weather_seed.unwrap_or(now.seed),
                self.weather_day.unwrap_or(now.day),
            );
        }
        if !self.release.is_empty() {
            screen.release_weather(&self.release, keeps_ground);
        }
        if !self.pins.is_empty() {
            screen.pin_weather(&self.pins, keeps_ground);
        }
    }
}

/// A picture asked for: another size, and/or another camera than the world's own.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct ShotRequest {
    pub size: Option<(u32, u32)>,
    pub camera: Option<CameraView>,
}

/// A picture of the world, and what it was drawn with.
pub struct Shot {
    pub image: Image,
    pub camera: Option<CameraView>,
    pub state: WorldState,
    pub scale_factor: f64,
}

/// Where the person's pointer is and was.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct PointerInfo {
    /// The window's pixels, physical, from the top left.
    pub pixel: Option<(f64, f64)>,
    /// The ground under it, metres east and north.
    pub ground: Option<(f64, f64)>,
    /// Where the last click on the map was, metres east and north.
    pub last_click: Option<(f64, f64)>,
}

/// What an edit did.
#[derive(Debug, Clone, PartialEq)]
pub struct EditOutcome {
    /// The map's revision after the edit.
    pub revision: u64,
    /// Whether the map changed.
    pub changed: bool,
    /// What the app says in its title of it, if anything.
    pub note: Option<String>,
}

/// What `erase_way` takes away.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum WayErase {
    /// The parts of the drawn ways within `radius` metres of the point `at` (east, north).
    Near { at: (f64, f64), radius: f64 },
    /// The path the generator makes.
    Generated,
}

/// A press, a way across the window and a release of a mouse button, as a person's hand makes them.
#[derive(Debug, Clone, PartialEq)]
pub struct Drag {
    /// The button pressed at the first pixel; with none, the pointer only moves over the pixels.
    pub button: Option<Button>,
    /// The window's pixels, physical, from the top left, in the order the pointer goes over them.
    pub pixels: Vec<(f64, f64)>,
    /// Whether Shift is held.
    pub shift: bool,
    /// Whether the button comes up at the last pixel; if not it stays down, and the next drag with
    /// the same button goes on with it.
    pub release: bool,
}

/// Something of the world asked to come to life now (the `spawn` tool, the `N` key): what, round which
/// place in metres east and north (the middle of the view if not said), and how many times life size it is
/// drawn (its own if not said). What can come today is a bird of a species.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Spawn {
    pub what: crate::birds::Species,
    pub at: Option<[f64; 2]>,
    pub size: Option<f64>,
}

pub trait World {
    /// `"window"` or `"headless"`.
    fn kind(&self) -> &'static str;
    fn source(&self) -> &MapSource;
    /// The map's source in words, for the server to say what it is driving.
    fn source_description(&self) -> String {
        let source = self.source();
        match (&source.file, source.blank) {
            (Some(file), _) => format!("file {}, seed {}", file.display(), source.seed),
            (None, Some(kind)) => format!("one {} tile, seed {}", kind.name(), source.seed),
            (None, None) => format!(
                "a {}x{} {} start map, seed {}",
                source.start_size.0,
                source.start_size.1,
                source.start.coast().name(),
                source.seed
            ),
        }
    }
    fn map(&self) -> &TileMap;
    /// How many edits the map has had.
    fn revision(&self) -> u64;
    /// The generator's layout of the map as it is now.
    fn pieces(&mut self) -> Result<Arc<Survey>, String>;
    /// The size of the picture the world draws, in pixels.
    fn size(&self) -> (u32, u32);
    /// Where the camera is, once the map is laid out and fitted.
    fn camera(&mut self) -> Option<CameraView>;
    /// Moves the camera; in a window, the person's own view moves.
    fn set_camera(&mut self, view: CameraView) -> Result<(), String>;
    /// A step of the zoom, as the + and the - of the scale make it.
    fn zoom(&mut self, step: Step) -> Result<(), String>;
    /// The scale's line as the screen shows it: the metres it stands for and its length in logical
    /// pixels. Nothing before the map is laid out.
    fn scale(&mut self) -> Option<Bar>;
    /// How many metres the eye is over the ground at the point the camera looks at, as the scale's panel
    /// says it. Nothing before the map is laid out.
    fn eye_above_ground(&mut self) -> Option<f64>;
    /// How many metres a pixel is across at the point looked at. Nothing before the map is laid out.
    fn metres_per_pixel(&mut self) -> Option<f64>;
    /// What a frame of the camera's view draws of the trees, counted.
    fn trees_counted(&mut self) -> Counted;
    /// What a frame of the camera's view asks of the small plants, counted.
    fn plants_counted(&mut self) -> crate::plants::Counted;
    fn state(&self) -> WorldState;
    fn change_state(&mut self, change: &StateChange) -> Result<(), String>;
    /// The ground under a pixel of the current view.
    fn pixel_to_ground(&mut self, x: f64, y: f64) -> Option<(f64, f64)>;
    fn pointer(&mut self) -> PointerInfo;
    /// Applies a kind or a tool of the palette to the tile at `place`, as a click does, and says what it did.
    fn paint(&mut self, place: Place, choice: Choice) -> Result<EditOutcome, String>;
    fn undo(&mut self) -> Result<EditOutcome, String>;
    /// Chooses a row of the palette as a click on it does: a tool or a kind of tile.
    fn choose(&mut self, choice: Option<Choice>) -> Result<(), String>;
    /// The row of the palette that is chosen.
    fn choice(&self) -> Option<Choice>;
    /// Moves the pointer over `drag`'s pixels with its button pressed through the window's own input
    /// code, as a person's hand does, and says what it did to the map. A headless world has no
    /// pointer and refuses.
    fn drag(&mut self, drag: &Drag) -> Result<EditOutcome, String>;
    /// Draws a way on the map, as a drawing tool does, or says why it cannot be drawn.
    fn draw_way(&mut self, way: Way) -> Result<EditOutcome, String>;
    /// Erases ways, or the generated path, and says what it did.
    fn erase_way(&mut self, erase: WayErase) -> Result<EditOutcome, String>;
    /// Says how many days it is since a storm, or nothing (`None`): an edit of the map, as the bar and the
    /// muis of a sandy beach follow it.
    fn set_days_since_storm(&mut self, days: Option<u32>) -> Result<EditOutcome, String>;
    /// Another start map in place of the map, shown whole; the revision goes on, and the history is
    /// emptied (`Session::start_again`). `start_size` is the columns and rows `start` was made from (a
    /// `Start` does not say them), kept in the world's source. Refused while a stroke is being drawn.
    fn start_again(
        &mut self,
        start: Start,
        start_size: (usize, usize),
        seed: u64,
    ) -> Result<EditOutcome, String>;
    fn screenshot(&mut self, request: &ShotRequest) -> Result<Shot, String>;
    /// What a frame of the view costs and draws (`stats.rs`); with `parts`, what each part of it costs
    /// is measured first by drawing the frame without it (`bench::profile::parts`), which holds the
    /// window a second or two.
    fn stats(&mut self, parts: bool) -> Result<crate::stats::Stats, String>;
    /// Shows the stats panel in the window, or not; a headless world has no window and refuses.
    fn show_stats(&mut self, on: bool) -> Result<(), String>;
    /// Brings what was asked for to life at the world's moment, and says where it is and for how long.
    fn spawn(&mut self, spawn: &Spawn) -> Result<crate::birds::Called, String>;
    /// The animal at a point of the ground at this moment, with what it is doing.
    fn animal_at(&mut self, east: f64, north: f64) -> Option<crate::animals::Found>;
    /// The rain on a point of the ground now, which is `falls_on`.
    fn rain_on(&mut self, east: f64, north: f64, falls_on: Option<FallsOn>) -> RainOn;
    /// The weather as it is heard, at the world's moment.
    fn sky(&mut self) -> crate::sound::Sky;
    /// The birds and the animals round a listener at a point, at the world's moment.
    fn creatures(&mut self, east: f64, north: f64) -> crate::sound::Creatures;
}
