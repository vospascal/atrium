//! The control surface end to end: the MCP protocol in process, each tool on a headless world with
//! answers checked by number, and the control channel on a loopback port. What is not covered is at the end.
//!
//! The numbers are the start map of seed 1 (30 by 26 tiles): the river (a lake with a current that sets
//! west) and the canal that meets it near (331, -345) are the features the generator draws there.

use std::io::{BufRead, BufReader, Cursor, Write};
use std::net::TcpStream;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::Duration;

use atrium_tiles::{Place, Start, TileKind, TileMap};
use serde_json::{json, Value};

use super::channel::client::Connection;
use super::channel::{port_file, ControlServer, Failure, Handler, Limits};
use super::commands::{self, Tool};
use super::context::Context;
use super::mcp::{self, Server};
use super::roots::Roots;
use crate::headless::Headless;
use crate::palette::Choice;
use crate::requests::MapSource;

fn start_map() -> MapSource {
    MapSource {
        start: Start::new(30, 26).unwrap(),
        start_size: (30, 26),
        seed: 1,
        file: None,
        blank: None,
    }
}

/// An empty folder of its own for every call: tests that share a name run at the same time.
fn scratch(name: &str) -> std::path::PathBuf {
    static CALLS: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let call = CALLS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let folder = std::env::temp_dir().join(format!(
        "atrium-map-control-{}-{call}-{name}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).unwrap();
    folder.canonicalize().unwrap()
}

/// A headless world on the start map that has not been laid out: a tool that needs no ground (the protocol,
/// `world`, a tile's kind) is answered without the generator's layout, which takes seconds.
fn context(name: &str) -> (Context, std::path::PathBuf) {
    let write_root = scratch(name);
    let roots = Roots::new(None, Some(&write_root)).unwrap();
    let world = Headless::new(
        &start_map(),
        (640, 400),
        1.0,
        Choice::Kind(TileKind::Pasture),
        false,
        2,
    )
    .unwrap();
    (Context::headless(roots, Box::new(world)), write_root)
}

/// The same with the start map laid out, once for all the tests that ask about ground, water or the camera
/// (`fixtures.rs`). These tests are `#[ignore]`d from the everyday run for the layout's sake.
fn laid_out_context(name: &str) -> (Context, std::path::PathBuf) {
    let write_root = scratch(name);
    let roots = Roots::new(None, Some(&write_root)).unwrap();
    let world = Headless::new(
        &start_map(),
        (640, 400),
        1.0,
        Choice::Kind(TileKind::Pasture),
        false,
        2,
    )
    .unwrap()
    .with_survey(crate::fixtures::large_shared_survey().clone());
    (Context::headless(roots, Box::new(world)), write_root)
}

/// The answer of `tool` on the headless start map, which must have succeeded.
fn ask(context: &mut Context, tool: Tool, arguments: Value) -> Value {
    context
        .call(tool, arguments)
        .unwrap_or_else(|why| panic!("{}: {}", tool.name(), why.message()))
}

mod protocol {
    use super::*;

    fn talk(lines: &[&str]) -> Vec<Value> {
        let (context, _) = context("protocol");
        let mut input = Vec::new();
        for line in lines {
            input.extend_from_slice(line.as_bytes());
            input.push(b'\n');
        }
        talk_bytes(context, input)
    }

    fn talk_bytes(context: Context, input: Vec<u8>) -> Vec<Value> {
        let mut output = Vec::new();
        Server::new(context)
            .serve(Cursor::new(input), &mut output)
            .unwrap();
        String::from_utf8(output)
            .unwrap()
            .lines()
            .map(|line| {
                serde_json::from_str(line).expect("standard output carries protocol messages only")
            })
            .collect()
    }

    #[test]
    fn initialize_names_the_server_and_says_how_it_drives() {
        let replies = talk(&[
            r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-03-26"}}"#,
        ]);
        assert_eq!(replies[0]["result"]["protocolVersion"], "2025-03-26");
        assert_eq!(replies[0]["result"]["serverInfo"]["name"], "atrium-map");
        assert!(replies[0]["result"]["instructions"]
            .as_str()
            .unwrap()
            .contains("headless"));
        let unknown = talk(&[
            r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"1999-01-01"}}"#,
        ]);
        assert_eq!(unknown[0]["result"]["protocolVersion"], mcp::REVISIONS[0]);
    }

    #[test]
    fn the_tool_list_is_every_tool_each_with_a_schema() {
        let replies = talk(&[r#"{"jsonrpc":"2.0","id":2,"method":"tools/list"}"#]);
        let tools = replies[0]["result"]["tools"].as_array().unwrap();
        let names: Vec<&str> = tools
            .iter()
            .map(|tool| tool["name"].as_str().unwrap())
            .collect();
        assert_eq!(
            names,
            [
                "view",
                "screenshot",
                "probe",
                "pointer",
                "world",
                "map",
                "paint",
                "undo",
                "way",
                "erase_way",
                "storm",
                "start",
                "choose",
                "drag",
                "stats",
                "spawn",
                "sound",
                "bench"
            ]
        );
        for tool in tools {
            assert_eq!(tool["inputSchema"]["type"], "object", "{}", tool["name"]);
            assert!(!tool["description"].as_str().unwrap().is_empty());
        }
    }

    #[test]
    #[ignore = "lays a map out with the generator, seconds each: cargo test -p atrium-map -- --ignored"]
    fn a_call_returns_the_answer_as_text_and_a_failed_tool_is_a_result_not_an_error() {
        let replies = talk(&[
            r#"{"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"probe","arguments":{"east":250,"north":-400}}}"#,
            r#"{"jsonrpc":"2.0","id":4,"method":"tools/call","params":{"name":"paint","arguments":{"tool":"nonsense","row":1,"column":1}}}"#,
        ]);
        assert_eq!(replies[0]["result"]["isError"], false);
        let answer: Value =
            serde_json::from_str(replies[0]["result"]["content"][0]["text"].as_str().unwrap())
                .unwrap();
        assert_eq!(answer["tile"]["kind"], "lake");
        // a tool that does not fit its arguments is the caller's error; a world that refuses is a result
        assert!(replies[1].get("error").is_some() || replies[1]["result"]["isError"] == true);
    }

    #[test]
    fn an_unknown_tool_a_bad_argument_and_an_unknown_method_are_errors_the_server_survives() {
        let replies = talk(&[
            r#"{"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"teleport"}}"#,
            r#"{"jsonrpc":"2.0","id":2,"method":"tools/call","params":{"name":"probe","arguments":{"east":"far"}}}"#,
            r#"{"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"probe","arguments":{"east":1,"north":2,"extra":3}}}"#,
            r#"{"jsonrpc":"2.0","id":4,"method":"resources/list"}"#,
            r#"{"jsonrpc":"2.0","id":5,"method":"ping"}"#,
        ]);
        assert_eq!(replies[0]["error"]["code"], -32602);
        assert!(replies[0]["error"]["message"]
            .as_str()
            .unwrap()
            .contains("the tools are view"));
        assert_eq!(replies[1]["error"]["code"], -32602);
        assert_eq!(
            replies[2]["error"]["code"], -32602,
            "a field the tool does not have is refused, not ignored"
        );
        assert_eq!(replies[3]["error"]["code"], -32601);
        assert_eq!(replies[4]["result"], json!({}));
    }

    #[test]
    fn a_line_that_is_not_json_is_a_parse_error_and_the_next_line_is_answered() {
        let replies = talk(&[
            "this is not json",
            r#"{"jsonrpc":"2.0","id":9,"method":"ping"}"#,
        ]);
        assert_eq!(replies[0]["error"]["code"], -32700);
        assert_eq!(replies[0]["id"], Value::Null);
        assert_eq!(replies[1]["id"], 9);
    }

    #[test]
    #[ignore = "lays a map out with the generator, seconds each: cargo test -p atrium-map -- --ignored"]
    fn a_line_over_the_limit_is_refused_without_being_kept_and_the_next_is_answered() {
        let (context, _) = context("oversized");
        let mut input = vec![b'a'; mcp::MAX_LINE_BYTES + 10];
        input.push(b'\n');
        input.extend_from_slice(br#"{"jsonrpc":"2.0","id":7,"method":"ping"}"#);
        input.push(b'\n');
        let replies = talk_bytes(context, input);
        assert_eq!(replies[0]["error"]["code"], -32600);
        assert!(replies[0]["error"]["message"]
            .as_str()
            .unwrap()
            .contains("too large"));
        assert_eq!(replies[1]["id"], 7);
    }

    #[test]
    fn a_batch_is_answered_and_one_over_the_limit_is_refused() {
        let replies = talk(&[
            r#"[{"jsonrpc":"2.0","id":1,"method":"ping"},{"jsonrpc":"2.0","method":"notifications/initialized"},{"jsonrpc":"2.0","id":2,"method":"ping"}]"#,
        ]);
        assert_eq!(
            replies[0].as_array().unwrap().len(),
            2,
            "a notification is not answered"
        );
        let many = format!(
            "[{}]",
            vec![r#"{"jsonrpc":"2.0","id":1,"method":"ping"}"#; mcp::MAX_BATCH_MESSAGES + 1]
                .join(",")
        );
        let refused = talk(&[many.as_str(), "[]"]);
        assert_eq!(refused[0]["error"]["code"], -32600);
        assert_eq!(refused[1]["error"]["code"], -32600);
    }
}

mod tools {
    use super::*;

    #[test]
    #[ignore = "lays a map out with the generator, seconds each: cargo test -p atrium-map -- --ignored"]
    fn probe_the_river_says_lake_the_current_sets_west_and_the_depth() {
        let (mut context, _) = laid_out_context("probe-river");
        let answer = ask(
            &mut context,
            Tool::Probe,
            json!({"east": 250, "north": -400}),
        );
        assert_eq!(answer["tile"]["kind"], "lake");
        assert_eq!(
            (
                answer["tile"]["row"].as_i64(),
                answer["tile"]["column"].as_i64()
            ),
            (Some(16), Some(8))
        );
        let water = &answer["water"];
        assert_eq!(water["kind"], "lake");
        // on the flat the water left north of the big bank at high water (`atrium_tiles`'s
        // `height/scour.rs`; it was the lake's deepest, 1.5 m, before the water shaped the mouth)
        assert_eq!(water["depth"], 0.994140625);
        assert_eq!(water["sea_share"], 0.0);
        assert!(
            water["flow"]["east"].as_f64().unwrap() < -0.1,
            "the river flows west: {water}"
        );
        assert!(water["flow"]["speed"].as_f64().unwrap() > 0.15);
        assert_eq!(answer["chunk"], json!({"column": 1, "row": 3}));
    }

    #[test]
    #[ignore = "lays a map out with the generator, seconds each: cargo test -p atrium-map -- --ignored"]
    fn probe_the_canal_where_it_meets_the_river_and_every_pasture_has_no_water() {
        let (mut context, _) = laid_out_context("probe-canal");
        let canal = ask(
            &mut context,
            Tool::Probe,
            json!({"east": 334, "north": -345}),
        );
        assert_eq!(canal["tile"]["kind"], "canal");
        assert_eq!(canal["water"]["kind"], "canal");
        assert_eq!(canal["water"]["depth"], 1.0);
        let map = ask(&mut context, Tool::Map, json!({}));
        let pastures = map["counts"]["pasture"].as_u64().unwrap();
        // (75 before bulbs were laid by the whole parcel, start version 5)
        assert_eq!(pastures, 56);
        let mut checked = 0;
        for row in 0..26 {
            for column in 0..30 {
                let place = atrium_tiles::Place::new(row, column);
                let (east, north) = place.centre();
                let answer = ask(
                    &mut context,
                    Tool::Probe,
                    json!({"east": east, "north": north}),
                );
                if answer["tile"]["kind"] == "pasture" {
                    assert!(
                        answer["water"].is_null(),
                        "pasture at {row},{column} has water: {answer}"
                    );
                    assert!(answer["ground_height"].as_f64().unwrap().is_finite());
                    checked += 1;
                }
            }
        }
        assert_eq!(checked, pastures, "every pasture tile was probed");
    }

    #[test]
    #[ignore = "lays a map out with the generator, seconds each: cargo test -p atrium-map -- --ignored"]
    fn probe_outside_the_map_and_with_half_a_point_is_said_not_guessed() {
        let (mut context, _) = laid_out_context("probe-outside");
        let outside = ask(
            &mut context,
            Tool::Probe,
            json!({"east": -5000, "north": 5000}),
        );
        assert!(
            outside["tile"].is_null() && outside["water"].is_null(),
            "{outside}"
        );
        assert!(context.call(Tool::Probe, json!({"east": 1})).is_err());
        assert!(context
            .call(Tool::Probe, json!({"x": 1, "east": 1, "north": 1}))
            .is_err());
    }

    #[test]
    #[ignore = "lays a map out with the generator, seconds each: cargo test -p atrium-map -- --ignored"]
    fn a_pixel_is_the_ground_under_it() {
        let (mut context, _) = laid_out_context("probe-pixel");
        // the window's middle row looks at the camera's own north, and moving the camera east by 100 metres
        // moves what a pixel shows east by 100 metres (the map's area is not the whole window: the
        // palette takes a strip, so the middle column is not the camera's east)
        let first = ask(
            &mut context,
            Tool::View,
            json!({"east": 300, "north": -300, "metres": 200, "tilt": 0, "turn": 0}),
        );
        let (x, y) = (
            first["size"]["width"].as_f64().unwrap() * 0.75,
            first["size"]["height"].as_f64().unwrap() / 2.0,
        );
        let before = ask(&mut context, Tool::Probe, json!({"x": x, "y": y}));
        assert!(
            (before["north"].as_f64().unwrap() + 300.0).abs() < 0.5,
            "{before}"
        );
        ask(&mut context, Tool::View, json!({"east": 400}));
        let after = ask(&mut context, Tool::Probe, json!({"x": x, "y": y}));
        let moved = after["east"].as_f64().unwrap() - before["east"].as_f64().unwrap();
        assert!((moved - 100.0).abs() < 0.5, "{before} then {after}");
        assert_eq!(after["pixel"], json!({"x": x, "y": y}));
    }

    #[test]
    #[ignore = "lays a map out with the generator, seconds each: cargo test -p atrium-map -- --ignored"]
    fn view_sets_the_camera_and_reads_it_back() {
        let (mut context, _) = laid_out_context("view");
        let set = ask(
            &mut context,
            Tool::View,
            json!({"east": 334, "north": -345, "metres": 120, "tilt": 55, "turn": 30}),
        );
        let camera = &set["camera"];
        assert_eq!(
            (
                camera["east"].as_f64(),
                camera["north"].as_f64(),
                camera["metres"].as_f64(),
                camera["tilt"].as_f64(),
                camera["turn"].as_f64()
            ),
            (
                Some(334.0),
                Some(-345.0),
                Some(120.0),
                Some(55.0),
                Some(30.0)
            )
        );
        let read = ask(&mut context, Tool::View, json!({}));
        assert_eq!(read["camera"], *camera);
        assert!(
            context.call(Tool::View, json!({"tilt": 90})).is_err(),
            "past the most tilt"
        );
        assert!(context.call(Tool::View, json!({"metres": -1})).is_err());
    }

    #[test]
    #[ignore = "lays a map out with the generator, seconds each: cargo test -p atrium-map -- --ignored"]
    fn view_steps_the_zoom_as_the_scales_buttons_do_and_says_the_scale() {
        let (mut context, _) = laid_out_context("zoom");
        let before = ask(&mut context, Tool::View, json!({"metres": 400, "tilt": 0}));
        // 420 pixels of map area over 400 m: the line's 120 pixels are 114 m
        assert_eq!(before["scale"]["says"], "114 m");
        assert_eq!(before["scale"]["metres"].as_f64(), Some(114.286));
        assert_eq!(before["scale"]["pixels"].as_f64(), Some(120.0));
        // straight down the eye is as far over the ground as it is from it: twice as far as after a step in
        let above = |answer: &Value| answer["scale"]["eye_above_ground"].as_f64().unwrap();
        let ground = ask(
            &mut context,
            Tool::Probe,
            json!({"east": before["camera"]["east"], "north": before["camera"]["north"]}),
        );
        let ground = ground["ground_height"].as_f64().unwrap();
        assert!(above(&before) > 300.0, "{}", above(&before));
        let nearer = ask(&mut context, Tool::View, json!({"zoom": "in"}));
        assert_eq!(nearer["camera"]["metres"].as_f64(), Some(200.0));
        assert_eq!(nearer["scale"]["says"], "57 m");
        assert!(
            ((above(&before) + ground) / (above(&nearer) + ground) - 2.0).abs() < 1e-3,
            "{} {} {ground}",
            above(&before),
            above(&nearer)
        );
        assert_eq!(nearer["camera"]["east"], before["camera"]["east"]);
        let back = ask(&mut context, Tool::View, json!({"zoom": "out"}));
        assert_eq!(back["camera"], before["camera"]);
        assert_eq!(back["scale"], before["scale"]);
        assert!(
            context.call(Tool::View, json!({"zoom": "closer"})).is_err(),
            "in or out"
        );
    }

    #[test]
    #[ignore = "lays a map out with the generator, seconds each: cargo test -p atrium-map -- --ignored"]
    fn view_counts_what_is_drawn_of_the_trees_and_world_sets_the_steps_it_goes_by() {
        let (mut context, _) = laid_out_context("sizes");
        let whole = json!({"metres": 900, "tilt": 0});
        let by_size = ask(&mut context, Tool::View, whole.clone())["drawn"]["trees"].clone();
        let number = |counted: &Value, key: &str| counted[key].as_u64().unwrap();
        assert!(number(&by_size, "standing") > 100);
        assert_eq!(number(&by_size, "full"), 0, "{by_size}");
        assert!(number(&by_size, "far") > 0);
        // every step at nothing: everything in full, as it was before the rule
        let state = ask(
            &mut context,
            Tool::World,
            json!({"sizes": {"thing": 0, "line": 0, "curve": 0}}),
        );
        assert_eq!(state["state"]["sizes"]["curve"].as_f64(), Some(0.0));
        let in_full = ask(&mut context, Tool::View, whole)["drawn"]["trees"].clone();
        assert_eq!(number(&in_full, "far"), 0);
        assert_eq!(number(&in_full, "full"), number(&in_full, "shadows"));
        assert!(number(&by_size, "triangles") * 3 < number(&in_full, "triangles"));
        assert!(
            context
                .call(Tool::World, json!({"sizes": {"thing": 500}}))
                .is_err(),
            "more than 256 pixels"
        );
        // the small plants: none of them from over the whole map, blocks of them from near, none when off
        ask(
            &mut context,
            Tool::World,
            json!({"sizes": {"thing": 1, "line": 0.25, "curve": 0.25}}),
        );
        let plants = |context: &mut Context, view: Value| {
            ask(context, Tool::View, view)["drawn"]["plants"].clone()
        };
        let from_afar = plants(&mut context, json!({"metres": 900, "tilt": 0}));
        assert_eq!(number(&from_afar, "tufts"), 0, "{from_afar}");
        let near = plants(&mut context, json!({"metres": 40, "tilt": 60}));
        assert!(
            number(&near, "blocks") > 0 && number(&near, "tufts") > 1000,
            "{near}"
        );
        assert!(number(&near, "chunks") <= number(&near, "blocks"));
        ask(&mut context, Tool::World, json!({"plants": false}));
        let off = plants(&mut context, json!({"metres": 40, "tilt": 60}));
        assert_eq!(number(&off, "tufts"), 0, "{off}");
    }

    #[test]
    fn world_sets_the_wind_the_clock_and_the_water() {
        let (mut context, _) = context("world");
        let answer = ask(
            &mut context,
            Tool::World,
            json!({"wind_speed": 8, "wind_from": 225, "time": 12.5, "paused": true, "living_water": false}),
        );
        let state = &answer["state"];
        assert_eq!(
            (
                state["wind"]["speed"].as_f64(),
                state["wind"]["from"].as_f64()
            ),
            (Some(8.0), Some(225.0))
        );
        assert_eq!(state["time"]["value"], 12.5);
        assert_eq!(state["time"]["paused"], true);
        assert_eq!(state["living_water"], false);
        // the grass and the hour of the day: on and the drawing's own light until they are set
        assert_eq!(
            (&state["plants"], &state["hour"]),
            (&json!(true), &json!(null))
        );
        let lit = ask(
            &mut context,
            Tool::World,
            json!({"plants": false, "hour": 19.5}),
        );
        assert_eq!(
            (&lit["state"]["plants"], &lit["state"]["hour"]),
            (&json!(false), &json!(19.5))
        );
        let drawn = ask(&mut context, Tool::World, json!({"hour": "drawn"}));
        assert_eq!(
            (&drawn["state"]["plants"], &drawn["state"]["hour"]),
            (&json!(false), &json!(null))
        );
        for refused in [
            json!({"hour": 24}),
            json!({"hour": "noon"}),
            json!({"hour": true}),
        ] {
            assert!(
                context.call(Tool::World, refused.clone()).is_err(),
                "{refused}"
            );
        }
        // a paused clock stands, and half a wind keeps the other half
        let again = ask(&mut context, Tool::World, json!({"wind_speed": 3}));
        assert_eq!(again["state"]["time"]["value"], 12.5);
        assert_eq!(again["state"]["wind"]["from"].as_f64(), Some(225.0));
        assert!(context
            .call(Tool::World, json!({"wind_speed": -1}))
            .is_err());
    }

    #[test]
    fn world_holds_the_weather_lets_go_of_it_works_it_out_for_a_day_and_tells_what_is_to_come() {
        let (mut context, _) = context("world-weather");
        let mut world = |arguments: Value| ask(&mut context, Tool::World, arguments);
        let plain = world(json!({}));
        let weather = &plain["state"]["weather"];
        assert_eq!(
            (&weather["cloud_cover"], &weather["day"]),
            (&json!(0.0), &json!(0))
        );
        // a headless world's land is at once as wet as its rain makes it
        let wet = world(json!({"cloud_cover": 1, "rain": 30, "temperature": 9}));
        let weather = &wet["state"]["weather"];
        assert_eq!(
            (&weather["wetness"], &weather["temperature"]),
            (&json!(1.0), &json!(9.0))
        );
        // let go of all of it, it is the weather of the seed, the day and the hour, but for what is held after
        let day = world(json!({
            "release": "all", "weather_seed": 2, "weather_day": 4, "hour": 10, "wind_speed": 3, "forecast": 3
        }));
        let weather = &day["state"]["weather"];
        assert_eq!(
            (
                &weather["seed"],
                &weather["day"],
                &weather["hour"],
                &weather["held"]
            ),
            (&json!(2), &json!(4), &json!(10.0), &json!(["wind_speed"]))
        );
        assert!(weather["rain"].as_f64().unwrap() > 1.0, "{weather}");
        let told = day["forecast"].as_str().unwrap();
        assert!(told.contains("a depression passes"), "{told}");
        assert_eq!(
            told.lines()
                .filter(|line| line.contains(" 3.0 m/s"))
                .count(),
            3,
            "{told}"
        );
        assert!(
            world(json!({}))["forecast"].is_null(),
            "only when it is asked for"
        );
    }

    #[test]
    fn world_holds_a_thunderstorm_and_tells_its_lightning_with_the_thunder_at_the_camera() {
        let (mut context, _) = context("world-thunderstorm");
        let mut world = |arguments: Value| ask(&mut context, Tool::World, arguments);
        assert_eq!(
            world(json!({"lightning": 60}))["lightning"],
            "no thunderstorm\n"
        );
        let storm = world(json!({"thunder": 1, "lightning": 600}));
        assert_eq!(storm["state"]["weather"]["cloud_cover"], 1.0);
        let told = storm["lightning"].as_str().unwrap();
        // ten a minute
        assert!((70..130).contains(&told.lines().count()), "{told}");
        assert!(
            told.contains("the ground") && told.contains(" s, at "),
            "{told}"
        );
        // a sky that is held after it ends it
        let calm = world(json!({"cloud_cover": 0.2, "lightning": 60}));
        assert_eq!(calm["lightning"], "no thunderstorm\n");
        assert_eq!(calm["state"]["weather"]["rain"], 0.0);
    }

    #[test]
    fn world_returns_every_look_key_and_sets_some_all_or_nothing() {
        let (mut context, _) = context("world-look");
        let all = ask(&mut context, Tool::World, json!({}));
        let look = &all["state"]["look"];
        assert_eq!(look["shallow_amount"], 0.55);
        assert_eq!(look["foam_colour"].as_array().unwrap().len(), 3);
        assert!(look.as_object().unwrap().len() >= 35);
        let set = ask(
            &mut context,
            Tool::World,
            json!({"look": {"shallow_amount": 0.25, "mark_colour": [1, 1, 1]}}),
        );
        assert_eq!(set["state"]["look"]["shallow_amount"], 0.25);
        assert_eq!(set["state"]["look"]["mark_colour"], json!([1.0, 1.0, 1.0]));
        // one wrong key refuses the whole call, the clock included
        let why = context
            .call(
                Tool::World,
                json!({"time": 5, "look": {"shallow_amount": 0.9, "nonsense": 1}}),
            )
            .unwrap_err();
        assert!(
            why.message().contains("`nonsense` is not a key"),
            "{}",
            why.message()
        );
        let again = ask(&mut context, Tool::World, json!({}));
        assert_eq!(again["state"]["look"]["shallow_amount"], 0.25);
        assert_eq!(again["state"]["time"]["value"], 0.0);
        let why = context
            .call(Tool::World, json!({"look": {"shallow_amount": 9}}))
            .unwrap_err();
        assert!(
            why.message().contains("out of its range 0 to 1"),
            "{}",
            why.message()
        );
    }

    #[test]
    fn world_sets_the_debug_view_by_name_and_says_what_its_colours_mean() {
        let (mut context, _) = context("world-debug");
        assert_eq!(
            ask(&mut context, Tool::World, json!({}))["state"]["debug"],
            "off"
        );
        let answer = ask(&mut context, Tool::World, json!({"debug": "flow"}));
        assert_eq!(answer["state"]["debug"], "flow");
        assert!(
            answer["legend"].as_str().unwrap().contains("hue"),
            "{answer}"
        );
        // the other settings are left as they were, and off is the look again
        assert_eq!(answer["state"]["living_water"], true);
        let off = ask(&mut context, Tool::World, json!({"debug": "off"}));
        assert_eq!(off["state"]["debug"], "off");
        assert!(off.get("legend").is_none());
        let why = context
            .call(Tool::World, json!({"debug": "smoke"}))
            .unwrap_err();
        assert!(
            why.message().contains("depth, flow, kind"),
            "{}",
            why.message()
        );
    }

    #[test]
    #[ignore = "lays a map out with the generator, seconds each: cargo test -p atrium-map -- --ignored"]
    fn the_map_lists_the_mouth_and_the_canal_join() {
        let (mut context, _) = laid_out_context("map");
        let map = ask(&mut context, Tool::Map, json!({}));
        assert_eq!(map["seed"], 1);
        assert_eq!(map["size"]["tiles"], 780);
        assert_eq!(map["counts"]["sea"], 131);
        let features = map["water_features"].as_array().unwrap();
        let near = |kind: &str, east: f64, north: f64, within: f64| {
            features.iter().any(|feature| {
                feature["feature"] == kind
                    && (feature["east"].as_f64().unwrap() - east).abs() <= within
                    && (feature["north"].as_f64().unwrap() - north).abs() <= within
            })
        };
        assert!(
            near("mouth", 213.0, -421.0, 30.0),
            "the mouth of the river: {features:?}"
        );
        assert!(
            near("line_meets_open_water", 334.0, -345.0, 10.0),
            "the canal joins the river: {features:?}"
        );
        assert_eq!(map["water_feature_counts"]["pond"], 3);
        assert_eq!(map["water_feature_counts"]["closed_lake"], 1);
        assert_eq!(
            map["not_found"].as_array().unwrap().len(),
            3,
            "what could not be found is said"
        );
        let without = ask(&mut context, Tool::Map, json!({"water_features": false}));
        assert!(without.get("water_features").is_none());
    }

    #[test]
    fn paint_changes_the_map_and_undo_takes_it_back() {
        let (mut context, _) = context("paint");
        let before = ask(&mut context, Tool::Map, json!({"water_features": false}));
        let painted = ask(
            &mut context,
            Tool::Paint,
            json!({"tool": "wood", "row": 3, "column": 4}),
        );
        let was = painted["tile"]["kind"].clone();
        assert_eq!(painted["changed"], true, "{painted}");
        assert_eq!(was, "wood");
        let after = ask(&mut context, Tool::Map, json!({"water_features": false}));
        assert!(after["revision"].as_u64() > before["revision"].as_u64());
        assert_eq!(
            after["counts"]["wood"].as_u64(),
            Some(before["counts"]["wood"].as_u64().unwrap() + 1)
        );
        let undone = ask(&mut context, Tool::Undo, json!({}));
        assert_eq!(undone["changed"], true);
        let back = ask(&mut context, Tool::Map, json!({"water_features": false}));
        assert_eq!(back["counts"], before["counts"]);
        assert!(
            context
                .call(Tool::Paint, json!({"tool": "wood", "row": 3}))
                .is_err(),
            "half a place"
        );
    }

    /// A headless world on one tile of pasture at row 0, column 0, with a lake painted east of it.
    fn pasture_and_lake_context(name: &str) -> Context {
        let write_root = scratch(name);
        let roots = Roots::new(None, Some(&write_root)).unwrap();
        let source = MapSource {
            blank: Some(TileKind::Pasture),
            ..start_map()
        };
        let world = Headless::new(
            &source,
            (640, 400),
            1.0,
            Choice::Kind(TileKind::Pasture),
            false,
            2,
        )
        .unwrap();
        let mut context = Context::headless(roots, Box::new(world));
        for (row, column, kind) in [(0, 1, "lake"), (0, 2, "pasture")] {
            ask(
                &mut context,
                Tool::Paint,
                json!({"tool": kind, "row": row, "column": column}),
            );
        }
        context
    }

    #[test]
    fn the_days_since_a_storm_are_said_read_cleared_and_undone_as_a_step_of_the_map_and_the_s_key_steps_them(
    ) {
        let mut context = pasture_and_lake_context("storm");
        let read = |context: &mut Context| ask(context, Tool::Storm, json!({}));
        let first = read(&mut context);
        assert_eq!(first["days_since_storm"], json!(null));
        assert_eq!(first["changed"], false);
        let said = ask(&mut context, Tool::Storm, json!({"days": 3}));
        assert_eq!(
            (said["days_since_storm"].clone(), said["changed"].clone()),
            (json!(3), json!(true))
        );
        assert!(said["revision"].as_u64() > first["revision"].as_u64());
        // the map says it, and reading is no edit
        let map = ask(&mut context, Tool::Map, json!({"water_features": false}));
        assert_eq!(map["days_since_storm"], 3);
        assert_eq!(read(&mut context)["revision"], said["revision"]);
        // the same again is no step
        let again = ask(&mut context, Tool::Storm, json!({"days": 3}));
        assert_eq!(again["changed"], false);
        assert_eq!(again["revision"], said["revision"]);
        assert!(again["note"].as_str().unwrap().contains("already"));
        // a step of the history: undo takes it back
        assert_eq!(ask(&mut context, Tool::Undo, json!({}))["changed"], true);
        assert_eq!(read(&mut context)["days_since_storm"], json!(null));
        use crate::control::world::World;
        // the S key goes through the steps and back to nothing, each an edit of the map, and shift is nothing
        let mut world = Headless::new(
            &start_map(),
            (640, 400),
            1.0,
            Choice::Kind(TileKind::Pasture),
            false,
            2,
        )
        .unwrap();
        let mut seen = Vec::new();
        for _ in 0..5 {
            let before = world.revision();
            let days = crate::control::keys::step_storm(&mut world, false).unwrap();
            assert!(world.revision() > before);
            seen.push(days);
        }
        assert_eq!(seen, [Some(1), Some(28), Some(56), None, Some(1)]);
        assert_eq!(
            crate::control::keys::step_storm(&mut world, true).unwrap(),
            None
        );
        assert_eq!(world.map().days_since_storm(), None);
        ask(&mut context, Tool::Storm, json!({"days": 40}));
        let cleared = ask(&mut context, Tool::Storm, json!({"clear": true}));
        assert_eq!(
            (
                cleared["days_since_storm"].clone(),
                cleared["changed"].clone()
            ),
            (json!(null), json!(true))
        );
        for wrong in [
            json!({"days": 2, "clear": true}),
            json!({"days": -2}),
            json!({"weeks": 2}),
        ] {
            assert!(matches!(
                context.call(Tool::Storm, wrong),
                Err(commands::ToolError::InvalidParams(_))
            ));
        }
    }

    /// A headless world on the Dutch start map of 20 by 16, seed 1, not laid out.
    fn small_dutch_context(name: &str) -> Context {
        let roots = Roots::new(None, Some(&scratch(name))).unwrap();
        let source = MapSource {
            start: Start::new(20, 16).unwrap(),
            start_size: (20, 16),
            ..start_map()
        };
        let world = Headless::new(
            &source,
            (640, 400),
            1.0,
            Choice::Kind(TileKind::Pasture),
            false,
            2,
        )
        .unwrap();
        Context::headless(roots, Box::new(world))
    }

    fn chalk_tiles(context: &mut Context) -> u64 {
        let map = ask(context, Tool::Map, json!({"water_features": false}));
        map["counts"]["chalk"].as_u64().unwrap_or(0)
    }

    #[test]
    fn start_replaces_the_map_by_another_start_map_and_refuses_to_lose_a_hand_made_change() {
        let mut context = small_dutch_context("start");
        let first = ask(&mut context, Tool::Start, json!({}));
        assert_eq!(
            (
                first["columns"].clone(),
                first["rows"].clone(),
                first["coast"].clone(),
                first["seed"].clone()
            ),
            (json!(20), json!(16), json!("dutch"), json!(1))
        );
        assert_eq!(first["changed"], false);
        assert_eq!(chalk_tiles(&mut context), 0);
        assert!(context.mode().contains("a 20x16 dutch start map, seed 1"));

        let chalk = ask(
            &mut context,
            Tool::Start,
            json!({"coast": "chalk", "columns": 30, "rows": 26, "seed": 3}),
        );
        assert_eq!(chalk["changed"], true);
        assert!(chalk["revision"].as_u64() > first["revision"].as_u64());
        assert_eq!(
            (
                chalk["columns"].clone(),
                chalk["rows"].clone(),
                chalk["coast"].clone(),
                chalk["seed"].clone()
            ),
            (json!(30), json!(26), json!("chalk"), json!(3))
        );
        assert!(chalk_tiles(&mut context) > 0, "the map is of chalk now");
        let map = ask(&mut context, Tool::Map, json!({"water_features": false}));
        assert_eq!(
            (map["seed"].clone(), map["size"]["rows"]["last"].clone()),
            (json!(3), json!(25))
        );
        assert!(
            context.mode().contains("a 30x26 chalk start map, seed 3"),
            "{}",
            context.mode()
        );
        // another start map is another map: undo does not cross it
        assert_eq!(ask(&mut context, Tool::Undo, json!({}))["changed"], false);

        // what is left out stays, and a hand-made change is not lost to a call without `discard`
        ask(
            &mut context,
            Tool::Paint,
            json!({"tool": "wood", "row": 8, "column": 10}),
        );
        let refused = context.call(Tool::Start, json!({"seed": 4})).unwrap_err();
        assert!(
            refused.message().contains("has changes"),
            "{}",
            refused.message()
        );
        assert_eq!(
            ask(&mut context, Tool::Map, json!({"water_features": false}))["seed"],
            3
        );
        let kept = ask(
            &mut context,
            Tool::Start,
            json!({"seed": 4, "discard": true}),
        );
        assert_eq!(
            (
                kept["coast"].clone(),
                kept["columns"].clone(),
                kept["seed"].clone()
            ),
            (json!("chalk"), json!(30), json!(4))
        );
        for wrong in [
            json!({"coast": "atlantis"}),
            json!({"columns": 5}),
            json!({"depth": 1}),
        ] {
            assert!(matches!(
                context.call(Tool::Start, wrong),
                Err(commands::ToolError::InvalidParams(_))
            ));
        }
    }

    #[test]
    fn the_m_and_c_keys_step_the_seed_and_the_coast_and_leave_hand_work_alone() {
        use crate::control::keys::{step_coast, step_seed};
        use crate::control::world::World;
        let source = MapSource {
            start: Start::new(20, 16).unwrap(),
            start_size: (20, 16),
            ..start_map()
        };
        let mut world = Headless::new(
            &source,
            (640, 400),
            1.0,
            Choice::Kind(TileKind::Pasture),
            false,
            2,
        )
        .unwrap();
        assert_eq!(step_seed(&mut world, false).unwrap(), 2);
        assert_eq!(step_seed(&mut world, true).unwrap(), 1);
        assert_eq!(step_seed(&mut world, true).unwrap(), 1, "not under 1");
        let coasts: Vec<_> = (0..4)
            .map(|_| step_coast(&mut world).unwrap().name())
            .collect();
        assert_eq!(coasts, ["chalk", "cornish", "dutch", "chalk"]);
        assert_eq!(world.source().start.coast().name(), "chalk");
        assert_eq!(world.map(), &TileMap::started(&world.source().start, 1));
        let painted = world
            .paint(Place::new(8, 10), Choice::Kind(TileKind::Wood))
            .unwrap();
        assert!(painted.changed);
        let revision = world.revision();
        assert!(step_seed(&mut world, false).is_err());
        assert!(step_coast(&mut world).is_err());
        assert_eq!((world.revision(), world.source().seed), (revision, 1));
    }

    #[test]
    fn a_way_is_drawn_and_erased_as_one_step_each_and_undo_takes_them_back() {
        let mut context = pasture_and_lake_context("way");
        let (east, north) = atrium_tiles::Place::new(0, 0).centre();
        let drawn = ask(
            &mut context,
            Tool::Way,
            json!({"kind": "track", "points": [[east - 10.0, north], [east + 10.0, north + 3.0]]}),
        );
        assert_eq!(drawn["changed"], true, "{drawn}");
        assert_eq!(drawn["way"]["kind"], "track");
        assert_eq!(drawn["way"]["width"], 3.0);
        assert_eq!(drawn["ways"], 1);
        let map = ask(&mut context, Tool::Map, json!({"water_features": false}));
        assert_eq!(map["ways"][0]["kind"], "track");
        assert_eq!(map["generated_path"], true);

        // The middle taken away: two ways, a step of the history.
        let erased = ask(
            &mut context,
            Tool::EraseWay,
            json!({"at": [east, north + 1.5], "radius": 4}),
        );
        assert_eq!(
            (erased["changed"].clone(), erased["ways"].clone()),
            (json!(true), json!(2))
        );
        // Nothing near: nothing changes and the answer says so.
        let nothing = ask(
            &mut context,
            Tool::EraseWay,
            json!({"at": [east, north + 15.0], "radius": 1}),
        );
        assert_eq!(nothing["changed"], false);
        assert!(nothing["note"].as_str().unwrap().contains("no way within"));
        let generated = ask(&mut context, Tool::EraseWay, json!({"generated": true}));
        assert_eq!(generated["generated_path"], false);
        assert_eq!(generated["changed"], true);
        let again = ask(&mut context, Tool::EraseWay, json!({"generated": true}));
        assert_eq!(again["changed"], false);

        // Undo takes back the path, the erased middle and the way, in that order.
        for (ways, generated_path) in [(2, true), (1, true), (0, true)] {
            assert_eq!(ask(&mut context, Tool::Undo, json!({}))["changed"], true);
            let map = ask(&mut context, Tool::Map, json!({"water_features": false}));
            assert_eq!(map["ways"].as_array().unwrap().len(), ways);
            assert_eq!(map["generated_path"], generated_path);
        }
    }

    #[test]
    fn a_way_into_the_lake_or_off_the_map_is_refused_with_where_and_changes_nothing() {
        let mut context = pasture_and_lake_context("way-refused");
        let (east, north) = atrium_tiles::Place::new(0, 0).centre();
        let (lake_east, _) = atrium_tiles::Place::new(0, 1).centre();
        let before = ask(&mut context, Tool::Map, json!({"water_features": false}));
        let refusal = context
            .call(
                Tool::Way,
                json!({"kind": "footpath", "points": [[east, north], [lake_east, north]]}),
            )
            .unwrap_err();
        assert!(
            matches!(&refusal, commands::ToolError::Failed(why) if why.starts_with("the way goes into the lake at ")),
            "{refusal:?}"
        );
        let off = context
            .call(
                Tool::Way,
                json!({"kind": "footpath", "points": [[east, north], [east, north + 200.0]]}),
            )
            .unwrap_err();
        assert!(
            off.message().starts_with("the way leaves the map at "),
            "{off:?}"
        );
        // A kind that is not one, and half the arguments, are the caller's error.
        for wrong in [
            json!({"kind": "road", "points": [[0, 0], [1, 1]]}),
            json!({"kind": "track", "points": [[0, 0]]}),
        ] {
            assert!(matches!(
                context.call(Tool::Way, wrong),
                Err(commands::ToolError::InvalidParams(_))
            ));
        }
        assert!(context.call(Tool::EraseWay, json!({"radius": 3})).is_err());
        let after = ask(&mut context, Tool::Map, json!({"water_features": false}));
        assert_eq!(after["revision"], before["revision"]);
        assert_eq!(after["ways"], before["ways"]);
    }

    #[test]
    fn choose_picks_a_row_of_the_palette_paint_does_not_take_a_path_tool_and_a_headless_world_has_no_drag(
    ) {
        let (mut context, _) = context("choose");
        for row in ["footpath", "track", "erase path", "erase", "wood"] {
            let chosen = ask(&mut context, Tool::Choose, json!({"choice": row}));
            assert_eq!(chosen["choice"], row);
            assert_eq!(chosen["world"], "headless");
        }
        assert!(matches!(
            context.call(Tool::Choose, json!({"choice": "road"})),
            Err(commands::ToolError::InvalidParams(_))
        ));
        // no row: the title says so, and a row chosen again is the choice again
        let none = ask(&mut context, Tool::Choose, json!({"choice": "none"}));
        assert_eq!(none["choice"], "none");
        let again = ask(&mut context, Tool::Choose, json!({"choice": "wood"}));
        assert_eq!(again["choice"], "wood");
        // a path tool draws over the map and is not a tile edit: paint says so and changes nothing
        let painted = ask(
            &mut context,
            Tool::Paint,
            json!({"tool": "footpath", "row": 3, "column": 4}),
        );
        assert_eq!(painted["changed"], false);
        assert!(painted["note"].as_str().unwrap().contains("path"));
        let refusal = context
            .call(
                Tool::Drag,
                json!({"button": "left", "pixels": [[10, 10], [50, 50]]}),
            )
            .unwrap_err();
        assert!(refusal.message().contains("no pointer"), "{refusal:?}");
    }

    #[test]
    fn pointer_in_a_headless_world_says_there_is_none() {
        let (mut context, _) = context("pointer");
        let answer = ask(&mut context, Tool::Pointer, json!({}));
        assert_eq!(answer["world"], "headless");
        assert!(
            answer["pixel"].is_null() && answer["last_click"].is_null(),
            "{answer}"
        );
    }

    #[test]
    fn bench_lists_its_scenarios_without_a_world() {
        let (mut context, _) = context("bench");
        let answer = ask(&mut context, Tool::Bench, json!({"action": "list"}));
        assert!(
            answer["scenarios"].as_array().unwrap().len() >= 7,
            "{answer}"
        );
        assert!(
            context
                .call(Tool::Bench, json!({"action": "approve"}))
                .is_err(),
            "there is no approve"
        );
    }

    #[test]
    fn a_path_outside_the_write_root_is_refused_before_a_picture_is_drawn() {
        let (mut context, _) = context("roots");
        for path in ["../escape.png", "/etc/escape.png"] {
            let why = context
                .call(Tool::Screenshot, json!({"path": path}))
                .unwrap_err();
            assert!(
                why.message().contains("write root") || why.message().contains("outside"),
                "{path}: {}",
                why.message()
            );
        }
        assert!(context
            .call(Tool::Screenshot, json!({"path": "not-a-picture.txt"}))
            .is_err());
    }

    #[test]
    fn every_tool_has_an_example_that_its_schema_allows() {
        for tool in Tool::ALL {
            let schema = commands::schema(tool);
            let example = commands::example(tool);
            let properties = schema["properties"].as_object().unwrap();
            for key in example.as_object().unwrap().keys() {
                assert!(
                    properties.contains_key(key),
                    "{}: the example has `{key}`, the schema does not",
                    tool.name()
                );
            }
            for required in schema["required"].as_array().into_iter().flatten() {
                assert!(
                    example.get(required.as_str().unwrap()).is_some(),
                    "{}: the example lacks `{required}`",
                    tool.name()
                );
            }
            assert!(!commands::title(tool).is_empty() && !commands::description(tool).is_empty());
        }
    }

    #[test]
    #[ignore = "lays a map out with the generator, seconds each: cargo test -p atrium-map -- --ignored"]
    fn something_asked_for_comes_to_the_middle_of_the_view_or_to_a_place_at_a_size() {
        let (mut context, _) = laid_out_context("spawn");
        ask(
            &mut context,
            Tool::World,
            json!({"birds": false, "time": 40, "paused": true}),
        );
        let view = ask(&mut context, Tool::View, json!({"tilt": 0, "metres": 200}));
        let came = ask(&mut context, Tool::Spawn, json!({"what": "herring-gull"}));
        assert_eq!(came["what"], "herring-gull");
        assert!((1.5..=3.5).contains(&came["size"].as_f64().unwrap()));
        let looks_at = &view["camera"];
        assert!((came["east"].as_f64().unwrap() - looks_at["east"].as_f64().unwrap()).abs() < 1.0);
        assert!(
            (came["north"].as_f64().unwrap() - looks_at["north"].as_f64().unwrap()).abs() < 1.0
        );
        assert!((19.5..46.0).contains(&came["seconds"].as_f64().unwrap()));
        assert!(came["note"].is_null(), "{came}");
        let came = ask(
            &mut context,
            Tool::Spawn,
            json!({"what": "herring-gull", "at": [320, -330], "size": 3}),
        );
        assert_eq!(
            (came["east"].as_f64(), came["north"].as_f64()),
            (Some(320.0), Some(-330.0))
        );
        assert_eq!(came["size"], 3.0);
        for what in ["buzzard", "carrion-crow", "white-stork"] {
            let came = ask(&mut context, Tool::Spawn, json!({"what": what}));
            assert_eq!(came["what"], what);
            assert!(came["note"].is_null(), "{came}");
            assert!(came["seconds"].as_f64().unwrap() >= 15.0, "{came}");
        }
        // from too near for its circle it comes and the answer says it flies on
        ask(&mut context, Tool::View, json!({"metres": 30}));
        let came = ask(&mut context, Tool::Spawn, json!({"what": "herring-gull"}));
        assert!(came["note"].as_str().unwrap().contains("zoom out"));
        // what is not a thing that can come, and a size that is none, are refused by name
        for (arguments, says) in [
            (json!({"what": "dragon"}), "herring-gull"),
            (json!({"what": "herring-gull", "size": 0}), "life size"),
            (json!({"what": "herring-gull", "size": 50}), "life size"),
        ] {
            let refused = context.call(Tool::Spawn, arguments).unwrap_err();
            assert!(refused.message().contains(says), "{}", refused.message());
        }
    }

    #[test]
    #[ignore = "lays a map out with the generator, seconds each: cargo test -p atrium-map -- --ignored"]
    fn the_examples_that_need_no_picture_run() {
        let (mut context, _) = laid_out_context("examples");
        for tool in [
            Tool::View,
            Tool::Probe,
            Tool::Pointer,
            Tool::World,
            Tool::Map,
            Tool::Paint,
            Tool::Undo,
            Tool::Way,
            Tool::EraseWay,
            Tool::Choose,
            Tool::Spawn,
        ] {
            context
                .call(tool, commands::example(tool))
                .unwrap_or_else(|why| panic!("{}: {}", tool.name(), why.message()));
        }
    }
}

mod channel {
    use super::*;

    /// A handler of its own, as the window's is: it echoes, fails, panics, or never answers.
    struct Echo {
        seen: AtomicUsize,
    }

    impl Handler for Echo {
        fn handle(&self, method: &str, params: Value) -> Result<Value, Failure> {
            self.seen.fetch_add(1, Ordering::Relaxed);
            match method {
                "echo" => Ok(params),
                "fail" => Err(Failure::new("it failed")),
                "panic" => panic!("a handler that panics"),
                "stall" => {
                    std::thread::sleep(Duration::from_secs(5));
                    Ok(Value::Null)
                }
                other => Err(Failure::new(format!("unknown method `{other}`"))),
            }
        }
    }

    fn small_limits() -> Limits {
        Limits {
            line_bytes: 4096,
            garbage_lines: 3,
            connections: 2,
            request: Duration::from_millis(300),
            line: Duration::from_millis(500),
            idle: Duration::from_secs(5),
        }
    }

    fn server() -> (ControlServer, Arc<Echo>) {
        let handler = Arc::new(Echo {
            seen: AtomicUsize::new(0),
        });
        (
            ControlServer::start(0, handler.clone(), small_limits()).unwrap(),
            handler,
        )
    }

    fn lines_of(stream: &TcpStream) -> BufReader<TcpStream> {
        stream
            .set_read_timeout(Some(Duration::from_secs(5)))
            .unwrap();
        BufReader::new(stream.try_clone().unwrap())
    }

    fn read_reply(reader: &mut BufReader<TcpStream>) -> Value {
        let mut line = String::new();
        reader.read_line(&mut line).unwrap();
        serde_json::from_str(&line).unwrap_or_else(|why| panic!("`{line}`: {why}"))
    }

    #[test]
    #[ignore = "lays a map out with the generator, seconds each: cargo test -p atrium-map -- --ignored"]
    fn a_port_of_zero_is_a_free_loopback_port_and_a_request_is_answered() {
        let (server, _) = server();
        assert_ne!(server.port(), 0);
        let mut connection = Connection::open(server.port()).unwrap();
        assert_eq!(
            connection.ask("echo", json!({"a": 1})).unwrap(),
            json!({"a": 1})
        );
        assert_eq!(connection.ask("fail", json!({})).unwrap_err(), "it failed");
        assert!(connection
            .ask("panic", json!({}))
            .unwrap_err()
            .contains("failed inside"));
        assert_eq!(
            connection.ask("echo", json!(2)).unwrap(),
            json!(2),
            "the connection goes on after a panic"
        );
        // loopback only: the listener's address is 127.0.0.1
        let local = TcpStream::connect(("127.0.0.1", server.port())).unwrap();
        assert!(local.peer_addr().unwrap().ip().is_loopback());
    }

    #[test]
    #[ignore = "lays a map out with the generator, seconds each: cargo test -p atrium-map -- --ignored"]
    fn a_request_that_takes_too_long_is_answered_timeout_and_the_next_is_served() {
        let (server, _) = server();
        let mut connection = Connection::open(server.port()).unwrap();
        assert_eq!(connection.ask("stall", json!({})).unwrap_err(), "timeout");
        assert_eq!(
            connection.ask("echo", json!("after")).unwrap(),
            json!("after")
        );
    }

    #[test]
    #[ignore = "lays a map out with the generator, seconds each: cargo test -p atrium-map -- --ignored"]
    fn garbage_is_answered_until_the_limit_and_then_the_connection_is_closed() {
        let (server, handler) = server();
        let mut stream = TcpStream::connect(("127.0.0.1", server.port())).unwrap();
        let mut reader = lines_of(&stream);
        for _ in 0..2 {
            writeln!(stream, "not json").unwrap();
            assert!(read_reply(&mut reader)["error"]
                .as_str()
                .unwrap()
                .contains("not JSON"));
        }
        writeln!(stream, "not json").unwrap();
        assert!(read_reply(&mut reader)["error"]
            .as_str()
            .unwrap()
            .contains("not JSON"));
        let mut rest = String::new();
        assert_eq!(
            reader.read_line(&mut rest).unwrap(),
            0,
            "closed after the third garbage line"
        );
        assert_eq!(
            handler.seen.load(Ordering::Relaxed),
            0,
            "garbage never reached the handler"
        );
    }

    #[test]
    #[ignore = "lays a map out with the generator, seconds each: cargo test -p atrium-map -- --ignored"]
    fn a_line_over_the_limit_is_answered_and_the_connection_closed() {
        let (server, _) = server();
        let mut stream = TcpStream::connect(("127.0.0.1", server.port())).unwrap();
        let mut reader = lines_of(&stream);
        let mut long = vec![b'a'; 10_000];
        long.push(b'\n');
        stream.write_all(&long).unwrap();
        assert!(read_reply(&mut reader)["error"]
            .as_str()
            .unwrap()
            .contains("longer than 4096"));
        let mut rest = String::new();
        assert_eq!(reader.read_line(&mut rest).unwrap(), 0);
    }

    #[test]
    #[ignore = "lays a map out with the generator, seconds each: cargo test -p atrium-map -- --ignored"]
    fn a_connection_over_the_limit_is_refused_and_a_closed_one_makes_room() {
        let (server, _) = server();
        let mut first = Connection::open(server.port()).unwrap();
        let mut second = Connection::open(server.port()).unwrap();
        first.ask("echo", json!(1)).unwrap();
        second.ask("echo", json!(1)).unwrap();
        let third = TcpStream::connect(("127.0.0.1", server.port())).unwrap();
        let mut reader = lines_of(&third);
        assert!(read_reply(&mut reader)["error"]
            .as_str()
            .unwrap()
            .contains("too many connections"));
        drop(second);
        let mut made_room = false;
        for _ in 0..40 {
            std::thread::sleep(Duration::from_millis(50));
            if Connection::open(server.port())
                .and_then(|mut fourth| fourth.ask("echo", json!(1)))
                .is_ok()
            {
                made_room = true;
                break;
            }
        }
        assert!(made_room, "a closed connection frees its place");
    }

    #[test]
    #[ignore = "lays a map out with the generator, seconds each: cargo test -p atrium-map -- --ignored"]
    fn a_request_without_a_method_is_answered_with_what_a_request_is() {
        let (server, _) = server();
        let mut stream = TcpStream::connect(("127.0.0.1", server.port())).unwrap();
        let mut reader = lines_of(&stream);
        writeln!(stream, r#"{{"id": 5}}"#).unwrap();
        let reply = read_reply(&mut reader);
        assert_eq!(
            (reply["id"].clone(), reply["ok"].clone()),
            (json!(5), json!(false))
        );
    }

    #[test]
    fn the_port_goes_to_a_file_under_the_write_root_and_is_removed() {
        let root = scratch("port-file");
        assert_eq!(port_file::read(&root), None);
        port_file::write(&root, 4242).unwrap();
        assert_eq!(port_file::read(&root), Some(4242));
        port_file::remove(&root);
        assert_eq!(port_file::read(&root), None);
    }

    /// The window's own handler, with a fake screen: the same tools, run through the channel on a world
    /// that is held by the test's thread and answers on it, as the window's event loop does.
    #[test]
    #[ignore = "lays a map out with the generator, seconds each: cargo test -p atrium-map -- --ignored"]
    fn the_tools_run_through_the_channel_on_a_world_held_by_another_thread() {
        type Request = (
            String,
            Value,
            std::sync::mpsc::Sender<Result<Value, Failure>>,
        );
        struct Relay(std::sync::Mutex<std::sync::mpsc::Sender<Request>>);
        impl Handler for Relay {
            fn handle(&self, method: &str, params: Value) -> Result<Value, Failure> {
                let (reply, answer) = std::sync::mpsc::channel();
                self.0
                    .lock()
                    .unwrap()
                    .send((method.to_owned(), params, reply))
                    .map_err(|_| Failure::new("closed"))?;
                answer.recv().unwrap()
            }
        }
        let (requests, incoming) = std::sync::mpsc::channel();
        let server = ControlServer::start(
            0,
            Arc::new(Relay(std::sync::Mutex::new(requests))),
            Limits::STANDARD,
        )
        .unwrap();
        let port = server.port();
        let client = std::thread::spawn(move || {
            let mut connection = Connection::open(port).unwrap();
            let probe = connection
                .ask("probe", json!({"east": 250, "north": -400}))
                .unwrap();
            let refused = connection
                .ask("bench", json!({"action": "list"}))
                .unwrap_err();
            (probe, refused)
        });
        // the "window": this thread owns the world and answers each request in turn
        let (mut owner, _) = laid_out_context("channel-window");
        for _ in 0..2 {
            let (method, params, reply) = incoming.recv_timeout(Duration::from_secs(30)).unwrap();
            let answer = match Tool::from_name(&method) {
                Some(tool) if tool.needs_world() => owner
                    .call(tool, params)
                    .map_err(|why| Failure::new(why.message())),
                _ => Err(Failure::new(format!(
                    "`{method}` runs in the process that is asked"
                ))),
            };
            reply.send(answer).unwrap();
        }
        let (probe, refused) = client.join().unwrap();
        assert_eq!(probe["tile"]["kind"], "lake");
        assert!(refused.contains("runs in the process that is asked"));
    }
    /// The tests that draw with a GPU: `cargo test -p atrium-map -- --ignored gpu::` runs only these.
    mod gpu {
        use super::*;

        #[test]
        #[ignore = "needs a GPU adapter: cargo test -p atrium-map -- --ignored"]
        fn a_screenshot_is_a_png_under_the_write_root_with_its_numbers() {
            if !crate::gpu::adapter_or_loud_skip() {
                return;
            }
            let (mut context, write_root) = laid_out_context("screenshot");
            ask(
                &mut context,
                Tool::World,
                json!({"time": 4.0, "paused": true}),
            );
            let answer = ask(
                &mut context,
                Tool::Screenshot,
                json!({"width": 320, "height": 200}),
            );
            let path = std::path::PathBuf::from(answer["path"].as_str().unwrap());
            assert!(path.starts_with(&write_root), "{path:?}");
            assert_eq!(
                (answer["width"].as_u64(), answer["height"].as_u64()),
                (Some(320), Some(200))
            );
            assert_eq!(answer["state"]["time"]["value"], 4.0);
            let bytes = std::fs::read(&path).unwrap();
            assert_eq!(&bytes[..8], b"\x89PNG\r\n\x1a\n");
            // a picture at another size does not move the world's own view
            let view = ask(&mut context, Tool::View, json!({}));
            assert_eq!(view["size"]["width"], 640);
            // and through MCP the picture arrives as an image block
            let mut server = Server::new(context);
            let mut output = Vec::new();
            server
                .serve(
                    Cursor::new(br#"{"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"screenshot","arguments":{"width":64,"height":40}}}"#.to_vec()),
                    &mut output,
                )
                .unwrap();
            let reply: Value = serde_json::from_slice(&output).unwrap();
            assert_eq!(reply["result"]["content"][1]["type"], "image");
        }
    }
}

// What these tests do not cover: the window itself. `app/control.rs` (the handler that hands a request to
// the event loop) and `app/world.rs` (the window as a `World`: the pointer, the clock, the screenshot of
// the surface's own renderer with its blue-first swizzle) need a display, and nothing here opens one. The
// bridged MCP server is covered only as far as the channel and a fake owner of the world above.
