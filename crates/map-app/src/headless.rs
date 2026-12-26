//! A world with no window: the map, the screen's camera and the offscreen renderer, held together so
//! that `--picture`, the tools' headless mode and the control surface's tests all draw with the window's
//! own code. The drawing (the generator's pieces drawn into chunks, the detail, the GPU) happens only
//! when a picture is asked for; everything the tools answer without a picture (the camera, a probe, the
//! map's water) is worked out from the layout alone, so it needs no GPU and no drawing.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::atomic::AtomicBool;
use std::sync::Arc;
use std::time::{Duration, Instant};

use atrium_tiles::{Layout, Piece, Place, Start, TileMap, Way};

use crate::camera::CameraView;
use crate::clock::Clock;
use crate::control::survey::Survey;
use crate::control::world::{
    Drag, EditOutcome, PointerInfo, Shot, ShotRequest, Spawn, StateChange, TimeState, WayErase,
    WindState, World, WorldState,
};
use crate::detail::{Next, Want, REST};
use crate::extent;
use crate::gpu::Gpu;
use crate::held;
use crate::image::Image;
use crate::map_file;
use crate::offscreen;
use crate::palette::Choice;
use crate::palette_svg;
use crate::piece_draw;
use crate::pipeline::{Drawn, Pipeline};
use crate::rasterise;
use crate::renderer::{Renderer, PICTURE_FORMAT};
use crate::requests::MapSource;
use crate::scale_bar::{Bar, Step};
use crate::scale_bar_svg;
use crate::scene::Slot;
use crate::screen::{Opening, Screen};
use crate::seams::{Details, Pictures};
use crate::session::Session;
use crate::tree_forms::Counted;
use crate::weather::{FallsOn, RainOn};

pub struct Headless {
    pub session: Session,
    pub screen: Screen,
    /// Made when the first picture is asked for.
    pub renderer: Option<Renderer>,
    pub pipeline: Pipeline,
    pub pictures: Pictures,
    pub details: Details,
    /// The map the page shown is of.
    pub map: Option<TileMap>,
    pub threads: usize,
    /// `--seams`: the page is compared with the generator's drawing, which has no trees standing.
    pub seams: bool,
    source: MapSource,
    size: (u32, u32),
    clock: Clock,
    /// The pieces of the map as of the session revision, made when something asks for them.
    survey: Option<(u64, Arc<Survey>)>,
    /// The palette strip is drawn for this choice and scale.
    palette: Option<(Option<Choice>, f64)>,
}

impl Headless {
    pub fn new(
        source: &MapSource,
        size: (u32, u32),
        scale_factor: f64,
        choice: Choice,
        seams: bool,
        threads: usize,
    ) -> Result<Headless, String> {
        let map = map_file::load(source)?;
        let mut screen = Screen::new(f64::from(size.0), f64::from(size.1), scale_factor);
        screen.open_with(Opening::for_source(source, None, None));
        screen.set_sky_birds(true);
        screen.set_weather_day(source.seed, 0);
        Ok(Headless {
            session: Session::new(
                source.blank.is_none().then_some(source.start),
                source.seed,
                map,
                choice,
            ),
            screen,
            renderer: None,
            pipeline: Pipeline::new(source.seed, threads),
            pictures: Pictures::new(),
            details: Details::new(),
            map: None,
            threads,
            seams,
            source: source.clone(),
            size,
            clock: Clock::standing(),
            survey: None,
            palette: None,
        })
    }

    /// Starts with a survey that was made for this map already, so that a test that asks about the same map
    /// as another does not lay it out again.
    #[cfg(test)]
    pub fn with_survey(mut self, survey: Arc<Survey>) -> Headless {
        self.survey = Some((self.session.revision(), survey));
        self
    }

    /// Makes the offscreen renderer if it is not made: the one thing here that needs a GPU.
    pub fn ensure_gpu(&mut self) -> Result<(), String> {
        if self.renderer.is_none() {
            let gpu = Gpu::new(&wgpu::Instance::default(), None)?;
            let mut renderer = Renderer::new(gpu, PICTURE_FORMAT);
            // the chunks are compared with the page in one piece, which has no relief
            renderer.set_flat_ground(self.seams);
            self.renderer = Some(renderer);
        }
        Ok(())
    }

    /// The generator's layout of the map as it is now, made once for each revision.
    fn survey(&mut self) -> Arc<Survey> {
        let revision = self.session.revision();
        match &self.survey {
            Some((held, pieces)) if *held == revision => pieces.clone(),
            _ => {
                let survey = Arc::new(Survey::new(Arc::new(
                    Layout::new(self.session.map(), self.session.seed()).pieces(),
                )));
                self.survey = Some((revision, survey.clone()));
                survey
            }
        }
    }

    /// Shows the page of the map as it is, with its ground, so that there is a camera and a pointer
    /// can be asked about the ground: no picture is drawn and no GPU is used. The drawing, when it
    /// comes, replaces this page with the same one.
    pub fn lay_out(&mut self) {
        let revision = self.session.revision();
        if self
            .screen
            .revision()
            .is_some_and(|shown| shown >= revision)
            && self.map.is_some()
        {
            return;
        }
        let survey = self.survey();
        let on_page: BTreeSet<Piece> = survey
            .pieces()
            .fingerprints()
            .map(|(piece, _)| piece)
            .collect();
        self.screen
            .set_map_sea(crate::screen::MapSea::of(survey.pieces()));
        self.screen
            .set_underfoot(crate::birds::Underfoot::of(self.session.map()));
        self.screen.set_seed(self.session.seed());
        let _ = self.screen.page_arrived(
            revision,
            extent::page_of(self.session.map()),
            on_page.clone(),
            &[],
        );
        for piece in on_page {
            if let Some(land) = survey.land(piece) {
                self.screen.chunk_arrived(piece, &land);
            }
        }
        self.map = Some(self.session.map().clone());
    }

    /// The window's frame drawn now: what changed of the page, the detail the camera wants, the palette and
    /// the frame itself, as `--picture` makes it.
    fn draw_now(&mut self) -> Result<Image, String> {
        self.ensure_gpu()?;
        self.lay_out();
        refresh(self, true, false, false)?;
        if !self.seams {
            settle_detail(self, false)?;
        }
        let wanted = (self.session.choice(), self.screen.palette_scale());
        if self.palette != Some(wanted) {
            let palette = rasterise::draw_svg(&palette_svg::write(wanted.0), wanted.1)?;
            self.screen.palette_drawn(palette.width, palette.height);
            if let Some(renderer) = self.renderer.as_mut() {
                renderer.set_image(Slot::Palette, &[palette]);
            }
            self.palette = Some(wanted);
        }
        if let Some(renderer) = self.renderer.as_mut() {
            scale_bar_svg::keep_current(&mut self.screen, renderer)?;
            crate::layers_svg::keep_current(&mut self.screen, renderer)?;
            crate::day_panel_svg::keep_current(&mut self.screen, renderer)?;
        }
        self.screen.set_seconds(self.clock.seconds(0.0) as f32);
        let (width, height) = self.size;
        let draws = self.frame_list();
        let renderer = self
            .renderer
            .as_mut()
            .ok_or("the renderer is made before anything is drawn")?;
        offscreen::draw_to_image(renderer, width, height, &draws)
    }

    /// The draw list of the frame as it is now.
    fn frame_list(&mut self) -> Vec<crate::scene::Draw> {
        self.screen.settle_the_ground();
        let flat_hexes = self.session.flat_hexes();
        let spot_hexes = self.session.spot_hexes(None);
        let rim = self.session.rim().to_vec();
        self.screen.draws(&flat_hexes, &spot_hexes, &rim, None)
    }

    fn outcome(&self, before: u64) -> EditOutcome {
        EditOutcome {
            revision: self.session.revision(),
            changed: self.session.revision() != before,
            note: self.session.note().map(str::to_owned),
        }
    }
}

impl World for Headless {
    fn kind(&self) -> &'static str {
        "headless"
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
        Ok(self.survey())
    }

    fn size(&self) -> (u32, u32) {
        self.size
    }

    fn camera(&mut self) -> Option<CameraView> {
        self.lay_out();
        self.screen.camera_view()
    }

    fn set_camera(&mut self, view: CameraView) -> Result<(), String> {
        self.lay_out();
        if self.screen.show(view) {
            Ok(())
        } else {
            Err("the map is not laid out yet".into())
        }
    }

    fn zoom(&mut self, step: Step) -> Result<(), String> {
        self.lay_out();
        if self.screen.scale_bar().is_none() {
            return Err("the map is not laid out yet".into());
        }
        self.screen.zoom_stepped(step);
        Ok(())
    }

    fn scale(&mut self) -> Option<Bar> {
        self.lay_out();
        self.screen.scale_bar()
    }

    fn eye_above_ground(&mut self) -> Option<f64> {
        self.lay_out();
        self.screen.eye_above_ground()
    }

    fn trees_counted(&mut self) -> Counted {
        self.lay_out();
        self.screen.trees_counted()
    }

    fn plants_counted(&mut self) -> crate::plants::Counted {
        self.lay_out();
        self.screen.plants_counted()
    }

    fn metres_per_pixel(&mut self) -> Option<f64> {
        self.lay_out();
        self.screen.metres_per_pixel()
    }

    fn state(&self) -> WorldState {
        WorldState {
            wind: WindState {
                speed: self.screen.wind().speed(),
                from: self.screen.wind().bearing_degrees(),
            },
            time: TimeState {
                value: self.clock.seconds(0.0),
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
            sound: false,
            sound_on: crate::sound::Output::Headphones,
            hour: self.screen.hour(),
            tide: self.screen.tide(),
            tide_fall: crate::tide::fall(self.screen.tide()),
            world_scale: self.screen.world_scale(),
            vsync: None,
            day: self.screen.day(),
            frames: None,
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
        if change.sound == Some(true) || change.sound_on.is_some() {
            return Err(
                "headless there is no sound device: the `sound` tool renders what would be heard to a file, `on` \
                 headphones or 5.1"
                    .to_string(),
            );
        }
        if change.vsync.is_some() {
            return Err(
                "headless there is no screen to wait for: vsync is the window's".to_string(),
            );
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
        self.clock
            .change(0.0, change.time, change.paused, change.rate)?;
        change.change_weather(&mut self.screen, false);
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
        self.screen.set_seconds(self.clock.seconds(0.0) as f32);
        Ok(())
    }

    fn pixel_to_ground(&mut self, x: f64, y: f64) -> Option<(f64, f64)> {
        self.lay_out();
        self.screen.metres_at(x, y)
    }

    fn pointer(&mut self) -> PointerInfo {
        PointerInfo::default()
    }

    fn paint(&mut self, place: Place, choice: Choice) -> Result<EditOutcome, String> {
        let before = self.session.revision();
        self.session.paint_once(place, choice);
        Ok(self.outcome(before))
    }

    fn undo(&mut self) -> Result<EditOutcome, String> {
        let before = self.session.revision();
        self.session.undo();
        Ok(self.outcome(before))
    }

    fn choose(&mut self, choice: Option<Choice>) -> Result<(), String> {
        match choice {
            Some(choice) => self.session.choose(choice),
            None => self.session.choose_none(),
        }
        Ok(())
    }

    fn choice(&self) -> Option<Choice> {
        self.session.choice()
    }

    fn drag(&mut self, _: &Drag) -> Result<EditOutcome, String> {
        Err("a headless world has no pointer to drag: use a window (--control), or way and erase_way".into())
    }

    fn draw_way(&mut self, way: Way) -> Result<EditOutcome, String> {
        let before = self.session.revision();
        self.session.draw_way(way)?;
        Ok(self.outcome(before))
    }

    fn erase_way(&mut self, erase: WayErase) -> Result<EditOutcome, String> {
        let before = self.session.revision();
        match erase {
            WayErase::Near { at, radius } => self.session.erase_ways_near(at, radius)?,
            WayErase::Generated => self.session.erase_generated_path()?,
        }
        Ok(self.outcome(before))
    }

    fn set_days_since_storm(&mut self, days: Option<u32>) -> Result<EditOutcome, String> {
        let before = self.session.revision();
        self.session.set_days_since_storm(days)?;
        Ok(self.outcome(before))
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
        Ok(self.outcome(before))
    }

    fn stats(&mut self, parts: bool) -> Result<crate::stats::Stats, String> {
        self.draw_now()?;
        let draws = self.frame_list();
        let size = self.size;
        let renderer = self
            .renderer
            .as_mut()
            .ok_or("the renderer is made before anything is drawn")?;
        let parts = if parts {
            let lines = crate::bench::profile::parts(renderer, size, &draws, 15)?;
            crate::stats::Parts::of(&lines, size)
        } else {
            None
        };
        let held = crate::stats::held(&renderer.held());
        Ok(crate::stats::Stats {
            frames: None,
            vsync: None,
            processor: None,
            gpu: None,
            plants: self.screen.plants_counted(),
            trees: self.screen.trees_counted(),
            held,
            parts,
        })
    }

    fn show_stats(&mut self, _on: bool) -> Result<(), String> {
        Err("a headless world has no window to show the stats panel in".to_string())
    }

    fn animal_at(&mut self, east: f64, north: f64) -> Option<crate::animals::Found> {
        self.lay_out();
        self.screen.set_seconds(self.clock.seconds(0.0) as f32);
        self.screen.animal_at(east, north)
    }

    fn rain_on(&mut self, east: f64, north: f64, falls_on: Option<FallsOn>) -> RainOn {
        self.lay_out();
        self.screen.set_seconds(self.clock.seconds(0.0) as f32);
        self.screen.settle_the_ground();
        self.screen.rain_on(east, north, falls_on)
    }

    fn sky(&mut self) -> crate::sound::Sky {
        self.lay_out();
        self.screen.set_seconds(self.clock.seconds(0.0) as f32);
        self.screen.sky()
    }

    fn creatures(&mut self, east: f64, north: f64) -> crate::sound::Creatures {
        self.lay_out();
        self.screen.set_seconds(self.clock.seconds(0.0) as f32);
        self.screen.creatures(east, north)
    }

    fn spawn(&mut self, spawn: &Spawn) -> Result<crate::birds::Called, String> {
        self.lay_out();
        self.screen.set_seconds(self.clock.seconds(0.0) as f32);
        self.screen.call_bird(spawn.what, spawn.at, spawn.size)
    }

    fn screenshot(&mut self, request: &ShotRequest) -> Result<Shot, String> {
        self.lay_out();
        let (own_size, own_camera) = (self.size, self.screen.camera());
        if let Some((width, height)) = request.size {
            self.size = (width, height);
            let (_, _, scale_factor) = self.screen.window();
            self.screen
                .resized(f64::from(width), f64::from(height), scale_factor);
        }
        if let Some(view) = request.camera {
            self.screen.show(view);
        }
        let drawn = self.draw_now();
        let camera = self.screen.camera_view();
        let (_, _, scale_factor) = self.screen.window();
        let state = self.state();
        // a headless world's own view is not moved by a picture from another
        if request.size.is_some() {
            self.size = own_size;
            self.screen
                .resized(f64::from(own_size.0), f64::from(own_size.1), scale_factor);
        }
        if request.camera.is_some() || request.size.is_some() {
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

/// Lays the map out as it is and shows the page, if the session wants one: the
/// pieces whose fingerprint changed when `allow_patch`, otherwise all of them.
pub fn refresh(
    state: &mut Headless,
    allow_patch: bool,
    compare: bool,
    timings: bool,
) -> Result<bool, String> {
    let renderer = state
        .renderer
        .as_mut()
        .ok_or("the renderer is made before anything is drawn")?;
    let Some(refresh) = state.session.next_refresh() else {
        return Ok(false);
    };
    if !allow_patch {
        // a pipeline that has drawn nothing draws every piece
        state.pipeline = Pipeline::new(refresh.seed, state.threads);
    } else {
        state.pipeline.set_seed(refresh.seed);
    }
    let revision = refresh.revision;
    let mut laid = None;
    let mut arrived = Vec::new();
    let times = state.pipeline.rebuild(
        &refresh.map,
        state.screen.visible(),
        |page| laid = Some(page.clone()),
        |piece, drawn| arrived.push((piece, drawn)),
    )?;
    let started = Instant::now();
    let Some(laid) = laid else {
        return Err("the pipeline laid nothing out".into());
    };
    let layout = laid.times;
    let change = state
        .screen
        .page_arrived(revision, laid.extent, laid.on_page, &laid.draw)
        .unwrap_or_else(|| unreachable!("a picture shows one page at a time"));
    state
        .screen
        .set_map_sea(crate::screen::MapSea::of(&laid.pieces));
    state
        .screen
        .set_underfoot(crate::birds::Underfoot::of(&refresh.map));
    state.screen.set_seed(refresh.seed);
    for piece in &change.dropped {
        let piece = *piece;
        renderer.remove_chunk(piece);
        state.pictures.remove(&piece);
    }
    for piece in &change.detail_dropped {
        renderer.remove_detail(*piece);
        state.details.remove(piece);
    }
    let drawn = arrived.len();
    let arrived_pieces: Vec<Piece> = arrived.iter().map(|(piece, _)| *piece).collect();
    let mut meshes = Duration::ZERO;
    let mut trees = Duration::ZERO;
    for (piece, drawn) in arrived {
        let Drawn {
            levels,
            water,
            land,
        } = drawn;
        if state.screen.chunk_arrived(piece, &land) {
            renderer.set_chunk(piece, &levels);
            let mesh_started = Instant::now();
            renderer.set_ground(piece, &land.heights);
            renderer.set_plants(piece, land.plants.as_deref());
            renderer.set_water(piece, land.water.as_deref().zip(water.as_deref()));
            meshes += mesh_started.elapsed();
            let trees_started = Instant::now();
            // `--seams` compares the page with the generator's drawing, which has no trees standing
            if !state.seams {
                if let Some(stand) = state.screen.stand(piece) {
                    renderer.set_trees(piece, &stand);
                }
            }
            trees += trees_started.elapsed();
            state.pictures.insert(
                piece,
                levels
                    .into_iter()
                    .next()
                    .unwrap_or_else(|| unreachable!("a chunk has levels")),
            );
        }
    }
    // the trees stood as each chunk came; now the ground beside each is the new map's
    if !state.seams {
        for (piece, stand) in state.screen.stands_beside(&arrived_pieces) {
            renderer.set_trees(piece, &stand);
        }
    }
    state.session.blueprint_arrived(revision);
    state.map = Some(refresh.map);
    if timings {
        eprintln!("{}", layout.steps());
        eprintln!(
            "{drawn} of {} chunks: {layout}, {times}, upload {:?} (of which the ground's, the plants' and the water's {meshes:?})",
            state.pictures.len(),
            started.elapsed(),
        );
        let water_bytes = renderer.water_bytes().0;
        eprintln!(
            "water: pictures of where it is painted and fields {:.1} MB held, drawn in {:.0} ms of thread time of the {:.0} ms the chunks took",
            water_bytes as f64 / 1e6,
            times.water.as_secs_f64() * 1000.0,
            times.drawing.as_secs_f64() * 1000.0,
        );
        let (tree_bytes, tree_count) = renderer.tree_bytes();
        eprintln!(
            "trees: {tree_count} on {} chunks, instances and shadows made and uploaded in {trees:?}, {:.1} MB held; {} triangles a tree seen near, {} a far crown, and {} of shadow",
            state.pictures.len(),
            tree_bytes as f64 / 1e6,
            crate::tree_forms::near_triangles(),
            crate::tree_forms::FAR_CROWN_TRIANGLES,
            crate::tree_forms::shadow_triangle_count(),
        );
        let mut held = renderer.held();
        held.extend(state.pipeline.held());
        held.push((
            "the pictures kept to compare",
            state
                .pictures
                .values()
                .map(|picture| picture.pixels.len() as u64)
                .sum(),
        ));
        eprintln!("memory held, MB: {}", held::holders(&held));
    }
    if allow_patch && compare {
        compare_with_fresh_pieces(&state.pipeline, &state.pictures, drawn)?;
    }
    Ok(true)
}

/// Every chunk the page has against its piece drawn afresh: whatever the edits
/// did, the chunks drawn only for the pieces that changed must be the same
/// pixels, exactly, as drawing every piece again.
fn compare_with_fresh_pieces(
    pipeline: &Pipeline,
    pictures: &Pictures,
    drawn: usize,
) -> Result<(), String> {
    let pieces = pipeline
        .pieces()
        .ok_or("no pieces to compare the page with")?;
    let (mut worst, mut pixels) = (0, 0);
    for (piece, held) in pictures {
        let (tree, _) = piece_draw::read(pieces, *piece)?;
        let (largest, count) = held.difference(&piece_draw::chunk_picture(&tree, *piece)?);
        worst = worst.max(largest);
        pixels += count;
    }
    eprintln!(
        "page against every chunk drawn afresh from its piece: only {drawn} of the {} were drawn for this edit; they differ by at most {worst} of 255 in {pixels} pixels{}",
        pictures.len(),
        if pixels == 0 { " (exactly the same)" } else { " (NOT the same)" }
    );
    Ok(())
}

/// Draws the detail the camera wants, as the window does once the camera has rested, but on
/// the calling thread's wait: every picture is drawn and given to the renderer before this returns.
pub fn settle_detail(state: &mut Headless, timings: bool) -> Result<(), String> {
    let renderer = state
        .renderer
        .as_mut()
        .ok_or("the renderer is made before anything is drawn")?;
    // what the window asks for at once and what it asks for when the camera has rested, each
    // chunk at the sharper of the two
    let mut sharpest: BTreeMap<Piece, Want> = BTreeMap::new();
    for now in [Duration::ZERO, REST] {
        if let Next::Ask(wants) = state.screen.poll_detail(now) {
            sharpest.extend(wants.into_iter().map(|want| (want.piece, want)));
        }
    }
    if sharpest.is_empty() {
        return Ok(());
    }
    let mut wanted: Vec<Want> = sharpest.into_values().collect();
    wanted.sort_by(|a, b| a.depth.total_cmp(&b.depth).then(a.piece.cmp(&b.piece)));
    let (Some(revision), Some(pieces)) = (state.screen.revision(), state.pipeline.pieces()) else {
        return Ok(());
    };
    let started = Instant::now();
    let mut failure = None;
    let (mut drawn, mut uploaded, mut thread_time) = (0, Duration::ZERO, Duration::ZERO);
    let mut water_time = Duration::ZERO;
    let mut by_level: BTreeMap<u32, usize> = BTreeMap::new();
    piece_draw::draw_details(
        pieces,
        &wanted,
        state.threads,
        &AtomicBool::new(false),
        |want, result| match result {
            Ok(chunk) => {
                thread_time += chunk.reading + chunk.drawing;
                water_time += chunk.water_drawing;
                let Some(let_go) = state
                    .screen
                    .detail_arrived(revision, want.piece, want.level)
                else {
                    return;
                };
                let uploading = Instant::now();
                renderer.set_detail(want.piece, &chunk.levels);
                if let Some(cover) = &chunk.water {
                    renderer.set_water_detail(want.piece, cover);
                }
                uploaded += uploading.elapsed();
                for piece in let_go {
                    renderer.remove_detail(piece);
                    state.details.remove(&piece);
                }
                let first = chunk
                    .levels
                    .into_iter()
                    .next()
                    .unwrap_or_else(|| unreachable!("a picture has levels"));
                state.details.insert(want.piece, (want.level, first));
                drawn += 1;
                *by_level.entry(want.level).or_default() += 1;
            }
            Err(why) => {
                failure.get_or_insert(why);
            }
        },
    );
    if let Some(why) = failure {
        return Err(why);
    }
    if timings {
        let levels: Vec<String> = by_level
            .iter()
            .map(|(level, count)| format!("{count} at {level}"))
            .collect();
        eprintln!(
            "detail: {drawn} pictures ({}) in {:?} on {} threads (thread time {thread_time:?}, of which the water's {water_time:?}; upload {uploaded:?}); held {} MB of the {} MB budget, the water's pictures {} MB of it",
            levels.join(", "),
            started.elapsed(),
            state.threads,
            state.screen.detail_bytes() >> 20,
            crate::detail::BUDGET_BYTES >> 20,
            renderer.water_bytes().1 >> 20,
        );
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::debug_view::DebugView;

    /// A headless world on the start map of seed 1, drawn 900 by 600 and looking at the whole of it from above.
    fn world() -> Headless {
        let source = MapSource {
            start: atrium_tiles::Start::new(30, 26).unwrap(),
            start_size: (30, 26),
            seed: 1,
            file: None,
            blank: None,
        };
        let mut world = Headless::new(
            &source,
            (900, 600),
            1.0,
            Choice::Kind(atrium_tiles::TileKind::Pasture),
            false,
            2,
        )
        .unwrap()
        .with_survey(crate::fixtures::large_shared_survey().clone());
        world
            .set_camera(CameraView {
                east: 440.0,
                north: -330.0,
                metres_across: 1000.0,
                tilt_degrees: 0.0,
                turn_degrees: 0.0,
                walking: false,
            })
            .unwrap();
        world
    }

    /// The picture of the world with `debug` showing, and the pixel (red, green, blue) that a point of the
    /// ground is drawn at in it.
    struct Seen {
        image: Image,
        camera: crate::camera::Camera,
    }

    fn seen(world: &mut Headless, debug: DebugView) -> Seen {
        world
            .change_state(&StateChange {
                debug: Some(debug),
                ..StateChange::default()
            })
            .unwrap();
        let shot = world.screenshot(&ShotRequest::default()).unwrap();
        Seen {
            image: shot.image,
            camera: world.screen.camera().unwrap(),
        }
    }

    impl Seen {
        fn at(&self, east: f64, north: f64) -> [u8; 3] {
            let at = self
                .camera
                .project(east, north)
                .expect("the point is in front of the camera");
            let (x, y) = (at.x as u32, at.y as u32);
            assert!(
                x < self.image.width && y < self.image.height,
                "({east}, {north}) is off the picture"
            );
            let first = ((y * self.image.width + x) * 4) as usize;
            [
                self.image.pixels[first],
                self.image.pixels[first + 1],
                self.image.pixels[first + 2],
            ]
        }
    }

    const MAGENTA: [u8; 3] = [255, 0, 204];

    #[test]
    #[ignore = "lays a map out with the generator, seconds each: cargo test -p atrium-map -- --ignored"]
    fn the_view_is_in_the_world_state_and_a_change_of_it_is_kept() {
        let mut world = world();
        assert_eq!(world.state().debug, DebugView::Off);
        world
            .change_state(&StateChange {
                debug: Some(DebugView::Flow),
                ..StateChange::default()
            })
            .unwrap();
        assert_eq!(world.state().debug, DebugView::Flow);
        assert_eq!(world.screen.debug(), DebugView::Flow);
        world.change_state(&StateChange::default()).unwrap();
        assert_eq!(
            world.state().debug,
            DebugView::Flow,
            "a change that names no view leaves it"
        );
    }
    /// The tests that draw with a GPU: `cargo test -p atrium-map -- --ignored gpu::` runs only these.
    mod gpu {
        use super::*;

        /// The flow view: the river sets west, which is the hue of cyan (red low, green and blue high), the closed
        /// lake has no current and is grey (equal channels), and nothing but the water is in false colour.
        #[test]
        #[ignore = "needs a GPU adapter: cargo test -p atrium-map -- --ignored"]
        fn the_flow_view_is_cyan_over_the_river_and_grey_on_the_closed_lake() {
            if !crate::gpu::adapter_or_loud_skip() {
                return;
            }
            let mut world = world();
            let flow = seen(&mut world, DebugView::Flow);
            // in the channel north of the sandbanks of the mouth
            let [red, green, blue] = flow.at(300.0, -380.0);
            assert!(
                green > red + 80 && blue > red + 80,
                "the river at (300, -380) flows west, so cyan: red {red}, green {green}, blue {blue}"
            );
            let [red, green, blue] = flow.at(383.0, -51.0);
            let spread = red.max(green).max(blue) - red.min(green).min(blue);
            assert!(
                spread <= 4,
                "the closed lake has no current, so grey: {red}, {green}, {blue}"
            );
            assert!(
                (140..=165).contains(&green),
                "the grey of a still water is 0.6: {green}"
            );
            // the sea is still too
            let [red, green, blue] = flow.at(60.0, -421.0);
            assert!(
                red.max(green).max(blue) - red.min(green).min(blue) <= 4,
                "the sea: {red}, {green}, {blue}"
            );
        }
        /// A look set by name (the `world` tool's `look`) reaches the picture, a refused one changes nothing.
        #[test]
        #[ignore = "needs a GPU adapter: cargo test -p atrium-map -- --ignored"]
        fn a_look_set_by_name_changes_the_picture_and_a_refused_one_changes_nothing() {
            if !crate::gpu::adapter_or_loud_skip() {
                return;
            }
            let mut world = world();
            let before = seen(&mut world, DebugView::Off).image;
            let change = |value: serde_json::Value| StateChange {
                look: Some(value.as_object().unwrap().clone()),
                ..StateChange::default()
            };
            world
                .change_state(&change(serde_json::json!({
                    "shallow_amount": 1.0, "shallow_depth": 3.0, "shallow_colour": [1.0, 0.0, 0.0]
                })))
                .unwrap();
            // the frame after the one the change is first drawn in: the first frames of a world still differ from
            // the later ones in a few pixels deep in a wood, where crowns overlap (seen 2026-12-12, the cause not
            // yet found), which is not what this test is about
            world.screenshot(&ShotRequest::default()).unwrap();
            let after = world.screenshot(&ShotRequest::default()).unwrap().image;
            let red = |image: &Image| {
                image
                    .pixels
                    .chunks_exact(4)
                    .filter(|pixel| pixel[0] > 200 && pixel[1] < 120 && pixel[2] < 120)
                    .count()
            };
            assert!(
                red(&after) > red(&before) + 500,
                "the shallows went red: {} against {}",
                red(&after),
                red(&before)
            );
            let refused = world.change_state(&StateChange {
                time: Some(9.0),
                look: Some(
                    serde_json::json!({"shallow_amount": 7})
                        .as_object()
                        .unwrap()
                        .clone(),
                ),
                ..StateChange::default()
            });
            assert!(refused.unwrap_err().contains("out of its range"));
            let still = world.screenshot(&ShotRequest::default()).unwrap().image;
            assert_eq!(still, after, "nothing was changed, the clock included");
        }

        /// **The wave's phase has no jump anywhere on the start map's west coast** (the check of the class: the
        /// surf's rows were cut at the edges of a chunk and at the creases of the coast). In the phase view each grey
        /// pixel is the fraction of the wave's cycle; between two neighbouring pixels it changes by the number of cycles
        /// in a pixel (`0.4 m` of a wave `3` m long or longer is at most a fifth of a cycle, 0.35 for the worst), counted round the whole
        /// cycle, so a crest's fall from white to black is no jump but a step to another place in the cycle is (the pairs on the fall
        /// itself are left out: the picture is the water's, resampled, and a pixel on the fall is a mix of its two sides). Every
        /// pixel pair of two windows is walked, along the shore, across it and over the headland's crease.
        #[test]
        #[ignore = "needs a GPU adapter: cargo test -p atrium-map -- --ignored"]
        fn the_phase_of_the_surf_has_no_jump_along_the_shore_across_it_or_over_a_crease() {
            if !crate::gpu::adapter_or_loud_skip() {
                return;
            }
            const MOST_CYCLES_A_PIXEL: f64 = 0.2;
            // a seam is a line of them (a chunk's edge across a window is hundreds of pixels). What is measured on the start
            // map is 100 pixels of 0.2 to 0.33 round the mouth of the creek (165 to 185 east, 315 to 325 south), where the
            // groove its water runs down the beach in and the pool at its foot (`atrium_tiles`'s `height/drainage.rs`) have
            // rims whose depth the rows follow: no seam, and left to be seen with the phase view (it was 24 in a patch
            // 11 m by 3 m when the creek's cut was the only one, and 78 before the groove's floor sloped and was kept
            // in cells of a metre, which made its rims smooth and sharper). Since a sandy beach has its bar
            // (`atrium_tiles`'s `height/beach.rs`) the worst step is 0.40, in the trough behind the bar, where the
            // rows that re-form after breaking on the bar are squeezed into a strip a few pixels wide: a barred
            // beach does that, it is no seam; it was 0.33
            const MOST_PIXELS_OVER: usize = 110;
            const NO_STEP_OVER: f64 = 0.45;
            let mut world = world();
            let mut walked = 0usize;
            let mut jumps = 0usize;
            let mut worst = (0.0f64, (0.0f64, 0.0f64, 0.0f64));
            // two windows of 360 m, the straight coast and the creek's mouth with the headland
            for north in [-150.0, -330.0] {
                world
                    .set_camera(CameraView {
                        east: 130.0,
                        north,
                        metres_across: 360.0,
                        tilt_degrees: 0.0,
                        turn_degrees: 0.0,
                        walking: false,
                    })
                    .unwrap();
                let phase = seen(&mut world, DebugView::Phase);
                let (width, height) = (phase.image.width, phase.image.height);
                let grey = |x: u32, y: u32| -> Option<f64> {
                    let first = ((y * width + x) * 4) as usize;
                    let [red, green, blue] = [
                        phase.image.pixels[first],
                        phase.image.pixels[first + 1],
                        phase.image.pixels[first + 2],
                    ];
                    (red.abs_diff(green) <= 2 && green.abs_diff(blue) <= 2)
                        .then(|| f64::from(green) / 255.0)
                };
                // a pixel that is phase and has phase all round it: the edge of the sea (the shore, a join with a
                // lake, the floor where the rows give way) is not the phase's to judge, and an edge pixel is a mix
                let inside = |x: u32, y: u32| -> Option<f64> {
                    for around_y in y - 1..=y + 1 {
                        for around_x in x - 1..=x + 1 {
                            grey(around_x, around_y)?;
                        }
                    }
                    grey(x, y)
                };
                // not the last 40 m before the map's edge, where the water ends at the hexagons' notches
                // (west of 40 m east, north of 60 m south of the map's north end)
                let left = (phase.camera.project(40.0, north).unwrap().x as u32).max(1);
                let top = (phase.camera.project(130.0, -60.0).unwrap().y.max(0.0) as u32).max(1);
                for y in top..height - 2 {
                    for x in left..width - 2 {
                        let Some(here) = inside(x, y) else { continue };
                        for (next_x, next_y) in [(x + 1, y), (x, y + 1)] {
                            let Some(there) = inside(next_x, next_y) else {
                                continue;
                            };
                            // a crest's fall is drawn from the water's picture resampled, so a pixel on it is a mix of the
                            // two sides: leave the pairs that have one near the fall
                            let near_fall = |phase: f64| !(0.15..=0.85).contains(&phase);
                            if near_fall(here) || near_fall(there) {
                                continue;
                            }
                            let change = there - here;
                            let step = (change - change.round()).abs();
                            walked += 1;
                            if step > MOST_CYCLES_A_PIXEL {
                                jumps += 1;
                            }
                            if step > worst.0 {
                                worst = (step, (north, f64::from(x), f64::from(y)));
                            }
                        }
                    }
                }
            }
            assert!(walked > 100_000, "only {walked} pixel pairs are phase");
            assert!(
                jumps <= MOST_PIXELS_OVER && worst.0 < NO_STEP_OVER,
                "{jumps} jumps of more than {MOST_CYCLES_A_PIXEL} of a cycle between pixels, the worst {:.2} at (window north, x, y) {:?}",
                worst.0,
                worst.1
            );
        }

        /// The look with nothing laid over the water's colour: no marks, no gusts, no foam, no swell tones and no
        /// shading by depth (a bed that is shallower at a mouth is the generator's and shows as shallows, which is
        /// the depth's), so that what is left along a line is the base colour, the thing the blend of a join is for.
        fn bare_colour() -> StateChange {
            StateChange {
                look: Some(
                    serde_json::json!({
                        "mark_strength": 0.0, "gust_strength": 0.0, "foam_strength": 0.0,
                        "near_tone": 0.0, "far_tone": 0.0, "sea_chop_tone": 0.0, "swash_mix": 0.0,
                        "shallow_amount": 0.0, "deep_darken": 0.0,
                    })
                    .as_object()
                    .unwrap()
                    .clone(),
                ),
                ..StateChange::default()
            }
        }

        /// Points every `STEP` metres of a straight line through (`east`, `north`) that stays in water the whole way
        /// and has more than one kind of water on it: the middle line across a join. `None` if no direction (of
        /// `DIRECTIONS`) has one.
        const REACH_EACH_WAY: f64 = 10.0;
        const STEP: f64 = 0.25;
        const DIRECTIONS: usize = 48;
        const BANK_METRES: f64 = 1.0;

        fn middle_line(
            world: &Headless,
            survey: &Survey,
            east: f64,
            north: f64,
        ) -> Option<Vec<(f64, f64)>> {
            (0..DIRECTIONS)
                .filter_map(|direction| {
                    let angle = std::f64::consts::PI * direction as f64 / DIRECTIONS as f64;
                    let (along_east, along_north) = (angle.cos(), angle.sin());
                    let count = (2.0 * REACH_EACH_WAY / STEP) as usize;
                    let mut kinds = BTreeSet::new();
                    let mut points = Vec::new();
                    for index in 0..=count {
                        let distance = -REACH_EACH_WAY + STEP * index as f64;
                        let (point_east, point_north) =
                            (east + along_east * distance, north + along_north * distance);
                        let kind_at = |at_east: f64, at_north: f64| {
                            crate::control::probe::probe(world.map(), survey, at_east, at_north)
                                .water
                                .and_then(|water| water.kind)
                        };
                        // the bank's outline is the drawing's, not the water's: judge the line only where the water
                        // goes on a metre each way (a bank sample painted without a kind of its own is no place either)
                        kinds.insert(kind_at(point_east, point_north)?);
                        for (near_east, near_north) in
                            [(1.0, 0.0), (-1.0, 0.0), (0.0, 1.0), (0.0, -1.0)]
                        {
                            kind_at(
                                point_east + near_east * BANK_METRES,
                                point_north + near_north * BANK_METRES,
                            )?;
                        }
                        points.push((point_east, point_north));
                    }
                    (kinds.len() > 1).then_some((kinds.len(), points))
                })
                // the line with the most kinds on it, and of those the first
                .max_by_key(|(kinds, _)| *kinds)
                .map(|(_, points)| points)
        }

        /// The largest step in colour along a line, between the mean of a metre of it and the mean of the next metre
        /// (the mean, so that one pixel of a drawn reed or a dither is not taken for a line), in levels of 255 of the
        /// channel that changes most, and where it is.
        fn worst_step(seen: &Seen, line: &[(f64, f64)]) -> (u8, (f64, f64)) {
            let window = (1.0 / STEP) as usize;
            // a pixel of the bank's outline or of a drawn asset is not water-coloured (not bluer than red), and a
            // metre with one in it is not the water's to judge
            let means: Vec<Option<[f64; 3]>> = line
                .chunks_exact(window)
                .map(|metre| {
                    let colours: Vec<[u8; 3]> = metre
                        .iter()
                        .map(|(east, north)| seen.at(*east, *north))
                        .collect();
                    colours
                        .iter()
                        .all(|colour| colour[1] > colour[0].saturating_add(15))
                        .then(|| {
                            std::array::from_fn(|channel| {
                                colours
                                    .iter()
                                    .map(|colour| f64::from(colour[channel]))
                                    .sum::<f64>()
                                    / colours.len() as f64
                            })
                        })
                })
                .collect();
            let mut worst = (0, line[0]);
            for (index, pair) in means.windows(2).enumerate() {
                let (Some(first), Some(second)) = (pair[0], pair[1]) else {
                    continue;
                };
                let step = (0..3)
                    .map(|channel| (first[channel] - second[channel]).abs())
                    .fold(0.0, f64::max)
                    .round() as u8;
                if step > worst.0 {
                    worst = (step, line[(index + 1) * window]);
                }
            }
            worst
        }

        /// What the largest step along the middle line of a join may be, in levels of 255 from one metre of it to the next.
        /// A blend over a reach of a few metres changes the colour by a few levels a metre; a line is a step of
        /// more.
        const STEP_LIMIT: u8 = 6;

        /// The joins of the start map, which the `map` tool finds: along the middle line across each (a straight line
        /// of 20 m, through the join and in water all the way, with two kinds of water on it) the colour changes by no
        /// more than `STEP_LIMIT` from one metre to the next. Without the blend (`water_picture::blend_joins`) the
        /// worst of them, a canal into a lake, steps by 22 (measured once, by taking the blend out).
        #[test]
        #[ignore = "needs a GPU adapter: cargo test -p atrium-map -- --ignored"]
        fn no_line_shows_across_any_join_of_waters_on_the_start_map() {
            use crate::control::features::{water_features, FeatureKind};
            if !crate::gpu::adapter_or_loud_skip() {
                return;
            }
            let mut world = world();
            let survey = crate::fixtures::large_shared_survey().clone();
            let joins: Vec<_> = water_features(survey.pieces())
                .into_iter()
                .filter(|feature| {
                    matches!(
                        feature.feature,
                        FeatureKind::Mouth
                            | FeatureKind::LineMeetsOpenWater
                            | FeatureKind::LineMeetsPond
                            | FeatureKind::LineMeetsLine
                    )
                })
                .collect();
            assert!(joins.len() >= 3, "the start map has joins: {joins:?}");
            world.change_state(&bare_colour()).unwrap();
            let mut judged = 0;
            let mut skipped = Vec::new();
            let mut worst_overall: (u8, String) = (0, String::new());
            for join in &joins {
                let label = format!(
                    "{:?} {} at ({:.0}, {:.0})",
                    join.feature,
                    join.kinds.join("/"),
                    join.east,
                    join.north
                );
                let Some(line) = middle_line(&world, &survey, join.east, join.north) else {
                    skipped.push(label);
                    continue;
                };
                world
                    .set_camera(CameraView {
                        east: join.east,
                        north: join.north,
                        metres_across: 2.4 * REACH_EACH_WAY,
                        tilt_degrees: 0.0,
                        turn_degrees: 0.0,
                        walking: false,
                    })
                    .unwrap();
                let seen = seen(&mut world, DebugView::Off);
                judged += 1;
                let (step, at) = worst_step(&seen, &line);
                let label = format!("{label}, step {step} at ({:.1}, {:.1})", at.0, at.1);
                assert!(step <= STEP_LIMIT, "a line shows across a join: {label}");
                if step >= worst_overall.0 {
                    worst_overall = (step, label);
                }
            }
            eprintln!(
                "{judged} of {} joins judged; not judged (no straight line of 20 m in water a metre from any bank with two kinds): {}; worst {}",
                joins.len(),
                skipped.join("; "),
                worst_overall.1
            );
            assert!(
                judged >= 3,
                "too few joins have a line to judge: {judged} of {}",
                joins.len()
            );
        }

        /// The depth view across the river mouth, from the river into the sea: every point of the water has a depth
        /// (none is the magenta of painted water with no depth, and none is the dimmed drawing of dry land). This is
        /// the view that showed a mouth with no depth for a shader's fault.
        #[test]
        #[ignore = "needs a GPU adapter: cargo test -p atrium-map -- --ignored"]
        fn the_depth_view_across_the_mouth_has_a_depth_everywhere_and_is_not_dry() {
            if !crate::gpu::adapter_or_loud_skip() {
                return;
            }
            let mut world = world();
            let depth = seen(&mut world, DebugView::Depth);
            let mut east = 120.0;
            // the line runs north of the sandbanks of the mouth, which are dry
            while east <= 290.0 {
                let [red, green, blue] = depth.at(east, -385.0);
                assert_ne!([red, green, blue], MAGENTA, "no depth at ({east}, -385)");
                // the ramp is teal here (green over red); the dimmed drawing of dry land is pale (about 0.8)
                assert!(
                    green >= red,
                    "({east}, -385) is not a water depth colour: {red}, {green}, {blue}"
                );
                assert!(
                    blue < 215 || red > 150,
                    "({east}, -385) is the pale dimmed drawing: {red}, {green}, {blue}"
                );
                east += 10.0;
            }
            // across the border between the river and the sea the colour is continuous: no step to "dry"
            let before = depth.at(205.0, -385.0);
            let after = depth.at(221.0, -385.0);
            for channel in 0..3 {
                assert!(
                    before[channel].abs_diff(after[channel]) < 40,
                    "the depth steps across the mouth: {before:?} to {after:?}"
                );
            }
        }
    }
}
