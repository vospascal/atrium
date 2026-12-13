//! The shader bench: shaders are built and judged on small scenes, not on the whole map.
//! See the README's "Shaders and the bench".

pub mod approved;
pub mod command;
pub mod faked;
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
            wind,
            debug,
            passes,
        } => {
            let scenario = chosen(&[scenario])?.remove(0);
            let mut show = show::Show::headless(size.0, size.1)?;
            show.load(&scenario)?;
            show.set_debug(debug);
            // given on the command line the passes are those, and `--dof off --ao off` is off whatever the scenario says
            if let Some(passes) = passes {
                show.set_passes(passes);
            }
            show.picture(
                seconds.unwrap_or(scenario.times[0]),
                wind.unwrap_or(scenario.wind),
            )?
            .write_png(&output)
        }
        Command::Profile { only, size, frames } => {
            let scenarios = chosen(&only)?;
            let mut show = show::Show::headless(size.0, size.1)?;
            let milliseconds = |time: std::time::Duration| time.as_secs_f64() * 1000.0;
            println!(
                "{}x{} pixels, 4 samples each; the median of {frames} frames, each waited for",
                size.0, size.1
            );
            for scenario in &scenarios {
                show.load(scenario)?;
                let (lines, listed, counts) = profile::profile(&mut show, scenario, frames)?;
                let draws = show.draws();
                let passes = profile::pass_times(&mut show.renderer, size, &draws, frames)?;
                println!(
                    "\n{} ({} chunks, {} tufts of which {} as triangles, {} trees in full of which {} with fewer leaves, {} as balls; the draw list made in {:.1} ms): {}",
                    scenario.name,
                    counts.chunks,
                    counts.tufts,
                    counts.tufts_as_triangles,
                    counts.trees_in_full,
                    counts.trees_with_few_leaves,
                    counts.trees_as_balls,
                    milliseconds(listed),
                    profile::says(&lines)
                );
                if !passes.is_empty() {
                    println!("{}", profile::says_passes(&passes));
                }
            }
            Ok(())
        }
        Command::Check { only } => {
            let scenarios = chosen(&only)?;
            let mut show = show::Show::headless(approved::SIZE.0, approved::SIZE.1)?;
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
    }
}
