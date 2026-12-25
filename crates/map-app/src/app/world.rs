//! The window as a `World`: what the tools ask of the person's own view. A request arrives on the
//! window's thread (`Event::Control`), so these methods read and change the very state the keys and the
//! pointer do.

use std::sync::Arc;

use atrium_tiles::{Layout, Place, Start, TileMap, Way};
use winit::dpi::PhysicalPosition;
use winit::event::{ElementState, MouseButton};
use winit::keyboard::ModifiersState;

use super::App;
use crate::camera::CameraView;
use crate::control::survey::Survey;
use crate::control::world::{
    Drag, EditOutcome, PointerInfo, Shot, ShotRequest, Spawn, StateChange, TimeState, WayErase,
    WindState, World, WorldState,
};
use crate::extent;
use crate::gesture;
use crate::offscreen;
use crate::palette::Choice;
use crate::requests::MapSource;
use crate::scale_bar::{Bar, Step};
use crate::screen::Region;
use crate::sound::Sound;
use crate::tree_forms::Counted;
use crate::weather::{FallsOn, RainOn};

impl App {
    /// What an edit did, given the session's revision before it.
    fn edit_outcome(&self, before: u64) -> EditOutcome {
        EditOutcome {
            revision: self.session.revision(),
            changed: self.session.revision() != before,
            note: self.session.note().map(str::to_owned),
        }
    }
}

impl World for App {
    fn kind(&self) -> &'static str {
        "window"
    }

    fn source(&self) -> &MapSource {
        &self.source
    }

    fn map(&self) -> &TileMap {
        self.session.map()
    }

    fn revision(&self) -> u64 {
        self.session.revision()
    }

    fn pieces(&mut self) -> Result<Arc<Survey>, String> {
        let revision = self.session.revision();
        if let Some((held, survey)) = &self.survey {
            if *held == revision {
                return Ok(survey.clone());
            }
        }
        // the window's own layout, when it is of this revision, is the one asked about; else one is made
        // on this thread, which takes about as long as a refresh does
        let pieces = match &self.pieces {
            Some((held, pieces)) if *held == revision => pieces.clone(),
            _ => Arc::new(Layout::new(self.session.map(), self.session.seed()).pieces()),
        };
        let survey = Arc::new(Survey::new(pieces));
        self.survey = Some((revision, survey.clone()));
        Ok(survey)
    }

    fn size(&self) -> (u32, u32) {
        let (width, height, _) = self.screen.window();
        (width as u32, height as u32)
    }

    fn camera(&mut self) -> Option<CameraView> {
        self.screen.camera_view()
    }

    fn set_camera(&mut self, view: CameraView) -> Result<(), String> {
        if self.screen.show(view) {
            Ok(())
        } else {
            Err("the map is not laid out yet".into())
        }
    }

    fn zoom(&mut self, step: Step) -> Result<(), String> {
        if self.screen.scale_bar().is_none() {
            return Err("the map is not laid out yet".into());
        }
        self.screen.zoom_stepped(step);
        Ok(())
    }

    fn scale(&mut self) -> Option<Bar> {
        self.screen.scale_bar()
    }

    fn eye_above_ground(&mut self) -> Option<f64> {
        self.screen.eye_above_ground()
    }

    fn trees_counted(&mut self) -> Counted {
        self.screen.trees_counted()
    }

    fn plants_counted(&mut self) -> crate::plants::Counted {
        self.screen.plants_counted()
    }

    fn metres_per_pixel(&mut self) -> Option<f64> {
        self.screen.metres_per_pixel()
    }

    fn state(&self) -> WorldState {
        let wind = self.screen.wind();
        WorldState {
            wind: WindState {
                speed: wind.speed(),
                from: wind.bearing_degrees(),
            },
            time: TimeState {
                value: self.clock.seconds(self.now()),
                paused: self.clock.paused(),
                rate: self.clock.rate(),
            },
            weather: self.screen.running_weather().clone(),
            living_water: self.screen.living(),
            debug: self.screen.debug(),
            dof: self.screen.passes().dof,
            ao: self.screen.passes().occlusion,
            look: crate::look::merged_json(self.screen.look(), self.screen.frame_look()),
            sizes: self.screen.steps(),
            plants: self.screen.plants(),
            trees: self.screen.trees(),
            timber: self.screen.timber(),
            birds: self.screen.sky_birds(),
            animals: self.screen.animals_on(),
            sound: self.sound.is_some(),
            sound_on: self.sound_on,
            hour: self.screen.hour(),
            tide: self.screen.tide(),
            tide_fall: crate::tide::fall(self.screen.tide()),
            world_scale: self.screen.world_scale(),
            vsync: self.window.as_ref().map(crate::app::Window3d::vsync),
            day: self.screen.day(),
            frames: self.frame_counter.reading(),
        }
    }

    fn change_state(&mut self, change: &StateChange) -> Result<(), String> {
        // everything that can be refused is checked before anything changes
        if let Some(why) = change.sizes.and_then(|steps| steps.refusal()) {
            return Err(why);
        }
        if let Some(why) = change.hour.flatten().and_then(crate::sun::refusal) {
            return Err(why);
        }
        if let Some(why) = change.tide.and_then(crate::tide::refusal) {
            return Err(why);
        }
        if let Some(why) = change.advance.and_then(crate::daytime::advance_refusal) {
            return Err(why);
        }
        if let Some(why) = change.day_speed.and_then(crate::daytime::speed_refusal) {
            return Err(why);
        }
        if let Some(why) = change
            .world_scale
            .and_then(crate::scene::world_scale_refusal)
        {
            return Err(why);
        }
        let looks = change
            .look
            .as_ref()
            .map(|changes| {
                crate::look::with_split_changes(
                    self.screen.look(),
                    self.screen.frame_look(),
                    changes,
                )
            })
            .transpose()?;
        // a device that will not open refuses the change before anything else does
        let sound_on = change.sound_on.unwrap_or(self.sound_on);
        match change.sound {
            Some(false) => self.sound = None,
            Some(true) if self.sound.is_none() => self.sound = Some(Sound::start(sound_on)?),
            // what plays goes on until the other output does
            _ if self.sound.is_some() && sound_on != self.sound_on => {
                self.sound = Some(Sound::start(sound_on)?);
            }
            _ => {}
        }
        self.sound_on = sound_on;
        let now = self.now();
        self.clock
            .change(now, change.time, change.paused, change.rate)?;
        // the window's land gets wet and dries by itself: a new weather finds it as it is
        change.change_weather(&mut self.screen, true);
        if let Some(living) = change.living_water {
            self.screen.set_living(living);
        }
        if let Some(debug) = change.debug {
            self.screen.set_debug(debug);
        }
        if let Some((water, frame)) = looks {
            self.screen.set_look(std::sync::Arc::new(water));
            self.screen.set_frame_look(std::sync::Arc::new(frame));
        }
        if let Some(steps) = change.sizes {
            self.screen.set_steps(steps);
        }
        if let Some(plants) = change.plants {
            self.screen.set_plants(plants);
        }
        if let Some(trees) = change.trees {
            self.screen.set_trees(trees);
        }
        if let Some(timber) = change.timber {
            self.screen.set_timber(timber);
        }
        if let Some(birds) = change.birds {
            self.screen.set_sky_birds(birds);
        }
        if let Some(animals) = change.animals {
            self.screen.set_animals(animals);
        }
        if let Some(hour) = change.hour {
            self.screen.set_hour(hour);
        }
        if let Some(tide) = change.tide {
            self.screen.set_tide(tide);
        }
        if let Some(world_scale) = change.world_scale {
            self.screen.set_world_scale(world_scale);
        }
        if let Some(vsync) = change.vsync {
            self.window
                .as_mut()
                .ok_or("the window is not open yet")?
                .set_vsync(vsync);
        }
        if let Some(hours) = change.advance {
            self.screen.advance_day(hours, 3600.0 * hours);
            self.screen.unsettle_the_ground();
        }
        if change.day_playing.is_some() || change.day_speed.is_some() {
            let day = self.screen.day();
            self.screen.set_day(crate::daytime::Day {
                playing: change.day_playing.unwrap_or(day.playing),
                speed: change.day_speed.unwrap_or(day.speed),
            });
        }
        if change.dof.is_some() || change.ao.is_some() {
            let now = self.screen.passes();
            self.screen.set_passes(crate::passes::Passes {
                dof: change.dof.unwrap_or(now.dof),
                occlusion: change.ao.unwrap_or(now.occlusion),
            });
        }
        self.screen.set_seconds(self.clock.seconds(now) as f32);
        self.needs_redraw = true;
        Ok(())
    }

    fn pixel_to_ground(&mut self, x: f64, y: f64) -> Option<(f64, f64)> {
        match self.screen.region_at(x, y) {
            Region::Map => self.screen.metres_at(x, y),
            Region::Palette { .. } | Region::Zoom(_) | Region::Layers(_) | Region::Day(_) => None,
        }
    }

    fn pointer(&mut self) -> PointerInfo {
        let (x, y) = self.pointer;
        let known = self.pointer_known;
        PointerInfo {
            pixel: known.then_some((x, y)),
            ground: if known {
                self.pixel_to_ground(x, y)
            } else {
                None
            },
            last_click: self.last_click,
        }
    }

    fn paint(&mut self, place: Place, choice: Choice) -> Result<EditOutcome, String> {
        let before = self.session.revision();
        self.session.paint_once(place, choice);
        Ok(self.edit_outcome(before))
    }

    fn choose(&mut self, choice: Option<Choice>) -> Result<(), String> {
        match choice {
            Some(choice) => self.session.choose(choice),
            None => self.session.choose_none(),
        }
        self.after_change();
        Ok(())
    }

    fn choice(&self) -> Option<Choice> {
        self.session.choice()
    }

    fn drag(&mut self, drag: &Drag) -> Result<EditOutcome, String> {
        let before = self.session.revision();
        let held = std::mem::replace(
            &mut self.modifiers,
            if drag.shift {
                ModifiersState::SHIFT
            } else {
                ModifiersState::empty()
            },
        );
        let button = drag.button.map(|button| match button {
            gesture::Button::Left => MouseButton::Left,
            gesture::Button::Middle => MouseButton::Middle,
            gesture::Button::Right => MouseButton::Right,
        });
        for (index, (x, y)) in drag.pixels.iter().enumerate() {
            self.pointer_moved(PhysicalPosition::new(*x, *y));
            if let (0, Some(button)) = (index, button) {
                self.button(ElementState::Pressed, button);
            }
        }
        if let (true, Some(button)) = (drag.release, button) {
            self.button(ElementState::Released, button);
        }
        self.modifiers = held;
        Ok(self.edit_outcome(before))
    }

    fn undo(&mut self) -> Result<EditOutcome, String> {
        let before = self.session.revision();
        self.session.undo();
        Ok(self.edit_outcome(before))
    }

    fn draw_way(&mut self, way: Way) -> Result<EditOutcome, String> {
        let before = self.session.revision();
        self.session.draw_way(way)?;
        Ok(self.edit_outcome(before))
    }

    fn erase_way(&mut self, erase: WayErase) -> Result<EditOutcome, String> {
        let before = self.session.revision();
        match erase {
            WayErase::Near { at, radius } => self.session.erase_ways_near(at, radius)?,
            WayErase::Generated => self.session.erase_generated_path()?,
        }
        Ok(self.edit_outcome(before))
    }

    fn set_days_since_storm(&mut self, days: Option<u32>) -> Result<EditOutcome, String> {
        let before = self.session.revision();
        self.session.set_days_since_storm(days)?;
        Ok(self.edit_outcome(before))
    }

    fn start_again(
        &mut self,
        start: Start,
        start_size: (usize, usize),
        seed: u64,
    ) -> Result<EditOutcome, String> {
        let before = self.session.revision();
        self.session.start_again(start, seed)?;
        self.screen.set_weather_day(seed, 0);
        self.source = MapSource {
            start,
            start_size,
            seed,
            blank: None,
            file: self.source.file.take(),
        };
        self.survey = None;
        self.screen.fitted_to(extent::page_of(self.session.map()));
        Ok(self.edit_outcome(before))
    }

    fn stats(&mut self, parts: bool) -> Result<crate::stats::Stats, String> {
        if parts {
            let draws = self.frame_draws();
            let window = self.window.as_mut().ok_or("the window is not open yet")?;
            let size = (window.config.width, window.config.height);
            let lines = crate::bench::profile::parts(&mut window.renderer, size, &draws, 15)?;
            self.stats.parts = crate::stats::Parts::of(&lines, size);
            if self.stats.shown {
                self.refresh_stats_panel();
            }
            self.needs_redraw = true;
        }
        Ok(self.current_stats())
    }

    fn animal_at(&mut self, east: f64, north: f64) -> Option<crate::animals::Found> {
        self.screen.animal_at(east, north)
    }

    fn rain_on(&mut self, east: f64, north: f64, falls_on: Option<FallsOn>) -> RainOn {
        self.screen.rain_on(east, north, falls_on)
    }

    fn sky(&mut self) -> crate::sound::Sky {
        self.screen
            .set_seconds(self.clock.seconds(self.now()) as f32);
        self.screen.sky()
    }

    fn creatures(&mut self, east: f64, north: f64) -> crate::sound::Creatures {
        self.screen.creatures(east, north)
    }

    fn spawn(&mut self, spawn: &Spawn) -> Result<crate::birds::Called, String> {
        self.screen
            .set_seconds(self.clock.seconds(self.now()) as f32);
        let called = self.screen.call_bird(spawn.what, spawn.at, spawn.size)?;
        self.needs_redraw = true;
        Ok(called)
    }

    fn show_stats(&mut self, on: bool) -> Result<(), String> {
        let window = self.window.as_mut().ok_or("the window is not open yet")?;
        // the GPU's times are read live only while the panel is shown
        window.renderer.time_passes_live(on);
        self.stats.shown = on;
        if on {
            self.refresh_stats_panel();
        } else {
            self.screen.set_stats_lines(None);
        }
        self.needs_redraw = true;
        Ok(())
    }

    fn screenshot(&mut self, request: &ShotRequest) -> Result<Shot, String> {
        if let Some((width, height)) = request.size {
            let (own_width, own_height, _) = self.screen.window();
            if (f64::from(width), f64::from(height)) != (own_width, own_height) {
                return Err(format!(
                    "a window draws at its own size, {own_width}x{own_height}; leave width and height out, or ask a headless world"
                ));
            }
        }
        let own_camera = self.screen.camera();
        if let Some(view) = request.camera {
            self.screen.look_at(
                view.east,
                view.north,
                view.metres_across,
                view.tilt_degrees,
                view.turn_degrees,
            );
        }
        self.screen
            .set_seconds(self.clock.seconds(self.now()) as f32);
        // a picture that is asked for shows what is, not what the worker has got to
        let worker = self.screen.set_worker(None);
        let draws = self.frame_draws();
        self.screen.set_worker(worker);
        let camera = self.screen.camera_view();
        let (width, height, scale_factor) = self.screen.window();
        let state = self.state();
        let drawn = match &mut self.window {
            Some(window) => {
                let workers = window.renderer.make_grounds_on(Vec::new());
                let drawn = offscreen::draw_to_image(
                    &mut window.renderer,
                    width as u32,
                    height as u32,
                    &draws,
                );
                window.renderer.make_grounds_on(workers);
                drawn
            }
            None => Err("the window is not open yet".into()),
        };
        if request.camera.is_some() {
            self.screen.restore_camera(own_camera);
        }
        Ok(Shot {
            image: drawn?,
            camera,
            state,
            scale_factor,
        })
    }
}
