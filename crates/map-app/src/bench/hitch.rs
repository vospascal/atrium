//! What holds up the frame's thread while the day goes by: the day's clock is run fast over a scenario or a
//! start map without a window, at 60 frames a second in real time (so that a worker thread gets the time it
//! would get), and each frame's time on the frame's thread is measured with what ran in it (`frame_spans`).
//! The GPU is waited for after each frame and outside the measure.

use std::collections::BTreeMap;
use std::time::{Duration, Instant};

use atrium_tiles::{Coast, Start};

use crate::bench::scenario::Scenario;
use crate::bench::show::Show;
use crate::daytime::Day;
use crate::derived::Worker;
use crate::frame_spans::{self, timed};
use crate::headless::{refresh, settle_detail, Headless};
use crate::renderer::{Renderer, PICTURE_FORMAT};
use crate::requests::MapSource;
use crate::scene::{Draw, Slot};
use crate::screen::Screen;
use crate::walk::Arrow;
use crate::weather::{Moment, Pins, Running};

/// The frames drawn before the measuring begins, which build what a first frame builds.
const WARM_UP: u32 = 60;
/// How far `Hitch::zoom` goes in, in lines of a mouse wheel: thirty times nearer.
const ZOOMED_LINES: f64 = 36.0;
const FRAME: f64 = 1.0 / 60.0;
/// A frame over this is one the eye sees as a hitch (60 frames a second), and a part over `SLOW_PART` is more than
/// the frame's thread may be given for the clock or the weather moving.
const SLOW_FRAME: Duration = Duration::from_micros(16_700);
const SLOW_PART: Duration = Duration::from_micros(500);

/// What is measured over.
#[derive(Debug, Clone, PartialEq)]
pub struct Hitch {
    /// A scenario's name, or a coast's (`dutch`, `chalk`, `cornish`) for a start map of it.
    pub target: String,
    /// The columns and rows of the start map.
    pub start: (usize, usize),
    pub hours: [f64; 2],
    /// Hours of the day a real second.
    pub speed: f64,
    pub walk: bool,
    /// Whether the camera goes from where it opens down to the ground and up again, once over the hours.
    pub zoom: bool,
    /// The seed and the day of the weather; the scenario's own or the first day of seed 1.
    pub day: Option<Moment>,
    pub size: (u32, u32),
}

pub fn run(hitch: &Hitch, scenario: Option<Scenario>) -> Result<(), String> {
    match scenario {
        Some(scenario) => {
            let mut show = Show::headless(hitch.size.0, hitch.size.1)?;
            show.load(&scenario)?;
            let day = hitch.day.or(scenario.weather_at);
            let rim = show.rim().to_vec();
            let (screen, renderer) = show.parts();
            measure(hitch, day, screen, renderer, |screen| {
                screen.draws(&[], &[], &rim, None)
            })
        }
        None => {
            let coast = Coast::from_name(&hitch.target)
                .ok_or_else(|| format!("no scenario and no coast is `{}`", hitch.target))?;
            let source = MapSource {
                start: Start::new(hitch.start.0, hitch.start.1)
                    .map_err(|why| why.to_string())?
                    .with_coast(coast),
                start_size: hitch.start,
                seed: 1,
                file: None,
                blank: None,
            };
            let threads = crate::parallel::default_threads();
            let choice = crate::palette::Choice::from_label("pasture").ok_or("no pasture")?;
            let mut state = Headless::new(&source, hitch.size, 2.0, choice, false, threads)?;
            state.renderer = Some(Renderer::new(
                crate::gpu::Gpu::new(&wgpu::Instance::default(), None)?,
                PICTURE_FORMAT,
            ));
            refresh(&mut state, false, false, false)?;
            settle_detail(&mut state, false)?;
            let palette = crate::rasterise::draw_svg(
                &crate::palette_svg::write(Some(choice)),
                state.screen.palette_scale(),
            )?;
            state.screen.palette_drawn(palette.width, palette.height);
            let renderer = state.renderer.as_mut().ok_or("no renderer")?;
            renderer.set_image(Slot::Palette, &[palette]);
            let session = &state.session;
            measure(hitch, hitch.day, &mut state.screen, renderer, |screen| {
                screen.draws(
                    &session.flat_hexes(),
                    &session.spot_hexes(None),
                    session.rim(),
                    None,
                )
            })
        }
    }
}

/// One frame as the window makes it, on this thread.
struct Frame {
    hour: f64,
    took: Duration,
    parts: Vec<(&'static str, Duration)>,
    /// How many times as coarse as the frame asked for the ground was of each chunk in sight that waited for it.
    coarser: Vec<Option<usize>>,
}

fn measure(
    hitch: &Hitch,
    day: Option<Moment>,
    screen: &mut Screen,
    renderer: &mut Renderer,
    mut list: impl FnMut(&Screen) -> Vec<Draw>,
) -> Result<(), String> {
    let from = day.unwrap_or_else(|| Moment::start_of(1));
    let start = Moment {
        hour: hitch.hours[0],
        ..from
    };
    screen.set_hour(Some(start.hour));
    screen.set_running_weather(Running::from(start, Pins::default()));
    screen.set_day(Day {
        playing: true,
        speed: hitch.speed * 3600.0,
    });
    screen.set_sky_birds(true);
    if hitch.walk {
        screen.walk_toggled(None);
        screen.walk_arrow(Arrow::Forward, true, false);
        screen.walk_arrow(Arrow::Right, true, false);
    }
    // as a window makes the maps that follow the clock: on the worker
    screen.set_worker(Some(
        Worker::spawn(|| {}).uploading_to(renderer.device().clone()),
    ));
    renderer.make_grounds_on(
        (0..crate::grounds_gpu::WORKERS)
            .map(|_| Worker::spawn(|| {}))
            .collect(),
    );
    let renderer_target = target(renderer, hitch.size);
    renderer.draw_by_looks(true);
    let frames = ((hitch.hours[1] - hitch.hours[0]) / hitch.speed / FRAME).round() as u32;
    let started = Instant::now();
    let mut measured = Vec::with_capacity(frames as usize);
    frame_spans::record();
    for number in 0..WARM_UP + frames {
        let due = started + Duration::from_secs_f64(f64::from(number + 1) * FRAME);
        let seconds = f64::from(number) * FRAME;
        frame_spans::take();
        let began = Instant::now();
        screen.set_seconds(seconds as f32);
        timed("walk", || screen.walk_on(Duration::from_secs_f64(seconds)));
        if hitch.zoom && number >= WARM_UP {
            let nearer = number - WARM_UP < frames / 2;
            let lines = ZOOMED_LINES / f64::from(frames / 2).max(1.0);
            screen.wheeled(if nearer { lines } else { -lines });
        }
        // the clock stands while the frames that are not counted are drawn
        if number >= WARM_UP {
            let hours = hitch.speed * FRAME;
            let clouds = screen.day().clouds_in(FRAME);
            timed("clock", || screen.advance_day(hours, clouds));
            timed("water on the ground", || screen.step_the_ground(hours));
        }
        timed("scale's picture", || {
            crate::scale_bar_svg::keep_current(screen, renderer)
        })?;
        timed("layers' picture", || {
            crate::layers_svg::keep_current(screen, renderer)
        })?;
        timed("day panel's picture", || {
            crate::day_panel_svg::keep_current(screen, renderer)
        })?;
        let draws = timed("list", || list(screen));
        timed("record and submit", || {
            renderer.draw(&renderer_target, hitch.size.0, hitch.size.1, &draws)
        });
        let took = began.elapsed();
        if number >= WARM_UP {
            measured.push(Frame {
                hour: screen.hour().unwrap_or_default(),
                took,
                parts: frame_spans::take(),
                coarser: renderer.grounds_awaited().collect(),
            });
        }
        renderer
            .device()
            .poll(wgpu::PollType::wait_indefinitely())
            .map_err(|why| format!("the graphics device did not finish: {why}"))?;
        std::thread::sleep(due.saturating_duration_since(Instant::now()));
    }
    println!("{}", says(hitch, &measured));
    Ok(())
}

fn target(renderer: &Renderer, (width, height): (u32, u32)) -> wgpu::TextureView {
    renderer
        .device()
        .create_texture(&wgpu::TextureDescriptor {
            label: Some("hitch"),
            size: wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: renderer.target_format(),
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            view_formats: &[],
            texture_binding_view_dimension: None,
        })
        .create_view(&wgpu::TextureViewDescriptor::default())
}

fn milliseconds(time: Duration) -> f64 {
    time.as_secs_f64() * 1000.0
}

/// The frames' times, each part's, and the slowest frames with what ran in them.
fn says(hitch: &Hitch, frames: &[Frame]) -> String {
    let mut times: Vec<Duration> = frames.iter().map(|frame| frame.took).collect();
    times.sort();
    let at = |share: f64| {
        times
            .get(((times.len().saturating_sub(1)) as f64 * share) as usize)
            .copied()
            .unwrap_or_default()
    };
    let mut text = format!(
        "{}{}, hours {:.1} to {:.1} at {} h/s: {} frames\n  the frame's thread: median {:.2} ms, 99th {:.2} ms, worst {:.2} ms; {} frames over {:.1} ms",
        hitch.target,
        match (hitch.walk, hitch.zoom) {
            (true, _) => ", walking",
            (false, true) => ", zooming in and out",
            (false, false) => "",
        },
        hitch.hours[0],
        hitch.hours[1],
        hitch.speed,
        frames.len(),
        milliseconds(at(0.5)),
        milliseconds(at(0.99)),
        milliseconds(at(1.0)),
        times.iter().filter(|time| **time > SLOW_FRAME).count(),
        milliseconds(SLOW_FRAME),
    );
    let mut parts: BTreeMap<&str, (u32, u32, Duration, Duration)> = BTreeMap::new();
    for (name, took) in frames.iter().flat_map(|frame| &frame.parts) {
        let (runs, slow, worst, all) = parts.entry(name).or_default();
        *runs += 1;
        *slow += u32::from(*took > SLOW_PART);
        *worst = (*worst).max(*took);
        *all += *took;
    }
    text.push_str("\n  part                   runs  over 0.5 ms   worst ms   mean ms");
    for (name, (runs, slow, worst, all)) in parts {
        text.push_str(&format!(
            "\n  {name:<22} {runs:>4}  {slow:>11}  {:>9.2}  {:>8.3}",
            milliseconds(worst),
            milliseconds(all) / f64::from(runs)
        ));
    }
    let coarser = || frames.iter().map(|frame| &frame.coarser);
    let times = |times: Option<usize>| {
        let all = coarser().flatten();
        all.filter(|waited| **waited == times).count()
    };
    text.push_str(&format!(
        "\n  chunks in sight with coarser ground than asked: in {} frames, {} in a row, {} at once; {} times a chunk twice as coarse, {} four times, {} eight times, {} with none",
        coarser().filter(|chunks| !chunks.is_empty()).count(),
        frames
            .split(|frame| frame.coarser.is_empty())
            .map(<[Frame]>::len)
            .max()
            .unwrap_or(0),
        coarser().map(Vec::len).max().unwrap_or(0),
        times(Some(2)),
        times(Some(4)),
        times(Some(8)),
        times(None),
    ));
    let mut slowest: Vec<&Frame> = frames.iter().collect();
    slowest.sort_by_key(|frame| std::cmp::Reverse(frame.took));
    text.push_str("\n  the slowest frames:");
    for frame in slowest.iter().take(8) {
        let ran: Vec<String> = frame
            .parts
            .iter()
            .filter(|(_, took)| *took > SLOW_PART)
            .map(|(name, took)| format!("{name} {:.2}", milliseconds(*took)))
            .collect();
        text.push_str(&format!(
            "\n    {:>6.2} ms at {:>5.2} h: {}",
            milliseconds(frame.took),
            frame.hour,
            ran.join(", ")
        ));
    }
    text
}
