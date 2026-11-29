//! `atrium-cli mcp` as a program: JSON-RPC over its standard input and
//! output, headless and bridged to a session's control channel. The server
//! is the real binary; the bridged tests put a stepped session behind a real
//! control channel in this process, with a stand-in for the app's `ui.*`.

use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};
use std::sync::Arc;

use atrium::config::SceneConfig;
use atrium::offline::{Output, RenderSettings};
use atrium_session::{Engine, UiControl, UiError};
use serde_json::{json, Value};

use super::scratch;

/// The repository root, canonical.
fn repository() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .expect("the repository")
}

/// A new, empty write root, canonical.
fn write_root(name: &str) -> PathBuf {
    let folder = scratch(name);
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).expect("a folder");
    folder.canonicalize().expect("it exists")
}

/// A running `atrium-cli mcp` and its two pipes.
struct Mcp {
    child: Child,
    input: ChildStdin,
    output: BufReader<ChildStdout>,
    next_id: u64,
    write_root: PathBuf,
}

impl Mcp {
    /// A headless server that may read the repository and write `write_root`.
    fn headless(name: &str) -> Self {
        Self::start(write_root(name), &[])
    }

    fn start(write_root: PathBuf, more: &[&str]) -> Self {
        let mut child = Command::new(env!("CARGO_BIN_EXE_atrium-cli"))
            .args(["mcp", "--automation-read-root"])
            .arg(repository())
            .arg("--automation-write-root")
            .arg(&write_root)
            .args(more)
            .current_dir(repository())
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::inherit())
            .spawn()
            .expect("atrium-cli mcp starts");
        let input = child.stdin.take().expect("stdin");
        let output = BufReader::new(child.stdout.take().expect("stdout"));
        let mut server = Self {
            child,
            input,
            output,
            next_id: 0,
            write_root,
        };
        let reply = server.request(
            "initialize",
            json!({"protocolVersion": "2025-06-18", "capabilities": {}, "clientInfo": {"name": "test", "version": "1"}}),
        );
        assert_eq!(reply["result"]["serverInfo"]["name"], "atrium", "{reply}");
        server.send(&json!({"jsonrpc": "2.0", "method": "notifications/initialized"}));
        server
    }

    fn send(&mut self, message: &Value) {
        self.send_text(&message.to_string());
    }

    fn send_text(&mut self, text: &str) {
        writeln!(self.input, "{text}").expect("written");
        self.input.flush().expect("flushed");
    }

    /// The next line the server wrote, which must be JSON: the standard
    /// output carries protocol messages only.
    fn receive(&mut self) -> Value {
        let mut line = String::new();
        let read = self.output.read_line(&mut line).expect("a line");
        assert!(read > 0, "the server closed its output");
        serde_json::from_str(&line).unwrap_or_else(|error| panic!("{line}: {error}"))
    }

    fn request(&mut self, method: &str, params: Value) -> Value {
        self.next_id += 1;
        let id = self.next_id;
        self.send(&json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params}));
        let reply = self.receive();
        assert_eq!(reply["id"], id, "{reply}");
        reply
    }

    /// A tool's result, which must not be an error.
    fn call(&mut self, tool: &str, arguments: Value) -> Value {
        let reply = self.request("tools/call", json!({"name": tool, "arguments": arguments}));
        let result = reply["result"].clone();
        assert!(result.is_object(), "{tool}: {reply}");
        assert_eq!(result["isError"], false, "{tool}: {result}");
        result
    }

    /// The text a tool failed with: a result that says `isError`.
    fn call_failing(&mut self, tool: &str, arguments: Value) -> String {
        let reply = self.request("tools/call", json!({"name": tool, "arguments": arguments}));
        let result = &reply["result"];
        assert_eq!(result["isError"], true, "{tool} should fail: {reply}");
        text(result, 0)
    }

    /// The JSON-RPC error code of a call that is refused as a request.
    fn call_refused(&mut self, tool: &str, arguments: Value) -> i64 {
        let reply = self.request("tools/call", json!({"name": tool, "arguments": arguments}));
        reply["error"]["code"]
            .as_i64()
            .unwrap_or_else(|| panic!("{tool} should be refused: {reply}"))
    }

    fn open_frog(&mut self) {
        self.call("open_scene", json!({"path": "scenes/frog.yaml"}));
    }
}

impl Drop for Mcp {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
        let _ = std::fs::remove_dir_all(&self.write_root);
    }
}

/// The text of block `index` of a tool result.
fn text(result: &Value, index: usize) -> String {
    result["content"][index]["text"]
        .as_str()
        .unwrap_or_else(|| panic!("no text block {index}: {result}"))
        .to_owned()
}

fn json_of(result: &Value, index: usize) -> Value {
    serde_json::from_str(&text(result, index)).expect("JSON text")
}

/// The tools the server lists, in its order.
const TOOLS: [&str; 19] = [
    "list_commands",
    "open_scene",
    "execute",
    "batch",
    "query",
    "inspect_scene",
    "undo",
    "redo",
    "render",
    "capture",
    "analyse",
    "compare",
    "screenshot",
    "ui_inspect",
    "ui_click",
    "ui_drag",
    "ui_key",
    "ui_type",
    "ui_scroll",
];

#[test]
fn initialize_names_the_server_and_negotiates_the_revision() {
    let mut server = Mcp::headless("mcp-initialize");
    for revision in ["2025-06-18", "2025-03-26", "2024-11-05"] {
        let reply = server.request(
            "initialize",
            json!({"protocolVersion": revision, "capabilities": {}}),
        );
        assert_eq!(reply["result"]["protocolVersion"], revision);
    }
    let reply = server.request("initialize", json!({"protocolVersion": "1999-01-01"}));
    assert_eq!(reply["result"]["protocolVersion"], "2025-06-18");
    let result = &reply["result"];
    assert_eq!(result["serverInfo"]["name"], "atrium");
    for capability in ["tools", "prompts", "resources"] {
        assert!(result["capabilities"][capability].is_object(), "{result}");
    }
    assert!(result["instructions"]
        .as_str()
        .expect("instructions")
        .contains("headless"));
    assert_eq!(server.request("ping", json!({}))["result"], json!({}));
}

#[test]
fn every_tool_is_listed_with_a_schema() {
    let mut server = Mcp::headless("mcp-tools-list");
    let reply = server.request("tools/list", Value::Null);
    let tools = reply["result"]["tools"].as_array().expect("tools");
    let names: Vec<&str> = tools
        .iter()
        .map(|tool| tool["name"].as_str().expect("a name"))
        .collect();
    assert_eq!(names, TOOLS);
    for tool in tools {
        let schema = &tool["inputSchema"];
        assert_eq!(schema["type"], "object", "{tool}");
        assert!(tool["description"]
            .as_str()
            .is_some_and(|text| text.len() > 20));
        assert_eq!(schema["additionalProperties"], false, "{tool}");
    }
    let by_name = |name: &str| {
        tools
            .iter()
            .find(|tool| tool["name"] == name)
            .expect("listed")["inputSchema"]
            .clone()
    };
    // The schemas come from the types the arguments are read into.
    assert_eq!(by_name("execute")["required"], json!(["command"]));
    assert!(by_name("render")["properties"]["seconds"].is_object());
    assert_eq!(by_name("batch")["properties"]["steps"]["maxItems"], 10_000);
    assert_eq!(
        by_name("compare")["required"],
        json!(["reference", "others"])
    );
}

#[test]
fn a_command_changes_the_scene_and_a_query_reads_it() {
    let mut server = Mcp::headless("mcp-command");
    let opened = server.call("open_scene", json!({"path": "scenes/frog.yaml"}));
    let described = json_of(&opened, 0);
    assert!(described["sources"]
        .as_array()
        .expect("sounds")
        .iter()
        .any(|sound| sound["id"] == "frogs"));

    let outcome = server.call(
        "execute",
        json!({"command": "sound.level", "params": {"sound": "frogs", "level_db": 50}}),
    );
    let outcome = json_of(&outcome, 0);
    assert_eq!(outcome["changed"], true);
    assert_eq!(outcome["step"], "Sound level · Frogs");

    let described = server.call("query", json!({"query": "scene.describe"}));
    let described = json_of(&described, 0);
    let frogs = described["sources"]
        .as_array()
        .expect("sounds")
        .iter()
        .find(|sound| sound["id"] == "frogs")
        .expect("the frogs")
        .clone();
    assert_eq!(frogs["spl"], 50.0);

    // inspect_scene: the description, the history and the unsaved state at once.
    let inspected = json_of(&server.call("inspect_scene", json!({})), 0);
    assert_eq!(inspected["unsaved"], true, "{inspected}");
    assert_eq!(
        inspected["history"]["undoable"],
        json!(["Sound level · Frogs"])
    );
    assert!(inspected["scene"]["sources"].is_array());

    // undo and redo move the scene along its history.
    let undone = json_of(&server.call("undo", json!({})), 0);
    assert_eq!(undone["changed"], true);
    let level_now = |server: &mut Mcp| {
        let described = json_of(&server.call("query", json!({"query": "scene.describe"})), 0);
        described["sources"][0]["spl"].as_f64().expect("a level")
    };
    assert_eq!(level_now(&mut server), 65.0);
    server.call("redo", json!({}));
    assert_eq!(level_now(&mut server), 50.0);
}

#[test]
fn a_refused_command_is_a_tool_error_that_says_why() {
    let mut server = Mcp::headless("mcp-refused");
    server.open_frog();
    let reason = server.call_failing(
        "execute",
        json!({"command": "sound.level", "params": {"sound": "nobody", "level_db": 50}}),
    );
    assert!(
        reason.contains("nobody") && reason.contains("frogs"),
        "{reason}"
    );
    // A command that is not one, and parameters that are not right, are the
    // agent's to correct too, with where to look.
    let unknown = server.call_failing("execute", json!({"command": "sound.levl"}));
    assert!(unknown.contains("no command `sound.levl`"), "{unknown}");
    let missing = server.call_failing(
        "execute",
        json!({"command": "sound.level", "params": {"sound": "frogs"}}),
    );
    assert!(missing.contains("describe sound.level"), "{missing}");
    // Nothing is open before open_scene.
    let mut fresh = Mcp::headless("mcp-fresh");
    let reason = fresh.call_failing("query", json!({"query": "scene.describe"}));
    assert!(reason.contains("open_scene"), "{reason}");
    // The catalog needs no scene.
    let listed = fresh.call("list_commands", json!({"filter": "sound.level"}));
    let listed = json_of(&listed, 0);
    assert_eq!(listed["commands"][0]["id"], "sound.level");
    assert!(listed["commands"][0]["parameters"]["properties"]["level_db"].is_object());
    assert_eq!(listed["queries"], json!([]));
}

#[test]
fn a_batch_stops_at_the_first_failure_and_says_which() {
    let mut server = Mcp::headless("mcp-batch");
    server.open_frog();
    let done = server.call(
        "batch",
        json!({"steps": [
            {"command": "sound.level", "params": {"sound": "frogs", "level_db": 45}},
            {"advance": 0.1},
            {"query": "transport.time"},
        ]}),
    );
    let results = json_of(&done, 0)["results"].clone();
    assert_eq!(results.as_array().map(Vec::len), Some(3));
    assert_eq!(results[0]["changed"], true);
    assert_eq!(results[1]["advanced_seconds"], 0.1);

    let failed = server.call_failing(
        "batch",
        json!({"steps": [
            {"command": "sound.level", "params": {"sound": "frogs", "level_db": 40}},
            {"query": "scene.unsaved"},
            {"command": "sound.level", "params": {"sound": "nobody", "level_db": 40}},
            {"command": "sound.level", "params": {"sound": "frogs", "level_db": 30}},
        ]}),
    );
    let failed: Value = serde_json::from_str(&failed).expect("JSON");
    assert_eq!(failed["step"], 3, "{failed}");
    assert!(failed["error"].as_str().expect("words").contains("nobody"));
    assert_eq!(failed["results"].as_array().map(Vec::len), Some(2));
    // The steps before it stay, and the one after it never ran.
    let level = json_of(&server.call("query", json!({"query": "scene.describe"})), 0);
    assert_eq!(level["sources"][0]["spl"], 40.0);

    // A step that cannot be read stops the batch before the first is taken.
    let misread = server.call_failing(
        "batch",
        json!({"steps": [
            {"command": "sound.level", "params": {"sound": "frogs", "level_db": 20}},
            {"command": "no.such"},
        ]}),
    );
    let misread: Value = serde_json::from_str(&misread).expect("JSON");
    assert_eq!(misread["step"], 2);
    let level = json_of(&server.call("query", json!({"query": "scene.describe"})), 0);
    assert_eq!(level["sources"][0]["spl"], 40.0, "nothing was run");
}

#[test]
fn a_render_is_written_inside_the_write_root_and_measured() {
    let mut server = Mcp::headless("mcp-render");
    server.open_frog();
    let rendered = server.call("render", json!({"seconds": 2}));
    let answer = json_of(&rendered, 0);
    let wav = PathBuf::from(answer["path"].as_str().expect("a path"));
    assert!(wav.starts_with(&server.write_root), "{}", wav.display());
    assert!(wav.exists() && wav.with_extension("json").exists());
    assert_eq!(answer["frames"], 96_000);
    assert_eq!(answer["channels"], json!(["L", "R"]));
    assert!(answer["levels"]
        .as_array()
        .is_some_and(|levels| levels.len() == 2));
    assert!(
        text(&rendered, 1).contains("dB SPL"),
        "the analyser's summary"
    );

    // A path of the agent's own, inside; and one outside, which is refused
    // and writes nothing.
    let chosen = server.write_root.join("mine/clip.wav");
    let answer = json_of(
        &server.call(
            "render",
            json!({"seconds": 0.5, "path": chosen.to_string_lossy()}),
        ),
        0,
    );
    assert_eq!(answer["path"], chosen.to_string_lossy().as_ref());
    assert!(chosen.exists());
    let outside =
        std::env::temp_dir().join(format!("atrium-mcp-outside-{}.wav", std::process::id()));
    let reason = server.call_failing(
        "render",
        json!({"seconds": 0.5, "path": outside.to_string_lossy()}),
    );
    assert!(reason.contains("outside the write root"), "{reason}");
    assert!(!outside.exists());
    // Not seconds the engine can record.
    assert_eq!(server.call_refused("render", json!({"seconds": 0})), -32602);
    assert_eq!(
        server.call_refused("render", json!({"seconds": 601})),
        -32602
    );
}

#[test]
fn analyse_and_compare_read_what_was_rendered_and_write_inside_the_root() {
    let mut server = Mcp::headless("mcp-analyse");
    server.open_frog();
    let first = json_of(&server.call("render", json!({"seconds": 2})), 0);
    let first = first["path"].as_str().expect("a path").to_owned();
    let analysed = server.call("analyse", json!({"file": first}));
    let summary = text(&analysed, 0);
    assert!(
        summary.contains("2 ch (L R)") && summary.contains("dB SPL"),
        "{summary}"
    );
    let written = json_of(&analysed, 1);
    let report = PathBuf::from(written["report"].as_str().expect("a report"));
    assert!(report.starts_with(&server.write_root) && report.exists());

    // A stretch of it; and a file that is nowhere inside the roots.
    server.call("analyse", json!({"file": first, "from": 0.5, "to": 1.5}));
    assert_eq!(
        server.call_refused("analyse", json!({"file": first, "from": 2, "to": 1})),
        -32602
    );
    let reason = server.call_failing("analyse", json!({"file": "/etc/hosts"}));
    assert!(reason.contains("root"), "{reason}");

    server.call(
        "execute",
        json!({"command": "sound.level", "params": {"sound": "frogs", "level_db": 40}}),
    );
    let second = json_of(&server.call("render", json!({"seconds": 2})), 0);
    let second = second["path"].as_str().expect("a path").to_owned();
    let compared = server.call("compare", json!({"reference": first, "others": [second]}));
    assert!(
        text(&compared, 0).contains("reference"),
        "{}",
        text(&compared, 0)
    );
    let comparison = PathBuf::from(
        json_of(&compared, 1)["comparison"]
            .as_str()
            .expect("a file"),
    );
    assert!(comparison.starts_with(&server.write_root) && comparison.exists());
    // The files to listen to need audio: a report JSON is refused.
    let reason = server.call_failing(
        "compare",
        json!({"reference": first, "others": [report.to_string_lossy()], "ab": true}),
    );
    assert!(reason.contains("audio"), "{reason}");
}

#[test]
fn the_roots_hold_for_every_file_a_tool_names() {
    let mut server = Mcp::headless("mcp-roots");
    let reason = server.call_failing("open_scene", json!({"path": "/etc/hosts"}));
    assert!(reason.contains("outside the read root"), "{reason}");
    server.open_frog();
    let reason = server.call_failing(
        "execute",
        json!({"command": "scene.save", "params": {"path": "/tmp/atrium-escaped.yaml", "title": ""}}),
    );
    assert!(reason.contains("outside the write root"), "{reason}");
    let reason = server.call_failing(
        "batch",
        json!({"steps": [{"command": "sound.add", "params": {"preset": "/etc/hosts"}}]}),
    );
    assert!(reason.contains("outside the read root"), "{reason}");
    // Saving inside the write root is allowed.
    let inside = server.write_root.join("saved.yaml");
    server.call(
        "execute",
        json!({"command": "scene.save", "params": {"path": inside.to_string_lossy(), "title": ""}}),
    );
    assert!(inside.exists());
}

#[test]
fn the_app_tools_say_they_need_a_running_app_when_headless() {
    let mut server = Mcp::headless("mcp-no-app");
    for (tool, arguments) in [
        ("screenshot", json!({})),
        ("ui_inspect", json!({})),
        ("ui_click", json!({"target": "button.undo"})),
        ("ui_drag", json!({"from": "a", "to": {"x": 1, "y": 2}})),
        ("ui_key", json!({"key": "z", "modifiers": ["meta"]})),
        ("ui_type", json!({"text": "hello"})),
        ("ui_scroll", json!({"target": "list", "dx": 0, "dy": 3})),
    ] {
        let reason = server.call_failing(tool, arguments);
        assert!(
            reason.contains("needs a running app") && reason.contains("--connect"),
            "{tool}: {reason}"
        );
    }
    // render in a bridged session is refused the other way round.
    let reason = {
        let mut bridged = bridged_server("mcp-render-bridged");
        bridged.0.call_failing("render", json!({"seconds": 1}))
    };
    assert!(reason.contains("capture"), "{reason}");
}

#[test]
fn what_is_not_a_tool_or_does_not_fit_is_an_invalid_params_error() {
    let mut server = Mcp::headless("mcp-invalid");
    assert_eq!(server.call_refused("no_such_tool", json!({})), -32602);
    assert_eq!(
        server.call_refused("execute", json!({})),
        -32602,
        "no command"
    );
    assert_eq!(
        server.call_refused("execute", json!({"command": "x", "loud": true})),
        -32602,
        "a field it does not take"
    );
    assert_eq!(
        server.call_refused("execute", json!({"command": 3})),
        -32602,
        "a wrong type"
    );
    assert_eq!(
        server.call_refused("undo", json!({"document": "lab"})),
        -32602
    );
    assert_eq!(
        server.call_refused("ui_click", json!({"target": "a", "x": 1.0})),
        -32602
    );
    let steps: Vec<Value> = (0..10_001)
        .map(|_| json!({"query": "scene.unsaved"}))
        .collect();
    assert_eq!(
        server.call_refused("batch", json!({"steps": steps})),
        -32602
    );
    // Arguments may be left out of a tool that takes none.
    let reply = server.request("tools/call", json!({"name": "inspect_scene"}));
    assert_eq!(reply["result"]["isError"], true, "no scene yet: {reply}");
    assert_eq!(
        server.request("no/such/method", json!({}))["error"]["code"],
        -32601
    );
}

#[test]
fn hostile_input_is_answered_and_the_server_goes_on() {
    let mut server = Mcp::headless("mcp-hostile");

    // A line of 20 MB is read and dropped, answered, and the next is served.
    let padding = "x".repeat(20 * 1024 * 1024);
    server.send_text(&format!(
        r#"{{"jsonrpc":"2.0","id":1,"method":"ping","params":{{"padding":"{padding}"}}}}"#
    ));
    let reply = server.receive();
    assert_eq!(reply["error"]["code"], -32600, "{reply}");
    assert!(reply["error"]["message"]
        .as_str()
        .expect("words")
        .starts_with("request too large"));
    assert_eq!(server.request("ping", json!({}))["result"], json!({}));

    // Not JSON, and nested deeper than 128: parse errors.
    server.send_text("{not json");
    assert_eq!(server.receive()["error"]["code"], -32700);
    let deep = format!(
        r#"{{"jsonrpc":"2.0","id":2,"method":"ping","params":{}1{}}}"#,
        "[".repeat(200),
        "]".repeat(200)
    );
    server.send_text(&deep);
    assert_eq!(server.receive()["error"]["code"], -32700);
    assert_eq!(server.request("ping", json!({}))["result"], json!({}));

    // A batch: answered together, notifications in it silent; one past 100
    // messages is refused whole; an empty one is not a batch.
    server.send_text(
        r#"[{"jsonrpc":"2.0","id":10,"method":"ping"},{"jsonrpc":"2.0","method":"notifications/initialized"},{"jsonrpc":"2.0","id":11,"method":"ping"}]"#,
    );
    let replies = server.receive();
    assert_eq!(replies.as_array().map(Vec::len), Some(2), "{replies}");
    let many: Vec<Value> = (0..101)
        .map(|id| json!({"jsonrpc": "2.0", "id": id, "method": "ping"}))
        .collect();
    server.send(&Value::Array(many));
    assert_eq!(server.receive()["error"]["code"], -32600);
    server.send_text("[]");
    assert_eq!(server.receive()["error"]["code"], -32600);
    let hundred: Vec<Value> = (0..100)
        .map(|id| json!({"jsonrpc": "2.0", "id": id, "method": "ping"}))
        .collect();
    server.send(&Value::Array(hundred));
    assert_eq!(server.receive().as_array().map(Vec::len), Some(100));

    // Messages that are not requests.
    for bad in [
        "42",
        r#"[1]"#,
        r#"{"jsonrpc":"1.0","id":3,"method":"ping"}"#,
        r#"{"jsonrpc":"2.0","id":{},"method":"ping"}"#,
    ] {
        server.send_text(bad);
        let reply = server.receive();
        let error = if reply.is_array() { &reply[0] } else { &reply };
        assert_eq!(error["error"]["code"], -32600, "{bad}: {reply}");
    }
    assert_eq!(server.request("ping", json!({}))["result"], json!({}));
}

#[test]
fn the_listening_prompt_and_its_resource_are_the_skill() {
    let mut server = Mcp::headless("mcp-prompt");
    let listed = server.request("prompts/list", Value::Null);
    assert_eq!(listed["result"]["prompts"][0]["name"], "atrium-listening");
    let got = server.request("prompts/get", json!({"name": "atrium-listening"}));
    let message = got["result"]["messages"][0]["content"]["text"]
        .as_str()
        .expect("text");
    let skill = std::fs::read_to_string(repository().join("skills/atrium-listening/SKILL.md"))
        .expect("the skill");
    assert_eq!(message, skill);
    assert_eq!(got["result"]["messages"][0]["role"], "user");
    assert!(server.request("prompts/get", json!({"name": "nope"}))["error"]["code"].is_i64());
    assert!(server.request(
        "prompts/get",
        json!({"name": "atrium-listening", "arguments": {"a": "b"}})
    )["error"]["code"]
        .is_i64());

    let resources = server.request("resources/list", Value::Null);
    let uri = resources["result"]["resources"][0]["uri"]
        .as_str()
        .expect("a uri")
        .to_owned();
    let read = server.request("resources/read", json!({"uri": uri}));
    assert_eq!(read["result"]["contents"][0]["text"], skill.as_str());
    assert_eq!(
        server.request("resources/read", json!({"uri": "atrium://nothing"}))["error"]["code"],
        -32002
    );
}

#[test]
fn it_will_not_start_without_both_roots() {
    let repository = repository();
    let run = |arguments: &[&str]| {
        Command::new(env!("CARGO_BIN_EXE_atrium-cli"))
            .arg("mcp")
            .args(arguments)
            .stdin(Stdio::null())
            .output()
            .expect("runs")
    };
    for arguments in [
        vec![],
        vec![
            "--automation-read-root",
            repository.to_str().expect("utf-8"),
        ],
        vec![
            "--automation-write-root",
            repository.to_str().expect("utf-8"),
        ],
        vec!["--connect", "1"],
    ] {
        let output = run(&arguments);
        assert_eq!(output.status.code(), Some(2), "{arguments:?}");
        assert!(output.stdout.is_empty(), "nothing on the protocol's output");
        let message = String::from_utf8_lossy(&output.stderr);
        assert!(
            message.contains("--automation-"),
            "{arguments:?}: {message}"
        );
    }
    // A root that is not a folder stops it too.
    let output = run(&[
        "--automation-read-root",
        repository.to_str().expect("utf-8"),
        "--automation-write-root",
        "/no/such/folder",
    ]);
    assert_eq!(output.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&output.stderr).contains("write root"));
}

// -- Bridged ---------------------------------------------------------------

/// What the app answers for `ui.*` in these tests: a screenshot that writes a
/// small PNG where it was told to, an inspect that says what it was asked.
struct StandIn;

/// A 1 × 1 PNG.
const PNG: [u8; 67] = [
    0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a, 0x00, 0x00, 0x00, 0x0d, 0x49, 0x48, 0x44, 0x52,
    0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01, 0x08, 0x06, 0x00, 0x00, 0x00, 0x1f, 0x15, 0xc4,
    0x89, 0x00, 0x00, 0x00, 0x0d, 0x49, 0x44, 0x41, 0x54, 0x78, 0x9c, 0x63, 0x60, 0x00, 0x00, 0x00,
    0x02, 0x00, 0x01, 0xe2, 0x21, 0xbc, 0x33, 0x00, 0x00, 0x00, 0x00, 0x49, 0x45, 0x4e, 0x44, 0xae,
    0x42, 0x60, 0x82,
];

impl UiControl for StandIn {
    fn handle(&self, method: String, params_json: String) -> Result<String, UiError> {
        let params: Value = serde_json::from_str(&params_json).expect("params are JSON");
        match method.as_str() {
            "ui.screenshot" => {
                let path = params["path"].as_str().expect("a checked path");
                std::fs::write(path, PNG).expect("written");
                Ok(json!({"path": path, "width": 1, "height": 1, "scale": 1.0, "theme": params["theme"], "asked": params})
                    .to_string())
            }
            "ui.inspect" => Ok(json!({"panel": params["panel"], "nodes": []}).to_string()),
            "ui.click" => match params["target"].as_str() {
                Some("button.undo") => Ok(json!({"clicked": "button.undo"}).to_string()),
                other => Err(UiError::Failed {
                    reason: format!("no control `{}`; there is button.undo", other.unwrap_or("")),
                }),
            },
            other => Err(UiError::Failed {
                reason: format!("the stand-in does not answer {other}"),
            }),
        }
    }
}

/// A stepped session of the frog scene behind a control channel in this
/// process, and a server bridged to it. The session's write root is the
/// server's, or another folder, which the session's own check then holds the
/// server's files to as well. The session is returned to keep it alive, and
/// the port.
fn bridged(name: &str, same_write_root: bool) -> (Mcp, Arc<Engine>, u16) {
    // A scene's own recordings are found from the repository.
    std::env::set_current_dir(repository()).expect("the repository");
    let config = SceneConfig::load("scenes/frog.yaml").expect("a scene");
    let settings = RenderSettings {
        output: Output::Headphones,
        ..RenderSettings::default()
    };
    let (config, _) = settings.prepare_scene(config).expect("prepared");
    let engine = Engine::stepped(config, settings.sample_rate, settings.block_frames)
        .expect("a stepped session");
    engine.set_ui_control(Some(Arc::new(StandIn)));
    let server_root = write_root(name);
    let session_root = if same_write_root {
        server_root.clone()
    } else {
        write_root(&format!("{name}-session"))
    };
    let port = engine
        .clone()
        .start_control(
            0,
            Some(repository().to_string_lossy().into_owned()),
            Some(session_root.to_string_lossy().into_owned()),
        )
        .expect("the control channel starts");
    let server = Mcp::start(server_root, &["--connect", &port.to_string()]);
    (server, engine, port)
}

fn bridged_server(name: &str) -> (Mcp, Arc<Engine>, u16) {
    bridged(name, true)
}

#[test]
fn bridged_it_drives_the_session_behind_the_channel() {
    let (mut server, engine, _) = bridged_server("mcp-bridged");
    // The channel's session is what a command changes.
    let outcome = json_of(
        &server.call(
            "execute",
            json!({"command": "sound.level", "params": {"sound": "frogs", "level_db": 52}}),
        ),
        0,
    );
    assert_eq!(outcome["changed"], true);
    let described = engine
        .query(atrium_session::Query::SceneDescribe)
        .expect("answers");
    assert_eq!(described["sources"][0]["spl"], 52.0);
    let device = json_of(&server.call("query", json!({"query": "output.device"})), 0);
    assert_eq!(device["stepped"], true, "{device}");
    // The catalog comes from the session.
    let listed = json_of(
        &server.call("list_commands", json!({"filter": "output."})),
        0,
    );
    assert!(listed["queries"]
        .as_array()
        .expect("queries")
        .iter()
        .any(|query| query["id"] == "output.device"));

    // A capture lands in this server's write root, whichever root the session has.
    let captured = server.call("capture", json!({"seconds": 1}));
    let answer = json_of(&captured, 0);
    let wav = PathBuf::from(answer["path"].as_str().expect("a path"));
    assert!(wav.starts_with(&server.write_root), "{}", wav.display());
    assert!(wav.exists());
    assert!(text(&captured, 1).contains("dB SPL"));
    let reason = server.call_failing(
        "capture",
        json!({"seconds": 1, "path": "/tmp/atrium-escaped.wav"}),
    );
    assert!(reason.contains("outside the write root"), "{reason}");

    // Time cannot be advanced from outside a session that plays by itself, and
    // a scene is not opened over one.
    let reason = server.call_failing("batch", json!({"steps": [{"advance": 1}]}));
    assert!(reason.contains("cannot be advanced"), "{reason}");
    let reason = server.call_failing("open_scene", json!({"path": "scenes/frog.yaml"}));
    assert!(reason.contains("bridged"), "{reason}");
    // A script goes to the session whole, and says where it stopped.
    let failed = server.call_failing(
        "batch",
        json!({"steps": [{"query": "scene.unsaved"}, {"command": "sound.level", "params": {"sound": "nobody", "level_db": 1}}]}),
    );
    let failed: Value = serde_json::from_str(&failed).expect("JSON");
    assert_eq!(failed["step"], 2, "{failed}");
    assert_eq!(failed["results"].as_array().map(Vec::len), Some(1));
}

#[test]
fn bridged_the_sessions_own_roots_apply_as_well() {
    // The server may write here, the session only there: a capture needs both.
    let (mut server, _engine, _) = bridged("mcp-two-roots", false);
    let reason = server.call_failing("capture", json!({"seconds": 1}));
    assert!(
        reason.contains("outside the write root") && reason.contains("-session"),
        "{reason}"
    );
    // And a file outside the server's is refused by the server, before the session.
    let reason = server.call_failing(
        "capture",
        json!({"seconds": 1, "path": "/tmp/atrium-escaped.wav"}),
    );
    assert!(reason.contains("outside the write root"), "{reason}");
    assert!(!reason.contains("-session"), "{reason}");
}

#[test]
fn bridged_a_screenshot_is_an_image_block_of_the_png_the_app_wrote() {
    let (mut server, _engine, _) = bridged_server("mcp-screenshot");
    let result = server.call(
        "screenshot",
        json!({"width": 5, "height": 100000, "theme": "dark"}),
    );
    let image = &result["content"][0];
    assert_eq!(image["type"], "image");
    assert_eq!(image["mimeType"], "image/png");
    assert_eq!(decode(image["data"].as_str().expect("data")), PNG);
    // What the app was asked: the sides clamped to 16 to 4096, a path in this
    // server's write root.
    let shown = json_of(&result, 1);
    assert_eq!(shown["asked"]["width"], 16);
    assert_eq!(shown["asked"]["height"], 4096);
    assert_eq!(shown["asked"]["theme"], "dark");
    assert!(PathBuf::from(shown["path"].as_str().expect("a path")).starts_with(&server.write_root));

    let inspected = json_of(&server.call("ui_inspect", json!({"panel": "map"})), 0);
    assert_eq!(inspected["panel"], "map");
    json_of(
        &server.call("ui_click", json!({"target": "button.undo"})),
        0,
    );
    let reason = server.call_failing("ui_click", json!({"target": "button.redo"}));
    assert!(reason.contains("there is button.undo"), "{reason}");
}

#[test]
fn bridged_the_connection_is_made_again_when_the_session_closes_it() {
    let (mut server, engine, port) = bridged_server("mcp-reconnect");
    server.call("query", json!({"query": "scene.unsaved"}));
    // What the app does when it moves its channel to a new engine: the old
    // connections close and the port stays. The next call must not fail for it.
    engine.stop_control();
    engine
        .clone()
        .start_control(
            port,
            Some(repository().to_string_lossy().into_owned()),
            Some(server.write_root.to_string_lossy().into_owned()),
        )
        .expect("the same port again");
    server.call("query", json!({"query": "scene.unsaved"}));
    // And when nothing listens any more the failure says so, and the server goes on.
    engine.stop_control();
    let reason = server.call_failing("query", json!({"query": "scene.unsaved"}));
    assert!(reason.contains("no session is listening"), "{reason}");
    assert_eq!(server.request("ping", json!({}))["result"], json!({}));
}

#[test]
fn a_port_nothing_listens_on_falls_back_to_a_headless_session() {
    // Port 1 is never open for a user process.
    let mut server = Mcp::start(write_root("mcp-fallback"), &["--connect", "1"]);
    let opened = server.call("open_scene", json!({"path": "scenes/frog.yaml"}));
    assert!(json_of(&opened, 0)["sources"].is_array());
}

/// Base64 text as bytes.
fn decode(text: &str) -> Vec<u8> {
    let value = |character: u8| match character {
        b'A'..=b'Z' => character - b'A',
        b'a'..=b'z' => character - b'a' + 26,
        b'0'..=b'9' => character - b'0' + 52,
        b'+' => 62,
        b'/' => 63,
        _ => panic!("not base64: {}", character as char),
    };
    let mut bytes = Vec::new();
    for chunk in text.trim_end_matches('=').as_bytes().chunks(4) {
        let mut group = 0u32;
        for (position, character) in chunk.iter().enumerate() {
            group |= u32::from(value(*character)) << (18 - 6 * position);
        }
        for position in 0..chunk.len() - 1 {
            bytes.push((group >> (16 - 8 * position)) as u8);
        }
    }
    bytes
}
