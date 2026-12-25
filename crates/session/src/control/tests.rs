//! What needs the server's own limits shortened, or its insides: a request
//! that never returns, and a capture of a scene that plays nothing.

use std::io::{BufRead, BufReader, Write};
use std::net::TcpStream;
use std::sync::Arc;
use std::time::Duration;

use serde_json::{json, Value};

use super::roots::Roots;
use super::{ControlServer, Limits};
use crate::engine::test_support::{play_for, run, stepped};
use crate::engine::Engine;
use crate::ui_control::{UiControl, UiError};
use crate::Command;

/// A server with a request time of a fifth of a second.
fn impatient(engine: &Arc<Engine>) -> ControlServer {
    let limits = Limits {
        request: Duration::from_millis(200),
        ..Limits::STANDARD
    };
    ControlServer::start(engine, 0, Roots::new(None, None).expect("roots"), limits)
        .expect("the server starts")
}

fn ask(stream: &mut TcpStream, request: Value) -> Value {
    writeln!(stream, "{request}").expect("written");
    let mut line = String::new();
    BufReader::new(stream.try_clone().expect("a handle"))
        .read_line(&mut line)
        .expect("a reply");
    serde_json::from_str(&line).expect("JSON")
}

/// A handler that takes longer than a request may.
struct Slow;

impl UiControl for Slow {
    fn handle(&self, _method: String, _params: String) -> Result<String, UiError> {
        std::thread::sleep(Duration::from_millis(900));
        Ok("{}".into())
    }
}

/// A request unanswered in time is answered `timeout`, and the connection
/// goes on: the next request is read and answered.
#[test]
fn a_request_that_takes_too_long_is_answered_timeout() {
    let engine = stepped("scenes/frog.yaml");
    engine.set_ui_control(Some(Arc::new(Slow)));
    let server = impatient(&engine);
    let mut stream = TcpStream::connect(("127.0.0.1", server.port())).expect("connects");

    let started = std::time::Instant::now();
    let reply = ask(&mut stream, json!({"id": 1, "method": "ui.inspect"}));
    assert_eq!(reply, json!({"id": 1, "ok": false, "error": "timeout"}));
    assert!(
        started.elapsed() < Duration::from_millis(800),
        "it did not wait for the handler"
    );

    let next = ask(
        &mut stream,
        json!({"id": 2, "method": "engine.query", "params": {"query": {"query": "transport.paused"}}}),
    );
    assert_eq!(next["ok"], json!(true), "{next}");
}

/// A scene that is paused plays nothing the tap carries, so a capture of it
/// says so instead of waiting or writing an empty file.
#[test]
fn a_capture_of_a_paused_scene_says_nothing_was_played() {
    let engine = stepped("scenes/soft-wind-only.yaml");
    run(&engine, Command::TransportPause { paused: true });
    // Past the fade out.
    play_for(&engine, 1.0);
    let server = impatient(&engine);
    let mut stream = TcpStream::connect(("127.0.0.1", server.port())).expect("connects");
    let reply = ask(
        &mut stream,
        json!({"id": 1, "method": "capture", "params": {"seconds": 0.5}}),
    );
    assert_eq!(reply["ok"], json!(false), "{reply}");
    assert!(
        reply["error"].as_str().expect("words").contains("paused"),
        "{reply}"
    );
    // And the recording is not left running: a second capture is not refused
    // as already running.
    run(&engine, Command::TransportPause { paused: false });
    let again = ask(
        &mut stream,
        json!({"id": 2, "method": "capture", "params": {"seconds": 0.2}}),
    );
    assert_eq!(again["ok"], json!(true), "{again}");
}

/// The levels of a capture are the engine's own, whatever the master volume:
/// the file holds the output as played, so the calibration is corrected by
/// the volume and a quieter session reads as loud as a louder one.
#[test]
fn a_capture_is_calibrated_for_the_master_volume() {
    let capture_at = |volume: f32| {
        let engine = stepped("scenes/soft-wind-only.yaml");
        run(&engine, Command::OutputVolume { volume });
        let server = impatient(&engine);
        let mut stream = TcpStream::connect(("127.0.0.1", server.port())).expect("connects");
        let reply = ask(
            &mut stream,
            json!({"id": 1, "method": "capture", "params": {"seconds": 1.0}}),
        );
        assert_eq!(reply["ok"], json!(true), "{reply}");
        let result = &reply["result"];
        let peak = result["levels"][0]["peak"].as_f64().expect("a peak");
        (
            peak,
            result["full_scale_db_spl"].as_f64().expect("a calibration"),
        )
    };
    let (loud_peak, loud_scale) = capture_at(1.0);
    let (quiet_peak, quiet_scale) = capture_at(0.25);
    assert!(loud_peak > 0.0);
    assert!(
        (quiet_peak / loud_peak - 0.25).abs() < 0.02,
        "{quiet_peak} {loud_peak}"
    );
    let expected = 20.0 * 4f64.log10();
    assert!(
        (quiet_scale - loud_scale - expected).abs() < 1e-9,
        "{quiet_scale} {loud_scale}"
    );
}

/// A request made with `Engine::request` is answered as a client of the
/// channel would be: the same answer, the same refusal of a file outside the
/// roots, the same reply to a method that is not one. A failed script keeps
/// its `step` and `results` in the failure.
#[test]
fn a_request_without_a_socket_is_answered_as_on_the_channel() {
    let engine = stepped("scenes/frog.yaml");
    let roots = Roots::new(None, None).expect("roots");
    let answered = engine
        .request(
            &roots,
            "engine.query",
            json!({"query": {"query": "transport.paused"}}),
        )
        .expect("answered");
    assert_eq!(answered, json!(false));

    let outside = engine
        .request(
            &roots,
            "engine.execute",
            json!({"command": {"command": "scene.save", "params": {"path": "/etc/atrium.yaml", "title": ""}}}),
        )
        .expect_err("outside the write root");
    assert!(outside.message.contains("write root"), "{outside}");

    let unknown = engine
        .request(&roots, "no.such", Value::Null)
        .expect_err("not a method");
    assert!(unknown.message.contains("no method `no.such`"), "{unknown}");

    let failed = engine
        .request(
            &roots,
            "engine.script",
            json!({"steps": [{"query": "transport.paused"}, {"advance": 0.01}, {"command": "sound.level", "params": {"sound": "nobody", "level_db": 40}}]}),
        )
        .expect_err("a sound that is not there");
    assert_eq!(failed.extra["step"], json!(3));
    assert_eq!(failed.extra["results"].as_array().map(Vec::len), Some(2));
}

/// `engine.check` and the `command.check` query answer whether a command can
/// run and why not, with the reason `engine.execute` of it gives, and a file
/// outside the roots is disabled as it is refused; nothing is run.
#[test]
fn a_check_over_the_channel_gives_the_reason_execute_gives() {
    let engine = stepped("scenes/frog.yaml");
    let roots = Roots::new(None, None).expect("roots");
    let unknown = json!({"command": "sound.level", "params": {"sound": "nobody", "level_db": 40}});

    let checked = engine
        .request(&roots, "engine.check", json!({"command": unknown}))
        .expect("answered");
    let refused = engine
        .request(&roots, "engine.execute", json!({"command": unknown}))
        .expect_err("a sound that is not there");
    assert_eq!(checked["enabled"], json!(false));
    assert_eq!(checked["reason"], json!(refused.message));

    let by_query = engine
        .request(
            &roots,
            "engine.query",
            json!({"query": {"query": "command.check", "params": {"command": unknown}}}),
        )
        .expect("answered");
    assert_eq!(by_query, checked, "the query is the same answer");

    let runs = engine
        .request(
            &roots,
            "engine.check",
            json!({"command": {"command": "sound.level", "params": {"sound": "frogs", "level_db": 40}}}),
        )
        .expect("answered");
    assert_eq!(runs, json!({"enabled": true, "reason": null}));
    assert!(
        engine.history(crate::Document::Scene).undoable.is_empty(),
        "checking ran nothing"
    );

    let outside = engine
        .request(
            &roots,
            "engine.check",
            json!({"command": {"command": "scene.save", "params": {"path": "/etc/atrium.yaml", "title": ""}}}),
        )
        .expect("answered");
    assert_eq!(outside["enabled"], json!(false));
    assert!(
        outside["reason"]
            .as_str()
            .is_some_and(|reason| reason.contains("write root")),
        "{outside}"
    );
}

/// The file says what it was played on, which is the listener's setup and not the scene file's speakers, and a 5.1
/// has its six channels in the file's order.
#[test]
fn a_capture_says_the_output_of_the_listeners_setup() {
    let engine = stepped("scenes/soft-wind-only.yaml");
    let folder = std::env::temp_dir().join(format!("atrium-capture-output-{}", std::process::id()));
    std::fs::create_dir_all(&folder).expect("a folder");
    let roots = Roots::new(None, Some(folder.to_string_lossy().into_owned())).expect("roots");
    let surround = crate::setup_for_speakers(
        "room".into(),
        crate::OutputMode::Surround51,
        crate::LIVING_ROOM,
    );
    let cases = [
        (
            crate::setup_for_headphones("head".into()),
            "stereo",
            "hrtf",
            json!(["L", "R"]),
        ),
        (
            surround,
            "5.1",
            "vbap",
            json!(["L", "R", "C", "LFE", "Ls", "Rs"]),
        ),
    ];
    for (setup, layout, mode, channels) in cases {
        run(
            &engine,
            Command::OutputListen {
                setup: Some(setup),
                play_on: None,
            },
        );
        let (answer, _) = engine
            .capture_in_steps(&roots, &json!({"seconds": 0.1}), 0.1, &mut || {})
            .expect("captured");
        assert_eq!(answer["channels"], channels);
        let sidecar = std::fs::read_to_string(answer["sidecar"].as_str().expect("a sidecar"));
        let sidecar: Value = serde_json::from_str(&sidecar.expect("it reads")).expect("JSON");
        let said = sidecar.to_string();
        assert!(said.contains(&format!("\"layout\":\"{layout}\"")), "{said}");
        assert!(said.contains(&format!("\"mode\":\"{mode}\"")), "{said}");
    }
    std::fs::remove_dir_all(&folder).expect("removed");
}

/// A capture in steps runs its host before every step, and what the host tells
/// the engine there is in what is captured.
#[test]
fn a_capture_in_steps_hears_what_is_told_on_the_way() {
    let engine = stepped("scenes/soft-wind-only.yaml");
    let roots = Roots::new(None, None).expect("roots");
    let mut steps = 0;
    let (answer, frames) = engine
        .capture_in_steps(&roots, &json!({"seconds": 1.0}), 0.1, &mut || {
            if steps == 5 {
                run(&engine, Command::OutputVolume { volume: 0.0 });
            }
            steps += 1;
        })
        .expect("captured");
    assert_eq!((steps, &answer["seconds"]), (10, &json!(1.0)), "{answer}");
    let loudest = |frames: &[f32]| frames.iter().fold(0.0_f32, |most, one| most.max(one.abs()));
    let (before, after) = frames.split_at(frames.len() / 2);
    let settled = &after[after.len() / 2..];
    assert!(loudest(before) > 0.0);
    assert!(loudest(settled) < 0.01 * loudest(before));
}
