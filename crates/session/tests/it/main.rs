//! The control channel as a client sees it: JSON lines over a real socket to
//! a stepped session, so no sound device is opened and time moves only when
//! a request advances it.

use std::io::{BufRead, BufReader, Read, Write};
use std::net::{Shutdown, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use atrium::config::SceneConfig;
use atrium_session::{Engine, UiControl, UiError};
use serde_json::{json, Value};

const SAMPLE_RATE: u32 = 48_000;
const BLOCK_FRAMES: usize = 512;

/// A stepped session of `scene` with the control channel on a free port,
/// writing under a folder of its own. Scene paths resolve against the
/// repository root, where tests run.
struct Session {
    engine: Arc<Engine>,
    port: u16,
    write_root: PathBuf,
}

impl Session {
    fn new(scene: &str) -> Self {
        let engine = stepped(scene);
        let write_root = std::env::temp_dir().join(format!(
            "atrium-control-{}-{}",
            std::process::id(),
            scene.replace('/', "-")
        ));
        std::fs::create_dir_all(&write_root).expect("a folder to write in");
        let write_root = write_root.canonicalize().expect("it exists");
        let port = engine
            .clone()
            .start_control(0, None, Some(write_root.to_string_lossy().into_owned()))
            .expect("the control channel starts");
        assert_ne!(port, 0, "a free port was picked");
        Self {
            engine,
            port,
            write_root,
        }
    }

    fn client(&self) -> Client {
        Client::connect(self.port)
    }
}

fn stepped(scene: &str) -> Arc<Engine> {
    std::env::set_current_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/../..")).expect("repository");
    let document = SceneConfig::load(scene).expect("the scene loads");
    Engine::stepped(document, SAMPLE_RATE, BLOCK_FRAMES).expect("it plays")
}

struct Client {
    reader: BufReader<TcpStream>,
    writer: TcpStream,
}

impl Client {
    fn connect(port: u16) -> Self {
        let stream = TcpStream::connect(("127.0.0.1", port)).expect("the channel is listening");
        stream
            .set_read_timeout(Some(Duration::from_secs(120)))
            .expect("timeout");
        Self {
            reader: BufReader::new(stream.try_clone().expect("a second handle")),
            writer: stream,
        }
    }

    fn write(&mut self, text: &str) {
        self.writer.write_all(text.as_bytes()).expect("written");
        self.writer.write_all(b"\n").expect("written");
    }

    fn read(&mut self) -> Value {
        let mut line = String::new();
        self.reader.read_line(&mut line).expect("a reply");
        serde_json::from_str(&line).unwrap_or_else(|error| panic!("`{line}`: {error}"))
    }

    /// Whether the server has closed the connection (no more lines).
    fn closed(&mut self) -> bool {
        let mut rest = Vec::new();
        matches!(self.reader.read_to_end(&mut rest), Ok(_) | Err(_)) && rest.is_empty()
    }

    fn call(&mut self, method: &str, params: Value) -> Value {
        self.write(&json!({"id": 7, "method": method, "params": params}).to_string());
        let reply = self.read();
        assert_eq!(reply["id"], json!(7), "the reply answers the request");
        reply
    }

    /// A call that must succeed: its result.
    fn ok(&mut self, method: &str, params: Value) -> Value {
        let reply = self.call(method, params);
        assert_eq!(reply["ok"], json!(true), "{method}: {reply}");
        reply["result"].clone()
    }
}

fn command(id: &str, params: Value) -> Value {
    json!({"command": id, "params": params})
}

fn first_sound(session: &Session) -> String {
    session.engine.scene().sources[0].id.clone()
}

#[test]
fn execute_changes_a_level_and_query_reads_it_back() {
    let session = Session::new("scenes/frog.yaml");
    let sound = first_sound(&session);
    let mut client = session.client();
    let outcome = client.ok(
        "engine.execute",
        json!({"command": command("sound.level", json!({"sound": sound, "level_db": 51.5}))}),
    );
    assert_eq!(outcome["changed"], json!(true));
    let scene = client.ok(
        "engine.query",
        json!({"query": {"query": "scene.describe"}}),
    );
    assert_eq!(scene["sources"][0]["spl"], json!(51.5));

    // A merged step joins its gesture; a refusal says what to fix.
    let merged = client.ok(
        "engine.execute_merged",
        json!({"command": command("sound.level", json!({"sound": sound, "level_db": 52.0})),
               "gesture": "level:test"}),
    );
    assert_eq!(merged["changed"], json!(true));
    let refused = client.call(
        "engine.execute",
        json!({"command": command("sound.level", json!({"sound": "nobody", "level_db": 52.0}))}),
    );
    assert_eq!(refused["ok"], json!(false));
    assert!(refused["error"].as_str().expect("words").contains("nobody"));

    // The catalog lists commands and queries with their schemas.
    let catalog = client.ok("engine.commands", json!({}));
    assert!(catalog["commands"].as_array().expect("list").len() > 50);
    assert!(catalog["queries"]
        .as_array()
        .expect("list")
        .iter()
        .any(|query| query["id"] == json!("output.device")));
    let unknown = client.call("no.such", json!({}));
    assert_eq!(unknown["ok"], json!(false));
    assert!(unknown["error"]
        .as_str()
        .expect("words")
        .contains("engine.script"));
}

#[test]
fn a_script_stops_at_the_first_refused_step_and_says_which() {
    let session = Session::new("scenes/frog.yaml");
    let sound = first_sound(&session);
    let mut client = session.client();
    let level = |db: f64| command("sound.level", json!({"sound": sound, "level_db": db}));
    let results = client.ok(
        "engine.script",
        json!({"steps": [level(50.0), {"advance": 0.1}, {"query": "scene.describe"}]}),
    );
    let results = results.as_array().expect("a result for each step");
    assert_eq!(results.len(), 3);
    assert_eq!(results[0]["changed"], json!(true));
    assert_eq!(results[1]["frames"], json!(4800));
    assert_eq!(results[2]["sources"][0]["spl"], json!(50.0));

    // The third step is refused (an unknown sound): the first two were done
    // and are reported, the fourth is not taken.
    let stopped = client.call(
        "engine.script",
        json!({"steps": [level(40.0), {"advance": 0.05},
                          command("sound.level", json!({"sound": "nobody", "level_db": 1})),
                          level(30.0)]}),
    );
    assert_eq!(stopped["ok"], json!(false));
    assert_eq!(stopped["step"], json!(3));
    assert_eq!(stopped["results"].as_array().expect("done so far").len(), 2);
    assert_eq!(session.engine.scene().sources[0].spl, 40.0);

    // A step that cannot be read stops everything before the first runs.
    let misread = client.call(
        "engine.script",
        json!({"steps": [level(20.0), {"command": "no.such"}]}),
    );
    assert_eq!(misread["step"], json!(2));
    assert_eq!(session.engine.scene().sources[0].spl, 40.0);
}

#[test]
fn a_line_of_twenty_megabytes_is_refused_and_the_connection_closed() {
    let session = Session::new("scenes/frog.yaml");
    let mut client = session.client();
    // The server stops reading at its limit, so the rest may be refused to
    // the writer; the reply is read all the same.
    let line = vec![b'x'; 20 * 1024 * 1024];
    let _ = client.writer.write_all(&line);
    let _ = client.writer.write_all(b"\n");
    let reply = client.read();
    assert_eq!(reply["ok"], json!(false));
    assert!(reply["error"]
        .as_str()
        .expect("words")
        .contains("longer than"));
    let _ = client.writer.shutdown(Shutdown::Write);
    assert!(client.closed(), "the connection was closed");
    // The session is unharmed.
    session.client().ok(
        "engine.query",
        json!({"query": {"query": "transport.paused"}}),
    );
}

#[test]
fn eight_lines_that_are_not_json_close_the_connection() {
    let session = Session::new("scenes/frog.yaml");
    let mut client = session.client();
    for attempt in 1..=7 {
        client.write("this is not json");
        let reply = client.read();
        assert_eq!(reply["ok"], json!(false), "garbage line {attempt}");
        assert!(reply["error"]
            .as_str()
            .expect("words")
            .starts_with("not JSON"));
    }
    // Real requests in between do not undo the count.
    assert_eq!(
        client.call(
            "engine.query",
            json!({"query": {"query": "transport.paused"}})
        )["ok"],
        json!(true)
    );
    client.write("{{{");
    let last = client.read();
    assert_eq!(last["ok"], json!(false));
    assert!(client.closed(), "the eighth closed it");
}

#[test]
fn a_seventeenth_connection_is_refused() {
    let session = Session::new("scenes/frog.yaml");
    // Each must be seen to be served before the next, so the count is exact.
    let mut held: Vec<Client> = (0..16)
        .map(|_| {
            let mut client = session.client();
            client.ok(
                "engine.query",
                json!({"query": {"query": "transport.paused"}}),
            );
            client
        })
        .collect();
    let mut seventeenth = session.client();
    let reply = seventeenth.read();
    assert_eq!(reply["ok"], json!(false));
    assert!(reply["error"]
        .as_str()
        .expect("words")
        .contains("too many connections"));
    assert!(seventeenth.closed());
    // One going frees a place.
    held.pop();
    std::thread::sleep(Duration::from_millis(300));
    session.client().ok(
        "engine.query",
        json!({"query": {"query": "transport.paused"}}),
    );
}

#[test]
fn ui_requests_without_a_handler_say_no_ui_is_attached() {
    let session = Session::new("scenes/frog.yaml");
    let mut client = session.client();
    let reply = client.call("ui.screenshot", json!({}));
    assert_eq!(reply["ok"], json!(false));
    assert_eq!(reply["error"], json!("no UI is attached"));
}

/// A stand-in for the app: it records what it is asked and answers.
struct RecordingUi {
    asked: Mutex<Vec<(String, Value)>>,
}

impl UiControl for RecordingUi {
    fn handle(&self, method: String, params_json: String) -> Result<String, UiError> {
        let params: Value = serde_json::from_str(&params_json).expect("params are JSON");
        self.asked
            .lock()
            .expect("lock")
            .push((method.clone(), params));
        match method.as_str() {
            "ui.inspect" => Ok(json!({"panels": ["map", "layers"]}).to_string()),
            _ => Err(UiError::Failed {
                reason: format!("{method} is not here"),
            }),
        }
    }
}

#[test]
fn a_handler_the_app_sets_receives_ui_requests() {
    let session = Session::new("scenes/frog.yaml");
    let ui = Arc::new(RecordingUi {
        asked: Mutex::new(Vec::new()),
    });
    session.engine.set_ui_control(Some(ui.clone()));
    let mut client = session.client();
    let inspected = client.ok("ui.inspect", json!({"what": "layers"}));
    assert_eq!(inspected, json!({"panels": ["map", "layers"]}));
    {
        let asked = ui.asked.lock().expect("lock");
        let (method, params) = &asked[0];
        assert_eq!(method, "ui.inspect");
        assert_eq!(params["what"], json!("layers"));
        // The handler is told where it may write.
        assert_eq!(
            params["write_root"],
            json!(session.write_root.to_string_lossy())
        );
    }
    // Its refusal is the request's error.
    let refused = client.call("ui.click", json!({}));
    assert_eq!(refused["ok"], json!(false));
    assert!(refused["error"]
        .as_str()
        .expect("words")
        .contains("not here"));

    // A file the request names is checked before the app sees it.
    let outside = client.call("ui.screenshot", json!({"path": "/etc/atrium.png"}));
    assert_eq!(outside["ok"], json!(false));
    assert!(outside["error"]
        .as_str()
        .expect("words")
        .contains("write root"));
    let inside = session.write_root.join("shot.png");
    let reply = client.call("ui.screenshot", json!({"path": inside}));
    assert!(
        reply["error"].as_str().expect("words").contains("not here"),
        "the handler was reached: {reply}"
    );
    assert_eq!(
        ui.asked.lock().expect("lock").last().expect("asked").1["path"],
        json!(inside.to_string_lossy())
    );

    // Taking the handler away puts it back as it was.
    session.engine.set_ui_control(None);
    assert_eq!(
        session.client().call("ui.inspect", json!({}))["error"],
        json!("no UI is attached")
    );
}

/// The interleaved float samples of a WAV file written by the engine.
fn read_wav(path: &Path) -> (u32, usize, Vec<f32>) {
    let bytes = std::fs::read(path).expect("the WAV is there");
    assert_eq!(&bytes[..4], b"RIFF");
    let mut at = 12;
    let (mut rate, mut channels) = (0, 0);
    while at + 8 <= bytes.len() {
        let id = &bytes[at..at + 4];
        let length = u32::from_le_bytes(bytes[at + 4..at + 8].try_into().expect("4")) as usize;
        let body = &bytes[at + 8..at + 8 + length];
        match id {
            b"fmt " => {
                channels = u16::from_le_bytes(body[2..4].try_into().expect("2")) as usize;
                rate = u32::from_le_bytes(body[4..8].try_into().expect("4"));
            }
            b"data" => {
                let samples = body
                    .chunks_exact(4)
                    .map(|sample| f32::from_le_bytes(sample.try_into().expect("4")))
                    .collect();
                return (rate, channels, samples);
            }
            _ => {}
        }
        at += 8 + length + (length & 1);
    }
    panic!("no data chunk");
}

#[test]
fn a_capture_on_a_stepped_session_is_what_advance_renders() {
    let session = Session::new("scenes/soft-wind-only.yaml");
    // What `advance` renders for the same scene, in one call.
    let witness = stepped("scenes/soft-wind-only.yaml");
    let expected = witness.advance(2.0);

    let mut client = session.client();
    let named = session.write_root.join("two-seconds.wav");
    let reply = client.ok("capture", json!({"seconds": 2, "path": named}));
    let (rate, channels, samples) = read_wav(&named);
    assert_eq!((rate, channels), (SAMPLE_RATE, 6));
    assert_eq!(
        samples.len(),
        2 * SAMPLE_RATE as usize * channels,
        "2 s of frames"
    );
    assert!(
        samples.iter().any(|sample| sample.abs() > 0.0),
        "the capture is of sound, not silence"
    );
    assert_eq!(samples, expected, "sample for sample what advance gives");

    // The reply: the file, the levels, the analyser's summary.
    assert_eq!(reply["path"], json!(named.to_string_lossy()));
    assert_eq!(reply["frames"], json!(2 * SAMPLE_RATE));
    assert_eq!(reply["dropped_frames"], json!(0));
    assert_eq!(reply["channels"], json!(["L", "R", "C", "LFE", "Ls", "Rs"]));
    let peak = samples
        .iter()
        .fold(0f32, |peak, sample| peak.max(sample.abs()));
    let reported = reply["levels"]
        .as_array()
        .expect("a level for each channel")
        .iter()
        .map(|level| level["peak"].as_f64().expect("peak") as f32)
        .fold(0f32, f32::max);
    assert_eq!(reported, peak);
    let summary = reply["summary"].as_str().expect("the summary");
    assert!(summary.contains("capture two-seconds.wav"), "{summary}");
    assert!(summary.contains("dB SPL"), "calibrated: {summary}");

    // Its sidecar says it is a capture, and carries what a render's does.
    let sidecar: Value = serde_json::from_str(
        &std::fs::read_to_string(named.with_extension("json")).expect("the sidecar"),
    )
    .expect("JSON");
    assert_eq!(sidecar["kind"], json!("capture"));
    assert_eq!(sidecar["capture"]["stepped"], json!(true));
    assert_eq!(
        sidecar["channels"],
        json!(["L", "R", "C", "LFE", "Ls", "Rs"])
    );
    assert_eq!(sidecar["frames"], json!(2 * SAMPLE_RATE));
    assert!(sidecar["calibration"]["full_scale_db_spl"].is_number());
    assert!(sidecar["git"].is_object() && sidecar["scene"]["fnv1a_64"].is_string());

    // A capture goes on from where the session is: what follows is what
    // `advance` renders next.
    let after = client.ok("capture", json!({"seconds": 0.5}));
    let default_path = PathBuf::from(after["path"].as_str().expect("a path"));
    assert!(default_path.starts_with(session.write_root.join("captures")));
    let (_, _, later) = read_wav(&default_path);
    assert_eq!(later, witness.advance(0.5));
}

#[test]
fn a_capture_path_outside_the_write_root_is_refused() {
    let session = Session::new("scenes/frog.yaml");
    let mut client = session.client();
    let elsewhere = std::env::temp_dir().join(format!("atrium-outside-{}.wav", std::process::id()));
    for path in [
        elsewhere.to_string_lossy().into_owned(),
        session
            .write_root
            .join("../escape.wav")
            .to_string_lossy()
            .into_owned(),
    ] {
        let reply = client.call("capture", json!({"seconds": 0.1, "path": path}));
        assert_eq!(reply["ok"], json!(false), "{path}");
        assert!(reply["error"]
            .as_str()
            .expect("words")
            .contains("write root"));
    }
    assert!(!elsewhere.exists());
    // Nor may a file be saved there by a command, and not a word of seconds
    // that is not one be recorded.
    let saved = client.call(
        "engine.execute",
        json!({"command": command("scene.save", json!({"path": elsewhere.with_extension("yaml"), "title": "x"}))}),
    );
    assert_eq!(saved["ok"], json!(false));
    assert!(saved["error"]
        .as_str()
        .expect("words")
        .contains("write root"));
    assert_eq!(
        client.call("capture", json!({"seconds": 601}))["ok"],
        json!(false)
    );
    assert_eq!(
        client.call("capture", json!({"seconds": "two"}))["ok"],
        json!(false)
    );
    // And a file to read must be inside the read root.
    let read = client.call(
        "engine.execute",
        json!({"command": command("sound.add", json!({"preset": "/etc/hosts"}))}),
    );
    assert_eq!(read["ok"], json!(false));
    assert!(read["error"].as_str().expect("words").contains("read root"));
}

#[test]
fn a_session_with_no_channel_has_no_port_and_stopping_closes_it() {
    let engine = stepped("scenes/frog.yaml");
    let port = engine.clone().start_control(0, None, None).expect("on");
    assert!(
        engine.clone().start_control(0, None, None).is_err(),
        "once at a time"
    );
    let mut client = Client::connect(port);
    client.ok(
        "engine.query",
        json!({"query": {"query": "transport.paused"}}),
    );
    engine.stop_control();
    assert!(client.closed(), "its connections are closed");
    assert!(
        TcpStream::connect(("127.0.0.1", port)).is_err(),
        "and the port"
    );
    // It can be started again.
    engine
        .clone()
        .start_control(0, None, None)
        .expect("on again");
    engine.stop_control();
}
