//! A scenario on a screen and a renderer: the scene staged, the camera put where the scenario says,
//! the clock and the wind set. The window draws this to its surface and the checks and the sheet to
//! a picture; both with the renderer's own `draw`, so what is judged is what the app draws.

use std::collections::BTreeSet;
use std::path::Path;
use std::time::{Duration, Instant};

use atrium_tiles::Piece;

use crate::bench::scenario::{Scenario, Scene};
use crate::bench::staged::Staged;
use crate::bench::{faked, tiles};
use crate::by_size::Quality;
use crate::debug_view::DebugView;
use crate::gpu::Gpu;
use crate::passes::{self, DepthOfField, Passes};
use crate::renderer::{Renderer, PICTURE_FORMAT};
use crate::scene::Draw;
use crate::screen::{Opening, Screen};
use crate::shaders;
use crate::weather::{Moment, Pins, Quantity, Running, Weather};
use crate::wind::{Wind, WindStep};

/// The most of the clouds' drift, in seconds, from one picture of a passing day to the next: further, and a cloud
/// would be somewhere else each time.
const CLOUDS_A_PICTURE: f64 = 15.0;
const PICTURES_A_SECOND: f32 = 25.0;

/// How long a scenario took to be put on the screen: made (by the generator or from shapes) and
/// given to the renderer.
#[derive(Debug, Clone, Copy)]
pub struct Loaded {
    pub made: Duration,
    pub given: Duration,
    pub chunks: usize,
}

pub struct Show {
    pub renderer: Renderer,
    screen: Screen,
    /// The chunks of the scenario now shown, to be taken away when another comes.
    shown: BTreeSet<Piece>,
    /// The shown map's sides, where its slab shows (`Staged::rim`).
    rim: Vec<crate::rim::Side>,
    size: (u32, u32),
    scale_factor: f64,
    /// The passes the person set (keys, `--dof`, `--ao`): they stay across scenarios, while a scenario that has passes of
    /// its own shows them for as long as it is the one shown, and does not leave them to the next.
    passes: Passes,
    /// The hour the person set (`H`), kept the same way: a scenario that says its own hour is lit by
    /// it while it is shown and does not leave it to the next.
    hour: Option<f64>,
    /// The person's own weather, kept by a scenario that says none.
    weather: Weather,
    tide: f64,
    /// The person's own switches of what a scenario with a `layer:` has set its own way, kept the same way.
    before_layer: Option<Kept>,
}

/// What the person set on the screen that stays across a scenario: the ground's painting, the water, the plants and
/// the debug view.
#[derive(Clone, Copy)]
struct Kept {
    ground_paint: bool,
    living: bool,
    plants: bool,
    debug: DebugView,
}

impl Kept {
    fn of(screen: &Screen) -> Kept {
        Kept {
            ground_paint: screen.ground_paint(),
            living: screen.living(),
            plants: screen.plants(),
            debug: screen.debug(),
        }
    }
}

impl Show {
    /// A show on a renderer that draws to pictures (`PICTURE_FORMAT`), of `width` by `height` pixels.
    pub fn headless(width: u32, height: u32) -> Result<Show, String> {
        let gpu = Gpu::new(&wgpu::Instance::default(), None)?;
        Ok(Show::on(
            Renderer::new(gpu, PICTURE_FORMAT),
            width,
            height,
            1.0,
        ))
    }

    /// A show on a renderer made for a window.
    pub fn on(renderer: Renderer, width: u32, height: u32, scale_factor: f64) -> Show {
        let mut show = Show {
            renderer,
            screen: Screen::new(f64::from(width), f64::from(height), scale_factor),
            shown: BTreeSet::new(),
            rim: Vec::new(),
            size: (width, height),
            scale_factor,
            // a look is judged as the approved pictures are drawn, without a pass, until `F` or `O` is pressed
            passes: Passes::NONE,
            hour: None,
            weather: Weather::default(),
            tide: 0.0,
            before_layer: None,
        };
        show.screen.without_controls();
        show
    }

    /// Draws from here on with every shader as `directory` has its files now, or as built, and with the function
    /// `emptied` of them doing nothing (`shaders::empty_function`); refused if no shader has it.
    pub fn use_shaders(
        &mut self,
        directory: Option<&Path>,
        emptied: Option<&str>,
    ) -> Result<(), String> {
        let mut found = emptied.is_none();
        for shader in shaders::LIST {
            let mut parts = match directory {
                Some(directory) => shader.parts_in_directory(directory)?,
                None => shader.compiled_in(),
            };
            found |= emptied.is_some_and(|name| shaders::empty_function(&mut parts, name));
            shaders::check(&parts)?;
            self.renderer
                .replace_shader(shader.id, &shaders::joined(&parts))?;
        }
        let mut parts = passes::parts(&|file| match directory {
            Some(directory) => shaders::read_in(directory, file),
            None => Ok(file.compiled_in.to_string()),
        })?;
        found |= emptied.is_some_and(|name| shaders::empty_function(&mut parts, name));
        shaders::check(&parts)?;
        self.renderer.replace_passes(shaders::joined(&parts));
        if !found {
            return Err(format!(
                "no shader has a function `{}`",
                emptied.unwrap_or_default()
            ));
        }
        Ok(())
    }

    pub fn resized(&mut self, width: u32, height: u32, scale_factor: f64) {
        self.size = (width, height);
        self.scale_factor = scale_factor;
        self.screen
            .resized(f64::from(width), f64::from(height), scale_factor);
    }

    /// Puts the scenario on the screen in place of the one before.
    pub fn load(&mut self, scenario: &Scenario) -> Result<Loaded, String> {
        self.load_altered(scenario, |_| {})
    }

    /// Puts the scenario on the screen as `load` does, with the staged scene altered by `alter` before it is given to
    /// the renderer: a check that what the shader paints does not hang on one of its inputs draws the scene with that
    /// input changed.
    pub fn load_altered(
        &mut self,
        scenario: &Scenario,
        alter: impl FnOnce(&mut Staged),
    ) -> Result<Loaded, String> {
        let started = Instant::now();
        let mut staged = match &scenario.scene {
            Scene::Tiles { map, seed } => tiles::staged(map, *seed)?,
            Scene::Faked {
                area,
                shapes,
                trees,
            } => faked::staged(*area, shapes, trees),
        };
        alter(&mut staged);
        let made = started.elapsed();
        let started = Instant::now();
        // what the person set on the screen stays across a scenario: its switches, the hour, the wind, the look
        let kept = self
            .before_layer
            .take()
            .unwrap_or_else(|| Kept::of(&self.screen));
        let (wind, look, frame_look) = (
            self.screen.wind(),
            self.screen.look().clone(),
            self.screen.frame_look().clone(),
        );
        self.screen = Screen::new(
            f64::from(self.size.0),
            f64::from(self.size.1),
            self.scale_factor,
        );
        self.screen.without_controls();
        self.screen.set_ground_paint(kept.ground_paint);
        self.screen.set_living(kept.living);
        self.screen.set_plants(kept.plants);
        // a scenario that says its hour is judged by it; one that says none keeps the person's
        self.screen.set_hour(scenario.hour.or(self.hour));
        // the same for the tide: a scenario that says none keeps the person's
        self.screen.set_tide(scenario.tide.unwrap_or(self.tide));
        self.screen.set_wind(wind);
        match scenario.weather_at {
            // the weather of the hours before it is known, and so is the ground
            Some(moment) => self
                .screen
                .set_running_weather(Running::from(moment, scenario.pins)),
            None => {
                self.set_weather(scenario.weather.unwrap_or(self.weather));
                // showers wet the ground place by place, unless the scenario says how wet it is
                if self.screen.weather().value(Quantity::Showery) > 0.0
                    && scenario.pins.get(Quantity::Wetness).is_none()
                {
                    self.screen.release_weather(&[Quantity::Wetness], false);
                }
            }
        }
        self.screen.set_birds(scenario.birds.clone());
        self.screen.set_sky_birds(scenario.sky_birds);
        self.screen
            .set_animals(scenario.animals || !scenario.placed_animals.is_empty());
        self.screen.clear_placed_animals();
        for placed in &scenario.placed_animals {
            self.screen.place_animal(placed);
        }
        self.screen.set_walker(scenario.walker);
        self.screen.set_only_bird(scenario.only_bird);
        self.screen.set_debug(kept.debug);
        self.screen.set_look(look);
        self.screen.set_frame_look(frame_look);
        // a scenario that has passes of its own is judged with them; one that has none keeps the person's
        self.screen.set_passes(if scenario.passes == Passes::NONE {
            self.passes
        } else {
            scenario.passes
        });
        if let Some(layer) = scenario.layer {
            layer.change().change_switches(&mut self.screen);
            self.before_layer = Some(kept);
        }
        self.screen.set_steps(scenario.quality.steps());
        let camera = scenario.camera;
        self.screen.open_with(Opening {
            tilt_degrees: camera.tilt_degrees.min(crate::camera::MOST_TILT_DEGREES),
            turn_degrees: camera.turn_degrees,
            metres_across: Some(camera.metres_across),
        });
        let chunks = staged.chunks.len();
        let pieces = staged.pieces.clone();
        self.rim = std::mem::take(&mut staged.rim);
        staged.show(&mut self.screen, &mut self.renderer, &self.shown);
        self.shown = pieces;
        self.look_at_start(scenario);
        Ok(Loaded {
            made,
            given: started.elapsed(),
            chunks,
        })
    }

    /// Puts the camera where the scenario says.
    pub fn look_at_start(&mut self, scenario: &Scenario) {
        let camera = scenario.camera;
        self.screen.show(crate::camera::CameraView {
            east: camera.east,
            north: camera.north,
            metres_across: camera.metres_across,
            tilt_degrees: camera.tilt_degrees,
            turn_degrees: camera.turn_degrees,
            walking: camera.walking,
        });
    }

    /// The living water at `seconds` of its clock under `wind`.
    pub fn set_clock(&mut self, seconds: f32, wind: Wind) {
        self.screen.set_seconds(seconds);
        if wind != self.screen.wind() {
            self.screen.set_wind(wind);
        }
    }

    pub fn wind_stepped(&mut self, step: WindStep) {
        self.screen.wind_stepped(step);
    }

    /// The weather is `weather` and stands still, but for the wind, which has a clock's hand (`set_clock`).
    pub fn set_weather(&mut self, weather: Weather) {
        let pins = Pins::of(&weather).with_wind(self.screen.wind());
        self.screen
            .set_running_weather(Running::asked_for(0, None, &pins));
    }

    /// `K`: the next cloud cover, or with shift the one before.
    pub fn weather_stepped(&mut self, back: bool) -> Result<(), String> {
        let cover = self.screen.weather().next_cover(back);
        let pins = Pins::default().with(Quantity::CloudCover, cover)?;
        self.screen.pin_weather(&pins, true);
        self.weather = *self.screen.weather();
        Ok(())
    }

    /// The shown scenario from `start` to the hour `until` of that day, in `frames` pictures given to `each`: the
    /// weather (but for `pins`) and the light go on with the day, as in the map's window while the day's clock runs,
    /// and the world's own time goes on from `seconds`, `PICTURES_A_SECOND`.
    pub fn day(
        &mut self,
        start: Moment,
        pins: &Pins,
        until: f64,
        seconds: f32,
        frames: u32,
        mut each: impl FnMut(u32, crate::image::Image) -> Result<(), String>,
    ) -> Result<(), String> {
        self.screen.set_seconds(seconds);
        self.screen.set_hour(Some(start.hour));
        self.screen.set_running_weather(Running::from(start, *pins));
        self.screen.settle_the_ground();
        let step = (until - start.hour) / f64::from(frames);
        let (width, height) = self.size;
        for frame in 0..frames {
            self.screen
                .set_seconds(seconds + frame as f32 / PICTURES_A_SECOND);
            if frame > 0 {
                self.screen
                    .advance_day(step, (3600.0 * step).min(CLOUDS_A_PICTURE));
                self.screen.step_the_ground(step);
                self.screen.catch_up_the_ground();
            }
            let draws = self.draws();
            let image = crate::offscreen::draw_to_image(&mut self.renderer, width, height, &draws)?;
            each(frame, image)?;
        }
        Ok(())
    }

    pub fn water_toggled(&mut self) {
        self.screen.water_toggled();
    }

    /// The ground at a pixel of the picture, metres east and north (`Screen::metres_at`).
    #[cfg(test)]
    pub fn metres_at(&self, x: f64, y: f64) -> Option<(f64, f64)> {
        self.screen.metres_at(x, y)
    }

    /// `B`: the birds of the sky on and off, until the next scenario, which says its own. Returns whether they
    /// come now.
    pub fn birds_toggled(&mut self) -> bool {
        let on = !self.screen.sky_birds();
        self.screen.set_sky_birds(on);
        on
    }

    /// `A`: the animals of the map on and off. Returns whether they are drawn now.
    pub fn animals_toggled(&mut self) -> bool {
        let on = !self.screen.animals_on();
        self.screen.set_animals(on);
        on
    }

    /// Shift+`G`: the ground's painting over its drawing on and off. Returns whether it is painted now.
    pub fn ground_paint_toggled(&mut self) -> bool {
        let on = !self.screen.ground_paint();
        self.screen.set_ground_paint(on);
        on
    }

    /// `G`: the grass and its flowers on and off. Returns whether they are drawn now.
    pub fn plants_toggled(&mut self) -> bool {
        let on = !self.screen.plants();
        self.screen.set_plants(on);
        on
    }

    /// `Q`: the next quality, low after high, until the next scenario, which is drawn at its own.
    /// Returns the quality now.
    pub fn quality_stepped(&mut self) -> Quality {
        let next = Quality::of(&self.screen.steps()).map_or(Quality::Low, Quality::next);
        self.screen.set_steps(next.steps());
        next
    }

    /// `V`: the tide an hour later, or high water again. Returns the tide now, in hours after high water.
    pub fn tide_stepped(&mut self, back_to_high: bool) -> f64 {
        self.tide = if back_to_high {
            0.0
        } else {
            crate::tide::hour_after(self.screen.tide())
        };
        self.screen.set_tide(self.tide);
        self.tide
    }

    /// `H`: the light of the sun an hour later, from noon when the light was the drawing's own;
    /// `back_to_drawn` for the drawing's own light again. Returns the hour now.
    pub fn hour_stepped(&mut self, back_to_drawn: bool) -> Option<f64> {
        self.hour = crate::sun::hour_after(self.screen.hour(), back_to_drawn);
        self.screen.set_hour(self.hour);
        self.hour
    }

    /// The next debug view of the water (`debug_view.rs`); the one now shown.
    pub fn debug_stepped(&mut self) -> DebugView {
        let next = self.screen.debug().next();
        self.screen.set_debug(next);
        next
    }

    pub fn set_debug(&mut self, debug: DebugView) {
        self.screen.set_debug(debug);
    }

    /// Uses `look` for the water from the next frame: no pipeline and no shader changes with it.
    pub fn set_look(&mut self, look: std::sync::Arc<crate::look::Look>) {
        self.screen.set_look(look);
    }

    /// The next depth of field mode (`passes.rs`); the one now shown.
    pub fn dof_stepped(&mut self) -> DepthOfField {
        let passes = self.screen.passes();
        let dof = passes.dof.next();
        self.set_passes(Passes { dof, ..passes });
        dof
    }

    /// The ambient occlusion on and off; whether it is on now.
    pub fn occlusion_toggled(&mut self) -> bool {
        let passes = self.screen.passes();
        let occlusion = !passes.occlusion;
        self.set_passes(Passes {
            occlusion,
            ..passes
        });
        occlusion
    }

    pub fn set_passes(&mut self, passes: Passes) {
        self.passes = passes;
        self.screen.set_passes(passes);
    }

    pub fn passes(&self) -> Passes {
        self.screen.passes()
    }

    /// Uses `look` for the passes over the frame from the next frame (`frame.look`).
    pub fn set_frame_look(&mut self, look: std::sync::Arc<crate::look::Look>) {
        self.screen.set_frame_look(look);
    }

    pub fn debug(&self) -> DebugView {
        self.screen.debug()
    }

    pub fn wind(&self) -> Wind {
        self.screen.wind()
    }

    /// The screen, for the camera's controls (`camera_input`), which are the map window's.
    pub fn screen_mut(&mut self) -> &mut Screen {
        &mut self.screen
    }

    /// The size of its pictures, in pixels.
    pub fn size(&self) -> (u32, u32) {
        self.size
    }

    /// The screen and the renderer apart, for a loop that drives both (`bench/hitch.rs`).
    pub fn parts(&mut self) -> (&mut Screen, &mut Renderer) {
        (&mut self.screen, &mut self.renderer)
    }

    /// The shown map's sides.
    pub fn rim(&self) -> &[crate::rim::Side] {
        &self.rim
    }

    /// What to draw now.
    pub fn draws(&mut self) -> Vec<Draw> {
        self.screen.settle_the_ground();
        self.screen.draws(&[], &[], &self.rim, None)
    }

    /// The scenario at `seconds` as a picture of the size the show has.
    pub fn picture(&mut self, seconds: f32, wind: Wind) -> Result<crate::image::Image, String> {
        self.screen.set_seconds(seconds);
        self.screen.wind_since_the_start(wind);
        let (width, height) = self.size;
        let draws = self.draws();
        crate::offscreen::draw_to_image(&mut self.renderer, width, height, &draws)
    }
}
