//! The Model Context Protocol over standard input and output: JSON-RPC 2.0,
//! one message per line, written by hand as SoundCraft's and FieldCraft's
//! servers are (no SDK: the protocol this server speaks is a dozen methods).
//!
//! The input is hostile. A line is at most 16 MiB (a longer one is answered
//! `request too large` and the server goes on), a batch holds at most 100
//! messages, JSON nested deeper than 128 levels is a parse error (serde's own
//! limit), and a tool that panics is a failed tool, not a dead server.

use std::io::{self, BufRead, Write};
use std::panic::{catch_unwind, AssertUnwindSafe};

use serde_json::{json, Map, Value};

use super::context::{result, Block, Context, ToolError};
use super::lines::{read_line, Line};
use super::{prompt, tools};
use tools::Tool;

/// The longest line the server reads (bytes).
pub(super) const MAX_LINE_BYTES: usize = 16 * 1024 * 1024;
/// The most messages in one JSON-RPC batch.
pub(super) const MAX_BATCH_MESSAGES: usize = 100;
/// The protocol revisions spoken, the newest first. A client that asks for one
/// of them gets it; one that asks for another gets the newest.
pub(super) const REVISIONS: [&str; 3] = ["2025-06-18", "2025-03-26", "2024-11-05"];

const PARSE_ERROR: i64 = -32700;
const INVALID_REQUEST: i64 = -32600;
const METHOD_NOT_FOUND: i64 = -32601;
const INVALID_PARAMS: i64 = -32602;
const RESOURCE_NOT_FOUND: i64 = -32002;

/// What an agent is told when it connects.
const INSTRUCTIONS: &str = "Atrium renders an environment of sounds around a listener, and \
this server lets you change it with commands and then measure what it plays. Call \
`list_commands` for what can be done, `execute` or `batch` to do it, `render` or `capture` to \
record what the session plays and have it analysed, and `analyse` or `compare` to measure files. \
Do not say how something sounds without measuring it: levels are calibrated dB SPL. Read the \
prompt `atrium-listening` first. Every file you read or write must lie inside the roots this \
server was started with.";

/// A JSON-RPC error: its code and words.
struct RpcError {
    code: i64,
    message: String,
}

impl RpcError {
    fn new(code: i64, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
        }
    }

    fn invalid_params(message: impl Into<String>) -> Self {
        Self::new(INVALID_PARAMS, message)
    }
}

/// `{"jsonrpc": "2.0", "id": …, "error": {…}}`.
fn error_reply(id: Value, code: i64, message: impl Into<String>) -> Value {
    json!({"jsonrpc": "2.0", "id": id, "error": {"code": code, "message": message.into()}})
}

/// The server: what the tools work on, and the loop that reads lines.
pub(super) struct Server {
    context: Context,
}

impl Server {
    pub(super) fn new(context: Context) -> Self {
        Self { context }
    }

    /// Answer every line of `input` on `output` until the input ends.
    pub(super) fn serve(
        &mut self,
        mut input: impl BufRead,
        mut output: impl Write,
    ) -> io::Result<()> {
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

    /// The reply to one line: a message, or a batch of them.
    fn handle_line(&mut self, line: &[u8]) -> Option<Value> {
        let parsed: Value = match serde_json::from_slice(line) {
            Ok(parsed) => parsed,
            Err(error) => {
                return Some(error_reply(
                    Value::Null,
                    PARSE_ERROR,
                    format!("parse error: {error}"),
                ))
            }
        };
        match parsed {
            Value::Array(messages) => self.handle_batch(messages),
            message => self.handle_message(message),
        }
    }

    /// A JSON-RPC batch: the replies to its messages that have one, as an
    /// array, and nothing if none has.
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

    /// The reply to one message; none for a notification, and for what a
    /// client says in reply to us (this server asks nothing).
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
        // No id: a notification. None of them asks anything of this server.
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

    /// What `method` answers.
    fn request(&mut self, method: &str, params: Option<Value>) -> Result<Value, RpcError> {
        match method {
            "initialize" => self.initialize(params),
            "ping" => Ok(json!({})),
            "tools/list" => {
                no_cursor(params)?;
                Ok(json!({"tools": tools::list()}))
            }
            "tools/call" => self.call_tool(params),
            "prompts/list" => {
                no_cursor(params)?;
                Ok(json!({"prompts": [{
                    "name": prompt::NAME,
                    "title": "Listening with Atrium",
                    "description": prompt::description(),
                    "arguments": [],
                }]}))
            }
            "prompts/get" => get_prompt(params),
            "resources/list" => {
                no_cursor(params)?;
                Ok(json!({"resources": [{
                    "uri": prompt::URI,
                    "name": prompt::NAME,
                    "title": "Listening with Atrium",
                    "description": prompt::description(),
                    "mimeType": "text/markdown",
                }]}))
            }
            "resources/templates/list" => Ok(json!({"resourceTemplates": []})),
            "resources/read" => read_resource(params),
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
            "capabilities": {
                "tools": {"listChanged": false},
                "prompts": {"listChanged": false},
                "resources": {"subscribe": false, "listChanged": false},
            },
            "serverInfo": {
                "name": "atrium",
                "title": "Atrium",
                "version": env!("CARGO_PKG_VERSION"),
            },
            "instructions": format!("{INSTRUCTIONS} This server is {}.", self.context.mode()),
        }))
    }

    /// `tools/call`: an unknown tool or arguments that do not fit are
    /// `-32602`; a tool that fails is a result that says `isError`.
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
        match catch_unwind(AssertUnwindSafe(|| tool.call(context, arguments))) {
            Ok(Ok(output)) => Ok(output.into_result()),
            Ok(Err(ToolError::InvalidParams(message))) => {
                Err(RpcError::invalid_params(format!("{name}: {message}")))
            }
            Ok(Err(ToolError::Failed(message))) => Ok(result(vec![Block::Text(message)], true)),
            Err(_) => Ok(result(
                vec![Block::Text(format!(
                    "`{name}` failed inside the server; see its standard error. The server is \
                     still running"
                ))],
                true,
            )),
        }
    }
}

/// `params` as an object: absent or `null` is an empty one.
fn object(params: Option<Value>) -> Result<Map<String, Value>, RpcError> {
    match params {
        None | Some(Value::Null) => Ok(Map::new()),
        Some(Value::Object(object)) => Ok(object),
        Some(_) => Err(RpcError::invalid_params("`params` is an object")),
    }
}

/// A list that comes in one page takes no continuation: only `null` or none.
fn no_cursor(params: Option<Value>) -> Result<(), RpcError> {
    match object(params)?.get("cursor") {
        None | Some(Value::Null) => Ok(()),
        Some(_) => Err(RpcError::invalid_params(
            "the list comes in one page: there is no cursor to continue from",
        )),
    }
}

/// `prompts/get`: the skill's text as the user's message.
fn get_prompt(params: Option<Value>) -> Result<Value, RpcError> {
    let params = object(params)?;
    match params.get("name").and_then(Value::as_str) {
        Some(prompt::NAME) => {}
        Some(other) => {
            return Err(RpcError::invalid_params(format!(
                "unknown prompt `{other}`; the prompt is `{}`",
                prompt::NAME
            )))
        }
        None => return Err(RpcError::invalid_params("`name` is a prompt's name")),
    }
    let arguments_given = params
        .get("arguments")
        .is_some_and(|arguments| !arguments.is_null() && arguments != &json!({}));
    if arguments_given {
        return Err(RpcError::invalid_params(format!(
            "`{}` takes no arguments",
            prompt::NAME
        )));
    }
    Ok(json!({
        "description": prompt::description(),
        "messages": [{
            "role": "user",
            "content": {"type": "text", "text": prompt::LISTENING},
        }],
    }))
}

/// `resources/read`: the skill's text, the one resource.
fn read_resource(params: Option<Value>) -> Result<Value, RpcError> {
    let params = object(params)?;
    let uri = params
        .get("uri")
        .and_then(Value::as_str)
        .ok_or_else(|| RpcError::invalid_params("`uri` is a resource's address"))?;
    if uri != prompt::URI {
        return Err(RpcError::new(
            RESOURCE_NOT_FOUND,
            format!("no resource `{uri}`; the resource is `{}`", prompt::URI),
        ));
    }
    Ok(json!({"contents": [{
        "uri": prompt::URI,
        "mimeType": "text/markdown",
        "text": prompt::LISTENING,
    }]}))
}
