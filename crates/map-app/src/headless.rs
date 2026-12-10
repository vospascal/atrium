//! A world with no window: the map, the screen's camera and the offscreen renderer, held together so
//! that `--picture`, the tools' headless mode and the control surface's tests all draw with the window's
//! own code. The drawing (the generator's pieces drawn into chunks, the detail, the GPU) happens only
//! when a picture is asked for; everything the tools answer without a picture (the camera, a probe, the
//! map's water) is worked out from the layout alone, so it needs no GPU and no drawing.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::atomic::AtomicBool;
use std::sync::Arc;
use std::time::{Duration, Instant};

use atrium_tiles::{Layout, Piece, Pieces, Place, TileMap};

use crate::camera::CameraView;
use crate::clock::Clock;
use crate::control::world::{
    EditOutcome, PointerInfo, Shot, ShotRequest, StateChange, TimeState, WindState, World,
    WorldState,
};
use crate::detail::{Next, REST};
use crate::extent;
use crate::gpu::Gpu;
use crate::image::Image;
use crate::land::Land;
use crate::map_file;
use crate::offscreen;
use crate::palette::Choice;
use crate::palette_svg;
use crate::piece_draw;
use crate::pipeline::{Drawn, Pipeline};
use crate::rasterise;
use crate::renderer::{Renderer, PICTURE_FORMAT};
use crate::requests::MapSource;
use crate::scene::Slot;
use crate::screen::{Opening, Screen};
use crate::seams::{Details, Pictures};
use crate::session::Session;
use crate::trees;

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
    pub seed: u64,
    pub threads: usize,
    /// `--seams`: the page is compared with the generator's drawing, which has no trees standing.
    pub seams: bool,
    source: MapSource,
    size: (u32, u32),
    clock: Clock,
    /// The pieces of the map as of the session revision, made when something asks for them.
    survey: Option<(u64, Arc<Pieces>)>,
    /// The palette strip is drawn for this choice and scale.
    palette: Option<(Choice, f64)>,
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
            seed: source.seed,
            threads,
            seams,
            source: source.clone(),
            size,
            clock: Clock::standing(),
            survey: None,
            palette: None,
        })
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
    fn survey(&mut self) -> Arc<Pieces> {
        let revision = self.session.revision();
        match &self.survey {
            Some((held, pieces)) if *held == revision => pieces.clone(),
            _ => {
                let pieces = Arc::new(Layout::new(self.session.map(), self.seed).pieces());
                self.survey = Some((revision, pieces.clone()));
                pieces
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
        let pieces = self.survey();
        let on_page: BTreeSet<Piece> = pieces.fingerprints().map(|(piece, _)| piece).collect();
        let _ = self.screen.page_arrived(
            revision,
            extent::page_of(self.session.map()),
            on_page.clone(),
            &[],
        );
        for piece in on_page {
            if let Some(land) = Land::of(&pieces, piece) {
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
        self.screen.set_seconds(self.clock.seconds(0.0) as f32);
        let flat_hexes = self.session.flat_hexes();
        let spot_hexes = self.session.spot_hexes(None);
        let rim = self.session.rim().to_vec();
        let (width, height) = self.size;
        let draws = self.screen.draws(&flat_hexes, &spot_hexes, &rim, None);
        let renderer = self
            .renderer
            .as_mut()
            .ok_or("the renderer is made before anything is drawn")?;
        offscreen::draw_to_image(renderer, width, height, &draws)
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

    fn pieces(&mut self) -> Result<Arc<Pieces>, String> {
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
        if self.screen.look_at(
            view.east,
            view.north,
            view.metres_across,
            view.tilt_degrees,
            view.turn_degrees,
        ) {
            Ok(())
        } else {
            Err("the map is not laid out yet".into())
        }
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
            living_water: self.screen.living(),
        }
    }

    fn change_state(&mut self, change: &StateChange) -> Result<(), String> {
        self.clock
            .change(0.0, change.time, change.paused, change.rate)?;
        if let Some(wind) = change.wind {
            self.screen.set_wind(wind);
        }
        if let Some(living) = change.living_water {
            self.screen.set_living(living);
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
        let chosen = self.session.choice();
        self.session.choose(choice);
        self.session.press(place.centre(), false);
        self.session.release();
        self.session.choose(chosen);
        Ok(self.outcome(before))
    }

    fn undo(&mut self) -> Result<EditOutcome, String> {
        let before = self.session.revision();
        self.session.undo();
        Ok(self.outcome(before))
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
            self.screen.look_at(
                view.east,
                view.north,
                view.metres_across,
                view.tilt_degrees,
                view.turn_degrees,
            );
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
        state.pipeline = Pipeline::new(state.seed, state.threads);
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
    state.session.blueprint_arrived(revision);
    state.map = Some(refresh.map);
    if timings {
        eprintln!(
            "{drawn} of {} chunks: {layout}, {times}, upload {:?} (of which meshes {meshes:?}; {:.1} MB of meshes held for {} chunks)",
            state.pictures.len(),
            started.elapsed(),
            renderer.ground_bytes() as f64 / 1e6,
            state.pictures.len(),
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
            "trees: {tree_count} on {} chunks, instances and shadows made and uploaded in {trees:?}, {:.1} MB held; {} triangles a tree (crown twice, trunk) and {} of shadow",
            state.pictures.len(),
            tree_bytes as f64 / 1e6,
            trees::triangles_per_tree(),
            trees::shadow_triangle_count(),
        );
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
    // the camera has been as it is for as long as the app waits before it asks
    state.screen.poll_detail(Duration::ZERO);
    let Next::Ask(wanted) = state.screen.poll_detail(REST) else {
        return Ok(());
    };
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
