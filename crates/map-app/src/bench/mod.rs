//! The shader bench: shaders are built and judged on small scenes, not on the whole map.
//! See the README's "Shaders and the bench".

pub mod approved;
pub mod command;
pub mod faked;
pub mod hitch;
pub mod profile;
pub mod reload;
pub mod scenario;
pub mod shape;
pub mod sheet;
pub mod show;
pub mod staged;
pub mod tiles;
pub mod window;

use std::path::PathBuf;

/// The crate's folder, where the bench's scenarios and approved pictures are kept.
fn crate_directory() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

/// One file for each scenario.
pub fn scenarios_directory() -> PathBuf {
    crate_directory().join("bench").join("scenarios")
}

/// The approved pictures.
pub fn approved_directory() -> PathBuf {
    crate_directory().join("bench").join("approved")
}

/// The repository, where the sketches' paths (`docs/sketches/...`) begin.
pub fn repository_directory() -> PathBuf {
    crate_directory().join("..").join("..")
}

/// The shaders' source files, which the bench reads from disk.
pub fn shaders_directory() -> PathBuf {
    crate_directory().join("src")
}

/// Runs a bench command.
pub fn run(command: command::Command) -> Result<(), String> {
    use command::Command;
    match command {
        Command::Window { scenario } => window::run(scenario.as_deref()),
        Command::Sheet { output, only } => {
            let scenarios = chosen(&only)?;
            let mut show = show::Show::headless(sheet::PICTURE_SIZE.0, sheet::PICTURE_SIZE.1)?;
            let (written, entries) =
                sheet::draw(&mut show, &scenarios, &output, &repository_directory())?;
            eprintln!(
                "{:<34} {:>6} {:>9} {:>9} {:>12} {:>12}",
                "scenario", "chunks", "made ms", "given ms", "1st frame ms", "next frame ms"
            );
            for entry in &entries {
                let timing = entry.timing;
                eprintln!(
                    "{:<34} {:>6} {:>9.0} {:>9.1} {:>12.1} {:>12.1}",
                    entry.scenario.name,
                    timing.chunks,
                    timing.made.as_secs_f64() * 1000.0,
                    timing.given.as_secs_f64() * 1000.0,
                    timing.first_frame.as_secs_f64() * 1000.0,
                    timing.next_frame.as_secs_f64() * 1000.0
                );
            }
            for path in written {
                println!("{}", path.display());
            }
            Ok(())
        }
        Command::Picture {
            scenario,
            output,
            seconds,
            size,
            pins,
            debug,
            passes,
            hour,
            camera,
            quality,
        } => {
            let scenario = chosen(&[scenario])?
                .remove(0)
                .seen(hour, camera.as_deref())?
                .at_quality(quality)
                .holding(&pins);
            let mut show = show::Show::headless(size.0, size.1)?;
            show.load(&scenario)?;
            show.set_debug(debug);
            // given on the command line the passes are those, and `--dof off --ao off` is off whatever the scenario says
            if let Some(passes) = passes {
                show.set_passes(passes);
            }
            show.picture(seconds.unwrap_or(scenario.times[0]), scenario.wind)?
                .write_png(&output)
        }
        Command::Day {
            scenario,
            folder,
            at,
            hours,
            seconds,
            frames,
            size,
        } => {
            let scenario = chosen(&[scenario])?.remove(0);
            let day = at.or(scenario.weather_at).ok_or(
                "the scenario has no `weather-at:`: say the day, --day <seed>,<day from 0>",
            )?;
            std::fs::create_dir_all(&folder)
                .map_err(|why| format!("{} is not made: {why}", folder.display()))?;
            let mut show = show::Show::headless(size.0, size.1)?;
            show.load(&scenario)?;
            let start = crate::weather::Moment {
                hour: hours.start,
                ..day
            };
            let seconds = seconds.unwrap_or(scenario.times[0]);
            show.day(
                start,
                &scenario.pins,
                hours.end,
                seconds,
                frames,
                |frame, image| image.write_png(&folder.join(format!("frame-{frame:04}.png"))),
            )
        }
        Command::Hitch(hitch) => {
            let scenario = match chosen(std::slice::from_ref(&hitch.target)) {
                Ok(mut scenarios) => Some(scenarios.remove(0)),
                Err(_) => None,
            };
            hitch::run(&hitch, scenario)
        }
        Command::Profile {
            only,
            size,
            frames,
            hour,
            quality,
            functions,
            from_source,
        } => {
            let scenarios = chosen(&only)?
                .into_iter()
                .map(|scenario| Ok(scenario.seen(hour, None)?.at_quality(quality)))
                .collect::<Result<Vec<_>, String>>()?;
            let mut show = show::Show::headless(size.0, size.1)?;
            let source = from_source.then(shaders_directory);
            if from_source {
                show.use_shaders(source.as_deref(), None)?;
            }
            let milliseconds = |time: std::time::Duration| time.as_secs_f64() * 1000.0;
            println!(
                "{}x{} pixels, 4 samples each; the median of {frames} frames, each waited for",
                size.0, size.1
            );
            if !functions.is_empty() {
                let rows = profile::functions(
                    &mut show,
                    &scenarios,
                    frames,
                    &functions,
                    source.as_deref(),
                )?;
                println!("{}", profile::says_functions(&scenarios, &functions, &rows));
                return Ok(());
            }
            for scenario in &scenarios {
                show.load(scenario)?;
                let (lines, listed, counts) = profile::profile(&mut show, scenario, frames)?;
                let draws = show.draws();
                let passes = profile::pass_times(&mut show.renderer, size, &draws, frames)?;
                println!(
                    "\n{} at {} quality ({} chunks, {} tufts of which {} seen, {:.3} a pixel, and {} asked as triangles, {} trees in full of which {} with fewer leaves, {} as balls, {:.1} casters asked a pixel for its shadow; the draw list made in {:.1} ms): {}",
                    scenario.name,
                    scenario.quality.name(),
                    counts.chunks,
                    counts.tufts,
                    counts.tufts_seen,
                    counts.tufts_a_pixel(size),
                    counts.tufts_as_triangles,
                    counts.trees_in_full,
                    counts.trees_with_few_leaves,
                    counts.trees_as_balls,
                    counts.casters_asked,
                    milliseconds(listed),
                    profile::says(&lines)
                );
                if !passes.is_empty() {
                    println!("{}", profile::says_passes(&passes));
                }
            }
            Ok(())
        }
        Command::Check { only, from_source } => {
            let scenarios = chosen(&only)?;
            let mut show = show::Show::headless(approved::SIZE.0, approved::SIZE.1)?;
            if from_source {
                show.use_shaders(Some(&shaders_directory()), None)?;
            }
            let mut failed = 0;
            for scenario in &scenarios {
                for checked in approved::check(&mut show, scenario, &approved_directory())? {
                    eprintln!("{}", checked.says());
                    failed += usize::from(!checked.passes());
                }
            }
            if failed > 0 {
                return Err(format!("{failed} pictures are not the approved ones"));
            }
            Ok(())
        }
        Command::Approve { scenario, reason } => {
            let scenarios = chosen(&scenario.into_iter().collect::<Vec<_>>())?;
            let mut show = show::Show::headless(approved::SIZE.0, approved::SIZE.1)?;
            for scenario in &scenarios {
                for path in approved::approve(
                    &mut show,
                    scenario,
                    &approved_directory(),
                    &reason,
                    &approved::today(),
                )? {
                    eprintln!("approved {}", path.display());
                }
            }
            Ok(())
        }
    }
}

/// The scenarios of the folder, or those of them that are named (all if none is).
fn chosen(only: &[String]) -> Result<Vec<scenario::Scenario>, String> {
    let all = scenario::load_all(&scenarios_directory())?;
    if only.is_empty() {
        return Ok(all);
    }
    only.iter()
        .map(|name| {
            all.iter()
                .find(|scenario| &scenario.name == name)
                .cloned()
                .ok_or_else(|| format!("no scenario `{name}`; there are {}", window::names(&all)))
        })
        .collect()
}

/// A headless show for a test, or **a loud failure if there is no GPU adapter**: a bench check
/// that cannot draw has checked nothing, and a test that passed anyway would say it had. Set
/// `ATRIUM_BENCH_NO_GPU=skip` to skip the drawing tests on a machine that has none; they then
/// say so on stderr, and the pictures are not checked.
#[cfg(test)]
pub fn headless_or_loud_skip(size: (u32, u32)) -> Option<show::Show> {
    match show::Show::headless(size.0, size.1) {
        Ok(show) => Some(show),
        Err(why) => {
            if std::env::var("ATRIUM_BENCH_NO_GPU").is_ok_and(|value| value == "skip") {
                eprintln!(
                    "\n!!!! NO GPU: the bench's pictures were NOT drawn and NOT checked ({why}) !!!!\n"
                );
                None
            } else {
                panic!(
                    "no GPU adapter, so the bench's pictures cannot be drawn or checked ({why}). \
                     Set ATRIUM_BENCH_NO_GPU=skip to skip them knowingly."
                );
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every approved picture belongs to a scenario and time that exist, so that a renamed scenario
    /// does not leave its picture behind unchecked.
    #[test]
    fn every_approved_picture_belongs_to_a_scenario_and_time_that_exists() {
        let scenarios = scenario::load_all(&scenarios_directory()).unwrap();
        let expected: std::collections::BTreeSet<String> = scenarios
            .iter()
            .flat_map(|scenario| {
                scenario
                    .times
                    .iter()
                    .map(|&seconds| approved::file_name(&scenario.name, seconds))
            })
            .collect();
        for entry in std::fs::read_dir(approved_directory()).unwrap() {
            let name = entry.unwrap().file_name().to_string_lossy().into_owned();
            if name.ends_with(".png") {
                assert!(
                    expected.contains(&name),
                    "{name} is approved but no scenario draws it (renamed? delete it)"
                );
            }
        }
    }
    /// The tests that draw with a GPU: `cargo test -p atrium-map -- --ignored gpu::` runs only these.
    mod gpu {
        use super::*;

        /// **Every scenario is drawn at each of its times and compared with its approved picture.**
        /// With no GPU this fails loudly (see `headless_or_loud_skip`). A failure writes the new
        /// picture and a picture of the difference beside the approved one, and says how to approve.
        #[test]
        #[ignore = "needs a GPU adapter: cargo test -p atrium-map -- --ignored"]
        fn every_scenario_is_drawn_as_its_approved_picture() {
            let Some(mut show) = headless_or_loud_skip(approved::SIZE) else {
                return;
            };
            let scenarios = scenario::load_all(&scenarios_directory()).unwrap();
            assert!(!scenarios.is_empty());
            let mut failures = Vec::new();
            for scenario in &scenarios {
                for checked in approved::check(&mut show, scenario, &approved_directory()).unwrap()
                {
                    if !checked.passes() {
                        failures.push(checked.says());
                    }
                }
            }
            assert!(failures.is_empty(), "\n{}\n", failures.join("\n"));
        }

        /// **A chunk drawn with a version of the shaders that has only some looks is drawn as with the whole ones**
        /// (`looks.rs`): a look that `of_ground` or a plant field does not tell of would be missing here. The GPU rounds
        /// a sum otherwise in another program, which moves a tuft's edge by a pixel here and there: at most 0.5 in
        /// 1000 pixels were off by more than 2 levels when this was written. A look that is missing is far more.
        #[test]
        #[ignore = "needs a GPU adapter: cargo test -p atrium-map -- --ignored"]
        fn a_chunk_drawn_by_its_looks_is_drawn_as_with_the_whole_shaders() {
            const MOST_OFF: f64 = 0.002;
            let Some(mut show) = headless_or_loud_skip(approved::SIZE) else {
                return;
            };
            let mut failures = Vec::new();
            for scenario in scenario::load_all(&scenarios_directory()).unwrap() {
                show.load(&scenario).unwrap();
                let whole = show.picture(scenario.times[0], scenario.wind).unwrap();
                show.renderer.draw_by_looks(true);
                // the first asks for the versions
                show.picture(scenario.times[0], scenario.wind).unwrap();
                show.renderer.finish_versions();
                let by_looks = show.picture(scenario.times[0], scenario.wind).unwrap();
                show.renderer.draw_by_looks(false);
                let pixels = whole.pixels.chunks_exact(4);
                let all = pixels.len() as f64;
                let off = pixels
                    .zip(by_looks.pixels.chunks_exact(4))
                    .filter(|(one, other)| one.iter().zip(*other).any(|(a, b)| a.abs_diff(*b) > 2))
                    .count() as f64;
                if off / all > MOST_OFF {
                    failures.push(format!("{}: {:.4} of the pixels", scenario.name, off / all));
                }
            }
            assert!(failures.is_empty(), "\n{}\n", failures.join("\n"));
        }

        /// **The drawing's flat water shows nowhere on a slate coast**, over many seeds: where the field has no water
        /// (a stream's mouth on the sand beside the rock at its foot) it is wet sand or rock. Told by the drawing's
        /// own blue, which nothing the shaders paint has.
        #[test]
        #[ignore = "needs a GPU adapter: cargo test -p atrium-map -- --ignored"]
        fn no_flat_drawn_water_on_a_slate_coast() {
            use atrium_tiles::{Coast, Start, TileMap};

            let Some(mut show) = headless_or_loud_skip(approved::SIZE) else {
                return;
            };
            let base = scenario::load_all(&scenarios_directory()).unwrap()[0].clone();
            let start = Start::new(20, 16).unwrap().with_coast(Coast::Cornish);
            let mut failures = Vec::new();
            for seed in 1..=12 {
                let mut scenario = base.clone();
                scenario.name = format!("cornish-{seed}");
                scenario.scene = scenario::Scene::Tiles {
                    map: TileMap::started(&start, seed).to_string(),
                    seed,
                };
                scenario.camera = scenario::Camera {
                    east: 300.0,
                    north: -240.0,
                    metres_across: 650.0,
                    tilt_degrees: 40.0,
                    turn_degrees: 0.0,
                    walking: false,
                };
                show.load(&scenario).unwrap();
                let picture = show.picture(0.0, scenario.wind).unwrap();
                let flat = picture
                    .pixels
                    .chunks_exact(4)
                    .filter(|pixel| {
                        (122..=129).contains(&pixel[0])
                            && (160..=168).contains(&pixel[1])
                            && (161..=170).contains(&pixel[2])
                    })
                    .count();
                if flat > MOST_FLAT {
                    failures.push(format!("seed {seed}: {flat} pixels"));
                }
            }
            assert!(failures.is_empty(), "\n{}\n", failures.join("\n"));
        }

        /// The generator's drawing of a map, each piece's SVG drawn by resvg at a pixel to the metre and nothing of
        /// the app's in between: what the drawing layer is judged against.
        struct Drawn(std::collections::BTreeMap<atrium_tiles::Piece, crate::image::Image>);

        impl Drawn {
            const MARGIN: u32 = 2;

            fn of(map: &atrium_tiles::TileMap, seed: u64) -> Drawn {
                let side = atrium_tiles::Piece::SIDE;
                let pieces = atrium_tiles::Layout::new(map, seed).pieces();
                let names: Vec<_> = pieces.fingerprints().map(|(piece, _)| piece).collect();
                let pixels = side as u32 + 2 * Drawn::MARGIN;
                Drawn(
                    names
                        .into_iter()
                        .map(|piece| {
                            let tree = crate::rasterise::parse(pieces.svg(piece).unwrap()).unwrap();
                            let scale = side / crate::rasterise::size(&tree).0;
                            let shift = f64::from(Drawn::MARGIN);
                            let picture = crate::rasterise::draw(
                                &tree,
                                [scale, shift, shift],
                                pixels,
                                pixels,
                                None,
                            );
                            (piece, picture.unwrap())
                        })
                        .collect(),
                )
            }

            /// The colour at a point, between the four pixels round it; `None` off the map and at its edge.
            fn at(&self, (east, north): (f64, f64)) -> Option<[f64; 3]> {
                let side = atrium_tiles::Piece::SIDE;
                let (column, row) = ((east / side).floor(), (-north / side).floor());
                let picture = self
                    .0
                    .get(&atrium_tiles::Piece::new(column as i32, row as i32))?;
                let margin = f64::from(Drawn::MARGIN) - 0.5;
                let (x, y) = (east - column * side + margin, -north - row * side + margin);
                let mut colour = [0.0; 3];
                for (step_x, step_y) in [(0.0, 0.0), (1.0, 0.0), (0.0, 1.0), (1.0, 1.0)] {
                    let (at_x, at_y) = (x.floor() + step_x, y.floor() + step_y);
                    let share = (1.0 - (x - at_x).abs()) * (1.0 - (y - at_y).abs());
                    let first = 4 * (at_y as usize * picture.width as usize + at_x as usize);
                    let pixel = &picture.pixels[first..first + 4];
                    if pixel[3] < 255 {
                        return None;
                    }
                    for (sum, channel) in colour.iter_mut().zip(pixel) {
                        *sum += share * f64::from(*channel);
                    }
                }
                Some(colour)
            }
        }

        /// How far a picture from above is from the drawing: the share of its pixels that are off by more than
        /// `LINE_OFF`, which a line missing or laid over is, and the share of its squares of `SQUARE` pixels whose mean
        /// is off by more than `TINT_OFF`, which a tint is, and noise and a line's soft edge are not.
        fn off_the_drawing(
            show: &show::Show,
            picture: &crate::image::Image,
            drawn: &Drawn,
        ) -> [f64; 2] {
            const SQUARE: u32 = 8;
            const LINE_OFF: f64 = 12.0;
            const TINT_OFF: f64 = 2.0;
            let (mut pixels, mut pixels_off, mut squares, mut squares_off) = (0, 0, 0, 0);
            for top in (0..picture.height).step_by(SQUARE as usize) {
                for left in (0..picture.width).step_by(SQUARE as usize) {
                    let mut sums = [0.0; 3];
                    let mut judged = 0;
                    for y in top..(top + SQUARE).min(picture.height) {
                        for x in left..(left + SQUARE).min(picture.width) {
                            let Some(wanted) = show
                                .metres_at(f64::from(x) + 0.5, f64::from(y) + 0.5)
                                .and_then(|at| drawn.at(at))
                            else {
                                continue;
                            };
                            let first = 4 * (y * picture.width + x) as usize;
                            let off: [f64; 3] = std::array::from_fn(|channel| {
                                f64::from(picture.pixels[first + channel]) - wanted[channel]
                            });
                            judged += 1;
                            pixels_off += i32::from(off.iter().any(|off| off.abs() > LINE_OFF));
                            for (sum, off) in sums.iter_mut().zip(off) {
                                *sum += off;
                            }
                        }
                    }
                    pixels += judged;
                    // (a square at the map's edge has the rim's wall in it)
                    if judged == SQUARE * SQUARE {
                        squares += 1;
                        let most = TINT_OFF * f64::from(judged);
                        squares_off += i32::from(sums.iter().any(|sum| sum.abs() > most));
                    }
                }
            }
            assert!(squares > 1000, "the map fills the picture");
            [
                f64::from(pixels_off) / f64::from(pixels),
                f64::from(squares_off) / f64::from(squares),
            ]
        }

        /// **The drawing layer is the generator's drawing and nothing else**, on every coast and over a few seeds: from
        /// straight above, each pixel's ground is looked up in resvg's own picture of the generator's SVG. What the look
        /// grows next must not creep into it, and neither must the hour, the weather or the living water, which are set
        /// here to what paints the most.
        #[test]
        #[ignore = "needs a GPU adapter: cargo test -p atrium-map -- --ignored"]
        fn the_drawing_layer_is_the_generators_drawing() {
            use crate::layers::Layer;
            use atrium_tiles::{Coast, Start, TileMap};

            let Some(mut show) = headless_or_loud_skip((600, 400)) else {
                return;
            };
            let base = scenario::load_all(&scenarios_directory()).unwrap()[0].clone();
            let mut failures = Vec::new();
            for coast in Coast::ALL {
                for seed in 1..=3 {
                    let map =
                        TileMap::started(&Start::new(20, 16).unwrap().with_coast(coast), seed);
                    let mut scenario = base.clone();
                    scenario.scene = scenario::Scene::Tiles {
                        map: map.to_string(),
                        seed,
                    };
                    scenario.camera = scenario::Camera {
                        east: 290.0,
                        north: -200.0,
                        metres_across: 560.0,
                        tilt_degrees: 0.0,
                        turn_degrees: 0.0,
                        walking: false,
                    };
                    scenario.hour = Some(19.5);
                    scenario.weather = Some(crate::weather::Weather::of_sky(0.6, 8.0));
                    scenario.layer = Some(Layer::Drawing);
                    let drawn = Drawn::of(&map, seed);
                    show.load(&scenario).unwrap();
                    let mut picture = show.picture(0.0, scenario.wind).unwrap();
                    let name = format!("{} {seed}", coast.name());
                    let [lines, tinted] = off_the_drawing(&show, &picture, &drawn);
                    if lines > MOST_LINES_OFF || tinted > MOST_TINTED {
                        failures.push(format!(
                            "{name}: {lines:.4} of the pixels, {tinted:.4} of the squares"
                        ));
                    }
                    // and the check sees a shade of 3 per cent over one field
                    for y in 160..240 {
                        for x in 260..340 {
                            let first = 4 * (y * picture.width + x) as usize;
                            for channel in &mut picture.pixels[first..first + 3] {
                                *channel = (f64::from(*channel) * 0.97).round() as u8;
                            }
                        }
                    }
                    let [_, tinted] = off_the_drawing(&show, &picture, &drawn);
                    if tinted <= MOST_TINTED {
                        failures.push(format!(
                            "{name}: a tinted field passes, {tinted:.4} of the squares"
                        ));
                    }
                }
            }
            assert!(failures.is_empty(), "\n{}\n", failures.join("\n"));
        }

        /// What the drawing layer may be off the drawing (`off_the_drawing`) where the ground is steep under a picture
        /// laid on it from above: 0.0043 of the pixels and 0.0112 of the squares were, at most, when this was written.
        const MOST_LINES_OFF: f64 = 0.01;
        const MOST_TINTED: f64 = 0.02;

        /// How many pixels of the drawing's water colour a picture may hold by chance.
        const MOST_FLAT: usize = 12;

        /// **Nothing of the drawing shows on a bare face of rock**: no contour, contour number, hex edge or path, on
        /// every map with a cliff and from near and far. The scene is drawn twice, once with its chunks' pictures as
        /// they are and once with every pixel of them magenta, and where the rock's debug view shows the face proper
        /// (its white, under the brow's soil and over the splash zone) the two must be the same: what is drawn there
        /// does not read the picture at all. The face is found in the debug view drawn both ways too, as a pixel white
        /// in both (the debug view dims the picture where there is no rock, so a pixel that follows the picture is
        /// not the face), and only where its eight neighbours are face, so the face's own edge, a pixel that is part
        /// turf, is not judged.
        #[test]
        #[ignore = "needs a GPU adapter: cargo test -p atrium-map -- --ignored"]
        fn nothing_of_the_drawing_shows_on_a_bare_face() {
            use crate::bench::staged::Staged;
            use crate::debug_view::DebugView;
            use crate::image::Image;

            let Some(mut show) = headless_or_loud_skip(approved::SIZE) else {
                return;
            };
            fn magenta(staged: &mut Staged) {
                for (_, chunk) in &mut staged.chunks {
                    for level in &mut chunk.levels {
                        for pixel in level.pixels.chunks_exact_mut(4) {
                            pixel[..3].copy_from_slice(&[255, 0, 255]);
                        }
                    }
                }
            }
            let picture = |show: &mut show::Show,
                           scenario: &scenario::Scenario,
                           debug: DebugView,
                           magenta_drawing: bool|
             -> Image {
                show.set_debug(debug);
                if magenta_drawing {
                    show.load_altered(scenario, magenta).unwrap();
                } else {
                    show.load(scenario).unwrap();
                }
                show.picture(scenario.times[0], scenario.wind).unwrap()
            };
            let scenarios = scenario::load_all(&scenarios_directory()).unwrap();
            let named = |name: &str| {
                scenarios
                    .iter()
                    .find(|scenario| scenario.name == name)
                    .unwrap_or_else(|| panic!("no scenario {name}"))
                    .clone()
            };
            let mut close = named("chalk-cliff-tiles");
            close.camera = scenario::Camera {
                east: 40.0,
                north: -200.0,
                metres_across: 110.0,
                tilt_degrees: 70.0,
                turn_degrees: 40.0,
                walking: false,
            };
            // from straight above a face of 75 degrees is a strip a quarter of its height wide: the 100 m one
            let mut from_above = named("chalk-cliff-tiles");
            from_above.camera = scenario::Camera {
                east: 40.0,
                north: -200.0,
                metres_across: 200.0,
                tilt_degrees: 0.0,
                turn_degrees: 0.0,
                walking: false,
            };
            let views = [
                named("chalk-cliff-tiles"),
                named("chalk-bluff-tiles"),
                close,
                from_above,
            ];
            let mut failures = Vec::new();
            for (index, scenario) in views.iter().enumerate() {
                show.resized(approved::SIZE.0, approved::SIZE.1, 1.0);
                let debug_as_drawn = picture(&mut show, scenario, DebugView::Rock, false);
                let debug_magenta = picture(&mut show, scenario, DebugView::Rock, true);
                let as_drawn = picture(&mut show, scenario, DebugView::Off, false);
                let in_magenta = picture(&mut show, scenario, DebugView::Off, true);
                let (width, height) = (as_drawn.width as usize, as_drawn.height as usize);
                let pixel = |image: &Image, column: usize, row: usize| {
                    let at = (row * width + column) * 4;
                    [image.pixels[at], image.pixels[at + 1], image.pixels[at + 2]]
                };
                // the rock view's white with no more than a hundredth of its green for turf in it: a pixel a
                // few hundredths turf (a spread of 3) is a few hundredths the drawing's too, rightly, and was
                // judged as face where a cliff's end slopes down to the land beside it
                let white = |colour: [u8; 3]| {
                    colour.iter().all(|&channel| channel > 230)
                        && colour.iter().max().unwrap() - colour.iter().min().unwrap() <= 1
                };
                let face = |column: usize, row: usize| {
                    let (drawn, painted) = (
                        pixel(&debug_as_drawn, column, row),
                        pixel(&debug_magenta, column, row),
                    );
                    white(drawn) && drawn == painted
                };
                let (mut judged, mut differ, mut most) = (0usize, 0usize, 0u8);
                let mut where_differ = Vec::new();
                for row in 1..height - 1 {
                    for column in 1..width - 1 {
                        let all_face = (row - 1..=row + 1).all(|near_row| {
                            (column - 1..=column + 1).all(|near_column| face(near_column, near_row))
                        });
                        if !all_face {
                            continue;
                        }
                        judged += 1;
                        let (drawn, painted) = (
                            pixel(&as_drawn, column, row),
                            pixel(&in_magenta, column, row),
                        );
                        let difference = drawn
                            .iter()
                            .zip(painted)
                            .map(|(one, other)| one.abs_diff(other))
                            .max()
                            .unwrap();
                        if difference > 1 {
                            differ += 1;
                            if where_differ.len() < 8 {
                                where_differ
                                    .push(format!("({column}, {row}) {drawn:?} {painted:?}"));
                            }
                        }
                        most = most.max(difference);
                    }
                }
                // a view with too little face would check nothing
                let share = judged as f64 / (width * height) as f64;
                if share < 0.02 {
                    failures.push(format!(
                        "view {index} ({}): only {:.1}% of the picture is face",
                        scenario.name,
                        share * 100.0
                    ));
                }
                if differ > 0 {
                    failures.push(format!(
                        "view {index} ({}): {differ} of {judged} pixels of the face follow the drawing, by up to {most}, \
                         at {}",
                        scenario.name,
                        where_differ.join(", ")
                    ));
                }
            }
            show.set_debug(DebugView::Off);
            assert!(failures.is_empty(), "\n{}\n", failures.join("\n"));
        }
    }
}
