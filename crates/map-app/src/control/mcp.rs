//! The Model Context Protocol over standard input and output: JSON-RPC 2.0, one message per line,
//! written by hand in the shape of the sound side's server (`crates/cli/src/mcp/protocol.rs`; no SDK:
//! the protocol is a dozen methods). Every tool is a thin translation onto `commands`.
//!
//! The input is hostile. A line is at most 16 MiB (a longer one is answered `request too large` and the
//! server goes on), a batch holds at most 100 messages, JSON nested deeper than 128 levels is a parse
//! error (serde's own limit), and a tool that panics is a failed tool, not a dead server. Standard
//! output carries protocol messages only.

use std::io::{self, BufRead, Write};
use std::panic::{catch_unwind, AssertUnwindSafe};

use serde_json::{json, Map, Value};

use super::channel::lines::{read_line, Line};
use super::commands::{self, Tool, ToolError};
use super::context::Context;

/// The longest line the server reads (bytes).
pub const MAX_LINE_BYTES: usize = 16 * 1024 * 1024;
/// The most messages in one JSON-RPC batch.
pub const MAX_BATCH_MESSAGES: usize = 100;
/// The most bytes of a picture that are sent back as an image block; a larger one is only named.
const MOST_IMAGE_BYTES: u64 = 8 * 1024 * 1024;
/// The protocol revisions spoken, the newest first.
pub const REVISIONS: [&str; 3] = ["2025-06-18", "2025-03-26", "2024-11-05"];

const PARSE_ERROR: i64 = -32700;
const INVALID_REQUEST: i64 = -32600;
const METHOD_NOT_FOUND: i64 = -32601;
const INVALID_PARAMS: i64 = -32602;

const INSTRUCTIONS: &str = "The atrium map: a hex-tile landscape with living water. Use `screenshot` to see it and \
`probe` to ask what is at a point (the tile, the ground height, and for water its kind, depth, flow and sea \
share, as the shader is given them) instead of guessing from a picture; `map` lists the water features with \
positions (mouths, places a line meets open water, closed lakes, ponds) and the fences, gates, stiles and bridges; `view` moves the camera and `world` sets \
wind, time and the living water; `pointer` says what the person is pointing at; `paint`, `way`, `erase_way`, `storm`, `start` and `undo` edit the map \
(`way` draws a path; `erase_way` takes a stretch of a drawn path, or the generated path, away; `storm` says how many days \
it is since a storm, which the bar and the muis of a sandy beach follow; `start` replaces the map by another start map: its size, coast or seed); `choose` picks a row of \
the palette (footpath, track and erase path draw and erase paths with the left drag) and `drag` moves the pointer with a \
button down through the window's own input, so a person's drawing can be driven; \
`bench` draws the shader bench's scenarios. Files you write go only under the write root; files you read only under the read root.";

struct RpcError {
    code: i64,
    message: String,
}

impl RpcError {
    fn new(code: i64, message: impl Into<String>) -> RpcError {
        RpcError {
            code,
            message: message.into(),
        }
    }

    fn invalid_params(message: impl Into<String>) -> RpcError {
        RpcError::new(INVALID_PARAMS, message)
    }
}

fn error_reply(id: Value, code: i64, message: impl Into<String>) -> Value {
    json!({"jsonrpc": "2.0", "id": id, "error": {"code": code, "message": message.into()}})
}

/// The server: what the tools work on, and the loop that reads lines.
pub struct Server {
    context: Context,
}

impl Server {
    pub fn new(context: Context) -> Server {
        Server { context }
    }

    /// Answer every line of `input` on `output` until the input ends.
    pub fn serve(&mut self, mut input: impl BufRead, mut output: impl Write) -> io::Result<()> {
        loop {
            let reply = match read_line(&mut input, MAX_LINE_BYTES)? {
                Line::End => return Ok(()),
                Line::TooLong => Some(error_reply(
                    Value::Null,
                    INVALID_REQUEST,
                    format!("request too large: a line is at most {MAX_LINE_BYTES} bytes"),
                )),
                Line::Text(line) => {
                    if line.iter().all(u8::is_ascii_whitespace) {
                        continue;
                    }
                    self.handle_line(&line)
                }
            };
            if let Some(reply) = reply {
                writeln!(output, "{reply}")?;
                output.flush()?;
            }
        }
    }

    fn handle_line(&mut self, line: &[u8]) -> Option<Value> {
        let parsed: Value = match serde_json::from_slice(line) {
            Ok(parsed) => parsed,
            Err(why) => {
                return Some(error_reply(
                    Value::Null,
                    PARSE_ERROR,
                    format!("parse error: {why}"),
                ))
            }
        };
        match parsed {
            Value::Array(messages) => self.handle_batch(messages),
            message => self.handle_message(message),
        }
    }

    fn handle_batch(&mut self, messages: Vec<Value>) -> Option<Value> {
        if messages.is_empty() {
            return Some(error_reply(
                Value::Null,
                INVALID_REQUEST,
                "a batch holds at least one message",
            ));
        }
        if messages.len() > MAX_BATCH_MESSAGES {
            return Some(error_reply(
                Value::Null,
                INVALID_REQUEST,
                format!(
                    "a batch holds at most {MAX_BATCH_MESSAGES} messages, not {}",
                    messages.len()
                ),
            ));
        }
        let replies: Vec<Value> = messages
            .into_iter()
            .filter_map(|message| self.handle_message(message))
            .collect();
        (!replies.is_empty()).then_some(Value::Array(replies))
    }

    fn handle_message(&mut self, message: Value) -> Option<Value> {
        let Value::Object(mut object) = message else {
            return Some(error_reply(
                Value::Null,
                INVALID_REQUEST,
                "a message is a JSON object",
            ));
        };
        let id = object.remove("id");
        let method = object
            .get("method")
            .and_then(Value::as_str)
            .map(str::to_owned);
        let Some(method) = method else {
            if id.is_some() && (object.contains_key("result") || object.contains_key("error")) {
                return None;
            }
            return Some(error_reply(
                id.filter(|id| id.is_string() || id.is_number())
                    .unwrap_or(Value::Null),
                INVALID_REQUEST,
                "a request has a `method`",
            ));
        };
        if object.get("jsonrpc") != Some(&json!("2.0")) {
            return Some(error_reply(
                id.unwrap_or(Value::Null),
                INVALID_REQUEST,
                "`jsonrpc` is \"2.0\"",
            ));
        }
        // no id: a notification, which asks nothing of this server
        let id = id?;
        if !(id.is_string() || id.is_number()) {
            return Some(error_reply(
                Value::Null,
                INVALID_REQUEST,
                "an `id` is a string or a number",
            ));
        }
        let params = object.remove("params");
        Some(match self.request(&method, params) {
            Ok(result) => json!({"jsonrpc": "2.0", "id": id, "result": result}),
            Err(error) => error_reply(id, error.code, error.message),
        })
    }

    fn request(&mut self, method: &str, params: Option<Value>) -> Result<Value, RpcError> {
        match method {
            "initialize" => self.initialize(params),
            "ping" => Ok(json!({})),
            "tools/list" => {
                no_cursor(params)?;
                Ok(json!({"tools": tool_list()}))
            }
            "tools/call" => self.call_tool(params),
            other => Err(RpcError::new(
                METHOD_NOT_FOUND,
                format!("method not found: `{other}`"),
            )),
        }
    }

    fn initialize(&self, params: Option<Value>) -> Result<Value, RpcError> {
        let params = object(params)?;
        let asked = params
            .get("protocolVersion")
            .and_then(Value::as_str)
            .ok_or_else(|| RpcError::invalid_params("`protocolVersion` is a revision's date"))?;
        let revision = REVISIONS
            .into_iter()
            .find(|revision| *revision == asked)
            .unwrap_or(REVISIONS[0]);
        Ok(json!({
            "protocolVersion": revision,
            "capabilities": {"tools": {"listChanged": false}},
            "serverInfo": {"name": "atrium-map", "title": "Atrium map", "version": env!("CARGO_PKG_VERSION")},
            "instructions": format!("{INSTRUCTIONS} This server is {}.", self.context.mode()),
        }))
    }

    /// `tools/call`: an unknown tool or arguments that do not fit are `-32602`; a tool that fails is a
    /// result that says `isError`.
    fn call_tool(&mut self, params: Option<Value>) -> Result<Value, RpcError> {
        let params = object(params)?;
        let name = params
            .get("name")
            .and_then(Value::as_str)
            .ok_or_else(|| RpcError::invalid_params("`name` is a tool's name"))?;
        let tool = Tool::from_name(name).ok_or_else(|| {
            let names: Vec<&str> = Tool::ALL.into_iter().map(Tool::name).collect();
            RpcError::invalid_params(format!(
                "unknown tool `{name}`; the tools are {}",
                names.join(", ")
            ))
        })?;
        let arguments = match params.get("arguments") {
            None | Some(Value::Null) => Value::Null,
            Some(arguments @ Value::Object(_)) => arguments.clone(),
            Some(_) => return Err(RpcError::invalid_params("`arguments` is an object")),
        };
        let context = &mut self.context;
        match catch_unwind(AssertUnwindSafe(|| context.call(tool, arguments))) {
            Ok(Ok(answer)) => Ok(self.result_of(tool, &answer)),
            Ok(Err(ToolError::InvalidParams(message))) => {
                Err(RpcError::invalid_params(format!("{name}: {message}")))
            }
            Ok(Err(ToolError::Failed(message))) => Ok(content(vec![text(message)], true)),
            Err(_) => Ok(content(
                vec![text(format!("`{name}` failed inside the server; see its standard error. The server is still running"))],
                true,
            )),
        }
    }

    /// The answer as text, and for a screenshot the picture as an image block, read from the file the tool
    /// wrote if it is inside the write root and not larger than `MOST_IMAGE_BYTES`.
    fn result_of(&self, tool: Tool, answer: &Value) -> Value {
        let mut blocks = vec![text(answer.to_string())];
        if tool == Tool::Screenshot {
            if let Some(path) = answer["path"].as_str() {
                match self.picture(path) {
                    Ok(png) => blocks.push(
                        json!({"type": "image", "data": base64(&png), "mimeType": "image/png"}),
                    ),
                    Err(why) => blocks.push(text(format!("(the picture is not attached: {why})"))),
                }
            }
        }
        content(blocks, false)
    }

    fn picture(&self, path: &str) -> Result<Vec<u8>, String> {
        let resolved = self.context.roots().write_path(path)?;
        let length = std::fs::metadata(&resolved)
            .map_err(|why| why.to_string())?
            .len();
        if length > MOST_IMAGE_BYTES {
            return Err(format!("it is {length} bytes; open the file"));
        }
        std::fs::read(&resolved).map_err(|why| why.to_string())
    }
}

fn base64(bytes: &[u8]) -> String {
    crate::bench::sheet::base64(bytes)
}

fn text(message: String) -> Value {
    json!({"type": "text", "text": message})
}

fn content(blocks: Vec<Value>, is_error: bool) -> Value {
    json!({"content": blocks, "isError": is_error})
}

/// The `tools/list` result's tools: name, description and input schema.
pub fn tool_list() -> Vec<Value> {
    Tool::ALL
        .into_iter()
        .map(|tool| {
            json!({
                "name": tool.name(),
                "title": commands::title(tool),
                "description": format!(
                    "{}\nExample arguments: {}",
                    commands::description(tool),
                    commands::example(tool)
                ),
                "inputSchema": commands::schema(tool),
            })
        })
        .collect()
}

fn object(params: Option<Value>) -> Result<Map<String, Value>, RpcError> {
    match params {
        None | Some(Value::Null) => Ok(Map::new()),
        Some(Value::Object(object)) => Ok(object),
        Some(_) => Err(RpcError::invalid_params("`params` is an object")),
    }
}

fn no_cursor(params: Option<Value>) -> Result<(), RpcError> {
    match object(params)?.get("cursor") {
        None | Some(Value::Null) => Ok(()),
        Some(_) => Err(RpcError::invalid_params(
            "the list comes in one page: there is no cursor to continue from",
        )),
    }
}
