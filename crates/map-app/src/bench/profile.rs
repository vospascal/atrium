//! What a frame of a scenario costs, and what each part of it costs: the frame is drawn many times
//! and waited for, whole and with one part left out of its draw list at a time. A part's cost is
//! what leaving it out saves. Nothing is read back, so the time is the frame's alone.

use std::path::Path;
use std::time::{Duration, Instant};

use crate::renderer::Renderer;
use crate::scene::Draw;

use super::scenario::Scenario;
use super::show::Show;

/// A part of a frame that can be left out of its draw list.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    Ground,
    Plants,
    Trees,
    TreeShadows,
    Water,
    Landmarks,
    Surroundings,
    Animals,
    Timber,
    Passes,
}

impl Part {
    pub const ALL: [Part; 10] = [
        Part::Ground,
        Part::Plants,
        Part::Trees,
        Part::TreeShadows,
        Part::Water,
        Part::Landmarks,
        Part::Surroundings,
        Part::Animals,
        Part::Timber,
        Part::Passes,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Part::Ground => "the ground",
            Part::Plants => "plants",
            Part::Trees => "trees",
            Part::TreeShadows => "tree shadows",
            Part::Water => "water",
            Part::Landmarks => "landmarks",
            Part::Surroundings => "land past the map",
            Part::Animals => "animals",
            Part::Timber => "timber props",
            Part::Passes => "passes over the frame",
        }
    }

    /// The part whose leaving out leaves this one out too, so this one's cost is in that one's: the
    /// water is painted on the ground's meshes.
    pub fn within(self) -> Option<Part> {
        match self {
            Part::Water => Some(Part::Ground),
            _ => None,
        }
    }

    /// Whether `draw` is of this part. Without its `Ground` the chunks' meshes are not drawn (the water
    /// painted on them with them), without its `Water` the ground is the drawing's alone, and without
    /// its `Passes` no pass is drawn over the frame.
    pub fn has(self, draw: &Draw) -> bool {
        matches!(
            (self, draw),
            (Part::Ground, Draw::Mesh { .. })
                | (Part::Plants, Draw::Plants { .. })
                | (Part::Trees, Draw::Trees { .. })
                | (Part::TreeShadows, Draw::Shadows { .. })
                | (Part::Water, Draw::Water { .. })
                | (Part::Landmarks, Draw::Modelled(..))
                | (Part::Surroundings, Draw::Surroundings(_))
                | (Part::Animals, Draw::Animals(_))
                | (Part::Timber, Draw::Props { .. } | Draw::Bars(_))
                | (Part::Passes, Draw::Passes(_))
        )
    }
}

/// How much a frame draws: tufts of plants, and trees by how they are drawn.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Counts {
    pub tufts: u64,
    /// Of the tufts, those that are seen and so are drawn: the GPU's own count.
    pub tufts_seen: u64,
    /// Of the tufts, those drawn as one triangle each.
    pub tufts_as_triangles: u64,
    pub trees_in_full: u64,
    /// Of the trees in full, those with fewer leaves.
    pub trees_with_few_leaves: u64,
    pub trees_as_balls: u64,
    pub chunks: u64,
    /// How many trees and landmarks a pixel asks whether it is in their shadow, in the mean (`shadow_count.rs`).
    pub casters_asked: f64,
}

impl Counts {
    /// The tufts that are drawn for each pixel of a picture of `size`: what a wide view of plants costs follows it.
    pub fn tufts_a_pixel(&self, size: (u32, u32)) -> f64 {
        self.tufts_seen as f64 / (f64::from(size.0) * f64::from(size.1))
    }
}

/// What `draws` at `size` draw, which are drawn once for it.
pub fn counts(renderer: &mut Renderer, size: (u32, u32), draws: &[Draw]) -> Result<Counts, String> {
    let into = target(renderer, size);
    renderer.draw(&into, size.0, size.1, draws);
    let casters_asked = renderer.shadows_a_pixel(&into, size, draws)?;
    let mut counts = Counts {
        tufts_seen: renderer.tufts_seen()?,
        casters_asked,
        ..Counts::default()
    };
    for draw in draws {
        match draw {
            Draw::Plants { blocks, .. } => {
                for block in blocks {
                    counts.tufts += u64::from(block.tufts);
                    if block.drawn == crate::plants::Drawn::Triangles {
                        counts.tufts_as_triangles += u64::from(block.tufts);
                    }
                }
            }
            Draw::Trees { drawn, .. } => {
                counts.trees_in_full += u64::from(drawn.full);
                counts.trees_with_few_leaves += u64::from(drawn.full - drawn.leafy);
                counts.trees_as_balls += u64::from(drawn.crowns.saturating_sub(drawn.full));
            }
            Draw::Mesh { .. } => counts.chunks += 1,
            _ => {}
        }
    }
    Ok(counts)
}

/// The middle of `times`, which is not empty.
pub fn median(mut times: Vec<Duration>) -> Duration {
    times.sort();
    times[times.len() / 2]
}

/// One line of a profile: what was drawn and the median of its frames.
pub struct Line {
    pub left_out: Option<Part>,
    pub frame: Duration,
}

/// The scenario at its first time, drawn `frames` times whole and `frames` times without each part
/// it has; the median frame of each, and the median time its draw list took to make.
pub fn profile(
    show: &mut Show,
    scenario: &Scenario,
    frames: usize,
) -> Result<(Vec<Line>, Duration, Counts), String> {
    show.set_clock(scenario.times[0], scenario.wind);
    let mut made = Vec::with_capacity(frames);
    for _ in 0..frames {
        let started = Instant::now();
        std::hint::black_box(show.draws());
        made.push(started.elapsed());
    }
    let listed = median(made);
    let draws = show.draws();
    let size = show.size();
    Ok((
        parts(&mut show.renderer, size, &draws, frames)?,
        listed,
        counts(&mut show.renderer, size, &draws)?,
    ))
}

/// `draws` at `size` drawn `frames` times whole and `frames` times without each part they have: the
/// median frame of each, the whole first. The scenarios' profile and the whole map's (`--picture
/// --timings`) are this.
pub fn parts(
    renderer: &mut Renderer,
    size: (u32, u32),
    draws: &[Draw],
    frames: usize,
) -> Result<Vec<Line>, String> {
    as_in_a_window(renderer, size, draws, |renderer| {
        timed_parts(renderer, size, draws, frames)
    })
}

/// What each of `functions` of the shaders costs in each scenario: the frame of `scenarios` whole, then with each
/// function doing nothing (`shaders::empty_function`), row by row. What it feeds is then worked out from nothing,
/// which may cost more or less than from something: it says where to look, as a part left out does. A function costs
/// tenths of a millisecond and the GPU's clock moves a frame by more, so a row is the least frame of `ROUNDS` rounds
/// through all of them in turn.
pub fn functions(
    show: &mut Show,
    scenarios: &[Scenario],
    frames: usize,
    functions: &[String],
    directory: Option<&Path>,
) -> Result<Vec<Vec<Least>>, String> {
    let emptied: Vec<Option<&str>> = std::iter::once(None)
        .chain(functions.iter().map(|name| Some(name.as_str())))
        .collect();
    let mut rows = vec![vec![Least::default(); scenarios.len()]; emptied.len()];
    for _ in 0..ROUNDS {
        for (emptied, row) in emptied.iter().zip(&mut rows) {
            show.use_shaders(directory, *emptied)?;
            for (scenario, least) in scenarios.iter().zip(row) {
                show.load(scenario)?;
                show.set_clock(scenario.times[0], scenario.wind);
                let draws = show.draws();
                let size = show.size();
                let times = as_in_a_window(&mut show.renderer, size, &draws, |renderer| {
                    frame_times(renderer, size, &draws, frames)
                })?;
                let passes = pass_times(&mut show.renderer, size, &draws, frames)?;
                least.lessen(times.into_iter().min().unwrap_or(Duration::MAX), &passes);
            }
        }
    }
    Ok(rows)
}

/// How many times `functions` goes through them all.
const ROUNDS: usize = 3;

/// The least time a frame took, and each of its passes on the GPU.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Least {
    pub frame: Option<Duration>,
    pub passes: Vec<(&'static str, Duration)>,
}

impl Least {
    fn lessen(&mut self, frame: Duration, passes: &[(&'static str, Duration)]) {
        self.frame = Some(self.frame.map_or(frame, |least| least.min(frame)));
        for (label, time) in passes {
            match self.passes.iter_mut().find(|(held, _)| held == label) {
                Some((_, least)) => *least = (*least).min(*time),
                None => self.passes.push((label, *time)),
            }
        }
    }
}

/// The rows of `functions` as words: a column a scenario, the whole frame and its passes first and then what each
/// function costs, of the frame and of each pass it is seen in.
pub fn says_functions(scenarios: &[Scenario], functions: &[String], rows: &[Vec<Least>]) -> String {
    let milliseconds = |time: Duration| time.as_secs_f64() * 1000.0;
    let mut text = String::new();
    for (column, scenario) in scenarios.iter().enumerate() {
        let whole = &rows[0][column];
        let frame = whole.frame.unwrap_or_default();
        text.push_str(&format!(
            "\n{}: {:.2} ms a frame",
            scenario.name,
            milliseconds(frame)
        ));
        for (label, time) in &whole.passes {
            text.push_str(&format!(
                "\n    {label:<22} {:>6.2} ms",
                milliseconds(*time)
            ));
        }
        for (name, row) in functions.iter().zip(&rows[1..]) {
            let without = &row[column];
            text.push_str(&format!(
                "\n  {name:<24} costs {:>6.2} ms",
                milliseconds(frame) - milliseconds(without.frame.unwrap_or_default())
            ));
            for ((label, time), (_, less)) in whole.passes.iter().zip(&without.passes) {
                let saved = milliseconds(*time) - milliseconds(*less);
                if saved.abs() >= SEEN_IN_A_PASS {
                    text.push_str(&format!(", {saved:.2} of {label}"));
                }
            }
        }
    }
    text
}

/// What a function must save of a pass to be said, ms: a pass's least time is the same to a few hundredths.
const SEEN_IN_A_PASS: f64 = 0.03;

/// Measures with each chunk drawn by its own looks, as a window draws it once its versions of the shaders are built.
fn as_in_a_window<Measured>(
    renderer: &mut Renderer,
    size: (u32, u32),
    draws: &[Draw],
    measure: impl FnOnce(&mut Renderer) -> Result<Measured, String>,
) -> Result<Measured, String> {
    let before = renderer.draw_by_looks(true);
    renderer.draw(&target(renderer, size), size.0, size.1, draws);
    renderer.finish_versions();
    let measured = measure(renderer);
    renderer.draw_by_looks(before);
    measured
}

fn timed_parts(
    renderer: &mut Renderer,
    size: (u32, u32),
    draws: &[Draw],
    frames: usize,
) -> Result<Vec<Line>, String> {
    let mut lines = vec![Line {
        left_out: None,
        frame: frame_time(renderer, size, draws, frames)?,
    }];
    for part in Part::ALL {
        if !draws.iter().any(|draw| part.has(draw)) {
            continue;
        }
        let without: Vec<Draw> = draws
            .iter()
            .filter(|draw| !part.has(draw))
            .cloned()
            .collect();
        lines.push(Line {
            left_out: Some(part),
            frame: frame_time(renderer, size, &without, frames)?,
        });
    }
    Ok(lines)
}

/// The GPU's own time for each pass of a frame of `draws` (`pass_timer.rs`), the median of `frames`
/// frames; none if the device cannot time them.
pub fn pass_times(
    renderer: &mut Renderer,
    size: (u32, u32),
    draws: &[Draw],
    frames: usize,
) -> Result<Vec<(&'static str, Duration)>, String> {
    as_in_a_window(renderer, size, draws, |renderer| {
        timed_passes(renderer, size, draws, frames)
    })
}

fn timed_passes(
    renderer: &mut Renderer,
    size: (u32, u32),
    draws: &[Draw],
    frames: usize,
) -> Result<Vec<(&'static str, Duration)>, String> {
    if !renderer.time_passes(true) {
        return Ok(Vec::new());
    }
    let target = target(renderer, size);
    let mut each: Vec<Vec<(&'static str, Duration)>> = Vec::with_capacity(frames);
    for frame in 0..frames + 3 {
        renderer.draw(&target, size.0, size.1, draws);
        let times = renderer.pass_times()?;
        if frame >= 3 {
            each.push(times);
        }
    }
    renderer.time_passes(false);
    let passes = each.first().map_or(0, Vec::len);
    Ok((0..passes)
        .map(|pass| {
            let label = each[0][pass].0;
            (
                label,
                median(each.iter().map(|times| times[pass].1).collect()),
            )
        })
        .collect())
}

/// The passes' times as words, one a line, and what they come to together. On this Mac (M3 Max,
/// Metal) a pass that draws into the frame's own target reads 0, so a 0 is said as not timed; and the
/// GPU overlaps passes, so one pass's time may hold some of the next's: what leaving a part out saves
/// (`says`) is the surer number.
pub fn says_passes(passes: &[(&'static str, Duration)]) -> String {
    let milliseconds = |time: Duration| time.as_secs_f64() * 1000.0;
    let mut text = String::from("  the GPU's time for each pass:");
    for (label, time) in passes {
        if time.is_zero() {
            text.push_str(&format!("\n    {label:<20}  not timed"));
        } else {
            text.push_str(&format!(
                "\n    {label:<20} {:>7.2} ms",
                milliseconds(*time)
            ));
        }
    }
    let all: Duration = passes.iter().map(|(_, time)| *time).sum();
    text.push_str(&format!(
        "\n    {:<20} {:>7.2} ms",
        "together",
        milliseconds(all)
    ));
    text
}

/// A target of `size` in the renderer's format, which nothing reads.
fn target(renderer: &Renderer, (width, height): (u32, u32)) -> wgpu::TextureView {
    renderer
        .device()
        .create_texture(&wgpu::TextureDescriptor {
            label: Some("profile"),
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

/// The lines as words: the whole frame, then what each part costs.
pub fn says(lines: &[Line]) -> String {
    let milliseconds = |time: Duration| time.as_secs_f64() * 1000.0;
    let whole = lines[0].frame;
    let mut text = format!("{:.1} ms a frame", milliseconds(whole));
    for line in &lines[1..] {
        let part = line.left_out.map_or("", Part::name);
        text.push_str(&format!(
            "\n  without {part:<22} {:>7.1} ms   the {part} cost {:>6.1} ms",
            milliseconds(line.frame),
            milliseconds(whole.saturating_sub(line.frame))
        ));
    }
    text
}

/// The median of `frames` frames of `draws`.
fn frame_time(
    renderer: &mut Renderer,
    size: (u32, u32),
    draws: &[Draw],
    frames: usize,
) -> Result<Duration, String> {
    Ok(median(frame_times(renderer, size, draws, frames)?))
}

/// `frames` frames of `draws`, each waited for, after a few that are not counted.
fn frame_times(
    renderer: &mut Renderer,
    (width, height): (u32, u32),
    draws: &[Draw],
    frames: usize,
) -> Result<Vec<Duration>, String> {
    let target = target(renderer, (width, height));
    let mut times = Vec::with_capacity(frames);
    for frame in 0..frames + 3 {
        let started = Instant::now();
        renderer.draw(&target, width, height, draws);
        renderer
            .device()
            .poll(wgpu::PollType::wait_indefinitely())
            .map_err(|why| format!("the graphics device did not finish: {why}"))?;
        if frame >= 3 {
            times.push(started.elapsed());
        }
    }
    Ok(times)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_median_is_the_middle_frame_whatever_their_order() {
        let milliseconds = |values: &[u64]| {
            values
                .iter()
                .map(|value| Duration::from_millis(*value))
                .collect::<Vec<_>>()
        };
        assert_eq!(
            median(milliseconds(&[9, 1, 5, 40, 3])),
            Duration::from_millis(5)
        );
        assert_eq!(median(milliseconds(&[7])), Duration::from_millis(7));
    }

    #[test]
    fn each_part_is_its_own_draws_and_no_other_part_has_them() {
        let draws = [Draw::Over, Draw::Tint([1, 2, 3])];
        for part in Part::ALL {
            assert!(draws.iter().all(|draw| !part.has(draw)), "{}", part.name());
        }
    }

    mod gpu {
        use super::super::*;
        use crate::bench::{headless_or_loud_skip, scenario, scenarios_directory};
        use crate::by_size::Quality;

        /// The widest fields of plants, at the size of a window: how many tufts are drawn for each of its pixels. On
        /// 2026-12-25 the wide heath had 0.144 at high and 0.048 at low, and its plants cost 2.4 and 1.1 ms.
        #[test]
        #[ignore = "needs a GPU adapter: cargo test -p atrium-map -- --ignored gpu::"]
        fn a_wide_view_draws_few_tufts_for_each_pixel() {
            let size = (2560, 1720);
            let Some(mut show) = headless_or_loud_skip(size) else {
                return;
            };
            let scenarios = scenario::load_all(&scenarios_directory()).unwrap();
            for name in [
                "heath-wide-tiles",
                "bog-with-pools-by-heath-wide-tiles",
                "wheat-fields-wide-tiles",
            ] {
                let scenario = scenarios
                    .iter()
                    .find(|scenario| scenario.name == name)
                    .unwrap_or_else(|| panic!("no scenario {name}"));
                for (quality, most) in [(Quality::High, 0.16), (Quality::Low, 0.055)] {
                    show.load(&scenario.clone().at_quality(Some(quality)))
                        .unwrap();
                    show.set_clock(scenario.times[0], scenario.wind);
                    let draws = show.draws();
                    let drawn = counts(&mut show.renderer, size, &draws)
                        .unwrap()
                        .tufts_a_pixel(size);
                    println!("{name} at {}: {drawn:.3}", quality.name());
                    assert!(drawn > 0.0, "{name} has plants");
                    assert!(drawn < most, "{name} at {}: {drawn:.3}", quality.name());
                }
            }
        }
    }
}
