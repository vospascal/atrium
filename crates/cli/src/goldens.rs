//! `atrium-cli goldens`: no sound in Atrium changes without someone noticing.
//!
//! A golden is a file in `goldens/`: how a scene is rendered, the hash of the
//! samples, and the analyser's key numbers. The check renders each again the
//! way `atrium-cli run … --render` does (`run::session::render`) and compares
//! (`compare`, which has no render and no file in it). The rule is
//! tangency-labs/solidcore's and fieldcraft's: a golden proves a result
//! unchanged, not correct, and a change that moves one is blessed on purpose,
//! with its reason. `goldens/README.md` and `crates/cli/README.md` are the
//! design record.
//!
//! - `arguments`: the command line
//! - `file`: a golden on disk, the list of them
//! - `item`: one golden's render, hashed and measured
//! - `measure`: the numbers kept from the report, and their tolerances
//! - `compare`: the decision
//! - `output`: what is printed, and the JSON
//! - `sha256`, `date`: the hash and the date, written here to need no crate

mod arguments;
mod compare;
mod date;
mod file;
mod item;
mod measure;
mod output;
mod sha256;

use std::path::Path;
use std::time::Instant;

use atrium::offline::Provenance;

use arguments::{parse, Action, Add, USAGE};
use compare::{compare, Measured};
use file::{Blessed, Golden, Made, Recorded, GOLDEN_VERSION};
use item::render_and_measure;
use output::{item_text, json_document, summary_text, Item, Tally};

/// `atrium-cli goldens`: the arguments after the subcommand. The exit code.
pub fn main(arguments: &[String]) -> i32 {
    if arguments
        .iter()
        .any(|argument| argument == "--help" || argument == "-h")
    {
        print!("{USAGE}");
        return 0;
    }
    let arguments = match parse(arguments) {
        Ok(arguments) => arguments,
        Err(message) => {
            eprintln!("atrium-cli goldens: {message}\n\n{USAGE}");
            return 2;
        }
    };
    let directory = arguments.directory.as_path();
    let result = match arguments.action {
        Action::Check { names, json } => return check(directory, names, json),
        Action::Add(add) => record(directory, &add),
        Action::Bless { name, reason } => bless(directory, name.as_deref(), &reason),
        Action::Remove(name) => {
            file::remove(directory, &name).map(|path| println!("Removed {}", path.display()))
        }
    };
    match result {
        Ok(()) => 0,
        Err(error) => {
            eprintln!("atrium-cli goldens: {error}");
            1
        }
    }
}

/// Render and compare the goldens named, or all of them, saying each as it is
/// done. 1 if one changed or failed.
fn check(directory: &Path, names: Vec<String>, json: bool) -> i32 {
    let names = if names.is_empty() {
        match file::list(directory) {
            Ok(names) => names,
            Err(error) => {
                eprintln!("atrium-cli goldens: {error}");
                return 1;
            }
        }
    } else {
        names
    };
    if names.is_empty() {
        eprintln!(
            "atrium-cli goldens: no goldens in {}: a check of nothing is not a pass \
             (`atrium-cli goldens --add <scene.yaml> --reason \"…\"` records one)",
            directory.display()
        );
        return 1;
    }
    let name_width = names.iter().map(String::len).max().unwrap_or(0);
    let started = Instant::now();
    let mut items = Vec::new();
    let mut tally = Tally::default();
    for name in names {
        let item = check_one(directory, &name);
        tally.add(&item);
        if !json {
            print!("{}", item_text(&item, name_width));
        }
        items.push(item);
    }
    let elapsed_seconds = started.elapsed().as_secs_f64();
    if json {
        println!("{}", json_document(&items, &tally, elapsed_seconds));
    } else {
        print!("{}", summary_text(&tally, elapsed_seconds));
    }
    i32::from(!tally.is_clean())
}

/// One golden rendered again and compared.
fn check_one(directory: &Path, name: &str) -> Item {
    let started = Instant::now();
    let mut item = Item {
        name: name.to_owned(),
        made: None,
        recorded_on: None,
        outcome: Err(String::new()),
        elapsed_seconds: 0.0,
    };
    item.outcome = file::read(directory, name).and_then(|golden| {
        item.made = Some(describe(&golden.made));
        item.recorded_on = Some(golden.blessed.platform.clone());
        let measured = render_and_measure(&golden.made)?;
        Ok(compare(&golden, &measured))
    });
    item.elapsed_seconds = started.elapsed().as_secs_f64();
    item
}

/// `30 s headphones`: what a golden's line says of how it is made.
fn describe(made: &Made) -> String {
    format!("{} s {}", made.seconds, made.output)
}

/// `--add`: render a scene and record it as a new golden.
fn record(directory: &Path, add: &Add) -> Result<(), String> {
    if Path::new(&add.scene).is_absolute() {
        return Err(format!(
            "{}: give the scene from the repository root (scenes/…), so the golden \
             means the same on every machine",
            add.scene
        ));
    }
    if file::path_of(directory, &add.name).exists() {
        return Err(format!(
            "{} already exists: `--bless {} --reason \"…\"` records it again",
            file::path_of(directory, &add.name).display(),
            add.name
        ));
    }
    let provenance =
        Provenance::of(&add.scene).map_err(|error| format!("{}: {error}", add.scene))?;
    let mut made = Made {
        scene: add.scene.clone(),
        output: add.output.clone(),
        seed: 0,
        seconds: add.seconds,
        sample_rate: 48_000,
        block_frames: 512,
        start_seconds: add.start_seconds,
        weather_speed: add.weather_speed,
    };
    let measured = render_and_measure(&made)?;
    made.seed = measured.seed;
    let golden = golden_of(made, measured, &provenance, &add.reason);
    let path = file::write(directory, &add.name, &golden)?;
    println!(
        "Recorded {} ({}, {} numbers, samples {})",
        path.display(),
        describe(&golden.made),
        golden.numbers.len(),
        &golden.samples.sha256[..12]
    );
    Ok(())
}

/// `--bless`: render the golden `name` (or all) again and record what it is
/// now, keeping how it is made. Every render is made before any file is
/// written, so a scene that no longer builds leaves them all as they were.
fn bless(directory: &Path, name: Option<&str>, reason: &str) -> Result<(), String> {
    let names = match name {
        Some(name) => vec![name.to_owned()],
        None => file::list(directory)?,
    };
    if names.is_empty() {
        return Err(format!("no goldens in {} to bless", directory.display()));
    }
    let mut blessed = Vec::new();
    for name in names {
        let golden = file::read(directory, &name)?;
        let provenance = Provenance::of(&golden.made.scene)
            .map_err(|error| format!("{name}: {}: {error}", golden.made.scene))?;
        let measured =
            render_and_measure(&golden.made).map_err(|error| format!("{name}: {error}"))?;
        let comparison = compare(&golden, &measured);
        let moved = comparison.beyond_tolerance().count();
        let was = match comparison.status {
            compare::Status::Identical => "was identical".to_owned(),
            compare::Status::WithinTolerance => "was the same within tolerance".to_owned(),
            compare::Status::Changed => format!("{moved} numbers beyond their tolerance"),
        };
        let mut made = golden.made.clone();
        made.seed = measured.seed;
        blessed.push((name, golden_of(made, measured, &provenance, reason), was));
    }
    for (name, golden, was) in blessed {
        let path = file::write(directory, &name, &golden)?;
        println!("Blessed {} ({was})", path.display());
    }
    Ok(())
}

/// A golden of what was just measured, blessed today for `reason`.
fn golden_of(made: Made, measured: Measured, provenance: &Provenance, reason: &str) -> Golden {
    Golden {
        golden_version: GOLDEN_VERSION,
        made,
        samples: measured.samples,
        blessed: Blessed {
            date: date::today(),
            commit: provenance.commit().map(str::to_owned),
            dirty: provenance.dirty(),
            platform: file::current_platform(),
            reason: reason.to_owned(),
        },
        numbers: measured.numbers.iter().map(Recorded::from).collect(),
    }
}

#[cfg(test)]
mod tests {
    use super::file::tests::{golden, temporary_directory};
    use super::*;

    #[test]
    fn a_golden_that_is_not_there_fails_with_a_message_and_exit_1() {
        let directory = temporary_directory("missing");
        let item = check_one(&directory, "nothere");
        let error = item.outcome.expect_err("there is no such golden");
        assert!(error.contains("no golden called `nothere`"), "{error}");
        assert_eq!(check(&directory, vec!["nothere".into()], true), 1);
        assert_eq!(
            check(&directory, vec![], true),
            1,
            "a check of nothing is not a pass"
        );
        let _ = std::fs::remove_dir_all(&directory);
    }

    /// The golden and the render are the same thing: a golden's hash is the
    /// hash of the samples `run --render` writes for the same options.
    #[test]
    fn a_goldens_samples_are_the_samples_run_render_writes() {
        let directory = temporary_directory("same-as-render");
        let wav = directory.join("render.wav");
        // Scenes name their files from the repository root, where the program
        // runs. No other test of this crate reads the working directory.
        std::env::set_current_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/../.."))
            .expect("the repository root");
        let scene = "scenes/noise-colours-test.yaml";
        let code = crate::run::main(&[
            scene.to_owned(),
            "--headphones".to_owned(),
            "--seconds".to_owned(),
            "2".to_owned(),
            "--render".to_owned(),
            wav.display().to_string(),
        ]);
        assert_eq!(code, 0);
        let written = atrium::audio::decode::decode_channels(&wav).expect("the render's WAV");

        let made = Made {
            scene: scene.to_owned(),
            output: "headphones".to_owned(),
            seed: 1,
            seconds: 2.0,
            sample_rate: 48_000,
            block_frames: 512,
            start_seconds: 0.0,
            weather_speed: 1.0,
        };
        let measured = render_and_measure(&made).expect("rendered");
        assert_eq!(
            measured.samples.sha256,
            sha256::hash_samples(&written.interleaved)
        );
        assert_eq!(measured.samples.channels, written.channels);
        assert_eq!(
            measured.samples.frames * written.channels,
            written.interleaved.len()
        );
        let _ = std::fs::remove_dir_all(&directory);
    }

    #[test]
    fn a_scene_that_no_longer_builds_fails_the_check() {
        let directory = temporary_directory("unbuildable");
        let scene = directory.join("broken.yaml");
        std::fs::write(&scene, "sounds: [this is not a scene").expect("a scene");
        let mut broken = golden();
        broken.made.scene = scene.display().to_string();
        file::write(&directory, "broken", &broken).expect("written");
        let mut gone = golden();
        gone.made.scene = directory.join("deleted.yaml").display().to_string();
        file::write(&directory, "deleted", &gone).expect("written");

        for name in ["broken", "deleted"] {
            let item = check_one(&directory, name);
            assert!(item.outcome.is_err(), "{name}");
        }
        assert_eq!(check(&directory, vec![], true), 1);
        // Blessing renders first and writes after, so nothing is touched.
        let before = std::fs::read_to_string(file::path_of(&directory, "broken")).expect("a file");
        assert!(bless(&directory, None, "tuned").is_err());
        let after = std::fs::read_to_string(file::path_of(&directory, "broken")).expect("a file");
        assert_eq!(before, after);
        let _ = std::fs::remove_dir_all(&directory);
    }

    #[test]
    fn add_refuses_an_existing_name_a_scene_with_a_path_from_elsewhere_and_a_missing_scene() {
        let directory = temporary_directory("add");
        file::write(&directory, "frog", &golden()).expect("written");
        let add = |scene: &str, name: &str| Add {
            scene: scene.into(),
            output: "headphones".into(),
            seconds: 5.0,
            start_seconds: 0.0,
            weather_speed: 1.0,
            name: name.into(),
            reason: "test".into(),
        };
        let exists = record(&directory, &add("scenes/frog.yaml", "frog")).expect_err("exists");
        assert!(
            exists.contains("already exists") && exists.contains("--bless"),
            "{exists}"
        );
        let absolute =
            record(&directory, &add("/scenes/frog.yaml", "other")).expect_err("absolute");
        assert!(absolute.contains("repository root"), "{absolute}");
        assert!(record(&directory, &add("scenes/nothing.yaml", "other")).is_err());
        assert_eq!(file::list(&directory).expect("lists"), ["frog"]);
        let _ = std::fs::remove_dir_all(&directory);
    }
}
