//! `--picture`: one frame drawn offscreen with the window's drawing code and
//! written as a PNG, so the app can be looked at without a screen.

use std::time::Instant;

use crate::headless::{refresh, settle_detail, Headless};
use crate::offscreen;
use crate::palette_svg;
use crate::rasterise;
use crate::requests::{MapSource, PictureRequest};
use crate::scene::Slot;
use crate::screen::Opening;
use crate::seams;
use crate::weather::Running;

pub fn run(
    source: &MapSource,
    request: &PictureRequest,
    timings: bool,
    threads: usize,
) -> Result<(), String> {
    let mut state = Headless::new(
        source,
        (request.width, request.height),
        request.scale_factor,
        request.choice,
        request.seams,
        threads,
    )?;
    state.ensure_gpu()?;

    state
        .screen
        .open_with(Opening::for_source(source, request.tilt, request.turn));
    // the chunks are compared with the drawing, whose water is its own
    state
        .screen
        .set_living(request.living_water && !request.seams);
    state.screen.set_seconds(request.seconds as f32);
    state.screen.set_debug(request.debug);
    state.screen.set_passes(request.passes);
    state.screen.set_steps(request.steps);
    state.screen.set_ground_paint(request.ground_paint);
    state.screen.set_plants(request.plants);
    state.screen.set_trees(request.trees);
    state.screen.set_timber(request.timber);
    // the chunks are compared with the drawing, over which nothing flies
    state.screen.set_sky_birds(request.birds && !request.seams);
    state.screen.set_animals(request.animals && !request.seams);
    state.screen.set_hour(request.hour);
    state.screen.set_tide(request.tide);
    state.screen.set_world_scale(request.world_scale);
    let running = Running::asked_for(source.seed, request.weather_at, &request.pins);
    state.screen.set_running_weather(running);
    if timings {
        eprintln!("fonts read in {:?}", rasterise::load_fonts());
        // what this wind does to a beach that is open to the sea
        let wind = state.screen.wind();
        let surf = crate::waves::surf(
            wind.speed(),
            wind.bearing_degrees(),
            crate::waves::GENERATORS_BEACH,
        );
        eprintln!(
            "{wind}: the sea is {:.2} m high with a period of {:.1} s; on a beach open to it \
             it breaks in {:.2} m of water, {:.1} m from the shore, with {:.1} crests between",
            surf.sea.height,
            surf.sea.period,
            surf.breaking_depth,
            surf.breaking_distance,
            surf.crests
        );
        eprint!(
            "and at a steep shore open to it:\n{}",
            crate::steep_shore::report(
                surf.sea.height,
                surf.sea.period,
                f64::from(crate::look::WATER.defaults().scalar("shore_splash")),
            )
        );
    }
    refresh(&mut state, false, false, timings)?;
    if request.patched {
        // a close view that has rested before the edit, as in the window: the edit then
        // draws again only what it changed of it
        if let Some(view) = request.camera_view() {
            state.screen.show(view);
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
    if !request.generated_path {
        state.session.erase_generated_path()?;
        eprintln!("{}", state.session.title());
    }
    for way in &request.ways {
        state.session.draw_way(way.clone())?;
        eprintln!("{}", state.session.title());
    }
    if request.days_since_storm.is_some() {
        state
            .session
            .set_days_since_storm(request.days_since_storm)?;
        eprintln!("{}", state.session.title());
    }
    state.session.choose(request.choice);
    if !request.unrefreshed {
        let refreshed = refresh(&mut state, request.patched, request.patched, timings)?;
        // what the window does after an edit: the detail of the ground the edit changed
        // was let go with the chunks and is drawn again, the rest is as it was
        if refreshed && request.patched && request.view.is_some() {
            settle_detail(&mut state, timings)?;
        }
    }

    if let Some(view) = request.camera_view() {
        state.screen.show(view);
    }
    if let (true, Some((east, north))) = (request.placing, request.pointer) {
        state.screen.placing_at(east, north);
    }
    if !request.seams {
        settle_detail(&mut state, timings)?;
    }

    let palette = rasterise::draw_svg(
        &palette_svg::write(state.session.choice()),
        state.screen.palette_scale(),
    )?;
    state.screen.palette_drawn(palette.width, palette.height);
    state
        .renderer
        .as_mut()
        .ok_or("the renderer is made first")?
        .set_image(Slot::Palette, &[palette]);
    if let Some(renderer) = state.renderer.as_mut() {
        crate::scale_bar_svg::keep_current(&mut state.screen, renderer)?;
        crate::layers_svg::keep_current(&mut state.screen, renderer)?;
        crate::day_panel_svg::keep_current(&mut state.screen, renderer)?;
    }

    let started = Instant::now();
    let flat_hexes = state.session.flat_hexes();
    if !request.seams {
        state.screen.set_hover(state.session.hover(request.pointer));
    }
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
        state
            .renderer
            .as_mut()
            .ok_or("the renderer is made first")?,
        request.width,
        request.height,
        &state.screen.draws(&flat_hexes, &spot_hexes, &rim, None),
    )?;
    if timings {
        eprintln!("frame, drawn and read back: {:?}", started.elapsed());
        // the uploads are done by now, and the frame has its own targets
        if let Some(renderer) = &state.renderer {
            eprintln!(
                "  the renderer holds, MB: {}",
                crate::held::holders(&renderer.held())
            );
            eprintln!(
                "  the ground's meshes: {:.1} MB; chunks by the metres of a cell: {:?}",
                renderer.ground_bytes() as f64 / 1e6,
                renderer.ground_strides()
            );
        }
        // the first frame has the GPU's pipelines to set up; the next ones are what each frame of the window costs
        // (drawn, finished on the GPU and read back: the read back is the same whatever is on)
        let mut each = Vec::new();
        for _ in 0..30 {
            let again = Instant::now();
            offscreen::draw_to_image(
                state
                    .renderer
                    .as_mut()
                    .ok_or("the renderer is made first")?,
                request.width,
                request.height,
                &state.screen.draws(&flat_hexes, &spot_hexes, &rim, None),
            )?;
            each.push(again.elapsed());
        }
        each.sort();
        eprintln!(
            "the same frame again, 30 times, drawn and read back: median {:?}, fastest {:?}",
            each[each.len() / 2],
            each[0]
        );
        // walking every frame is a frame after a move: a second of it at 60 frames, the list of what
        // to draw made (on the CPU) apart from drawing it (on the GPU, read back)
        if state.screen.walking() {
            let (mut made, mut drawn) = (Vec::new(), Vec::new());
            state
                .screen
                .walk_arrow(crate::walk::Arrow::Forward, true, false);
            for frame in 0..=60 {
                let step = Instant::now();
                state
                    .screen
                    .walk_on(std::time::Duration::from_secs_f64(f64::from(frame) / 60.0));
                let draws = state.screen.draws(&flat_hexes, &spot_hexes, &rim, None);
                made.push(step.elapsed());
                let draw = Instant::now();
                offscreen::draw_to_image(
                    state
                        .renderer
                        .as_mut()
                        .ok_or("the renderer is made first")?,
                    request.width,
                    request.height,
                    &draws,
                )?;
                drawn.push(draw.elapsed());
            }
            state
                .screen
                .walk_arrow(crate::walk::Arrow::Forward, false, false);
            let said = |mut times: Vec<std::time::Duration>| {
                times.sort();
                format!(
                    "median {:?}, worst {:?}",
                    times[times.len() / 2],
                    times[times.len() - 1]
                )
            };
            eprintln!(
                "walking a second at 60 frames: the list made {}; drawn and read back {}",
                said(made),
                said(drawn)
            );
        }
        // what each part of the frame costs, waited for and not read back (`bench/profile.rs`)
        let draws = state.screen.draws(&flat_hexes, &spot_hexes, &rim, None);
        let counts = crate::bench::profile::counts(
            state
                .renderer
                .as_mut()
                .ok_or("the renderer is made first")?,
            (request.width, request.height),
            &draws,
        )?;
        let lines = crate::bench::profile::parts(
            state
                .renderer
                .as_mut()
                .ok_or("the renderer is made first")?,
            (request.width, request.height),
            &draws,
            15,
        )?;
        eprintln!(
            "the frame, not read back ({} chunks, {} tufts of which {} seen and {} asked as triangles, {} trees in full of which {} with fewer leaves, {} as balls, {:.1} casters asked a pixel for its shadow), the median of 15: {}",
            counts.chunks,
            counts.tufts,
            counts.tufts_seen,
            counts.tufts_as_triangles,
            counts.trees_in_full,
            counts.trees_with_few_leaves,
            counts.trees_as_balls,
            counts.casters_asked,
            crate::bench::profile::says(&lines)
        );
        let passes = crate::bench::profile::pass_times(
            state
                .renderer
                .as_mut()
                .ok_or("the renderer is made first")?,
            (request.width, request.height),
            &draws,
            15,
        )?;
        if !passes.is_empty() {
            eprintln!("{}", crate::bench::profile::says_passes(&passes));
        }
        // by now the system has taken back what of the uploads it takes back
        if let Some(system) = crate::held::of_the_system() {
            eprintln!("  after those the system has for the program: {system}");
        }
    }
    if request.seams {
        // the detail is compared with the whole drawing, so it is drawn only now: the frame above
        // is of the chunks, as the page in one piece it is compared with is
        settle_detail(&mut state, timings)?;
        let map = state.map.as_ref().ok_or("--seams has no page")?;
        seams::report(seams::Inputs {
            renderer: state
                .renderer
                .as_mut()
                .ok_or("the renderer is made first")?,
            screen: &mut state.screen,
            pictures: &state.pictures,
            details: &state.details,
            map,
            seed: state.session.seed(),
            chunked: &image,
            request,
            flat_hexes: &flat_hexes,
        })?;
    }
    image.write_png(&request.output)
}
