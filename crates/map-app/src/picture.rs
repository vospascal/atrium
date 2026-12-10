//! `--picture`: one frame drawn offscreen with the window's drawing code and
//! written as a PNG, so the app can be looked at without a screen.

use std::collections::BTreeMap;
use std::fs::File;
use std::io::BufWriter;
use std::path::Path;
use std::sync::atomic::AtomicBool;
use std::time::{Duration, Instant};

use atrium_tiles::TileMap;

use crate::camera::TILTED_DEGREES;
use crate::command_line::{MapSource, PictureRequest};
use crate::detail::{Next, REST};
use crate::gpu::Gpu;
use crate::image::Image;
use crate::map_file;
use crate::offscreen;
use crate::palette_svg;
use crate::piece_draw;
use crate::pipeline::Pipeline;
use crate::rasterise;
use crate::renderer::{Renderer, PICTURE_FORMAT};
use crate::scene::Slot;
use crate::screen::{Opening, Screen};
use crate::seams::{self, Details, Pictures};
use crate::session::Session;
use crate::trees;

struct State {
    session: Session,
    screen: Screen,
    renderer: Renderer,
    pipeline: Pipeline,
    pictures: Pictures,
    details: Details,
    /// The map the page shown is of.
    map: Option<TileMap>,
    seed: u64,
    threads: usize,
    /// `--seams`: the page is compared with the generator's drawing, which has no trees standing.
    seams: bool,
}

pub fn run(
    source: &MapSource,
    request: &PictureRequest,
    timings: bool,
    threads: usize,
) -> Result<(), String> {
    let map = map_file::load(source)?;
    let gpu = Gpu::new(&wgpu::Instance::default(), None)?;
    let mut renderer = Renderer::new(gpu, PICTURE_FORMAT);
    // the chunks are compared with the page in one piece, which has no relief
    renderer.set_flat_ground(request.seams);
    let mut state = State {
        session: Session::new(
            source.blank.is_none().then_some(source.start),
            source.seed,
            map,
            request.choice,
        ),
        screen: Screen::new(
            f64::from(request.width),
            f64::from(request.height),
            request.scale_factor,
        ),
        renderer,
        pipeline: Pipeline::new(source.seed, threads),
        pictures: Pictures::new(),
        details: Details::new(),
        map: None,
        seed: source.seed,
        threads,
        seams: request.seams,
    };

    state
        .screen
        .open_with(Opening::for_source(source, request.tilt, request.turn));
    if timings {
        eprintln!("fonts read in {:?}", rasterise::load_fonts());
    }
    refresh(&mut state, false, timings)?;
    if request.patched {
        // a close view that has rested before the edit, as in the window: the edit then
        // draws again only what it changed of it
        if let Some(view) = &request.view {
            state.screen.look_at(
                view.east,
                view.north,
                view.metres_across,
                request.tilt.unwrap_or(TILTED_DEGREES),
                request.turn.unwrap_or(0.0),
            );
            settle_detail(&mut state, timings)?;
        }
    }

    for paint in &request.paints {
        let started = Instant::now();
        state.session.choose(paint.choice);
        state.session.press(paint.place.centre(), false);
        state.session.release();
        if timings {
            eprintln!("one edit, share code included: {:?}", started.elapsed());
        }
        eprintln!("{}", state.session.title());
    }
    state.session.choose(request.choice);
    if !request.unrefreshed {
        let refreshed = refresh(&mut state, request.patched, timings)?;
        // what the window does after an edit: the detail of the ground the edit changed
        // was let go with the chunks and is drawn again, the rest is as it was
        if refreshed && request.patched && request.view.is_some() {
            settle_detail(&mut state, timings)?;
        }
    }

    if let Some(view) = &request.view {
        state.screen.look_at(
            view.east,
            view.north,
            view.metres_across,
            request.tilt.unwrap_or(TILTED_DEGREES),
            request.turn.unwrap_or(0.0),
        );
    }
    if !request.seams {
        settle_detail(&mut state, timings)?;
    }

    let palette = rasterise::draw_svg(
        &palette_svg::write(state.session.choice()),
        state.screen.palette_scale(),
    )?;
    state.screen.palette_drawn(palette.width, palette.height);
    state.renderer.set_image(Slot::Palette, &[palette]);

    let started = Instant::now();
    let flat_hexes = state.session.flat_hexes();
    // the chunks and the page in one piece are compared without anything over them
    let spot_hexes = if request.seams {
        Vec::new()
    } else {
        state.session.spot_hexes(request.pointer)
    };
    // the chunks and the page in one piece are compared without walls
    let rim = if request.seams {
        Vec::new()
    } else {
        state.session.rim().to_vec()
    };
    let image = offscreen::draw_to_image(
        &mut state.renderer,
        request.width,
        request.height,
        &state.screen.draws(&flat_hexes, &spot_hexes, &rim, None),
    )?;
    if timings {
        eprintln!("frame, drawn and read back: {:?}", started.elapsed());
        // the first frame has the GPU's pipelines to set up; a second is what each frame of the window costs
        let again = Instant::now();
        offscreen::draw_to_image(
            &mut state.renderer,
            request.width,
            request.height,
            &state.screen.draws(&flat_hexes, &spot_hexes, &rim, None),
        )?;
        eprintln!(
            "the same frame again, drawn and read back: {:?}",
            again.elapsed()
        );
    }
    if request.seams {
        // the detail is compared with the whole drawing, so it is drawn only now: the frame above
        // is of the chunks, as the page in one piece it is compared with is
        settle_detail(&mut state, timings)?;
        let map = state.map.as_ref().ok_or("--seams has no page")?;
        seams::report(seams::Inputs {
            renderer: &mut state.renderer,
            screen: &mut state.screen,
            pictures: &state.pictures,
            details: &state.details,
            map,
            seed: state.seed,
            chunked: &image,
            request,
            flat_hexes: &flat_hexes,
        })?;
    }
    write_png(&request.output, &image)
}

/// Lays the map out as it is and shows the page, if the session wants one: the
/// pieces whose fingerprint changed when `allow_patch`, otherwise all of them.
fn refresh(state: &mut State, allow_patch: bool, timings: bool) -> Result<bool, String> {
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
        |piece, levels, land| arrived.push((piece, levels, land)),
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
        state.renderer.remove_chunk(piece);
        state.pictures.remove(&piece);
    }
    for piece in &change.detail_dropped {
        state.renderer.remove_detail(*piece);
        state.details.remove(piece);
    }
    let drawn = arrived.len();
    let mut meshes = Duration::ZERO;
    let mut trees = Duration::ZERO;
    for (piece, levels, land) in arrived {
        if state.screen.chunk_arrived(piece, &land) {
            state.renderer.set_chunk(piece, &levels);
            let mesh_started = Instant::now();
            state.renderer.set_ground(piece, &land.heights);
            meshes += mesh_started.elapsed();
            let trees_started = Instant::now();
            // `--seams` compares the page with the generator's drawing, which has no trees standing
            if !state.seams {
                if let Some(stand) = state.screen.stand(piece) {
                    state.renderer.set_trees(piece, &stand);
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
            state.renderer.ground_bytes() as f64 / 1e6,
            state.pictures.len(),
        );
        let (tree_bytes, tree_count) = state.renderer.tree_bytes();
        eprintln!(
            "trees: {tree_count} on {} chunks, instances and shadows made and uploaded in {trees:?}, {:.1} MB held; {} triangles a tree (crown twice, trunk) and {} of shadow",
            state.pictures.len(),
            tree_bytes as f64 / 1e6,
            trees::triangles_per_tree(),
            trees::shadow_triangle_count(),
        );
    }
    if allow_patch {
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
fn settle_detail(state: &mut State, timings: bool) -> Result<(), String> {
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
    let mut by_level: BTreeMap<u32, usize> = BTreeMap::new();
    piece_draw::draw_details(
        pieces,
        &wanted,
        state.threads,
        &AtomicBool::new(false),
        |want, result| match result {
            Ok(chunk) => {
                thread_time += chunk.reading + chunk.drawing;
                let Some(let_go) = state
                    .screen
                    .detail_arrived(revision, want.piece, want.level)
                else {
                    return;
                };
                let uploading = Instant::now();
                state.renderer.set_detail(want.piece, &chunk.levels);
                uploaded += uploading.elapsed();
                for piece in let_go {
                    state.renderer.remove_detail(piece);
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
            "detail: {drawn} pictures ({}) in {:?} on {} threads (thread time {thread_time:?}, upload {uploaded:?}); held {} MB of the {} MB budget",
            levels.join(", "),
            started.elapsed(),
            state.threads,
            state.screen.detail_bytes() >> 20,
            crate::detail::BUDGET_BYTES >> 20
        );
    }
    Ok(())
}

fn write_png(path: &Path, image: &Image) -> Result<(), String> {
    let wrong = |why: &dyn std::fmt::Display| format!("{} does not write: {why}", path.display());
    let file = File::create(path).map_err(|why| wrong(&why))?;
    let mut encoder = png::Encoder::new(BufWriter::new(file), image.width, image.height);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    let mut writer = encoder.write_header().map_err(|why| wrong(&why))?;
    writer
        .write_image_data(&image.pixels)
        .map_err(|why| wrong(&why))
}
