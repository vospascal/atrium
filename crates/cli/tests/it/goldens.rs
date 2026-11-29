//! `atrium-cli goldens` as a program: the check of the short golden kept in
//! the repository, and a golden's life in a directory of its own, from
//! `--add` through a change to `--bless` and `--remove`.

use serde_json::{json, Value};

use super::{atrium_cli, code, lines, scratch};

/// What the program wrote to the standard output as text.
fn text(output: &std::process::Output) -> String {
    String::from_utf8_lossy(&output.stdout).into_owned()
}

/// The short golden in `goldens/` is the mechanism guarded in every run: it
/// renders again, and must be the golden's sound. On the platform that
/// recorded it that is `identical`; on another, the numbers decide.
#[test]
fn the_short_golden_in_the_repository_is_still_the_sound() {
    let checked = atrium_cli(&["goldens", "meadow-birds-5s", "--json"]);
    let document = lines(&checked).remove(0);
    assert_eq!(
        code(&checked),
        0,
        "the sound of scenes/meadow-birds.yaml moved: {document}"
    );
    let status = document["goldens"][0]["status"].as_str().expect("a status");
    assert!(
        ["identical", "same_within_tolerance"].contains(&status),
        "{status}"
    );
    assert_eq!(document["summary"]["passed"], true);
    assert_eq!(document["summary"]["total"], 1);

    // In words, for a person: one line for the golden and the summary.
    let in_words = atrium_cli(&["goldens", "meadow-birds-5s"]);
    assert_eq!(code(&in_words), 0);
    let words = text(&in_words);
    assert!(
        words.starts_with("meadow-birds-5s  5 s headphones"),
        "{words}"
    );
    assert!(words.contains("1 golden: 1 identical") || words.contains("same within tolerance"));
}

#[test]
fn a_golden_is_added_checked_found_changed_blessed_and_removed() {
    let directory = scratch("goldens");
    let directory_text = directory.to_str().expect("utf-8").to_owned();
    let _ = std::fs::remove_dir_all(&directory);
    let goldens = |arguments: &[&str]| {
        let mut all = vec!["goldens"];
        all.extend_from_slice(arguments);
        all.extend(["--directory", &directory_text]);
        atrium_cli(&all)
    };

    // A reason is required: a usage error, and nothing written.
    let refused = goldens(&["--add", "scenes/soft-wind-only.yaml"]);
    assert_eq!(code(&refused), 2);
    assert!(!directory.exists());

    // Recorded: the file says how it is made, and why.
    let added = goldens(&[
        "--add",
        "scenes/soft-wind-only.yaml",
        "--headphones",
        "--seconds",
        "2",
        "--name",
        "quick",
        "--reason",
        "a test",
    ]);
    assert_eq!(
        code(&added),
        0,
        "{}",
        String::from_utf8_lossy(&added.stderr)
    );
    let path = directory.join("quick.json");
    let recorded: Value =
        serde_json::from_str(&std::fs::read_to_string(&path).expect("the golden")).expect("JSON");
    assert_eq!(recorded["made"]["scene"], "scenes/soft-wind-only.yaml");
    assert_eq!(recorded["made"]["output"], "headphones");
    assert_eq!(recorded["made"]["seconds"], 2.0);
    assert_eq!(recorded["samples"]["channels"], 2);
    assert_eq!(recorded["samples"]["frames"], 96_000);
    assert_eq!(
        recorded["samples"]["sha256"].as_str().map(str::len),
        Some(64)
    );
    assert_eq!(recorded["blessed"]["reason"], "a test");
    let names: Vec<&str> = recorded["numbers"]
        .as_array()
        .expect("numbers")
        .iter()
        .map(|number| number["name"].as_str().expect("a name"))
        .collect();
    for kept in [
        "loudness band 1 from 0 Hz",
        "loudness mean",
        "sharpness",
        "roughness",
        "LAeq",
        "third octave 1000 Hz",
        "centroid",
        "onsets per minute",
        "struck notes per minute",
        "noise swells",
    ] {
        assert!(names.contains(&kept), "{kept} is not kept: {names:?}");
    }

    // Again, and nothing moved. It is already there, so adding it again is refused.
    let checked = goldens(&[]);
    assert_eq!(code(&checked), 0);
    assert!(text(&checked).contains("identical"), "{}", text(&checked));
    let again = goldens(&[
        "--add",
        "scenes/soft-wind-only.yaml",
        "--headphones",
        "--seconds",
        "2",
        "--name",
        "quick",
        "--reason",
        "a test",
    ]);
    assert_eq!(code(&again), 1);

    // The sound moved: another hash, LAeq 1 dB up.
    let mut moved = recorded.clone();
    moved["samples"]["sha256"] = json!("0".repeat(64));
    let laeq = moved["numbers"]
        .as_array_mut()
        .expect("numbers")
        .iter_mut()
        .find(|number| number["name"] == "LAeq")
        .expect("LAeq");
    laeq["value"] = json!(laeq["value"].as_f64().expect("a number") - 1.0);
    std::fs::write(&path, serde_json::to_string_pretty(&moved).expect("JSON")).expect("written");
    let changed = goldens(&[]);
    assert_eq!(code(&changed), 1, "{}", text(&changed));
    let words = text(&changed);
    assert!(words.contains("changed"), "{words}");
    assert!(words.contains("LAeq") && words.contains("+1"), "{words}");
    assert!(
        words.contains("1 golden: 0 identical, 1 changed"),
        "{words}"
    );
    let json_result = lines(&goldens(&["--json"])).remove(0);
    assert_eq!(json_result["goldens"][0]["status"], "changed");
    assert_eq!(json_result["summary"]["passed"], false);

    // Blessed on purpose, with its reason, and it is the sound again.
    let blessed = goldens(&[
        "--bless",
        "quick",
        "--reason",
        "the wind was meant to change",
    ]);
    assert_eq!(
        code(&blessed),
        0,
        "{}",
        String::from_utf8_lossy(&blessed.stderr)
    );
    let after: Value =
        serde_json::from_str(&std::fs::read_to_string(&path).expect("the golden")).expect("JSON");
    assert_eq!(after["samples"], recorded["samples"]);
    assert_eq!(after["blessed"]["reason"], "the wind was meant to change");
    assert_eq!(code(&goldens(&[])), 0);

    // A named golden that is not there fails, and a removed one is gone.
    assert_eq!(code(&goldens(&["nothere"])), 1);
    assert_eq!(code(&goldens(&["--remove", "quick"])), 0);
    assert!(!path.exists());
    assert_eq!(code(&goldens(&[])), 1, "a check of nothing is not a pass");
    let _ = std::fs::remove_dir_all(&directory);
}
