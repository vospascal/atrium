//! `--picture`: one frame drawn offscreen with the window's drawing code and
//! written as a PNG, so the app can be looked at without a screen.

use std::fs::File;
use std::io::BufWriter;
use std::path::Path;
use std::time::{Duration, Instant};

use atrium_tiles::{Piece, TileMap};

use crate::command_line::{MapSource, PictureRequest};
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
use crate::screen::Screen;
use crate::seams::{self, Pictures};
use crate::session::Session;
use crate::sharpen::{Next, REST};

/// The pieces a refresh drew again and dropped.
struct Changed {
    drawn: Vec<Piece>,
    dropped: Vec<Piece>,
}

struct State {
    session: Session,
    screen: Screen,
    renderer: Renderer,
    pipeline: Pipeline,
    pictures: Pictures,
    /// The map the page shown is of.
    map: Option<TileMap>,
    seed: u64,
    threads: usize,
}

pub fn run(
    source: &MapSource,
    request: &PictureRequest,
    timings: bool,
    threads: usize,
) -> Result<(), String> {
    let map = map_file::load(source)?;
    let gpu = Gpu::new(&wgpu::Instance::default(), None)?;
    let mut state = State {
        session: Session::new(source.start, source.seed, map, request.choice),
        screen: Screen::new(
            f64::from(request.width),
            f64::from(request.height),
            request.scale_factor,
        ),
        renderer: Renderer::new(gpu, PICTURE_FORMAT),
        pipeline: Pipeline::new(source.seed, threads),
        pictures: Pictures::new(),
        map: None,
        seed: source.seed,
        threads,
    };

    if timings {
        eprintln!("fonts read in {:?}", rasterise::load_fonts());
    }
    refresh(&mut state, false, timings)?;
    if request.patched {
        // a close view that has rested before the edit, as in the window: the edit then
        // draws again only what it changed of it
        if let Some(view) = &request.view {
            state
                .screen
                .look_at(view.east, view.north, view.metres_across);
            sharpen_if_wanted(
                &mut state.pipeline,
                &mut state.screen,
                &mut state.renderer,
                timings,
            )?;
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
        if let Some(changed) = refresh(&mut state, request.patched, timings)? {
            // what the window's thread does after an edit: the close view is drawn again if the edit
            // changed ground in it
            if let Some(view) = state
                .pipeline
                .close_view_changed_by(&changed.drawn, &changed.dropped)
            {
                let started = Instant::now();
                if let Some((revision, image, times)) = state.pipeline.close_picture(&view)? {
                    if timings {
                        eprintln!(
                            "sharpen after the edit: {} pieces drawn, {} kept, {:?} (the close view was soft for the layout, the pieces and the chunks before this, {:?} in all after the edit's pieces were known)",
                            times.drawn,
                            times.reused,
                            times.wall,
                            started.elapsed()
                        );
                    }
                    state.renderer.set_image(Slot::Sharp, &[image]);
                    state.screen.sharpened(revision, &view);
                }
            }
        }
    }

    if let Some(view) = &request.view {
        state
            .screen
            .look_at(view.east, view.north, view.metres_across);
    }
    if !request.seams {
        sharpen_if_wanted(
            &mut state.pipeline,
            &mut state.screen,
            &mut state.renderer,
            timings,
        )?;
    }

    let palette = rasterise::draw_svg(
        &palette_svg::write(state.session.choice()),
        state.screen.palette_scale(),
    )?;
    state.screen.palette_drawn(palette.width, palette.height);
    state.renderer.set_image(Slot::Palette, &[palette]);

    let started = Instant::now();
    let flat_hexes = state.session.flat_hexes();
    let image = offscreen::draw_to_image(
        &mut state.renderer,
        request.width,
        request.height,
        &state.screen.draws(&flat_hexes, None),
    )?;
    if timings {
        eprintln!("frame, drawn and read back: {:?}", started.elapsed());
    }
    if request.seams {
        let map = state.map.as_ref().ok_or("--seams has no page")?;
        seams::report(seams::Inputs {
            renderer: &mut state.renderer,
            screen: &mut state.screen,
            pipeline: &mut state.pipeline,
            pictures: &state.pictures,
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
fn refresh(state: &mut State, allow_patch: bool, timings: bool) -> Result<Option<Changed>, String> {
    let Some(refresh) = state.session.next_refresh() else {
        return Ok(None);
    };
    if !allow_patch {
        // a pipeline that has drawn nothing draws every piece
        state.pipeline = Pipeline::new(state.seed, state.threads);
    }
    let revision = refresh.revision;
    let mut laid = None;
    let mut arrived = Vec::new();
    let times = state.pipeline.rebuild(
        revision,
        &refresh.map,
        state.screen.visible(),
        |page| laid = Some(page.clone()),
        |piece, levels| arrived.push((piece, levels)),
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
    let changed = Changed {
        drawn: laid.draw,
        dropped: change.dropped.clone(),
    };
    let drawn = arrived.len();
    for (piece, levels) in arrived {
        if state.screen.chunk_arrived(piece) {
            state.renderer.set_chunk(piece, &levels);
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
            "{drawn} of {} chunks: {layout}, {times}, upload {:?}",
            state.pictures.len(),
            started.elapsed()
        );
    }
    if allow_patch {
        compare_with_fresh_pieces(&state.pipeline, &state.pictures, drawn)?;
    }
    Ok(Some(changed))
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

fn sharpen_if_wanted(
    pipeline: &mut Pipeline,
    screen: &mut Screen,
    renderer: &mut Renderer,
    timings: bool,
) -> Result<(), String> {
    // the view has been as it is for as long as the app waits before it sharpens
    screen.poll_sharpening(Duration::ZERO);
    let Next::Ask(view) = screen.poll_sharpening(REST) else {
        return Ok(());
    };
    let Some((revision, image, times)) = pipeline.close_picture(&view)? else {
        return Ok(());
    };
    if timings {
        eprintln!(
            "sharpen: {} pieces drawn, {} kept, {:?}",
            times.drawn, times.reused, times.wall
        );
    }
    renderer.set_image(Slot::Sharp, &[image]);
    screen.sharpened(revision, &view);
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
