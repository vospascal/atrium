//! What the window shows and how a scroll, a pinch, a drag or a click on it is
//! read: the camera on the map, the chunks of the page, their detail and the
//! palette. The window and the offscreen picture both go through this, so the
//! picture shows what the window would.

use std::collections::{BTreeMap, BTreeSet};
use std::time::Duration;

use atrium_tiles::Piece;

use std::sync::Arc;

use crate::by_size::Steps;
use crate::camera::{Camera, TILTED_DEGREES, WALK_TILT_DEGREES};
use crate::carried::Carried;
use crate::chunks;
use crate::clouds::CloudWords;
use crate::debug_view::DebugView;
use crate::derived::{Derived, Worker};
use crate::detail::{Detail, Next};
use crate::fog_field::FogGrounds;
use crate::geometry::{MetreRect, PixelRect};
use crate::gesture;
use crate::ground_shadow::GroundShadows;
use crate::hover::{self, Hover};
use crate::image::Image;
use crate::land::Land;
use crate::layers::{self, Layer, Switches};
use crate::look::{self, Look};
use crate::palette;
use crate::passes::{self, Passes};
use crate::path_preview::{self, Preview};
use crate::requests::MapSource;
use crate::rim::Side;
use crate::scale_bar::{self, Bar, Step};
use crate::scene::{self, Draw, FlatHex, LivingWater, ShownChunk};
use crate::shelter::Sheltered;
use crate::shown_page::ShownPage;
use crate::sight::Sight;
use crate::sun::Light;
use crate::terrain::{Terrain, WorldVertex};
use crate::tree_forms::Counted;
use crate::trees::Stand;
use crate::walk;
use crate::weather::{FallsOn, Moment, Pins, Quantity, RainOn, Running, Showers, Weather};
use crate::wet_ground::{Seen, Stretch, WetGround};
use crate::wind::{Wind, WindStep};

/// One line of a mouse wheel is this much zoom: a notch is a tenth.
const ZOOM_PER_WHEEL_LINE: f64 = 1.1;

/// How turning and tilting by dragging goes: a pixel of the pointer is this many degrees.
const DEGREES_PER_PIXEL: f64 = 0.25;

/// Walking, how far a line of a mouse wheel goes forward. By eye, at the walk's pace.
const WALK_METRES_PER_WHEEL_LINE: f64 = 4.0;

/// Walking, how far a pinch goes forward for the fingers' spread (0.02 is two percent). By eye.
const WALK_METRES_PER_PINCH: f64 = 100.0;

/// Walking, how many times further than the ground at the scale's distance two fingers and a
/// dragged button take the person. By eye, at the walk's pace.
const WALK_DRAG_FACTOR: f64 = 4.0;

/// Leaving a walk, the map is seen from this far: the ground round the person. By eye.
const AFTER_WALK_METRES_ACROSS: f64 = 120.0;

/// How far the wind that is drawn may be behind the weather's before it follows, in m/s and in degrees: steps too
/// small to see one of. By eye.
const WIND_STEP: f64 = 0.1;
const TURN_STEP: f64 = 1.0;

/// How the camera starts, before the first page fits it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Opening {
    pub tilt_degrees: f64,
    pub turn_degrees: f64,
    /// Close to the middle of the page, with this much ground across the map
    /// area, instead of the whole page.
    pub metres_across: Option<f64>,
}

/// How much ground is across the map area when a map starts from one tile: the
/// tile and the ring of spots round it, 88 m across, fill most of the width.
pub const BLANK_METRES_ACROSS: f64 = 130.0;

impl Opening {
    /// The opening for a map source, from the angles asked for if any.
    pub fn for_source(source: &MapSource, tilt: Option<f64>, turn: Option<f64>) -> Opening {
        Opening {
            tilt_degrees: tilt.unwrap_or(TILTED_DEGREES),
            turn_degrees: turn.unwrap_or(0.0),
            metres_across: source.blank.map(|_| BLANK_METRES_ACROSS),
        }
    }
}

impl Default for Opening {
    fn default() -> Opening {
        Opening {
            tilt_degrees: TILTED_DEGREES,
            turn_degrees: 0.0,
            metres_across: None,
        }
    }
}

/// Where a point of the window is.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Region {
    Palette {
        logical_y: f64,
    },
    /// A button of the scale in the bottom right corner (`scale_bar.rs`).
    Zoom(Step),
    /// The layers control in the bottom left corner of the map (`layers.rs`).
    Layers(layers::Hit),
    /// The day's panel beside it (`day_panel.rs`).
    Day(crate::day_panel::Hit),
    Map,
}

/// What a new page did to what the window holds.
pub struct PageChange {
    /// Chunks that are gone from the page.
    pub dropped: Vec<Piece>,
    /// Chunks whose detail (`detail.rs`) is of ground that is about to change, or
    /// gone: the renderer is to let go of it.
    pub detail_dropped: Vec<Piece>,
}

/// What a map's sea is besides the wind's, which comes with its pieces: the tides its current was solved at
/// (`atrium_tiles::Pieces::current_tides`) and the days since a storm, whose swell it has (`waves::storm_swell`).
/// A scene of no map's has the usual beach's tides and no storm.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct MapSea {
    pub tides: atrium_tiles::CurrentTides,
    pub days_since_storm: Option<u32>,
}

impl MapSea {
    pub fn of(pieces: &atrium_tiles::Pieces) -> MapSea {
        MapSea {
            tides: pieces.current_tides(),
            days_since_storm: pieces.days_since_storm(),
        }
    }
}

/// The day's panel's picture, or why it could not be drawn.
type PanelPicture = Result<Arc<Image>, String>;
/// The land past the map (`surroundings/`), by the revision of what stands on the chunks, the rim, the map's seed and
/// the colour of the sea.
type Surroundings = Derived<(u64, Vec<Side>, u64, [f32; 3]), Arc<[crate::surroundings::FarVertex]>>;

/// The crowns' shade on the dew, by the chunks' revision and the quarter hour; none before sunrise.
type DewShade = Derived<(u64, i64), Option<Arc<crate::dew_shade::ShadeMap>>>;

pub struct Screen {
    window_width: f64,
    window_height: f64,
    scale_factor: f64,
    camera: Option<Camera>,
    /// The ground held by a middle or right button that is down: east, north, up.
    held: Option<[f64; 3]>,
    /// Whether the person is being placed (their button was pressed), and the ground under the
    /// pointer where they would stand.
    placing: bool,
    placing_over: Option<[f64; 3]>,
    /// The path being drawn, shown as a ribbon on the ground (`path_preview.rs`).
    path_preview: Option<Preview>,
    /// The tile under the pointer while a kind is chosen, lit up (`hover.rs`).
    hover: Option<Hover>,
    /// The arrows held for walking, and when the person last moved by them.
    walk_held: walk::Held,
    walked_at: Option<Duration>,
    /// The heights of the chunks that are shown.
    terrain: Terrain,
    /// What the shown map's sea is besides the wind's.
    map_sea: MapSea,
    /// The landmarks on `terrain`, placed when a frame first asks after a chunk came or went: placing them
    /// is a model of a quarter of a million vertices, 1.5 ms, and was done every frame.
    landmarks: std::sync::OnceLock<crate::landmarks::Placed>,
    /// The lighthouses' lamps on `terrain`, found with the landmarks.
    lamps: std::sync::OnceLock<Vec<crate::landmarks::Lamp>>,
    /// What casts the landmarks' shadows by the sun, found with the landmarks.
    casters: std::sync::OnceLock<Arc<[crate::trees::TreeInstance]>>,
    /// The timber props of the chunks, placed.
    props: crate::props::Placed,
    /// The birds put over the map by hand (a scenario's): where each is comes from the living water's time
    /// and the wind.
    birds: Vec<crate::birds::Bird>,
    /// Whether birds come into the window while the map is seen from afar, and those that have
    /// (`birds::Sky`): brought to the frame's moment and view when the frame's draws are asked for.
    sky_birds: bool,
    /// The animals of the chunks that are shown (`animals`), and whether they are drawn.
    animals: crate::animals::Animals,
    animals_on: bool,
    sky: std::sync::Mutex<crate::birds::Sky>,
    /// The one species that comes by the clock, or each as the ground under the window says.
    only_bird: Option<crate::birds::Species>,
    /// What the shown map's tiles are, which says which birds come over them.
    underfoot: crate::birds::Underfoot,
    /// The walls along the rim with what they were made from: made again only when that changes or a chunk comes or
    /// goes, where they were made for every frame. The land and sea past it, walking, are the worker's.
    walls: Kept<Vec<Side>>,
    surroundings: std::sync::Mutex<Surroundings>,
    /// The map's seed, which the land past it is made from.
    seed: u64,
    opening: Opening,
    shown: ShownPage,
    detail: Detail,
    palette_size: Option<(f64, f64)>,
    /// The scale's picture that is in the renderer: what it says, at which scale of the screen,
    /// and its size in physical pixels.
    scale_picture: Option<(scale_bar::Says, f64, (f64, f64))>,
    /// The day's panel's picture as it was last drawn, of what it shows and the scale (its bits).
    day_panel_made: Derived<(crate::day_panel_svg::Shown, u64), PanelPicture>,
    /// Whether the layers' panel is open.
    layers_open: bool,
    /// The layers control's picture that is in the renderer: open or not, the layer it shows, at which
    /// scale of the screen, and its size in physical pixels.
    layers_picture: Option<(bool, Layer, f64, (f64, f64))>,
    /// The day's panel's picture that is in the renderer: what it shows, at which scale, and its size in
    /// physical pixels.
    day_panel_picture: Option<(crate::day_panel_svg::Shown, f64, (f64, f64))>,
    /// The stats panel's lines while it is shown (`stats.rs`), and its picture that is in the renderer:
    /// the lines, at which scale, and its size in physical pixels.
    stats_lines: Option<Vec<String>>,
    stats_picture: Option<(Vec<String>, f64, (f64, f64))>,
    /// The chunks that have water, each with the ground its moving water is on, if it has any.
    waters: BTreeMap<Piece, Option<MetreRect>>,
    /// Where the sea's waves get to under the wind, from the chunks that have arrived (`shelter.rs`).
    sheltered: Sheltered,
    /// The crowns' shade on the dew (`dew_shade.rs`), of the chunks' revision (`stands`) and the quarter hour of
    /// the day.
    dew_shade: std::cell::RefCell<DewShade>,
    /// Counts the changes of what stands on the chunks.
    stands: u64,
    /// The thread the maps that follow the clock and the weather are made on, in a window (`derived.rs`).
    worker: Option<Worker>,
    /// The ground's shadow by the sun, from the chunks that have arrived (`ground_shadow.rs`).
    ground_shadows: GroundShadows,
    fog_grounds: FogGrounds,
    /// Whether the water is painted over the drawing and moves (the `W` key).
    living: bool,
    /// Whether the small plants are drawn.
    plants: bool,
    /// Whether the trees and their shadows are drawn.
    trees: bool,
    /// Whether the fences, gates, stiles and bridges are drawn.
    timber: bool,
    /// Whether the ground is painted over its drawing.
    ground_paint: bool,
    /// The hour of the day the light is the sun's of; the drawing's own light when `None`.
    hour: Option<f64>,
    /// The tide in hours after high water: 0, high water, is the drawing's sea.
    tide: f64,
    /// The day's clock, which moves `hour` and `tide` together (`daytime.rs`).
    day: crate::daytime::Day,
    /// The living water's time, in seconds.
    seconds: f32,
    /// The weather of the world as time goes on.
    weather: Running,
    /// The wind that is drawn, which follows the weather's by small steps (`follow_the_wind`), and what has gone by
    /// with it.
    carried: Carried,
    /// The water the rain left on the ground, place by place.
    wet_ground: WetGround,
    /// What the water's drawing shows in place of the look (`debug_view.rs`).
    debug: DebugView,
    /// The numbers of the water's look (`look.rs`).
    look: Arc<Look>,
    /// Which passes over the finished frame are on, and the numbers of their look (`frame.look`).
    passes: Passes,
    frame_look: Arc<Look>,
    /// From what size on the screen a thing, a line of it and its full form are drawn (`by_size.rs`).
    steps: Steps,
    /// The share of the window's pixels each way the world is drawn at (`Draw::WorldScale`).
    world_scale: f64,
    /// Whether the palette's strip is at the left of the window and the scale in its bottom right
    /// corner (the bench has neither).
    controls_shown: bool,
}

/// Triangles made from `K` and from the chunks, kept until either changes: what a frame draws that only an edit
/// or a chunk changes, made for every frame before 2026-12-16.
#[derive(Debug, Default)]
struct Kept<K> {
    made: std::sync::Mutex<Option<(K, Arc<[WorldVertex]>)>>,
}

impl<K: PartialEq> Kept<K> {
    /// What `make` makes from `from`: the kept triangles if they were made from the same.
    fn of(&self, from: K, make: impl FnOnce() -> Vec<WorldVertex>) -> Arc<[WorldVertex]> {
        let mut made = self
            .made
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        match &*made {
            Some((kept_from, triangles)) if *kept_from == from => triangles.clone(),
            _ => {
                let triangles: Arc<[WorldVertex]> = Arc::from(make());
                *made = Some((from, triangles.clone()));
                triangles
            }
        }
    }

    /// Made again at the next frame: a chunk came or went.
    fn forget(&mut self) {
        *self
            .made
            .get_mut()
            .unwrap_or_else(|poisoned| poisoned.into_inner()) = None;
    }
}

impl Screen {
    /// A chunk came or went: the landmarks, the walls and the surroundings on the chunks are made again.
    fn forget_what_stands_on_the_chunks(&mut self) {
        self.landmarks = std::sync::OnceLock::new();
        self.lamps = std::sync::OnceLock::new();
        self.casters = std::sync::OnceLock::new();
        self.stands += 1;
        self.walls.forget();
    }

    pub fn new(window_width: f64, window_height: f64, scale_factor: f64) -> Screen {
        Screen {
            window_width,
            window_height,
            scale_factor,
            camera: None,
            held: None,
            placing: false,
            placing_over: None,
            path_preview: None,
            hover: None,
            walk_held: walk::Held::default(),
            walked_at: None,
            terrain: Terrain::new(),
            map_sea: MapSea::default(),
            landmarks: std::sync::OnceLock::new(),
            lamps: std::sync::OnceLock::new(),
            casters: std::sync::OnceLock::new(),
            props: crate::props::Placed::default(),
            birds: Vec::new(),
            sky_birds: false,
            animals: crate::animals::Animals::default(),
            animals_on: true,
            only_bird: None,
            underfoot: crate::birds::Underfoot::default(),
            sky: std::sync::Mutex::default(),
            walls: Kept::default(),
            surroundings: std::sync::Mutex::default(),
            seed: 0,
            opening: Opening::default(),
            shown: ShownPage::default(),
            detail: Detail::default(),
            palette_size: None,
            scale_picture: None,
            layers_open: false,
            layers_picture: None,
            day_panel_picture: None,
            day_panel_made: Derived::default(),
            stats_lines: None,
            stats_picture: None,
            waters: BTreeMap::new(),
            sheltered: Sheltered::default(),
            dew_shade: std::cell::RefCell::default(),
            stands: 0,
            worker: None,
            ground_shadows: GroundShadows::default(),
            fog_grounds: FogGrounds::default(),
            living: true,
            plants: true,
            trees: true,
            timber: true,
            ground_paint: true,
            hour: None,
            tide: 0.0,
            day: crate::daytime::Day::default(),
            seconds: 0.0,
            weather: Running::asked_for(0, None, &Pins::default()),
            carried: Carried::since_the_start(Wind::default(), None),
            wet_ground: WetGround::default(),
            debug: DebugView::Off,
            look: look::WATER.defaults(),
            passes: Passes::START,
            frame_look: look::FRAME.defaults(),
            steps: Steps::default(),
            world_scale: 1.0,
            controls_shown: true,
        }
    }

    /// Whether the water is painted over the drawing and moves.
    pub fn set_living(&mut self, living: bool) {
        self.living = living;
    }

    /// The `W` key: the water the drawing has, or the living water over it.
    pub fn water_toggled(&mut self) {
        self.living = !self.living;
    }

    /// Whether the living water is on.
    pub fn living(&self) -> bool {
        self.living
    }

    /// The wind of the world is held at `wind`.
    pub fn set_wind(&mut self, wind: Wind) {
        self.pin_weather(&Pins::default().with_wind(wind), true);
    }

    /// The wind has been `wind` since the world's time began, so that a picture is of its time and its wind
    /// alone, whatever was drawn before it (the shader bench), and so is the ground.
    pub fn wind_since_the_start(&mut self, wind: Wind) {
        if wind != self.wind() {
            self.set_wind(wind);
        }
        self.carried = Carried::since_the_start(wind, self.map_sea.days_since_storm);
        self.wet_ground.unsettle();
    }

    /// Works out what the hours before now left on the ground, where that is not known yet, and waits for it: for a
    /// picture. A window has it by and by (`step_the_ground`).
    pub fn settle_the_ground(&mut self) {
        if self.weather.wets_the_ground() && self.wet_ground.is_unsettled() {
            let past = self.weather.past(self.clouds_drift());
            self.wet_ground.settle(&past);
        }
    }

    /// The time was set and not lived through: the ground is what the hours before it made.
    pub fn unsettle_the_ground(&mut self) {
        self.wet_ground.unsettle();
    }

    /// The whole of the map's ground is brought up to now: for a picture.
    pub fn catch_up_the_ground(&mut self) {
        let drift = self.clouds_drift();
        let hour = self.weather.moment().hour;
        let now = Stretch::of(0.0, self.weather.now(), hour, drift);
        self.wet_ground.catch_up(&now);
    }

    /// `hours` have gone by for the ground since the last frame.
    pub fn step_the_ground(&mut self, hours: f64) {
        if !self.weather.wets_the_ground() {
            return;
        }
        let drift = self.clouds_drift();
        let hour = self.weather.moment().hour;
        let now = Stretch::of(hours, self.weather.now(), hour, drift);
        let weather = self.weather.clone();
        self.wet_ground
            .step(&now, self.worker.as_ref(), move || weather.past(drift));
    }

    /// The rain on a point of the ground now, which is `falls_on`.
    pub fn rain_on(&self, east: f64, north: f64, falls_on: Option<FallsOn>) -> RainOn {
        let showers = Showers::of(self.weather(), self.clouds_drift());
        let own = self.weather.wets_the_ground();
        let water = own.then(|| self.wet_ground.at(east, north)).flatten();
        RainOn::of(&showers, [east, north], water, falls_on)
    }

    /// The flash of lightning that is alight at this moment, on this map's ground.
    fn lightning(&self) -> Option<passes::Lightning> {
        let (flash, light) = self.weather.flash()?;
        let [east, north] = flash.place;
        let ground = self.terrain.height_or_paper(east, north);
        let base = self.weather().cloud_base();
        Some(passes::Lightning {
            place: [east, north, flash.height()],
            light,
            channel: flash.channel(base, ground),
        })
    }

    /// The weather as the sound asks it: at a place, with its gusts and its showers where they are drawn.
    pub(crate) fn sky(&self) -> crate::sound::Sky {
        crate::sound::Sky::new(self.weather.clone(), self.carried, f64::from(self.seconds))
    }

    /// The birds and the animals as a listener at a point of the ground may hear them.
    pub(crate) fn creatures(&self, east: f64, north: f64) -> crate::sound::Creatures {
        let animals = if self.animals_on {
            let (time, sky) = (f64::from(self.seconds), self.animal_sky());
            let reach = crate::sound::REACH_METRES;
            let ground = |east, north| self.terrain.height_or_paper(east, north);
            self.animals
                .within_earshot(east, north, reach, time, ground, sky)
        } else {
            Vec::new()
        };
        crate::sound::Creatures {
            birds: self.birds.clone(),
            sky: self
                .sky
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner())
                .clone(),
            animals,
            ground: self.terrain.height_or_paper(east, north),
        }
    }

    fn clouds_drift(&self) -> [f32; 4] {
        self.carried.clouds(f64::from(self.seconds))
    }

    /// What is drawn blows as the weather's wind does now. While the day goes by the wind changes a little all the
    /// time, and each change of what is drawn is a new sea and a new shelter behind the land: it follows when it is
    /// `WIND_STEP` or `TURN_STEP` behind. What a hand set is drawn exactly.
    fn follow_the_wind(&mut self, exactly: bool) {
        let (wind, drawn) = (self.weather.now().wind(), self.carried.wind());
        let turned = (wind.bearing_degrees() - drawn.bearing_degrees() + 180.0).rem_euclid(360.0);
        let behind = (wind.speed() - drawn.speed()).abs() >= WIND_STEP
            || (turned - 180.0).abs() >= TURN_STEP;
        if wind != drawn && (exactly || behind) {
            self.carry_on(wind, self.map_sea.days_since_storm);
        }
    }

    /// From now on it is `wind` that is drawn, with that storm's swell: what lies down the wind turns about the
    /// middle of the view.
    fn carry_on(&mut self, wind: Wind, days_since_storm: Option<u32>) {
        let (east, north) = self
            .camera
            .as_ref()
            .map_or((0.0, 0.0), |camera| camera.target());
        let seconds = f64::from(self.seconds);
        self.carried = self
            .carried
            .changed(wind, days_since_storm, seconds, [east, north]);
    }

    /// What a wind key does: the wind of the world changes by a step.
    pub fn wind_stepped(&mut self, step: WindStep) {
        self.set_wind(self.wind().stepped(step));
    }

    pub fn wind(&self) -> Wind {
        self.weather.now().wind()
    }

    pub fn weather(&self) -> &Weather {
        self.weather.now()
    }

    /// The weather as it goes on: its moment and what is held of it.
    pub fn running_weather(&self) -> &Running {
        &self.weather
    }

    /// The weather is `running` from here on. The day's hour is its hour from then on, whichever moves.
    pub fn set_running_weather(&mut self, running: Running) {
        self.weather = running;
        if let Some(extent) = self.shown.extent() {
            self.weather.set_over(extent);
        }
        self.weather.strikes_until(f64::from(self.seconds));
        self.wet_ground.unsettle();
        self.follow_the_wind(true);
    }

    /// Holds values of the weather at what `pins` says (`Running::pin`).
    pub fn pin_weather(&mut self, pins: &Pins, keeps_ground: bool) {
        self.weather.pin(pins, keeps_ground);
        self.weather.strikes_until(f64::from(self.seconds));
        if !keeps_ground {
            self.wet_ground.unsettle();
        }
        self.follow_the_wind(true);
    }

    /// Lets values of the weather go (`Running::release`).
    pub fn release_weather(&mut self, quantities: &[Quantity], keeps_ground: bool) {
        self.weather.release(quantities, keeps_ground);
        self.weather.strikes_until(f64::from(self.seconds));
        if !keeps_ground {
            self.wet_ground.unsettle();
        }
        self.follow_the_wind(true);
    }

    /// The weather is another seed's, or another day's, at the same hour.
    pub fn set_weather_day(&mut self, seed: u64, day: u32) {
        let moment = self.weather.moment();
        self.weather.set_moment(Moment {
            seed,
            day,
            ..moment
        });
        self.weather.strikes_until(f64::from(self.seconds));
        self.wet_ground.unsettle();
        self.follow_the_wind(true);
    }

    /// `hours` go by for the ground while the day stands still (`Running::ground_after`).
    pub fn ground_after(&mut self, hours: f64) {
        self.weather.ground_after(hours);
    }

    pub fn set_debug(&mut self, debug: DebugView) {
        self.debug = debug;
    }

    pub fn debug(&self) -> DebugView {
        self.debug
    }

    pub fn set_look(&mut self, look: Arc<Look>) {
        self.look = look;
    }

    pub fn look(&self) -> &Arc<Look> {
        &self.look
    }

    pub fn set_passes(&mut self, passes: Passes) {
        self.passes = passes;
    }

    pub fn passes(&self) -> Passes {
        self.passes
    }

    pub fn set_frame_look(&mut self, look: Arc<Look>) {
        self.frame_look = look;
    }

    pub fn frame_look(&self) -> &Arc<Look> {
        &self.frame_look
    }

    pub fn set_steps(&mut self, steps: Steps) {
        self.steps = steps;
    }

    pub fn steps(&self) -> Steps {
        self.steps
    }

    /// The share of the window's pixels each way the world is drawn at (`Draw::WorldScale`), from
    /// `WORLD_SCALE_LEAST` up to 1.
    pub fn set_world_scale(&mut self, world_scale: f64) {
        self.world_scale = world_scale.clamp(crate::scene::WORLD_SCALE_LEAST, 1.0);
    }

    pub fn world_scale(&self) -> f64 {
        self.world_scale
    }

    /// What a frame of this view draws of the trees, counted.
    /// Whether the small plants are drawn (`plants.rs`).
    pub fn set_plants(&mut self, plants: bool) {
        self.plants = plants;
    }

    pub fn plants(&self) -> bool {
        self.plants
    }

    /// Whether the ground is painted over its drawing (`water.wgsl`): the fields, the heath, the rock, the sand and the
    /// living water. Without it the map is shown by the drawing's own light on a clear dry day, whatever its hour and
    /// its weather.
    pub fn set_ground_paint(&mut self, ground_paint: bool) {
        self.ground_paint = ground_paint;
    }

    pub fn ground_paint(&self) -> bool {
        self.ground_paint
    }

    /// Whether the ground shown is the generator's drawing alone. (A debug view is the painting's shaders'.)
    fn shows_the_drawing(&self) -> bool {
        !self.ground_paint && self.debug == DebugView::Off
    }

    /// Whether the fences, gates, stiles and bridges are drawn.
    pub fn set_timber(&mut self, timber: bool) {
        self.timber = timber;
    }

    pub fn timber(&self) -> bool {
        self.timber
    }

    /// Whether the trees and their shadows are drawn.
    pub fn set_trees(&mut self, trees: bool) {
        self.trees = trees;
    }

    pub fn trees(&self) -> bool {
        self.trees
    }

    /// The light is the sun's at `hour` of the day (`sun.rs`), or the drawing's own again.
    /// The tide, in hours after high water (`tide.rs`).
    pub fn set_tide(&mut self, hours: f64) {
        self.tide = hours;
    }

    pub fn tide(&self) -> f64 {
        self.tide
    }

    /// Whether the day's clock runs and how fast (`daytime.rs`).
    pub fn day(&self) -> crate::daytime::Day {
        self.day
    }

    pub fn set_day(&mut self, day: crate::daytime::Day) {
        self.day = day;
    }

    /// The day's clock `hours` on: the sun's hour and the tide together (`daytime::advanced`), and the clouds with
    /// their rain, `clouds_seconds` of their drift (a clock that runs very fast leaves them behind).
    pub fn advance_day(&mut self, hours: f64, clouds_seconds: f64) {
        crate::frame_spans::timed("weather", || self.weather.pass(hours));
        self.carried = self.carried.clouds_ahead(clouds_seconds);
        crate::frame_spans::timed("follow the wind", || self.follow_the_wind(false));
        let (hour, tide) = crate::daytime::advanced(self.hour, self.tide, hours);
        self.hour = Some(hour);
        self.tide = tide;
    }

    /// The light is the sun's at `hour` of the day, or the drawing's own, and the weather is that hour's: noon's by
    /// the drawing's light.
    pub fn set_hour(&mut self, hour: Option<f64>) {
        self.hour = hour;
        self.weather.set_moment(Moment {
            hour: hour.unwrap_or(crate::daytime::FROM_DRAWN),
            ..self.weather.moment()
        });
        self.weather.strikes_until(f64::from(self.seconds));
        self.wet_ground.unsettle();
        self.follow_the_wind(true);
    }

    pub fn hour(&self) -> Option<f64> {
        self.hour
    }

    /// What a frame of the camera's view asks of the small plants.
    pub fn plants_counted(&self) -> crate::plants::Counted {
        let mut counted = crate::plants::Counted::default();
        for draw in self.draws(&[], &[], &[], None) {
            if let Draw::Plants { blocks, .. } = draw {
                counted.add(&blocks);
            }
        }
        counted
    }

    pub fn trees_counted(&self) -> Counted {
        let mut counted = Counted {
            standing: self
                .shown
                .chunks()
                .into_iter()
                .filter_map(|piece| self.terrain.tree_sizes(piece))
                .map(|sizes| u64::from(sizes.len()))
                .sum(),
            ..Counted::default()
        };
        for draw in self.draws(&[], &[], &[], None) {
            if let Draw::Trees { drawn, .. } = draw {
                counted.add(&drawn);
            }
        }
        counted
    }

    /// The living water's time is now `seconds`.
    pub fn set_seconds(&mut self, seconds: f32) {
        self.seconds = seconds;
        self.weather.strikes_until(f64::from(seconds));
    }

    /// These birds fly over the map from now on.
    pub fn set_birds(&mut self, birds: Vec<crate::birds::Bird>) {
        self.birds = birds;
    }

    /// What the map's tiles are: which birds come over them.
    pub fn set_underfoot(&mut self, underfoot: crate::birds::Underfoot) {
        self.underfoot = underfoot;
    }

    /// The map is laid out with this seed, from which the land past it is made too.
    pub fn set_seed(&mut self, seed: u64) {
        self.seed = seed;
    }

    /// Only birds of this species come by the clock, or each as the ground under the window says.
    pub fn set_only_bird(&mut self, only: Option<crate::birds::Species>) {
        self.only_bird = only;
    }

    /// Birds come into the window while the map is seen from afar, or none do and those in it are gone.
    pub fn set_sky_birds(&mut self, on: bool) {
        self.sky_birds = on;
        if !on {
            self.sky = std::sync::Mutex::default();
        }
    }

    /// The animals are drawn from now on, or not.
    pub fn set_animals(&mut self, on: bool) {
        self.animals_on = on;
    }

    pub fn animals_on(&self) -> bool {
        self.animals_on
    }

    /// One animal put down by hand, to do one thing (a scenario's `animal:` line).
    pub fn place_animal(&mut self, placed: &crate::animals::Placed) {
        self.animals.place(placed);
    }

    /// The animals put down by hand are taken away.
    pub fn clear_placed_animals(&mut self) {
        self.animals.clear_placed();
    }

    /// A walker who goes by a scenario's word for the animals to notice, instead of the person (`walker:`).
    pub fn set_walker(&mut self, walk: Option<crate::animals::Walk>) {
        self.animals.set_walk(walk);
    }

    /// What the animals have to take notice of: the person where they walk on the ground (the map seen from above has
    /// nobody on it), and the weather.
    fn animals_notice(&self) -> crate::animals::Notice {
        let wind = self.wind();
        let [east, north] = wind.towards();
        crate::animals::Notice {
            person: self
                .camera
                .as_ref()
                .filter(|camera| camera.is_walking())
                .map(|camera| (camera.view().east, camera.view().north)),
            weather: crate::animals::Weather {
                wind: wind.speed() as f32,
                blows: north.atan2(east) as f32,
                rain: self.weather().rain() as f32,
            },
        }
    }

    /// The animal at a point of the ground at this moment, if one is there.
    pub fn animal_at(&self, east: f64, north: f64) -> Option<crate::animals::Found> {
        self.animals
            .at(east, north, f64::from(self.seconds), self.animal_sky())
            .filter(|_| self.animals_on)
    }

    /// The hour and the tide, as the animals go by them.
    fn animal_sky(&self) -> crate::animals::Sky {
        crate::animals::Sky {
            fall: crate::tide::fall(self.tide),
            hour: self.hour,
        }
    }

    /// Whether birds come into the window while the map is seen from afar.
    pub fn sky_birds(&self) -> bool {
        self.sky_birds
    }

    /// A bird of a species comes into sight now because it was asked for (`birds::Sky::call`): round `at`
    /// or the middle of what the window shows, drawn `size` times life size or its species' own. It comes
    /// whether or not birds come by themselves.
    pub fn call_bird(
        &mut self,
        species: crate::birds::Species,
        at: Option<[f64; 2]>,
        size: Option<f64>,
    ) -> Result<crate::birds::Called, String> {
        let view = self.sky_view().ok_or("there is no camera yet")?;
        let wind = self.wind_blows();
        self.sky
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .call(species, size, at, f64::from(self.seconds), &view, wind)
    }

    /// What the window shows, as the birds of the sky need it (`birds::View`): the level they fly at, by the
    /// ground the camera looks at and how high the eye is, and the corners of what the window shows of that
    /// level. Nothing before there is a camera.
    fn sky_view(&self) -> Option<crate::birds::View> {
        let camera = self.camera.as_ref()?;
        let looks_at = camera.view();
        let area = camera.area();
        let corners_at = |level: f64| {
            let corner = |across: f64, down: f64| {
                camera
                    .plane_at(
                        area.left + area.width * across,
                        area.top + area.height * down,
                        level,
                    )
                    .map(|(east, north)| [east, north])
            };
            Some([
                corner(0.0, 0.0)?,
                corner(1.0, 0.0)?,
                corner(1.0, 1.0)?,
                corner(0.0, 1.0)?,
            ])
        };
        Some(crate::birds::View::of(
            self.terrain.height_or_paper(looks_at.east, looks_at.north),
            camera.pass_view().position,
            corners_at,
        ))
    }

    /// The wind as the air's movement: metres a second east and north.
    fn wind_blows(&self) -> [f64; 2] {
        let wind = self.wind();
        wind.towards().map(|part| part * wind.speed())
    }

    /// Whether the picture changes with time: a bird flies or may come, or the living water is on and some
    /// of it is in sight. A frame is drawn again and again for as long as this is so, and not otherwise.
    pub fn animating(&self) -> bool {
        self.walk_held.any()
            || self.worker.is_some() && self.sheltered.changing()
            || !self.birds.is_empty()
            || self.sky.lock().is_ok_and(|sky| sky.any())
            || self.sky_birds && self.sky_view().is_some_and(|view| view.afar())
            || self.animals_on
                && self.camera.as_ref().is_some_and(|camera| {
                    let camera = camera.scaled(self.world_scale);
                    self.animals
                        .any_seen(&camera.eye(), &self.steps, |east, north| {
                            self.terrain.height_or_paper(east, north)
                        })
                })
            || self.living
                && self.camera.as_ref().is_some_and(|camera| {
                    let sight = camera.sight();
                    self.waters.values().flatten().any(|wet| sight.sees(*wet))
                })
    }

    /// How the camera is to start. Only the first page uses it.
    pub fn open_with(&mut self, opening: Opening) {
        self.opening = opening;
    }

    /// The revision of the map the page is meant to show.
    pub fn revision(&self) -> Option<u64> {
        self.shown.revision()
    }

    pub fn resized(&mut self, window_width: f64, window_height: f64, scale_factor: f64) {
        let scale_changed = scale_factor != self.scale_factor;
        self.window_width = window_width;
        self.window_height = window_height;
        self.scale_factor = scale_factor;
        if scale_changed {
            self.palette_size = None;
        }
        let area = self.map_area();
        if let (Some(camera), Some(extent)) = (self.camera, self.shown.extent()) {
            self.camera = Some(camera.moved_to(extent, area));
        }
    }

    /// Takes the palette's strip and the scale away, so that the map has the whole window: the
    /// shader bench's.
    pub fn without_controls(&mut self) {
        self.controls_shown = false;
    }

    fn palette_width(&self) -> f64 {
        if self.controls_shown {
            (palette::WIDTH * self.scale_factor).round()
        } else {
            0.0
        }
    }

    fn map_area(&self) -> PixelRect {
        let left = self.palette_width();
        PixelRect {
            left,
            top: 0.0,
            width: (self.window_width - left).max(1.0),
            height: self.window_height.max(1.0),
        }
    }

    pub fn region_at(&self, x: f64, y: f64) -> Region {
        if x < self.palette_width() {
            return Region::Palette {
                logical_y: y / self.scale_factor,
            };
        }
        let layer = self.layers_corner().and_then(|(left, top)| {
            layers::hit(
                x / self.scale_factor - left,
                y / self.scale_factor - top,
                self.layers_open,
            )
        });
        if let Some(hit) = layer {
            return Region::Layers(hit);
        }
        let day = self.day_panel_corner().and_then(|(left, top)| {
            crate::day_panel::hit(x / self.scale_factor - left, y / self.scale_factor - top)
        });
        if let Some(hit) = day {
            return Region::Day(hit);
        }
        let step = self.scale_corner().and_then(|(left, top)| {
            scale_bar::step_at(x / self.scale_factor - left, y / self.scale_factor - top)
        });
        step.map_or(Region::Map, Region::Zoom)
    }

    /// Where the layers control's picture is, in logical pixels, if the controls are shown.
    fn layers_corner(&self) -> Option<(f64, f64)> {
        self.controls_shown.then(|| {
            layers::corner(
                self.palette_width() / self.scale_factor,
                self.window_height / self.scale_factor,
                self.layers_open,
            )
        })
    }

    /// Where the day's panel's picture is, in logical pixels, if the controls are shown.
    fn day_panel_corner(&self) -> Option<(f64, f64)> {
        self.controls_shown.then(|| {
            crate::day_panel::corner(
                self.palette_width() / self.scale_factor,
                (self.window_width - self.palette_width()) / self.scale_factor,
            )
        })
    }

    /// The hour under a point of the window on the day's panel's slider, wherever the point is up or
    /// down: a drag of the slider keeps it as the pointer strays off the track.
    pub fn day_slider_hour(&self, x: f64) -> Option<f64> {
        let (left, _) = self.day_panel_corner()?;
        Some(crate::day_panel::hour_at(x / self.scale_factor - left))
    }

    /// What the day's panel's picture is to show and at which scale, if the one in the renderer is not
    /// that (`day_panel_svg::keep_current`).
    pub fn day_panel_wanted(&self) -> Option<(crate::day_panel_svg::Shown, f64)> {
        self.day_panel_corner()?;
        let shown = crate::day_panel_svg::Shown::of(self.hour, self.tide, self.day);
        let held = self
            .day_panel_picture
            .as_ref()
            .is_some_and(|(held, scale, _)| *held == shown && *scale == self.scale_factor);
        (!held).then_some((shown, self.scale_factor))
    }

    /// A picture of the day's panel for the renderer to take in place of the one it has, with what it shows and at
    /// which scale: drawn here, or, with a worker, there, and then handed out when it is ready.
    pub fn day_panel_new(&mut self) -> Option<(crate::day_panel_svg::Shown, f64, PanelPicture)> {
        let (shown, scale_factor) = self.day_panel_wanted()?;
        let (key, image) = self.day_panel_made.current(
            (shown, scale_factor.to_bits()),
            self.worker.as_ref(),
            |held, now| held != now,
            |_| {
                let shown = crate::day_panel_svg::Shown::of(self.hour, self.tide, self.day);
                move || {
                    crate::rasterise::draw_svg(&crate::day_panel_svg::write(&shown), scale_factor)
                        .map(Arc::new)
                }
            },
        )?;
        let (shown, scale_factor) = (key.0.clone(), f64::from_bits(key.1));
        let held = self
            .day_panel_picture
            .as_ref()
            .is_some_and(|(held, scale, _)| *held == shown && *scale == scale_factor);
        (!held).then(|| (shown, scale_factor, image.clone()))
    }

    /// The day's panel's picture of `shown` at `scale_factor`, of this many pixels, is in the renderer.
    pub fn day_panel_drawn(
        &mut self,
        shown: crate::day_panel_svg::Shown,
        scale_factor: f64,
        width: u32,
        height: u32,
    ) {
        self.day_panel_picture = Some((shown, scale_factor, (f64::from(width), f64::from(height))));
    }

    /// Where the day's panel's picture is drawn, in physical pixels, once it is drawn.
    fn day_panel_drawing(&self) -> Option<PixelRect> {
        let (left, top) = self.day_panel_corner()?;
        let (_, _, (width, height)) = self.day_panel_picture.as_ref()?;
        Some(PixelRect {
            left: (left * self.scale_factor).round(),
            top: (top * self.scale_factor).round(),
            width: *width,
            height: *height,
        })
    }

    /// The stats panel is to say `lines`, or is not shown.
    pub fn set_stats_lines(&mut self, lines: Option<Vec<String>>) {
        if lines.is_none() {
            self.stats_picture = None;
        }
        self.stats_lines = lines;
    }

    /// What the stats panel's picture is to say and at which scale, if the one in the renderer is not
    /// that (`stats_svg::keep_current`).
    pub fn stats_wanted(&self) -> Option<(Vec<String>, f64)> {
        let lines = self.stats_lines.as_ref()?;
        let held = self
            .stats_picture
            .as_ref()
            .is_some_and(|(held, scale, _)| held == lines && *scale == self.scale_factor);
        (!held).then(|| (lines.clone(), self.scale_factor))
    }

    /// The stats panel's picture of `lines` at `scale_factor`, of this many pixels, is in the renderer.
    pub fn stats_drawn(&mut self, lines: Vec<String>, scale_factor: f64, width: u32, height: u32) {
        self.stats_picture = Some((lines, scale_factor, (f64::from(width), f64::from(height))));
    }

    /// Where the stats panel's picture is drawn, in physical pixels, while it is shown and drawn.
    fn stats_drawing(&self) -> Option<PixelRect> {
        self.stats_lines.as_ref()?;
        let (_, _, (width, height)) = self.stats_picture.as_ref()?;
        let (left, top) = crate::stats_svg::corner(
            self.palette_width() / self.scale_factor,
            (self.window_width - self.palette_width()) / self.scale_factor,
        );
        Some(PixelRect {
            left: (left * self.scale_factor).round(),
            top: (top * self.scale_factor).round(),
            width: *width,
            height: *height,
        })
    }

    /// The layer the map shows, read from its switches (`Layer::of`).
    pub fn layer(&self) -> Layer {
        Layer::of(&Switches {
            debug: self.debug,
            ground_paint: self.ground_paint,
            living_water: self.living,
            plants: self.plants,
            occlusion: self.passes.occlusion,
            trees: self.trees,
        })
    }

    /// The layers' button: the panel opens, or closes.
    pub fn layers_toggled(&mut self) {
        self.layers_open = !self.layers_open;
    }

    /// What the layers control's picture is to show and at which scale of the screen, if the one in the
    /// renderer is not that (`layers_svg::keep_current`).
    pub fn layers_wanted(&self) -> Option<(bool, Layer, f64)> {
        self.layers_corner()?;
        let wanted = (self.layers_open, self.layer(), self.scale_factor);
        let held = self
            .layers_picture
            .as_ref()
            .is_some_and(|(open, layer, scale, _)| (*open, *layer, *scale) == wanted);
        (!held).then_some(wanted)
    }

    /// The layers control's picture of `open` and `layer` at `scale_factor`, of this many pixels, is in
    /// the renderer.
    pub fn layers_drawn(
        &mut self,
        open: bool,
        layer: Layer,
        scale_factor: f64,
        width: u32,
        height: u32,
    ) {
        self.layers_picture = Some((
            open,
            layer,
            scale_factor,
            (f64::from(width), f64::from(height)),
        ));
    }

    /// Where the layers control's picture is drawn, in physical pixels: once it is drawn, and only while it
    /// is of the panel as it is now (open or not), since the two are of different sizes.
    fn layers_drawing(&self) -> Option<PixelRect> {
        let (left, top) = self.layers_corner()?;
        let (open, _, _, (width, height)) = self.layers_picture?;
        (open == self.layers_open).then(|| PixelRect {
            left: (left * self.scale_factor).round(),
            top: (top * self.scale_factor).round(),
            width,
            height,
        })
    }

    /// Where the scale's picture is, in logical pixels, if the scale is shown.
    fn scale_corner(&self) -> Option<(f64, f64)> {
        self.controls_shown.then(|| {
            scale_bar::corner(
                self.window_width / self.scale_factor,
                self.window_height / self.scale_factor,
            )
        })
    }

    /// The scale's line at the camera's scale: the metres it stands for and its length in logical
    /// pixels. Nothing before there is a camera.
    pub fn scale_bar(&self) -> Option<Bar> {
        self.camera
            .as_ref()
            .map(|camera| scale_bar::bar(camera.pixels_per_metre() / self.scale_factor))
    }

    /// How many metres a pixel of the screen is across at the point looked at. Nothing before there
    /// is a camera.
    pub fn metres_per_pixel(&self) -> Option<f64> {
        self.camera
            .as_ref()
            .map(|camera| 1.0 / camera.pixels_per_metre())
    }

    /// How many metres the eye is over the ground at the point the camera looks at: looking straight down,
    /// how far that ground is. Nothing before there is a camera.
    pub fn eye_above_ground(&self) -> Option<f64> {
        let camera = self.camera.as_ref()?;
        let looks_at = camera.view();
        let ground = self.terrain.height_or_paper(looks_at.east, looks_at.north);
        Some((camera.pass_view().position[2] - ground).max(0.0))
    }

    /// What the scale's picture is to say and at which scale of the screen, if the one in the
    /// renderer is not that (`scale_bar_svg::keep_current`).
    pub fn scale_wanted(&self) -> Option<(scale_bar::Says, f64)> {
        let bar = self.scale_corner().and(self.scale_bar())?;
        let walking = self.walking();
        // from eye height there is no one scale: the panel says so instead
        let says = scale_bar::Says {
            label: if walking {
                scale_bar::WALKING_LABEL.to_string()
            } else {
                bar.label()
            },
            above_ground: self
                .eye_above_ground()
                .filter(|_| !walking)
                .map(scale_bar::metres_said),
            person: walking || self.placing,
        };
        let held = self
            .scale_picture
            .as_ref()
            .is_some_and(|(said, scale, _)| *said == says && *scale == self.scale_factor);
        (!held).then_some((says, self.scale_factor))
    }

    /// The scale's picture that says `says` at `scale_factor`, of this many pixels, is in the renderer.
    pub fn scale_drawn(
        &mut self,
        says: scale_bar::Says,
        scale_factor: f64,
        width: u32,
        height: u32,
    ) {
        self.scale_picture = Some((says, scale_factor, (f64::from(width), f64::from(height))));
    }

    /// The scale as the frame draws it, in physical pixels.
    fn scale_drawing(&self) -> Option<scene::ScaleBar> {
        let (left, top) = self.scale_corner()?;
        let bar = self.scale_bar()?;
        let walking = self.walking();
        let physical = |x: f64, y: f64| {
            (
                (x * self.scale_factor).round(),
                (y * self.scale_factor).round(),
            )
        };
        let (picture_left, picture_top) = physical(left, top);
        Some(scene::ScaleBar {
            picture: self
                .scale_picture
                .as_ref()
                .map(|(_, _, (width, height))| PixelRect {
                    left: picture_left,
                    top: picture_top,
                    width: *width,
                    height: *height,
                }),
            strokes: if walking {
                Vec::new()
            } else {
                bar.strokes()
                    .into_iter()
                    .map(|[x, y, width, height]| {
                        let (stroke_left, stroke_top) = physical(left + x, top + y);
                        let (right, bottom) = physical(left + x + width, top + y + height);
                        PixelRect {
                            left: stroke_left,
                            top: stroke_top,
                            width: right - stroke_left,
                            height: bottom - stroke_top,
                        }
                    })
                    .collect()
            },
        })
    }

    /// A step of the zoom, as a button of the scale makes it: nearer or further about the point
    /// looked at, or the whole map in view from the tilt and the turn the camera has.
    pub fn zoom_stepped(&mut self, step: Step) {
        if step == Step::Walk {
            self.person_pressed();
            return;
        }
        match step.factor() {
            Some(factor) => self.zoomed(factor),
            None => {
                let area = self.map_area();
                if let (Some(camera), Some(extent)) = (self.camera, self.shown.extent()) {
                    self.camera = Some(Camera::fitted(
                        extent,
                        area,
                        camera.tilt_degrees(),
                        camera.turn_degrees(),
                    ));
                }
            }
        }
    }

    /// The whole of a page that covers `extent` in view, at the angles the camera has: another start map
    /// is shown from the moment it is chosen, not once its page has arrived. Nothing before the first
    /// page, which is fitted as the opening says.
    pub fn fitted_to(&mut self, extent: MetreRect) {
        let area = self.map_area();
        if let Some(camera) = self.camera {
            self.camera = Some(Camera::fitted(
                extent,
                area,
                camera.tilt_degrees(),
                camera.turn_degrees(),
            ));
        }
    }

    /// The ground at a point of the window, in metres east and north, which
    /// is where the ray through the pixel meets the surface: what a click, a
    /// stroke and a hover are over. Nothing before there is a camera, and nothing
    /// above the horizon.
    pub fn metres_at(&self, x: f64, y: f64) -> Option<(f64, f64)> {
        self.ground_point_at(x, y).map(|point| (point[0], point[1]))
    }

    /// The ground at a point of the window: where the ray through the pixel first
    /// meets the surface, as east, north and height (`Terrain::hit`), or the paper
    /// at height 0 where there is no surface under it.
    pub fn ground_point_at(&self, x: f64, y: f64) -> Option<[f64; 3]> {
        let (origin, direction) = self.camera.as_ref()?.ray(x, y);
        self.terrain.hit(origin, direction)
    }

    /// The page of the map as of `revision` is known: it covers `extent` and its
    /// drawing has `pieces`, of which `drawn` are about to be drawn again. This
    /// lists the chunks of the page before that are no longer on it, so that
    /// their pictures can go, and whether the detail was of ground that
    /// is about to change; it is nothing if this page is older than the one held.
    pub fn page_arrived(
        &mut self,
        revision: u64,
        extent: MetreRect,
        pieces: BTreeSet<Piece>,
        drawn: &[Piece],
    ) -> Option<PageChange> {
        let on_page = pieces.clone();
        let dropped = self.shown.page_arrived(revision, extent, pieces)?;
        self.weather.set_over(extent);
        self.ground_shadows.page(on_page);
        for piece in &dropped {
            self.terrain.remove(*piece);
            self.wet_ground.remove(*piece);
            self.animals.remove(*piece);
            self.props.changed(*piece);
            self.forget_what_stands_on_the_chunks();
            self.waters.remove(piece);
            self.sheltered.remove(*piece);
            self.ground_shadows.remove(*piece);
            self.fog_grounds.remove(*piece);
        }
        let area = self.map_area();
        // Only the first page fits the camera. After it the camera is in metres
        // and stays where it is when the page grows, so a tile added at the
        // edge does not make the map jump.
        let opening = self.opening;
        self.camera = Some(match self.camera {
            Some(camera) => camera.moved_to(extent, area),
            None => match opening.metres_across {
                None => Camera::fitted(extent, area, opening.tilt_degrees, opening.turn_degrees),
                Some(metres_across) => Camera::centred(
                    extent,
                    area,
                    extent.centre(),
                    metres_across,
                    opening.tilt_degrees,
                    opening.turn_degrees,
                ),
            },
        });
        self.sync_relief();
        // the detail is stale where the edit changes ground, and right everywhere else
        let detail_dropped = self.detail.changed(drawn.iter().chain(&dropped).copied());
        Some(PageChange {
            dropped,
            detail_dropped,
        })
    }

    /// What the shown map's sea is besides the wind's, which comes with its pieces.
    pub fn set_map_sea(&mut self, map_sea: MapSea) {
        let days = map_sea.days_since_storm;
        if days != self.map_sea.days_since_storm {
            self.carry_on(self.carried.wind(), days);
        }
        self.map_sea = map_sea;
    }

    /// A chunk arrived. This says whether it counts, and is then to be given to
    /// the renderer.
    pub fn chunk_arrived(&mut self, piece: Piece, land: &Land) -> bool {
        let counts = self.shown.chunk_arrived(piece);
        if counts {
            self.terrain.insert(piece, land);
            self.wet_ground.insert(piece, land.drains.clone());
            self.animals.insert(piece, land.habitat.clone());
            self.props.changed(piece);
            self.forget_what_stands_on_the_chunks();
            self.sheltered.insert(piece, land);
            self.ground_shadows.insert(piece, land);
            self.fog_grounds.insert(piece, land);
            match &land.water {
                Some(field) => {
                    self.waters.insert(piece, field.wet_bounds());
                }
                None => {
                    self.waters.remove(&piece);
                }
            }
            self.sync_relief();
        }
        counts
    }

    /// The trees of a chunk that is shown, standing on the ground as it is now.
    pub fn stand(&self, piece: Piece) -> Option<Stand> {
        self.terrain
            .trees(piece)
            .map(|trees| Stand::of(trees, &self.terrain))
    }

    /// The trees of the chunks in `arrived` and of the chunks beside them, standing on the ground as it is
    /// when all of them have come. A chunk's trees stand when it arrives, on what its neighbours hold
    /// then, and their shadows and the slope under the trees at its edge reach into the neighbours: where
    /// the neighbours are still of another map (`Session::start_again`: a chalk cliff under a Dutch
    /// wood) a shadow was draped over a cliff and stood in the air as a sheet. Chunks with no trees are
    /// left out.
    pub fn stands_beside(&self, arrived: &[Piece]) -> Vec<(Piece, Stand)> {
        let mut pieces = BTreeSet::new();
        for piece in arrived {
            for column in piece.column() - 1..=piece.column() + 1 {
                for row in piece.row() - 1..=piece.row() + 1 {
                    pieces.insert(Piece::new(column, row));
                }
            }
        }
        pieces
            .into_iter()
            .filter_map(|piece| self.stand(piece).map(|stand| (piece, stand)))
            .collect()
    }

    /// The outlines of the chunks that are shown on the screen, as the paper
    /// shows them, each as its corners in window pixels: where `--seams` looks for the
    /// borders of the chunks.
    pub fn chunk_outlines(&self) -> Vec<Vec<(f64, f64)>> {
        let Some(camera) = &self.camera else {
            return Vec::new();
        };
        self.shown
            .chunks()
            .into_iter()
            .map(|piece| {
                let ground = chunks::ground(piece);
                [
                    (ground.west, ground.north),
                    (ground.east, ground.north),
                    (ground.east, ground.south),
                    (ground.west, ground.south),
                ]
                .into_iter()
                .filter_map(|(east, north)| camera.project(east, north))
                .map(|at| (at.x, at.y))
                .collect()
            })
            .collect()
    }

    /// The ground the camera sees, once there is one.
    pub fn visible(&self) -> Option<Sight> {
        self.camera.as_ref().map(Camera::sight)
    }

    /// Shows exactly this: the camera looks at a point of the ground with
    /// `metres_across` metres across the map area there, from this angle. Nothing happens, and
    /// it says so, before a page has arrived: there is no ground to look at yet.
    pub fn look_at(
        &mut self,
        east: f64,
        north: f64,
        metres_across: f64,
        tilt_degrees: f64,
        turn_degrees: f64,
    ) -> bool {
        let Some(extent) = self.shown.extent() else {
            return false;
        };
        self.camera = Some(Camera::centred(
            extent,
            self.map_area(),
            (east, north),
            metres_across,
            tilt_degrees,
            turn_degrees,
        ));
        self.sync_relief();
        true
    }

    /// Shows a camera as the tools say it: looking at a point from a distance, or a person
    /// standing at it with their eyes `EYE_HEIGHT_METRES` above the ground there. Nothing happens,
    /// and it says so, before a page has arrived.
    pub fn show(&mut self, view: crate::camera::CameraView) -> bool {
        if !view.walking {
            return self.look_at(
                view.east,
                view.north,
                view.metres_across,
                view.tilt_degrees,
                view.turn_degrees,
            );
        }
        let Some(extent) = self.shown.extent() else {
            return false;
        };
        let ground = self.terrain.height(view.east, view.north).unwrap_or(0.0);
        self.camera = Some(Camera::walking(
            extent,
            self.map_area(),
            (view.east, view.north),
            ground,
            view.tilt_degrees,
            view.turn_degrees,
        ));
        self.sync_relief();
        true
    }

    /// The camera as the tools say it.
    pub fn camera_view(&self) -> Option<crate::camera::CameraView> {
        self.camera.as_ref().map(Camera::view)
    }

    /// The camera itself, to put back after a picture from another one.
    pub fn camera(&self) -> Option<Camera> {
        self.camera
    }

    pub fn restore_camera(&mut self, camera: Option<Camera>) {
        self.camera = camera;
    }

    /// The window's size in pixels and its scale factor.
    pub fn window(&self) -> (f64, f64, f64) {
        (self.window_width, self.window_height, self.scale_factor)
    }

    /// The camera knows how high the ground rises, for what it sees of it.
    fn sync_relief(&mut self) {
        let highest = self.terrain.tallest();
        if let Some(camera) = &mut self.camera {
            *camera = camera.with_relief(highest);
        }
    }

    /// Whether the camera is a person standing on the map.
    pub fn walking(&self) -> bool {
        self.camera.as_ref().is_some_and(Camera::is_walking)
    }

    /// The person's button: their circle follows the pointer over the ground until a click drops
    /// them (`drop_person`); pressed again, or walking, back to the map.
    pub fn person_pressed(&mut self) {
        if self.walking() {
            self.walk_toggled(None);
        } else {
            self.placing = !self.placing;
            self.placing_over = None;
        }
    }

    /// Whether the person is being placed: a click on the map drops them.
    pub fn placing(&self) -> bool {
        self.placing
    }

    /// The pointer is at `x`, `y` (window pixels): while the person is placed, their circle is on
    /// the ground under it, or nowhere off the ground.
    pub fn placing_pointer(&mut self, x: f64, y: f64) {
        if self.placing {
            self.placing_over = self.ground_point_at(x, y);
        }
    }

    /// The person is being placed and their circle lies at a point of the ground (`--placing`).
    pub fn placing_at(&mut self, east: f64, north: f64) {
        self.placing = true;
        self.placing_over = Some([east, north, self.terrain.height_or_paper(east, north)]);
    }

    /// Stops placing the person without dropping them (Escape).
    pub fn placing_cancelled(&mut self) {
        self.placing = false;
        self.placing_over = None;
    }

    /// Drops the person being placed on the ground under `x`, `y`: they stand there, facing the
    /// way the view faces. Whether they did: not off the ground, and not unless being placed.
    pub fn drop_person(&mut self, x: f64, y: f64) -> bool {
        if !self.placing || self.metres_at(x, y).is_none() {
            return false;
        }
        self.placing_cancelled();
        self.walk_toggled(Some((x, y)));
        true
    }

    /// The sky's colours at the hour, the day's with the drawing's own light (`sky.rs`), under `clouds`.
    fn sky_colours(
        &self,
        hour: Option<f64>,
        weather: &Weather,
        clouds: &CloudWords,
    ) -> crate::sky::Colours {
        let elevation = hour.map(|hour| crate::sun::Sun::at(hour).elevation.to_degrees());
        crate::sky::under_a_layer(
            crate::sky::colours(&self.frame_look, elevation),
            clouds.deep(),
            weather.one_layer() as f32,
        )
    }

    /// The path being drawn is shown as `preview`, or no path is (`None`).
    pub fn set_path_preview(&mut self, preview: Option<Preview>) {
        self.path_preview = preview;
    }

    /// The ribbon of the path being drawn, on the ground under it, in the look's colours.
    fn path_ribbon(&self) -> Vec<crate::terrain::WorldVertex> {
        let Some(preview) = &self.path_preview else {
            return Vec::new();
        };
        let byte = |channel: f32| (channel.clamp(0.0, 1.0) * 255.0).round() as u8;
        let colour = |name: &str| self.frame_look.colour(name).map(byte);
        path_preview::ribbon(
            preview,
            |east, north| self.terrain.height_or_paper(east, north),
            colour("path_preview_earth"),
            colour("path_preview_refused"),
            byte(self.frame_look.scalar("path_preview_alpha")),
        )
    }

    /// The tile under the pointer to light up is `hover`, or none is (`None`).
    pub fn set_hover(&mut self, hover: Option<Hover>) {
        self.hover = hover;
    }

    /// The light of the tile under the pointer, on the ground under it, by the look's numbers. Its veil is as
    /// high as the look says, and higher over a tile with trees: over their tops by the look's share, so that
    /// the box of light is round what stands on the tile.
    fn hover_light(&self) -> Vec<crate::terrain::WorldVertex> {
        let Some(hover) = &self.hover else {
            return Vec::new();
        };
        let byte = |channel: f32| (channel.clamp(0.0, 1.0) * 255.0).round() as u8;
        let look = &self.frame_look;
        let mut pieces: Vec<Piece> = hover
            .corners
            .iter()
            .map(|(east, north)| Piece::at(*east, *north))
            .collect();
        pieces.sort_unstable();
        pieces.dedup();
        let tallest_tree = pieces
            .into_iter()
            .filter_map(|piece| self.terrain.standing(piece))
            .flatten()
            .filter(|tree| scene::hexagon_holds(&hover.corners, tree.foot[0], tree.foot[1]))
            .map(|tree| tree.top)
            .fold(0.0, f64::max);
        hover::light(
            hover,
            &hover::Light {
                line: look.colour("hover_line").map(byte),
                mist: look.colour("hover_mist").map(byte),
                line_alpha: byte(look.scalar("hover_line_alpha")),
                line_width: f64::from(look.scalar("hover_line_width")),
                glow_alpha: byte(look.scalar("hover_glow_alpha")),
                glow_width: f64::from(look.scalar("hover_glow_width")),
                veil_alpha: byte(look.scalar("hover_veil_alpha")),
                veil_metres: f64::from(look.scalar("hover_veil_metres"))
                    .max(tallest_tree * f64::from(look.scalar("hover_veil_over_trees"))),
                ray_alpha: byte(look.scalar("hover_ray_alpha")),
            },
            |east, north| self.terrain.height_or_paper(east, north),
        )
    }

    /// The circle where the person would stand, at a pin's size on the screen.
    fn pin(&self) -> Vec<crate::terrain::WorldVertex> {
        let (Some([east, north, height]), Some(camera)) = (self.placing_over, &self.camera) else {
            return Vec::new();
        };
        let depth = camera.project_at(east, north, height).depth.max(1e-3);
        let radius = (crate::pin::RADIUS_LOGICAL_PIXELS * self.scale_factor
            / camera.pixels_per_metre_at(depth))
        .max(crate::pin::LEAST_RADIUS_METRES);
        crate::pin::circle((east, north), radius, |east, north| {
            self.terrain.height_or_paper(east, north)
        })
    }

    /// The `E` key: a person stands on the ground under `at` (a point of the window), or at the
    /// point looked at, facing the way the view faces; walking, back to the map round where they
    /// stand.
    pub fn walk_toggled(&mut self, at: Option<(f64, f64)>) {
        let Some(camera) = self.camera else {
            return;
        };
        let view = camera.view();
        if camera.is_walking() {
            self.walk_held = walk::Held::default();
            self.look_at(
                view.east,
                view.north,
                AFTER_WALK_METRES_ACROSS,
                TILTED_DEGREES,
                view.turn_degrees,
            );
            return;
        }
        let (east, north) = at
            .and_then(|(x, y)| self.metres_at(x, y))
            .unwrap_or((view.east, view.north));
        self.show(crate::camera::CameraView {
            east,
            north,
            tilt_degrees: WALK_TILT_DEGREES,
            walking: true,
            ..view
        });
    }

    /// An arrow key went down or up, with Shift held or not: walking, the person walks and turns
    /// with them held (`walk_on`). Whether it was the walk's.
    pub fn walk_arrow(&mut self, arrow: walk::Arrow, down: bool, running: bool) -> bool {
        if down && !self.walking() {
            return false;
        }
        self.walk_held.set(arrow, down);
        self.walk_held.set_running(running);
        true
    }

    /// The arrows held move the person by what they do in the time since the last frame. Whether
    /// the person moved.
    pub fn walk_on(&mut self, now: Duration) -> bool {
        let last = self.walked_at.replace(now);
        if !self.walk_held.any() || !self.walking() {
            return false;
        }
        let seconds = last.map_or(0.0, |last| now.saturating_sub(last).as_secs_f64());
        let stride = self.walk_held.stride(seconds);
        if let Some(camera) = &mut self.camera {
            camera.turn_by(stride.turn_degrees);
            camera.walk_by(stride.forward_metres, 0.0);
        }
        self.stand_on_ground();
        true
    }

    /// How much further than the ground follows a drag moves the person: walking, by
    /// `WALK_DRAG_FACTOR`; looking at the map, not at all.
    fn walk_drag_factor(&self) -> f64 {
        if self.walking() {
            WALK_DRAG_FACTOR
        } else {
            1.0
        }
    }

    /// Walking, the eyes over the ground where the person stands now.
    fn stand_on_ground(&mut self) {
        let Some(camera) = &mut self.camera else {
            return;
        };
        if camera.is_walking() {
            let view = camera.view();
            camera.stand_on(self.terrain.height(view.east, view.north).unwrap_or(0.0));
        }
    }

    /// A trackpad scroll: the map follows the fingers along the ground; walking, the person
    /// walks as the ground is pulled.
    pub fn panned_by_pixels(&mut self, delta_x: f64, delta_y: f64) {
        let factor = self.walk_drag_factor();
        if let Some(camera) = &mut self.camera {
            camera.pan_by_pixels(delta_x * factor, delta_y * factor);
        }
        self.stand_on_ground();
    }

    /// A drag with the left button, or a scroll with Option held: sideways turns
    /// the view the way the pointer goes and up the screen tilts it lower. Walking, the
    /// world is held under the pointer, as a photograph is turned round: what was under it
    /// stays under it.
    pub fn orbited_by_pixels(&mut self, delta_x: f64, delta_y: f64) {
        let walking = self.walking();
        let area_height = self.map_area().height;
        if let Some(camera) = &mut self.camera {
            if walking {
                let degrees_per_pixel = camera.field_of_view_degrees() / area_height.max(1.0);
                camera.turn_by(-delta_x * degrees_per_pixel);
                camera.tilt_by(delta_y * degrees_per_pixel);
            } else {
                camera.turn_by(-delta_x * DEGREES_PER_PIXEL);
                camera.tilt_by(-delta_y * DEGREES_PER_PIXEL);
            }
        }
    }

    /// The trackpad's rotate gesture: the map turns with the fingers, which is
    /// the view turning to the east when they turn counter-clockwise.
    pub fn rotated(&mut self, degrees: f64) {
        if let Some(camera) = &mut self.camera {
            camera.turn_by(degrees);
        }
    }

    /// The `T` key: between looking straight down and the tilted view; walking, back to the map.
    pub fn tilt_toggled(&mut self) {
        if self.walking() {
            self.walk_toggled(None);
            return;
        }
        if let Some(camera) = &mut self.camera {
            camera.toggle_tilt();
        }
    }

    /// A mouse wheel turned by `lines` (up is positive): zooms about the point looked at.
    pub fn wheeled(&mut self, lines: f64) {
        if self.walking() {
            self.walked(lines * WALK_METRES_PER_WHEEL_LINE);
        } else {
            self.zoomed(ZOOM_PER_WHEEL_LINE.powf(lines));
        }
    }

    /// Walking, the person goes forward by `metres` (back if negative).
    fn walked(&mut self, metres: f64) {
        if let Some(camera) = &mut self.camera {
            camera.walk_by(metres, 0.0);
        }
        self.stand_on_ground();
    }

    /// A pinch: `delta` is the fraction the fingers spread by (0.02 is two percent).
    /// Zooms about the point looked at, not about the fingers.
    pub fn pinched(&mut self, delta: f64) {
        if self.walking() {
            self.walked(delta * WALK_METRES_PER_PINCH);
        } else {
            self.zoomed(1.0 + delta);
        }
    }

    fn zoomed(&mut self, factor: f64) {
        if let Some(camera) = &mut self.camera {
            camera.zoom_by(factor);
        }
    }

    /// The distance in physical pixels the pointer may go with the left button down and
    /// the press still be a click: the logical distance times the screen's scale.
    pub fn click_slop(&self) -> f64 {
        gesture::CLICK_SLOP_LOGICAL_PIXELS * self.scale_factor
    }

    /// A middle or right button went down on the map at a point: the ground there,
    /// at its height, is held.
    pub fn grab_started(&mut self, x: f64, y: f64) {
        self.held = self.ground_point_at(x, y);
    }

    /// The pointer moved by `delta` to `x`, `y` with the ground held: the ground follows it.
    /// With nothing held, or the pointer off the ground, it follows by the pointer's
    /// own distance at the scale of the point looked at.
    pub fn grab_moved(&mut self, x: f64, y: f64, delta_x: f64, delta_y: f64) {
        let Some(camera) = &mut self.camera else {
            return;
        };
        let held = self.held.is_some_and(|held| camera.drag_ground(held, x, y));
        if !held {
            let factor = if camera.is_walking() {
                WALK_DRAG_FACTOR
            } else {
                1.0
            };
            camera.drag_flat(delta_x * factor, delta_y * factor);
        }
        self.stand_on_ground();
    }

    pub fn grab_ended(&mut self) {
        self.held = None;
    }

    /// What to do about the chunks' detail at this time.
    pub fn poll_detail(&mut self, now: Duration) -> Next {
        let waters = &self.waters;
        match &self.camera {
            Some(camera) => self
                .detail
                .poll(camera, &self.shown.chunks(), now, |piece| {
                    waters.contains_key(&piece)
                }),
            None => Next::Nothing,
        }
    }

    /// The picture of `level` for `piece`, drawn from the pieces of the map of
    /// `revision`, arrived. If it counts it is to be given to the renderer, and
    /// this lists the pictures the renderer is to let go of to stay within the
    /// budget; it is `None` if the picture is of an older map than the page or
    /// of a chunk that is not on it.
    pub fn detail_arrived(
        &mut self,
        revision: u64,
        piece: Piece,
        level: u32,
    ) -> Option<Vec<Piece>> {
        let watery = self.waters.contains_key(&piece);
        (self.shown.revision() == Some(revision) && self.shown.has_chunk(piece))
            .then(|| self.detail.arrived(piece, level, watery))
    }

    /// The memory the chunks' detail takes of the GPU's, in bytes.
    pub fn detail_bytes(&self) -> u64 {
        self.detail.total_bytes()
    }

    pub fn palette_scale(&self) -> f64 {
        self.scale_factor
    }

    /// The palette's picture of this many pixels is in the renderer.
    pub fn palette_drawn(&mut self, width: u32, height: u32) {
        self.palette_size = Some((f64::from(width), f64::from(height)));
    }

    pub fn needs_palette(&self) -> bool {
        self.palette_size.is_none()
    }

    /// The crowns' shade on the dew now, made again when the day is a quarter of an hour on or a chunk changes; `None`
    /// without an hour, before sunrise, while shade and sun have the same dew, or, with a worker, while the one made
    /// last is of a quarter further off than the one before.
    fn dew_shaded(&self) -> Option<Arc<crate::dew_shade::ShadeMap>> {
        let hour = self.hour?;
        if self.weather().shade_dew() - self.weather().dew() < 0.001 {
            return None;
        }
        let slot = (hour * 4.0).floor() as i64;
        let mut held = self.dew_shade.borrow_mut();
        let (&(_, of_slot), map) = held.current(
            (self.stands, slot),
            self.worker.as_ref(),
            |held, now| held != now,
            |_| {
                let trees = self.terrain.tree_lists();
                move || {
                    let crowns: Vec<crate::dew_shade::Crown> = trees
                        .iter()
                        .flat_map(|trees| trees.iter())
                        .map(crate::dew_shade::Crown::of)
                        .collect();
                    crate::dew_shade::shade_map(&crowns, slot as f64 / 4.0).map(Arc::new)
                }
            },
        )?;
        ((of_slot - slot).abs() <= 1).then(|| map.clone()).flatten()
    }

    /// Where the maps that follow the clock and the weather are made from now on: on `worker`'s thread, or, with
    /// none, here and exactly. Returns where they were made.
    pub fn set_worker(&mut self, worker: Option<Worker>) -> Option<Worker> {
        std::mem::replace(&mut self.worker, worker)
    }

    /// What to draw. `single_piece` is the page in one piece, for `--seams`, drawn
    /// where it says instead of the chunks.
    pub fn draws(
        &self,
        flat_hexes: &[FlatHex],
        spots: &[FlatHex],
        rim: &[Side],
        single_piece: Option<MetreRect>,
    ) -> Vec<Draw> {
        let sight = self.visible();
        let ground_sight = self.camera.as_ref().map(Camera::ground_sight);
        // the world is drawn, and judged by its size, at the pixels it is drawn in (`Draw::WorldScale`)
        let camera = self.camera.map(|camera| camera.scaled(self.world_scale));
        let walking = camera.as_ref().is_some_and(Camera::is_walking);
        // the places a tile could be painted are white hexagons past the rim: from eye height they are
        // wedges of white where the land goes on, and walking nobody paints
        let spots = if walking { &[] } else { spots };
        let walls = self.walls.of(rim.to_vec(), || {
            crate::frame_spans::timed("walls", || crate::walls::triangles(rim, &self.terrain))
        });
        let hover_light = self.hover_light();
        let mut animals = camera
            .as_ref()
            .filter(|_| self.animals_on)
            .map(|camera| {
                crate::frame_spans::timed("animals", || {
                    self.animals.frame(
                        f64::from(self.seconds),
                        &camera.eye(),
                        &self.steps,
                        |east, north| self.terrain.height_or_paper(east, north),
                        self.animal_sky(),
                        self.animals_notice(),
                    )
                })
            })
            .unwrap_or_default();
        let birds = crate::frame_spans::timed("birds", || {
            let (seconds, wind) = (f64::from(self.seconds), self.wind_blows());
            let mut sky = self
                .sky
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            if let Some(view) = self.sky_view() {
                let comes = match (self.sky_birds, self.only_bird) {
                    (false, _) => crate::birds::Comes::Nobody,
                    (true, None) => crate::birds::Comes::Any,
                    (true, Some(species)) => crate::birds::Comes::Only(species),
                };
                sky.keep(seconds, &view, comes, &self.underfoot, wind);
            }
            let aloft = std::mem::take(&mut animals.aloft);
            crate::birds::flying(&self.birds, &sky, &aloft, seconds, wind)
        });
        let animals = (!animals.is_empty()).then(|| Arc::new(animals));
        // the bare drawing is shown by its own light on a clear dry day: an hour's light, a cloud's shadow, wet ground
        // or fog would be painted over it as much as a field's colour is
        let drawing = self.shows_the_drawing();
        let plain_day = Weather::default();
        let sky = if drawing { &plain_day } else { self.weather() };
        let hour = self.hour.filter(|_| !drawing);
        let light = hour.map(Light::at);
        let [east, north, up] = crate::trees::light_direction();
        let clouds = CloudWords::of(
            sky,
            self.carried.clouds(f64::from(self.seconds)),
            light.as_ref(),
            [east, north, up],
        );
        let sky_colours = self.sky_colours(hour, sky, &clouds);
        let showers = Showers::of(sky, self.clouds_drift());
        let mut shower = showers.words();
        let mut weather = *sky;
        let mut wet_ground = None;
        if self.weather.wets_the_ground() && !drawing {
            // each place has its own water, or none has any
            weather = weather.with_dry_ground();
            wet_ground = self.wet_ground.seen().cloned();
            shower.ground = wet_ground.as_ref().map_or([0.0; 4], Seen::placed);
        }
        let covers = wet_ground.is_some() && light.is_some() && self.trees;
        let landmarks = self.landmarks.get_or_init(|| {
            crate::frame_spans::timed("landmarks", || crate::landmarks::placed_on(&self.terrain))
        });
        let casters = self.casters.get_or_init(|| {
            crate::frame_spans::timed("landmarks' shadows", || {
                crate::landmarks::casters_on(&self.terrain).into()
            })
        });
        let frame = scene::Frame {
            window_height: self.window_height,
            camera: camera.as_ref(),
            chunks: &self
                .shown
                .chunks()
                .into_iter()
                .map(|piece| ShownChunk {
                    piece,
                    detailed: self.detail.level_of(piece).is_some(),
                })
                .collect::<Vec<_>>(),
            terrain: &self.terrain,
            // (a landmark stands on a footing that is painted)
            landmarks: if drawing { &[] } else { landmarks },
            casters,
            props: &self.props,
            birds: &birds.drawn,
            birds_casting: &birds.casting,
            animals: animals.as_ref(),
            sight: sight.as_ref(),
            ground_sight: ground_sight.as_ref(),
            walls: &walls,
            single_piece,
            flat_hexes,
            spots,
            palette_size: self.palette_size,
            palette_width: self.palette_width(),
            scale: self.scale_drawing(),
            layers: self.layers_drawing(),
            day_panel: self.day_panel_drawing(),
            stats: self.stats_drawing(),
            steps: self.steps,
            world_scale: self.world_scale,
            plants: self.plants,
            plants_share: self
                .eye_above_ground()
                .map_or(1.0, crate::plants::share_at_height),
            trees: self.trees,
            timber: self.timber,
            hover_through: hover::weaker(
                &hover_light,
                f64::from(self.frame_look.scalar("hover_through")),
            ),
            hover: hover_light,
            pin: self.pin(),
            path_preview: self.path_ribbon(),
            sky: camera.as_ref().map_or_else(Vec::new, |camera| {
                crate::sky::triangles(camera, camera.area(), sky_colours)
            }),
            surroundings: walking.then(|| {
                let sea = self.frame_look.colour("surroundings_sea");
                let mut surroundings = self
                    .surroundings
                    .lock()
                    .unwrap_or_else(|poisoned| poisoned.into_inner());
                let made = surroundings.current(
                    (self.stands, rim.to_vec(), self.seed, sea),
                    self.worker.as_ref(),
                    |held, now| held != now,
                    |_| {
                        let (terrain, sides, seed) =
                            (self.terrain.clone(), rim.to_vec(), self.seed);
                        move || {
                            let tones = crate::surroundings::Tones {
                                sea: sea.map(f64::from),
                            };
                            let surface = |east, north| terrain.height(east, north);
                            Arc::from(crate::surroundings::triangles(
                                &sides, &surface, seed, tones,
                            ))
                        }
                    },
                );
                made.map_or_else(|| Arc::from([]), |(_, made)| Arc::clone(made))
            }),
            light,
            weather,
            clouds,
            shower,
            heaviest_rain: showers.heaviest(),
            wet_ground,
            ground_paint: (!drawing).then(|| self.look.clone()),
            // a debug view is drawn with the water's shader whether the water lives or not
            water: (!drawing && (self.living || self.debug.for_water() != DebugView::Off)).then(
                || LivingWater {
                    seconds: self.seconds,
                    tide_fall: crate::tide::fall(self.tide) as f32,
                    carried: self.carried,
                    debug: self.debug.for_water(),
                    shelter: crate::frame_spans::timed("shelter", || {
                        self.sheltered
                            .under(self.carried.wind().towards(), self.worker.as_ref())
                    }),
                    tides: self.map_sea.tides,
                    days_since_storm: self.map_sea.days_since_storm,
                },
            ),
            passes: camera.as_ref().and_then(|camera| {
                let view = camera.pass_view();
                let lamps = crate::landmarks::lamps_told(
                    self.lamps
                        .get_or_init(|| crate::landmarks::lamps_on(&self.terrain)),
                    f64::from(self.seconds),
                    light.map_or(0.0, |light| light.lamps),
                    [view.position[0], view.position[1]],
                    crate::waves::sea_slope(self.wind().speed()),
                );
                passes::plan(
                    self.passes,
                    self.debug,
                    &self.frame_look,
                    &view,
                    world_size(self.window_width, self.window_height, self.world_scale),
                    light.as_ref(),
                    Some(sky_colours.horizon),
                    lamps,
                    clouds,
                    // (shade keeps at least as much dew as the sun)
                    (sky.shade_dew() > 0.0 || self.debug == DebugView::Dew).then(|| {
                        let [full, gone, ..] = self.steps.detail_words();
                        passes::DewOnGrass {
                            shaded: crate::frame_spans::timed("dew shade", || self.dew_shaded()),
                            shade: sky.shade_dew() as f32,
                            detail: [full, gone],
                        }
                    }),
                    (showers.uneven(), covers),
                    sky,
                )
                .map(|plan| {
                    let towards = light.and_then(|light| light.shade.and(light.towards));
                    let plan = plan
                        .in_wind(&self.carried, self.seconds)
                        .in_weather(sky)
                        .in_showers(shower)
                        .lit_by(self.lightning().filter(|_| !drawing).as_ref());
                    let plan = if plan.fog {
                        let fall = crate::tide::fall(self.tide) as f32;
                        let air = self.carried.air(f64::from(self.seconds));
                        let ground = crate::frame_spans::timed("fog ground", || {
                            self.fog_grounds.under(fall, self.worker.as_ref())
                        });
                        plan.with_fog_ground(ground, air)
                    } else {
                        plan
                    };
                    plan.with_ground_shadow(towards.and_then(|towards| {
                        crate::frame_spans::timed("ground shadow", || {
                            self.ground_shadows.under(
                                towards,
                                crate::tide::fall(self.tide) as f32,
                                self.worker.as_ref(),
                            )
                        })
                    }))
                })
            }),
        };
        crate::frame_spans::timed("draw list", || scene::draw_list(&frame))
    }
}

/// The pixels the world is drawn in, in a window of `width` by `height` physical pixels drawing it at
/// `world_scale` of them each way: what `Renderer::draw` makes its frame's targets.
pub fn world_size(width: f64, height: f64, world_scale: f64) -> (u32, u32) {
    (
        ((width * world_scale).round() as u32).max(1),
        ((height * world_scale).round() as u32).max(1),
    )
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::chunks::touching;
    use crate::fixtures::some_land;
    use crate::scene::{Slot, Surface};

    /// 600 m by 400 m, a little west of the origin and north of it.
    fn extent() -> MetreRect {
        MetreRect {
            west: -50.0,
            south: 0.0,
            east: 550.0,
            north: 400.0,
        }
    }

    /// The pieces of the page, whatever is drawn in them.
    fn pieces() -> BTreeSet<Piece> {
        touching(extent())
    }

    /// A page of this revision with nothing changed.
    pub(crate) fn arrive(screen: &mut Screen, revision: u64) -> Option<PageChange> {
        screen.page_arrived(revision, extent(), pieces(), &[])
    }

    pub(crate) fn screen() -> Screen {
        Screen::new(1440.0, 900.0, 2.0)
    }

    #[test]
    fn the_scales_buttons_are_in_the_bottom_right_corner_and_step_the_zoom_by_two() {
        let mut screen = screen();
        arrive(&mut screen, 1);
        // logical 720 by 450: the picture's corner, and its buttons at its top right
        let (left, top) = scale_bar::corner(720.0, 450.0);
        let person = (
            (left + scale_bar::buttons_left() + 15.0) * 2.0,
            (top + 15.0) * 2.0,
        );
        assert_eq!(
            screen.region_at(person.0, person.1),
            Region::Zoom(Step::Walk)
        );
        let whole = (person.0, (top + scale_bar::WHOLE_TOP + 15.0) * 2.0);
        let plus = (whole.0, (top + scale_bar::ZOOM_TOP + 15.0) * 2.0);
        let minus = (plus.0, plus.1 + scale_bar::BUTTON * 2.0);
        assert_eq!(
            screen.region_at(whole.0, whole.1),
            Region::Zoom(Step::Whole)
        );
        assert_eq!(screen.region_at(plus.0, plus.1), Region::Zoom(Step::In));
        assert_eq!(screen.region_at(minus.0, minus.1), Region::Zoom(Step::Out));
        // the panel with the number is the map's: a stroke may begin on it
        assert_eq!(
            screen.region_at(plus.0, (top + scale_bar::PANEL_TOP + 10.0) * 2.0),
            Region::Map
        );
        let before = screen.scale_bar().expect("a camera");
        screen.zoom_stepped(Step::In);
        screen.zoom_stepped(Step::In);
        let nearer = screen.scale_bar().expect("a camera");
        assert!(nearer.metres < before.metres);
        // the line is what the camera's scale makes of its metres, in logical pixels
        let camera = screen.camera.expect("a camera");
        assert!((nearer.pixels - nearer.metres * camera.pixels_per_metre() / 2.0).abs() < 1e-9);
        screen.zoom_stepped(Step::Out);
        screen.zoom_stepped(Step::Out);
        let back = screen.scale_bar().expect("a camera");
        assert!((back.pixels - before.pixels).abs() < 1e-6 && back.metres == before.metres);
        // nearer and turned, the button of the whole map fits it again, from the same tilt and turn
        let fitted = screen.camera.expect("a camera");
        screen.zoom_stepped(Step::In);
        screen.zoom_stepped(Step::In);
        screen.zoom_stepped(Step::Whole);
        let whole = screen.camera.expect("a camera");
        assert!((whole.pixels_per_metre() - fitted.pixels_per_metre()).abs() < 1e-9);
        assert_eq!(whole.tilt_degrees(), fitted.tilt_degrees());
    }

    #[test]
    fn the_persons_button_places_them_with_a_circle_under_the_pointer_and_a_click_drops_them() {
        let mut screen = screen();
        arrive(&mut screen, 1);
        let area = screen.map_area();
        let (x, y) = area.centre();
        screen.placing_pointer(x, y);
        assert!(screen.pin().is_empty(), "not placing");
        assert!(!screen.drop_person(x, y));
        screen.zoom_stepped(Step::Walk);
        assert!(screen.placing());
        assert_eq!(
            screen.scale_wanted().map(|(says, _)| says.person),
            Some(true)
        );
        screen.placing_pointer(x, y);
        let pin = screen.pin();
        assert!(!pin.is_empty());
        // a pin's size on the screen: its ring projects to about its radius in pixels
        let camera = screen.camera.expect("a camera");
        let under = screen.ground_point_at(x, y).expect("ground");
        let rim = pin
            .iter()
            .filter_map(|vertex| {
                camera.project(f64::from(vertex.position[0]), f64::from(vertex.position[1]))
            })
            .map(|at| (at.x - x).hypot(at.y - y))
            .fold(0.0, f64::max);
        let radius = crate::pin::RADIUS_LOGICAL_PIXELS * 2.0;
        assert!(rim > radius * 0.7 && rim < radius * 1.5, "{rim} pixels");
        // Escape stops it; pressed again and clicked, the person stands where the circle was
        screen.placing_cancelled();
        assert!(!screen.placing() && screen.pin().is_empty());
        screen.zoom_stepped(Step::Walk);
        assert!(screen.drop_person(x, y));
        let standing = screen.camera_view().expect("a camera");
        assert!(standing.walking && !screen.placing());
        assert!(
            (standing.east - under[0]).abs() < 1e-6 && (standing.north - under[1]).abs() < 1e-6
        );
        // the button again is the map
        screen.zoom_stepped(Step::Walk);
        assert!(!screen.walking() && !screen.placing());
    }

    #[test]
    fn a_path_being_drawn_is_a_ribbon_in_the_looks_colours_over_the_world_and_red_when_refused() {
        let mut screen = screen();
        arrive(&mut screen, 1);
        let overlays = |screen: &Screen| -> Vec<Vec<crate::terrain::WorldVertex>> {
            screen
                .draws(&[], &[], &[], None)
                .into_iter()
                .filter_map(|draw| match draw {
                    Draw::Overlay(vertices) => Some(vertices),
                    _ => None,
                })
                .collect()
        };
        assert!(overlays(&screen).is_empty(), "no path, no ribbon");
        let preview = |refusal: Option<&str>| Preview {
            points: vec![(40.0, -40.0), (60.0, -45.0)],
            kind: atrium_tiles::WayKind::Footpath,
            refusal: refusal.map(str::to_owned),
        };
        screen.set_path_preview(Some(preview(None)));
        let [fine] = overlays(&screen)
            .try_into()
            .expect("one overlay: the ribbon");
        assert!(!fine.is_empty());
        let look = screen.frame_look().clone();
        let alpha = (look.scalar("path_preview_alpha") * 255.0).round() as u8;
        assert!(fine.iter().all(|vertex| vertex.colour[3] == alpha));
        screen.set_path_preview(Some(preview(Some("into the lake"))));
        let [refused] = overlays(&screen).try_into().expect("one overlay");
        assert_eq!(fine.len(), refused.len());
        // red is more red and less green than the earth, whatever the look's numbers are
        let [earth_red, earth_green, _, _] = fine[0].colour;
        let [red, green, _, _] = refused[0].colour;
        assert!(red as i32 - green as i32 > earth_red as i32 - earth_green as i32);
        screen.set_path_preview(None);
        assert!(overlays(&screen).is_empty());
    }

    #[test]
    fn the_person_walks_with_the_arrows_held_and_the_t_key_brings_the_map_back() {
        use crate::walk::{Arrow, WALKING_METRES_PER_SECOND};
        let mut screen = screen();
        arrive(&mut screen, 1);
        let before = screen.camera_view().expect("a camera");
        assert!(
            !screen.walk_arrow(Arrow::Forward, true, false),
            "not walking"
        );
        screen.walk_toggled(None);
        let standing = screen.camera_view().expect("a camera");
        assert!(standing.walking);
        assert_eq!((standing.east, standing.north), (before.east, before.north));
        assert_eq!(standing.turn_degrees, before.turn_degrees);
        assert_eq!(
            screen
                .scale_wanted()
                .map(|(says, _)| (says.label, says.person)),
            Some((scale_bar::WALKING_LABEL.to_string(), true))
        );
        // a second of the up arrow, in frames of a sixtieth, is a walker's second along the view
        assert!(screen.walk_arrow(Arrow::Forward, true, false));
        assert!(screen.animating());
        for frame in 0..=60 {
            screen.walk_on(Duration::from_secs_f64(frame as f64 / 60.0));
        }
        assert!(screen.walk_arrow(Arrow::Forward, false, false));
        assert!(!screen.walk_on(Duration::from_secs(2)));
        let walked = screen.camera_view().expect("a camera");
        let (sine, cosine) = before.turn_degrees.to_radians().sin_cos();
        let gone = (walked.east - standing.east, walked.north - standing.north);
        assert!(
            (gone.0 - WALKING_METRES_PER_SECOND * sine).abs() < 1e-6,
            "{gone:?}"
        );
        assert!(
            (gone.1 - WALKING_METRES_PER_SECOND * cosine).abs() < 1e-6,
            "{gone:?}"
        );
        // the wheel walks, and the zoom's steps do not move the person
        screen.wheeled(2.0);
        let wheeled = screen.camera_view().expect("a camera");
        assert!((wheeled.east - walked.east).hypot(wheeled.north - walked.north) > 1.9);
        screen.zoom_stepped(Step::In);
        assert_eq!(screen.camera_view(), Some(wheeled));
        // `T` is the map again, round where the person stood
        screen.tilt_toggled();
        let map = screen.camera_view().expect("a camera");
        assert!(!map.walking);
        assert_eq!((map.east, map.north), (wheeled.east, wheeled.north));
        assert_eq!(map.tilt_degrees, TILTED_DEGREES);
    }

    #[test]
    fn the_scales_picture_is_asked_for_when_its_number_changes_and_the_bench_has_none() {
        let mut screen = screen();
        assert_eq!(screen.scale_wanted(), None, "no camera yet");
        arrive(&mut screen, 1);
        let (label, scale_factor) = screen.scale_wanted().expect("the first picture");
        assert_eq!(scale_factor, 2.0);
        assert_eq!(screen.scale_drawing().expect("shown").picture, None);
        let size = |logical: f64| (logical * scale_factor) as u32;
        screen.scale_drawn(
            label.clone(),
            scale_factor,
            size(scale_bar::WIDTH),
            size(scale_bar::HEIGHT),
        );
        assert_eq!(screen.scale_wanted(), None);
        let drawing = screen.scale_drawing().expect("shown");
        let picture = drawing.picture.expect("drawn");
        // in the corner, 14 logical pixels from the window's edges
        assert_eq!(picture.left + picture.width + 28.0, 1440.0);
        assert_eq!(picture.top + picture.height + 28.0, 900.0);
        assert_eq!(drawing.strokes.len(), 3);
        assert!(drawing.strokes.iter().all(|stroke| {
            stroke.left >= picture.left
                && stroke.left + stroke.width <= picture.left + picture.width
                && stroke.top >= picture.top
                && stroke.top + stroke.height <= picture.top + picture.height
        }));
        // a wheel's step that keeps the number asks for nothing; enough of them change it
        screen.zoom_stepped(Step::In);
        screen.zoom_stepped(Step::In);
        screen.zoom_stepped(Step::In);
        let (nearer, _) = screen.scale_wanted().expect("another number");
        assert_ne!(nearer, label);
        // another scale of the screen is another picture
        screen.scale_drawn(nearer, 2.0, 272, 204);
        screen.resized(720.0, 450.0, 1.0);
        assert_eq!(screen.scale_wanted().map(|(_, scale)| scale), Some(1.0));

        let mut bench = self::screen();
        bench.without_controls();
        arrive(&mut bench, 1);
        assert_eq!(bench.scale_wanted(), None);
        assert_eq!(bench.scale_drawing(), None);
        assert_eq!(bench.region_at(1400.0, 700.0), Region::Map);
    }

    #[test]
    fn the_strip_is_220_logical_pixels_and_the_map_area_is_the_rest() {
        let screen = screen();
        assert_eq!(screen.palette_width(), 440.0);
        let area = screen.map_area();
        assert_eq!((area.left, area.width, area.height), (440.0, 1000.0, 900.0));
        assert_eq!(
            screen.region_at(100.0, 60.0),
            Region::Palette { logical_y: 30.0 }
        );
        assert_eq!(screen.region_at(440.0, 60.0), Region::Map);
    }

    #[test]
    fn only_the_first_blueprint_fits_the_page() {
        let mut screen = screen();
        assert!(screen.camera.is_none());
        screen.panned_by_pixels(10.0, 10.0);
        assert!(
            screen.camera.is_none(),
            "no view to move before the first blueprint"
        );
        arrive(&mut screen, 0);
        let fitted = *screen.camera.as_ref().unwrap();
        screen.wheeled(3.0);
        let zoomed = *screen.camera.as_ref().unwrap();
        assert!(zoomed.pixels_per_metre() > fitted.pixels_per_metre());
        arrive(&mut screen, 1);
        assert_eq!(
            screen.camera.as_ref().unwrap().pixels_per_metre(),
            zoomed.pixels_per_metre()
        );
    }

    #[test]
    fn a_page_that_grows_at_an_edge_does_not_move_the_map_on_the_screen() {
        let mut screen = screen();
        arrive(&mut screen, 0);
        let point_before = screen.metres_at(900.0, 450.0).unwrap();
        let scale = screen.camera.as_ref().unwrap().pixels_per_metre();
        // one more tile to the west and the north: the viewBox starts further out and is bigger
        let grown = MetreRect {
            west: -70.0,
            south: 0.0,
            east: 550.0,
            north: 420.0,
        };
        screen.page_arrived(1, grown, touching(grown), &[]);
        assert_eq!(screen.metres_at(900.0, 450.0).unwrap(), point_before);
        assert_eq!(screen.camera.as_ref().unwrap().pixels_per_metre(), scale);
    }

    #[test]
    fn a_wheel_zooms_about_the_point_looked_at_and_a_pinch_too_wherever_the_pointer_is() {
        let mut screen = screen();
        arrive(&mut screen, 0);
        let target = screen.camera.unwrap().target();
        let middle = screen.camera.unwrap().area().centre();
        let before = screen.metres_at(middle.0, middle.1).unwrap();
        screen.wheeled(2.0);
        let after = screen.metres_at(middle.0, middle.1).unwrap();
        assert!((before.0 - after.0).abs() < 1e-9 && (before.1 - after.1).abs() < 1e-9);
        assert_eq!(screen.camera.unwrap().target(), target);
        let scale = screen.camera.as_ref().unwrap().pixels_per_metre();
        screen.pinched(0.1);
        let pinched = screen.camera.as_ref().unwrap().pixels_per_metre();
        assert!((pinched / scale - 1.1).abs() < 1e-9);
        assert_eq!(screen.camera.unwrap().target(), target);
        screen.wheeled(-1.0);
        assert!(screen.camera.as_ref().unwrap().pixels_per_metre() < pinched);
    }

    #[test]
    fn a_grab_keeps_the_ground_under_the_pointer_and_off_the_ground_it_moves_by_the_pointer() {
        let mut screen = screen();
        arrive(&mut screen, 0);
        screen.wheeled(6.0);
        let held = screen.metres_at(900.0, 500.0).unwrap();
        screen.grab_started(900.0, 500.0);
        screen.grab_moved(950.0, 470.0, 50.0, -30.0);
        let under = screen.metres_at(950.0, 470.0).unwrap();
        assert!((held.0 - under.0).abs() < 1e-6 && (held.1 - under.1).abs() < 1e-6);
        // above the horizon: nothing under the pointer, so the point looked at moves by the pointer's distance
        screen.orbited_by_pixels(0.0, -1e6);
        let target = screen.camera.unwrap().target();
        let scale = screen.camera.unwrap().pixels_per_metre();
        screen.grab_moved(900.0, -100_000.0, 0.0, scale * 3.0);
        let moved = screen.camera.unwrap().target();
        assert!(
            (moved.1 - target.1 - 3.0).abs() < 1e-6,
            "{target:?} {moved:?}"
        );
        screen.grab_ended();
        // with nothing held a move follows the pointer's own distance too
        screen.grab_moved(900.0, 500.0, 0.0, scale * 3.0);
        assert!((screen.camera.unwrap().target().1 - moved.1 - 3.0).abs() < 1e-6);
    }

    #[test]
    fn the_weather_goes_on_with_the_day_s_clock_and_the_drawn_wind_follows_in_steps() {
        let mut screen = screen();
        screen.set_running_weather(Running::from(Moment::start_of(4), Pins::default()));
        let (mut drawn, mut changes) = (screen.carried.wind(), 0);
        for step in 0..3000 {
            screen.set_seconds(step as f32 * 0.04);
            screen.advance_day(0.02, 72.0);
            assert_eq!(screen.hour(), Some(screen.running_weather().moment().hour));
            let (wind, seen) = (screen.wind(), screen.carried.wind());
            assert!((wind.speed() - seen.speed()).abs() < WIND_STEP);
            if seen != drawn {
                (drawn, changes) = (seen, changes + 1);
            }
        }
        assert!((100..2500).contains(&changes), "{changes}");
        assert!(screen.running_weather().moment().day >= 2);
        // and a clock that stands leaves all of it as it is
        let stands = |screen: &Screen| {
            let weather = screen.running_weather();
            (weather.moment(), *weather.now())
        };
        let before = stands(&screen);
        screen.set_seconds(500.0);
        screen.ground_after(1.0);
        assert_eq!(stands(&screen), before);
    }

    #[test]
    fn a_wind_set_by_hand_is_drawn_exactly_and_stays_while_the_day_goes_on() {
        let mut screen = screen();
        screen.set_running_weather(Running::from(Moment::start_of(4), Pins::default()));
        let wind = Wind::new(7.03, 123.4).unwrap();
        screen.set_wind(wind);
        let cover = screen.weather().cover();
        screen.advance_day(20.0, 72_000.0);
        assert_eq!((screen.wind(), screen.carried.wind()), (wind, wind));
        assert_ne!(screen.weather().cover(), cover);
    }

    #[test]
    fn before_a_page_only_the_palette_is_drawn_and_after_its_chunks_the_chunks_come_first() {
        let mut screen = screen();
        screen.palette_drawn(440, 1000);
        let before = screen.draws(&[], &[], &[], None);
        assert!(matches!(
            before.last(),
            Some(Draw::Quad {
                slot: Slot::Palette,
                ..
            })
        ));
        assert_eq!(
            before.len(),
            3,
            "what is over the frame, the palette's strip and its picture"
        );
        arrive(&mut screen, 0);
        assert_eq!(
            screen.draws(&[], &[], &[], None).len(),
            8,
            "a frame has the camera, the passes, the weather, the ground's look, the clock of the living water and no chunk drawn yet"
        );
        let key = Piece::new(0, -1);
        assert!(screen.chunk_arrived(key, &some_land()));
        let after = screen.draws(&[], &[], &[], None);
        assert!(after.iter().any(|draw| matches!(
            draw,
            Draw::Mesh {
                surface: Surface::Chunk(piece),
                ..
            } if *piece == key
        )));
    }

    /// A close view of the middle of the page, with the chunks of it shown.
    fn close(screen: &mut Screen) -> Vec<crate::detail::Want> {
        arrive(screen, 0);
        for piece in pieces() {
            screen.chunk_arrived(piece, &some_land());
        }
        screen.wheeled(40.0);
        screen.poll_detail(Duration::from_secs(1));
        let Next::Ask(wants) = screen.poll_detail(Duration::from_secs(2)) else {
            panic!("a close view asks for detail");
        };
        assert!(!wants.is_empty());
        wants
    }

    fn detailed(screen: &Screen) -> Vec<Piece> {
        screen
            .draws(&[], &[], &[], None)
            .iter()
            .filter_map(|draw| match draw {
                Draw::Mesh {
                    surface: Surface::Detail(piece),
                    ..
                } => Some(*piece),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn a_far_view_asks_at_once_for_what_is_quick_and_a_close_one_for_more_once_it_has_rested() {
        let mut screen = screen();
        arrive(&mut screen, 0);
        for piece in pieces() {
            screen.chunk_arrived(piece, &some_land());
        }
        let quick = |screen: &mut Screen, seconds: u64| {
            if let Next::Ask(wants) = screen.poll_detail(Duration::from_secs(seconds)) {
                for want in wants {
                    assert!(want.level <= crate::detail::AT_ONCE, "{want:?}");
                    screen.detail_arrived(0, want.piece, want.level);
                }
            }
        };
        // the whole page in view: nothing that waits for the camera to rest
        quick(&mut screen, 1);
        assert_eq!(screen.poll_detail(Duration::from_secs(2)), Next::Nothing);
        screen.wheeled(40.0);
        quick(&mut screen, 3);
        assert!(matches!(
            screen.poll_detail(Duration::from_secs(3)),
            Next::WakeAt(_)
        ));
        let Next::Ask(sharper) = screen.poll_detail(Duration::from_secs(4)) else {
            panic!("a close view that has rested asks for more");
        };
        assert!(sharper
            .iter()
            .any(|want| want.level > crate::detail::AT_ONCE));
    }

    #[test]
    fn detail_that_arrives_is_drawn_from_and_one_of_an_older_map_is_not() {
        let mut screen = screen();
        let wants = close(&mut screen);
        let first = wants[0];
        // of the map before the page's: refused
        arrive(&mut screen, 1);
        assert_eq!(screen.detail_arrived(0, first.piece, first.level), None);
        assert!(detailed(&screen).is_empty());
        // of the page's map: held and drawn from
        assert_eq!(
            screen.detail_arrived(1, first.piece, first.level),
            Some(Vec::new())
        );
        assert_eq!(detailed(&screen), [first.piece]);
        // and not for a chunk that is not on the page
        assert_eq!(screen.detail_arrived(1, Piece::new(40, 40), 1024), None);
    }

    #[test]
    fn a_page_that_changes_ground_drops_its_detail_and_only_its() {
        let mut screen = screen();
        let wants = close(&mut screen);
        assert!(!wants.is_empty());
        for want in &wants {
            screen.detail_arrived(0, want.piece, want.level);
        }
        let changed = wants[0].piece;
        let change = screen
            .page_arrived(1, extent(), pieces(), &[changed])
            .unwrap();
        assert_eq!(change.detail_dropped, [changed]);
        assert!(!detailed(&screen).contains(&changed));
        for want in &wants[1..] {
            assert!(detailed(&screen).contains(&want.piece));
        }
        // the dropped one is asked for again from the new page, without waiting for the camera to move
        assert!(matches!(
            screen.poll_detail(Duration::from_secs(5)),
            Next::Ask(_)
        ));
    }

    #[test]
    #[ignore = "lays a map out with the generator, seconds each: cargo test -p atrium-map -- --ignored"]
    fn a_chunk_dropped_from_the_page_is_listed() {
        let mut screen = screen();
        arrive(&mut screen, 0);
        let gone = Piece::new(-1, -1);
        assert!(screen.chunk_arrived(gone, &some_land()));
        let mut fewer = pieces();
        fewer.remove(&gone);
        let change = screen.page_arrived(1, extent(), fewer, &[]).unwrap();
        assert_eq!(change.dropped, [gone]);
    }

    /// A screen showing the start map's chunks with their heights.
    fn screen_with_relief() -> Screen {
        let mut screen = screen();
        show(&mut screen, crate::fixtures::started_pieces(), 0);
        screen
    }

    /// `pieces` as the page of `revision`, its chunks arriving one after the other as the window gets them.
    /// Returns the trees each chunk stood with as it came.
    fn show(
        screen: &mut Screen,
        pieces: &atrium_tiles::Pieces,
        revision: u64,
    ) -> Vec<(Piece, Option<Stand>)> {
        let on_page: BTreeSet<Piece> = pieces.fingerprints().map(|(piece, _)| piece).collect();
        let west = on_page
            .iter()
            .map(|piece| piece.corner().0)
            .fold(f64::MAX, f64::min);
        let east = on_page
            .iter()
            .map(|piece| piece.corner().0 + 128.0)
            .fold(f64::MIN, f64::max);
        let south = on_page
            .iter()
            .map(|piece| piece.corner().1 - 128.0)
            .fold(f64::MAX, f64::min);
        let north = on_page
            .iter()
            .map(|piece| piece.corner().1)
            .fold(f64::MIN, f64::max);
        let extent = MetreRect {
            west,
            south,
            east,
            north,
        };
        screen.page_arrived(revision, extent, on_page.clone(), &[]);
        on_page
            .into_iter()
            .map(|piece| {
                let land = Land::of(pieces, piece).unwrap();
                assert!(screen.chunk_arrived(piece, &land));
                (piece, screen.stand(piece))
            })
            .collect()
    }

    /// A start map shown over the start map of another coast: the trees stand on the ground of the new
    /// map when every chunk has come, as they do on a screen that was shown the new map alone. A tree's
    /// shadow reaches into its neighbours, and those were of the other map when the chunk came: a Dutch
    /// wood's shadow stood on a chalk cliff as a sheet in the air (the window, 2026-12-20, `M` and `C`).
    #[test]
    #[ignore = "lays a map out with the generator, seconds each: cargo test -p atrium-map -- --ignored"]
    fn the_trees_of_a_map_shown_over_another_stand_on_the_new_ground() {
        use atrium_tiles::{Coast, Layout, Start, TileMap};
        let start = Start::new(20, 16).unwrap();
        let chalk = Layout::new(&TileMap::started(&start.with_coast(Coast::Chalk), 3), 3).pieces();
        let mut over = screen();
        show(&mut over, &chalk, 0);
        let arriving = show(&mut over, crate::fixtures::started_pieces(), 1);
        let arrived: Vec<Piece> = arriving.iter().map(|(piece, _)| *piece).collect();
        let mut alone = screen();
        show(&mut alone, crate::fixtures::started_pieces(), 0);
        let mut stale = 0;
        for (piece, stand) in over.stands_beside(&arrived) {
            assert_eq!(Some(&stand), alone.stand(piece).as_ref(), "{piece:?}");
        }
        for (piece, stood) in &arriving {
            if stood != &alone.stand(*piece) {
                stale += 1;
            }
        }
        assert!(
            stale > 0,
            "the trees that stood as the chunks came were not all right, or the test shows nothing"
        );
    }

    /// Where the start map's sea is, in the west: the piece with the most water in it is near it.
    fn sea_in_the_west() -> (f64, f64) {
        (110.0, -64.0)
    }

    /// The painting has colours of its own in the look (a wood's floor, a rock): without them it is black.
    #[test]
    fn the_ground_is_given_its_look_whether_the_water_lives_or_not_and_the_bare_drawing_no_weather()
    {
        let mut screen = screen();
        arrive(&mut screen, 1);
        screen.set_hour(Some(19.5));
        let pins = Pins::default()
            .with(Quantity::CloudCover, 0.6)
            .and_then(|pins| pins.with(Quantity::Rain, 4.0))
            .unwrap();
        screen.pin_weather(&pins, false);
        let holds = |screen: &Screen, wanted: fn(&Draw) -> bool| {
            screen.draws(&[], &[], &[], None).iter().any(wanted)
        };
        for living in [true, false] {
            screen.set_living(living);
            assert!(holds(&screen, |draw| matches!(draw, Draw::GroundPaint(_))));
        }
        let over_the_drawing = |draw: &Draw| {
            matches!(
                draw,
                Draw::GroundPaint(_)
                    | Draw::Water { .. }
                    | Draw::Light(_)
                    | Draw::Tint(_)
                    | Draw::Rain(_)
                    | Draw::WetGround(_)
                    | Draw::Modelled(..)
            ) || matches!(draw, Draw::Weather(weather, ..) if *weather != Weather::default())
        };
        screen.set_living(true);
        assert!(holds(&screen, |draw| matches!(draw, Draw::Rain(_))));
        screen.set_ground_paint(false);
        assert!(!holds(&screen, over_the_drawing));
        // a debug view is the painting's shaders'
        screen.set_debug(DebugView::Depth);
        assert!(holds(&screen, |draw| matches!(draw, Draw::Water { .. })));
    }

    #[test]
    #[ignore = "lays a map out with the generator, seconds each: cargo test -p atrium-map -- --ignored"]
    fn the_picture_moves_only_while_living_water_is_in_sight() {
        let mut screen = screen_with_relief();
        let (east, north) = sea_in_the_west();
        screen.look_at(east, north, 60.0, 60.0, 0.0);
        // an animal in sight moves the picture too, and there is one near this shore
        screen.set_animals(false);
        assert!(screen.animating(), "water in sight, the key on");
        screen.water_toggled();
        assert!(!screen.animating(), "the key off");
        screen.water_toggled();
        assert!(screen.animating());
        // water only in pools (no wet bounds) or none at all: nothing moves that is worth a frame
        screen.waters.values_mut().for_each(|wet| *wet = None);
        assert!(!screen.animating(), "no water in sight");
    }

    #[test]
    #[ignore = "lays a map out with the generator, seconds each: cargo test -p atrium-map -- --ignored"]
    fn a_dropped_chunk_takes_its_water_with_it() {
        let mut screen = screen_with_relief();
        let held = screen.waters.len();
        assert!(held > 0, "the start map has water");
        let gone = *screen.waters.keys().next().unwrap();
        let mut fewer: BTreeSet<Piece> = screen.waters.keys().copied().collect();
        fewer.remove(&gone);
        let extent = extent();
        screen.page_arrived(1, extent, fewer, &[]);
        assert_eq!(screen.waters.len(), held - 1);
    }

    #[test]
    #[ignore = "lays a map out with the generator, seconds each: cargo test -p atrium-map -- --ignored"]
    fn a_click_on_a_hill_is_on_the_hill_and_not_on_the_paper_behind_it() {
        let mut screen = screen_with_relief();
        let (_, (east, north, top)) = crate::fixtures::highest_piece();
        screen.look_at(east, north, 120.0, 65.0, 20.0);
        let camera = screen.camera.unwrap();
        assert!(
            (camera.relief_for_test() - screen.terrain.tallest()).abs() < 1e-6
                && camera.relief_for_test() >= top,
            "the camera knows the relief, the tops of the trees included"
        );
        let at = camera.project_at(east, north, top);
        let (hit_east, hit_north) = screen.metres_at(at.x, at.y).unwrap();
        assert!((hit_east - east).hypot(hit_north - north) < 0.05);
        // on the paper plane the same pixel is somewhere else, metres away
        let paper = camera.ground_at(at.x, at.y).unwrap();
        assert!((paper.0 - east).hypot(paper.1 - north) > 3.0, "{paper:?}");
        // and the point has its height
        let point = screen.ground_point_at(at.x, at.y).unwrap();
        assert!((point[2] - top).abs() < 0.05);
    }

    #[test]
    #[ignore = "lays a map out with the generator, seconds each: cargo test -p atrium-map -- --ignored"]
    fn a_grab_of_a_hill_keeps_the_point_of_the_hill_under_the_pointer() {
        let mut screen = screen_with_relief();
        let (_, (east, north, top)) = crate::fixtures::highest_piece();
        screen.look_at(east + 30.0, north - 10.0, 150.0, 60.0, 35.0);
        let at = screen.camera.unwrap().project_at(east, north, top);
        screen.grab_started(at.x, at.y);
        for (dx, dy) in [(40.0, -25.0), (-120.0, 60.0), (200.0, 30.0)] {
            screen.grab_moved(at.x + dx, at.y + dy, dx, dy);
            let now = screen.camera.unwrap().project_at(east, north, top);
            assert!(
                (now.x - (at.x + dx)).abs() < 0.05 && (now.y - (at.y + dy)).abs() < 0.05,
                "{now:?} not {},{}",
                at.x + dx,
                at.y + dy
            );
        }
    }

    #[test]
    #[ignore = "lays a map out with the generator, seconds each: cargo test -p atrium-map -- --ignored"]
    fn a_chunk_that_goes_takes_its_heights_with_it() {
        let mut screen = screen_with_relief();
        assert!(screen.terrain.highest() > 3.0);
        let pieces: BTreeSet<Piece> = BTreeSet::new();
        let change = screen.page_arrived(1, extent(), pieces, &[]).unwrap();
        assert!(!change.dropped.is_empty());
        assert!(screen.terrain.highest() < 1e-9);
        assert!(screen.camera.unwrap().relief_for_test() < 1e-9);
    }

    #[test]
    fn changing_the_scale_asks_for_the_palette_again() {
        let mut screen = screen();
        screen.palette_drawn(440, 1000);
        assert!(!screen.needs_palette());
        screen.resized(1440.0, 900.0, 2.0);
        assert!(!screen.needs_palette());
        screen.resized(720.0, 450.0, 1.0);
        assert!(screen.needs_palette());
    }

    #[test]
    fn the_camera_starts_tilted_fifty_degrees_with_north_up_and_the_whole_page_in_view() {
        let mut screen = screen();
        arrive(&mut screen, 0);
        let camera = screen.camera.unwrap();
        assert_eq!(camera.tilt_degrees(), 50.0);
        assert_eq!(camera.turn_degrees(), 0.0);
        for (east, north) in [
            (extent().west, extent().north),
            (extent().east, extent().south),
        ] {
            let at = camera.project(east, north).unwrap();
            assert!(at.x > camera.area().left && at.y > 0.0 && at.y < 900.0);
        }
    }

    #[test]
    fn an_opening_asks_for_the_angles_and_a_close_view_of_the_middle() {
        let mut screen = screen();
        screen.open_with(Opening {
            tilt_degrees: 60.0,
            turn_degrees: 40.0,
            metres_across: Some(100.0),
        });
        arrive(&mut screen, 0);
        let camera = screen.camera.unwrap();
        assert!((camera.tilt_degrees() - 60.0).abs() < 1e-9);
        assert!((camera.turn_degrees() - 40.0).abs() < 1e-9);
        assert_eq!(camera.target(), extent().centre());
        assert!((camera.area().width / camera.pixels_per_metre() - 100.0).abs() < 1e-9);
    }

    #[test]
    fn the_tilt_key_goes_to_the_top_view_and_back_keeping_the_point_looked_at() {
        let mut screen = screen();
        arrive(&mut screen, 0);
        screen.wheeled(5.0);
        let target = screen.camera.unwrap().target();
        screen.tilt_toggled();
        assert_eq!(screen.camera.unwrap().tilt_degrees(), 0.0);
        assert_eq!(screen.camera.unwrap().target(), target);
        screen.tilt_toggled();
        assert_eq!(screen.camera.unwrap().tilt_degrees(), 50.0);
        assert_eq!(screen.camera.unwrap().target(), target);
    }

    #[test]
    fn dragging_turns_sideways_and_tilts_up_and_down_within_the_limits() {
        let mut screen = screen();
        arrive(&mut screen, 0);
        screen.orbited_by_pixels(40.0, 0.0);
        let turned = screen.camera.unwrap().turn_degrees();
        assert!((turned - 350.0).abs() < 1e-9, "{turned}");
        screen.orbited_by_pixels(0.0, -40.0);
        assert!(screen.camera.unwrap().tilt_degrees() > 50.0);
        screen.orbited_by_pixels(0.0, -1e6);
        assert_eq!(screen.camera.unwrap().tilt_degrees(), 70.0);
        screen.orbited_by_pixels(0.0, 1e6);
        assert_eq!(screen.camera.unwrap().tilt_degrees(), 0.0);
    }

    #[test]
    fn the_rotate_gesture_turns_the_view_and_keeps_the_target() {
        let mut screen = screen();
        arrive(&mut screen, 0);
        let target = screen.camera.unwrap().target();
        screen.rotated(15.0);
        assert!((screen.camera.unwrap().turn_degrees() - 15.0).abs() < 1e-9);
        assert_eq!(screen.camera.unwrap().target(), target);
    }

    #[test]
    fn a_pointer_above_the_horizon_has_no_ground_and_so_no_place() {
        let mut screen = screen();
        arrive(&mut screen, 0);
        screen.orbited_by_pixels(0.0, -1e6);
        assert!(screen.metres_at(900.0, 450.0).is_some());
        assert!(screen.metres_at(900.0, -100_000.0).is_none());
    }

    /// A tile is picked by its ground: the pointer goes through a crown to the ground behind it.
    #[test]
    #[ignore = "lays a map out with the generator, seconds each: cargo test -p atrium-map -- --ignored"]
    fn a_click_on_a_crown_lands_on_the_ground_behind_it() {
        let mut screen = screen_with_relief();
        let pieces = crate::fixtures::started_pieces();
        let tallest = pieces
            .fingerprints()
            .flat_map(|(piece, _)| pieces.trees(piece).to_vec())
            .max_by(|a, b| a.height().total_cmp(&b.height()))
            .unwrap();
        screen.look_at(tallest.east(), tallest.north(), 60.0, 68.0, 20.0);
        let ground = screen
            .terrain
            .height_or_paper(tallest.east(), tallest.north());
        let top = screen.camera.unwrap().project_at(
            tallest.east(),
            tallest.north(),
            ground + tallest.height(),
        );
        let point = screen.ground_point_at(top.x, top.y).unwrap();
        // on the ground, whatever stands over it
        assert!((point[2] - screen.terrain.height_or_paper(point[0], point[1])).abs() < 0.05);
        // and not at the foot of the tree whose top it is: that is a different pixel
        let from_foot = (point[0] - tallest.east()).hypot(point[1] - tallest.north());
        assert!(from_foot > 3.0, "{from_foot} m from the foot");
    }
}
