//! `atrium-cli` as a program: its output, its exit codes, and the files it
//! writes. Every test runs the real binary from the repository root, where
//! the scenes' paths resolve.

mod goldens;
mod mcp;

use std::path::PathBuf;
use std::process::{Command, Output};

use serde_json::{json, Value};

/// Run `atrium-cli` with `arguments`.
fn atrium_cli(arguments: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_atrium-cli"))
        .args(arguments)
        .current_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/../.."))
        .output()
        .expect("atrium-cli runs")
}

/// What `output` wrote to the standard output, one JSON value per line.
fn lines(output: &Output) -> Vec<Value> {
    String::from_utf8_lossy(&output.stdout)
        .lines()
        .map(|line| serde_json::from_str(line).unwrap_or_else(|error| panic!("{line}: {error}")))
        .collect()
}

fn code(output: &Output) -> i32 {
    output.status.code().expect("it exited")
}

/// A path in the temporary directory that belongs to this test run.
fn scratch(name: &str) -> PathBuf {
    std::env::temp_dir().join(format!("atrium-cli-test-{}-{name}", std::process::id()))
}

#[test]
fn commands_lists_every_command_and_query_id() {
    let listed = atrium_cli(&["commands", "--json"]);
    assert_eq!(code(&listed), 0);
    let listed = lines(&listed).remove(0);
    let ids = |key: &str| -> Vec<String> {
        listed[key]
            .as_array()
            .expect("a list")
            .iter()
            .map(|entry| entry["id"].as_str().expect("an id").to_owned())
            .collect()
    };
    let known_commands: Vec<String> = atrium_session::list_commands()
        .into_iter()
        .map(|command| command.id)
        .collect();
    let known_queries: Vec<String> = atrium_session::list_queries()
        .into_iter()
        .map(|query| query.id)
        .collect();
    assert_eq!(ids("commands"), known_commands);
    assert_eq!(ids("queries"), known_queries);
    assert!(known_commands.len() > 50 && known_queries.len() >= 18);

    // The text lists the same ids, each with its line of documentation.
    let text = atrium_cli(&["commands"]);
    let text = String::from_utf8_lossy(&text.stdout);
    for id in known_commands.iter().chain(&known_queries) {
        assert!(text.contains(id.as_str()), "`{id}` is not listed");
    }

    // A filter keeps what it matches.
    let transport = atrium_cli(&["commands", "transport"]);
    let transport = String::from_utf8_lossy(&transport.stdout).into_owned();
    assert!(transport.contains("transport.seek") && transport.contains("transport.planned"));
    assert!(!transport.contains("sound.level"));
}

#[test]
fn describe_gives_the_schema_of_the_parameters_and_an_example() {
    let described = atrium_cli(&["describe", "sound.level", "--json"]);
    assert_eq!(code(&described), 0);
    let described = lines(&described).remove(0);
    assert_eq!(described["id"], "sound.level");
    assert_eq!(described["kind"], "edit");
    let properties = &described["parameters"]["properties"];
    assert!(properties["sound"].is_object() && properties["level_db"].is_object());
    assert_eq!(
        described["example"]["command"], "sound.level",
        "{described}"
    );

    // In words, for a person.
    let text = atrium_cli(&["describe", "sound.level"]);
    let text = String::from_utf8_lossy(&text.stdout).into_owned();
    assert!(text.contains("level_db") && text.contains("--cmd 'sound.level="));

    // A query, and what is neither.
    let query = atrium_cli(&["describe", "transport.planned", "--json"]);
    assert_eq!(
        lines(&query)[0]["parameters"]["required"],
        json!(["seconds"])
    );
    assert_eq!(code(&atrium_cli(&["describe", "sound.levl"])), 2);
}

#[test]
fn a_command_changes_the_scene_and_a_query_reads_it() {
    let run = atrium_cli(&[
        "run",
        "scenes/frog.yaml",
        "--cmd",
        r#"sound.level={"sound":"frogs","level_db":50}"#,
        "--query",
        "scene.describe",
    ]);
    assert_eq!(code(&run), 0, "{}", String::from_utf8_lossy(&run.stderr));
    let answers = lines(&run);
    assert_eq!(answers.len(), 2);
    assert_eq!(answers[0]["changed"], true);
    assert_eq!(answers[0]["step"], "Sound level · Frogs");
    let frogs = answers[1]["sources"]
        .as_array()
        .expect("sounds")
        .iter()
        .find(|sound| sound["id"] == "frogs")
        .expect("the frogs");
    assert_eq!(frogs["spl"], 50.0);
}

#[test]
fn a_script_moves_time_and_a_render_has_what_was_advanced() {
    let script = scratch("script.jsonl");
    let wav = scratch("script.wav");
    std::fs::write(
        &script,
        concat!(
            "{\"advance\": 0.5}\n",
            "{\"command\": \"sound.level\", \"params\": {\"sound\": \"frogs\", \"level_db\": 40}}\n",
            "{\"query\": \"edit.history\", \"params\": {\"document\": \"scene\"}}\n",
            "{\"advance\": 0.25}\n",
        ),
    )
    .expect("a script");
    let run = atrium_cli(&[
        "run",
        "scenes/frog.yaml",
        "--script",
        script.to_str().expect("utf-8"),
        "--seconds",
        "0.25",
        "--render",
        wav.to_str().expect("utf-8"),
    ]);
    assert_eq!(code(&run), 0, "{}", String::from_utf8_lossy(&run.stderr));
    let answers = lines(&run);
    assert_eq!(
        answers.len(),
        2,
        "an outcome and an answer; time says nothing"
    );
    assert_eq!(answers[1]["undoable"], json!(["Sound level · Frogs"]));

    // 0.5 + 0.25 + 0.25 seconds at the default 48 kHz, on two channels.
    let sidecar: Value = serde_json::from_str(
        &std::fs::read_to_string(wav.with_extension("json")).expect("a sidecar"),
    )
    .expect("JSON");
    assert_eq!(sidecar["frames"], 48_000);
    assert_eq!(sidecar["seconds"], 1.0);
    assert_eq!(sidecar["channels"], json!(["L", "R"]));
    let size = std::fs::metadata(&wav).expect("a WAV").len();
    assert!(
        size >= 48_000 * 2 * 4,
        "{size} bytes hold a second of f32 stereo"
    );
    let _ = std::fs::remove_file(&script);
    let _ = std::fs::remove_file(&wav);
    let _ = std::fs::remove_file(wav.with_extension("json"));
}

#[test]
fn a_scene_is_saved_after_the_steps() {
    let saved = scratch("saved.yaml");
    let run = atrium_cli(&[
        "run",
        "scenes/frog.yaml",
        "--cmd",
        r#"sound.level={"sound":"frogs","level_db":47}"#,
        "--save",
        saved.to_str().expect("utf-8"),
    ]);
    assert_eq!(code(&run), 0, "{}", String::from_utf8_lossy(&run.stderr));
    assert_eq!(lines(&run).len(), 2, "the level, and the save");
    let written = std::fs::read_to_string(&saved).expect("the saved scene");
    assert!(written.contains("47"), "{written}");
    let _ = std::fs::remove_file(&saved);
}

#[test]
fn a_refused_command_stops_the_run_at_its_step_with_exit_1() {
    let run = atrium_cli(&[
        "run",
        "scenes/frog.yaml",
        "--cmd",
        r#"sound.level={"sound":"frogs","level_db":50}"#,
        "--cmd",
        r#"sound.level={"sound":"no-such-sound","level_db":50}"#,
        "--query",
        "scene.describe",
    ]);
    assert_eq!(code(&run), 1);
    let answers = lines(&run);
    assert_eq!(answers.len(), 2, "the first step's answer, then the error");
    assert_eq!(answers[0]["changed"], true);
    assert_eq!(answers[1]["step"], 2);
    assert!(
        answers[1]["error"]
            .as_str()
            .expect("words")
            .contains("no-such-sound"),
        "{}",
        answers[1]
    );
}

#[test]
fn what_cannot_be_read_is_a_usage_error_and_takes_no_step() {
    // Nothing runs: the first step is good, and would have changed the scene.
    let run = atrium_cli(&[
        "run",
        "scenes/frog.yaml",
        "--cmd",
        r#"sound.level={"sound":"frogs","level_db":50}"#,
        "--cmd",
        "no.such.command",
    ]);
    assert_eq!(code(&run), 2);
    let answers = lines(&run);
    assert_eq!(answers.len(), 1, "only the error");
    assert_eq!(answers[0]["step"], 2);

    for usage in [
        &["run"][..],
        &["run", "scenes/frog.yaml", "--loud"],
        &["run", "scenes/frog.yaml", "--seconds", "soon"],
        &["run", "scenes/frog.yaml", "--render"],
        &["run", "scenes/frog.yaml", "--analyse", "--seconds", "1"],
        &["describe"],
        &["frobnicate"],
        &[],
    ] {
        let output = atrium_cli(usage);
        assert_eq!(code(&output), 2, "{usage:?}");
        assert!(!output.stderr.is_empty(), "{usage:?} says why");
    }
    for help in [&["--help"][..], &["run", "--help"], &["analyse", "--help"]] {
        let output = atrium_cli(help);
        assert_eq!(code(&output), 0, "{help:?}");
        assert!(String::from_utf8_lossy(&output.stdout).contains("usage: atrium-cli"));
    }
}

#[test]
fn a_scene_that_is_not_there_is_a_failure_before_the_steps() {
    let run = atrium_cli(&[
        "run",
        "scenes/no-such-scene.yaml",
        "--query",
        "scene.unsaved",
    ]);
    assert_eq!(code(&run), 1);
    let answers = lines(&run);
    assert_eq!(answers.len(), 1);
    assert!(answers[0].get("step").is_none() && answers[0]["error"].is_string());
}

#[test]
fn a_turning_head_is_a_command_the_run_sends_before_every_block() {
    // The same render, the head turned by hand at the start and by --turn:
    // the files differ, and the turn is a command like any other.
    let still = scratch("still.wav");
    let turning = scratch("turning.wav");
    for (wav, extra) in [(&still, &[][..]), (&turning, &["--turn", "90"][..])] {
        let mut arguments = vec![
            "run",
            "scenes/default.yaml",
            "--headphones",
            "--seconds",
            "2",
            "--render",
            wav.to_str().expect("utf-8"),
        ];
        arguments.extend_from_slice(extra);
        let run = atrium_cli(&arguments);
        assert_eq!(code(&run), 0, "{}", String::from_utf8_lossy(&run.stderr));
    }
    let (still_bytes, turning_bytes) = (
        std::fs::read(&still).expect("a WAV"),
        std::fs::read(&turning).expect("a WAV"),
    );
    assert_eq!(still_bytes.len(), turning_bytes.len());
    assert_ne!(
        still_bytes, turning_bytes,
        "a turned head hears another render"
    );
    for wav in [&still, &turning] {
        let _ = std::fs::remove_file(wav);
        let _ = std::fs::remove_file(wav.with_extension("json"));
    }

    let head = atrium_cli(&[
        "run",
        "scenes/frog.yaml",
        "--cmd",
        r#"listener.head={"yaw_degrees":30}"#,
    ]);
    assert_eq!(code(&head), 0);
    assert_eq!(
        lines(&head)[0]["changed"],
        false,
        "a head turn is not in the scene"
    );
}
