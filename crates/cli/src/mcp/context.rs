//! What a tool works on: the session it drives (a headless engine of its own,
//! or the running app over the control channel), the roots every file is held
//! to, and what a tool answers with.

use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

use atrium_session::{Engine, EngineError, Roots};
use serde_json::{json, Map, Value};

use super::base64;
use crate::client::Connection;

/// Why a tool did not answer.
#[derive(Debug)]
pub(super) enum ToolError {
    /// The arguments are not the tool's: JSON-RPC `-32602`, as an unknown tool
    /// is.
    InvalidParams(String),
    /// The tool could not do what was asked, and says why: a tool result with
    /// `isError`, which the agent reads and corrects.
    Failed(String),
}

impl ToolError {
    pub(super) fn failed(message: impl Into<String>) -> Self {
        Self::Failed(message.into())
    }

    /// A failure with fields beside its message (a failed script says which
    /// `step` and what `results` came before): the message and those fields
    /// as one JSON object, so the agent reads them all.
    pub(super) fn with_fields(message: &str, fields: Map<String, Value>) -> Self {
        if fields.is_empty() {
            return Self::failed(message);
        }
        let mut object = Map::new();
        object.insert("error".into(), json!(message));
        object.extend(fields);
        Self::Failed(Value::Object(object).to_string())
    }
}

impl From<EngineError> for ToolError {
    fn from(error: EngineError) -> Self {
        Self::failed(error.to_string())
    }
}

/// One block of a tool's answer.
pub(super) enum Block {
    Text(String),
    /// A PNG, as base64 text.
    Image(String),
}

/// What a tool answers with: text blocks, and for a picture an image block.
pub(super) struct ToolOutput {
    blocks: Vec<Block>,
}

impl ToolOutput {
    pub(super) fn text(text: impl Into<String>) -> Self {
        Self {
            blocks: vec![Block::Text(text.into())],
        }
    }

    /// `value` as compact JSON text.
    pub(super) fn json(value: &Value) -> Self {
        Self::text(value.to_string())
    }

    /// A PNG's bytes as an image block.
    pub(super) fn image(png: &[u8]) -> Self {
        Self {
            blocks: vec![Block::Image(base64::encode(png))],
        }
    }

    pub(super) fn and_text(mut self, text: impl Into<String>) -> Self {
        self.blocks.push(Block::Text(text.into()));
        self
    }

    /// The `tools/call` result.
    pub(super) fn into_result(self) -> Value {
        result(self.blocks, false)
    }
}

/// A `tools/call` result of `blocks`.
pub(super) fn result(blocks: Vec<Block>, is_error: bool) -> Value {
    let content: Vec<Value> = blocks
        .into_iter()
        .map(|block| match block {
            Block::Text(text) => json!({"type": "text", "text": text}),
            Block::Image(data) => json!({"type": "image", "data": data, "mimeType": "image/png"}),
        })
        .collect();
    json!({"content": content, "isError": is_error})
}

/// How the server drives a session.
enum Backend {
    /// A stepped session of a scene the agent opens, held by this process.
    Headless { engine: Option<Arc<Engine>> },
    /// The running app or player, over its control channel. The connection
    /// is made again when the app has closed it.
    Bridged {
        port: u16,
        connection: Option<Connection>,
        asked: u64,
    },
}

/// The session, the roots, and the numbering of the files a tool names
/// itself.
pub(super) struct Context {
    roots: Roots,
    backend: Backend,
}

/// Files a tool names itself are numbered, as the control channel's captures
/// are, so two calls in one second do not write one file.
static NAMED: AtomicUsize = AtomicUsize::new(0);

impl Context {
    pub(super) fn headless(roots: Roots) -> Self {
        Self {
            roots,
            backend: Backend::Headless { engine: None },
        }
    }

    pub(super) fn bridged(roots: Roots, port: u16, connection: Connection) -> Self {
        Self {
            roots,
            backend: Backend::Bridged {
                port,
                connection: Some(connection),
                asked: 0,
            },
        }
    }

    pub(super) fn is_bridged(&self) -> bool {
        matches!(self.backend, Backend::Bridged { .. })
    }

    pub(super) fn roots(&self) -> &Roots {
        &self.roots
    }

    /// Make `engine` the session, in place of the one before. Headless only.
    pub(super) fn open(&mut self, engine: Arc<Engine>) {
        if let Backend::Headless { engine: slot } = &mut self.backend {
            *slot = Some(engine);
        }
    }

    /// What the server says of how it is driving, for the agent and the log.
    pub(super) fn mode(&self) -> String {
        match &self.backend {
            Backend::Headless { .. } => {
                "headless: `open_scene` opens a scene as a stepped session with no sound device"
                    .to_owned()
            }
            Backend::Bridged { port, .. } => {
                format!("bridged to the session on 127.0.0.1:{port}")
            }
        }
    }

    /// Send `method` to the session as the control channel takes it, and give
    /// its answer: the engine's own answer in a headless session, the app's
    /// over the channel in a bridged one.
    pub(super) fn call(&mut self, method: &str, params: Value) -> Result<Value, ToolError> {
        match &mut self.backend {
            Backend::Headless { engine } => {
                let engine = engine.as_ref().ok_or_else(|| {
                    ToolError::failed("no scene is open: call `open_scene` first")
                })?;
                engine
                    .request(&self.roots, method, params)
                    .map_err(|failure| ToolError::with_fields(&failure.message, failure.extra))
            }
            Backend::Bridged {
                port,
                connection,
                asked,
            } => {
                // The app closes its connections when it moves the channel to
                // a new engine; ask again on a fresh one rather than fail.
                if connection.as_ref().is_some_and(Connection::is_closed) {
                    *connection = None;
                }
                if connection.is_none() {
                    *connection = Some(Connection::open(*port).map_err(ToolError::failed)?);
                }
                *asked += 1;
                let request = json!({"id": *asked, "method": method, "params": params});
                let reply = connection
                    .as_mut()
                    .expect("a connection was just made")
                    .ask(&request);
                let mut reply = match reply {
                    Ok(reply) => reply,
                    Err(message) => {
                        *connection = None;
                        return Err(ToolError::failed(format!(
                            "{message}; the connection was dropped and the next call makes a new one"
                        )));
                    }
                };
                if reply["ok"] == json!(true) {
                    return Ok(reply["result"].take());
                }
                let message = reply["error"]
                    .as_str()
                    .unwrap_or("the session did not say why")
                    .to_owned();
                let fields = match reply {
                    Value::Object(mut fields) => {
                        for key in ["id", "ok", "error"] {
                            fields.remove(key);
                        }
                        fields
                    }
                    _ => Map::new(),
                };
                Err(ToolError::with_fields(&message, fields))
            }
        }
    }

    /// `path` as a file a tool may read: inside the read root, or inside the
    /// write root, so that what the agent rendered can be analysed.
    pub(super) fn readable(&self, path: &str) -> Result<PathBuf, ToolError> {
        let read = match self.roots.read_path(path) {
            Ok(resolved) => return Ok(resolved),
            Err(error) => error,
        };
        match self.roots.write_path(path) {
            Ok(resolved) => Ok(resolved),
            Err(_) => Err(ToolError::failed(format!(
                "{read}; files this server wrote, inside the write root {}, may be read too",
                self.roots.write_root().display()
            ))),
        }
    }

    /// `path` as a file a tool may write: inside the write root.
    pub(super) fn writable(&self, path: &str) -> Result<PathBuf, ToolError> {
        Ok(self.roots.write_path(path)?)
    }

    /// `<write root>/<folder>/<stem>-<seconds since 1970>-<n>.<extension>`, a
    /// file name the agent did not choose.
    pub(super) fn named_file(&self, folder: &str, stem: &str, extension: &str) -> PathBuf {
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |since| since.as_secs());
        let made = NAMED.fetch_add(1, Ordering::Relaxed);
        self.roots
            .write_root()
            .join(folder)
            .join(format!("{stem}-{now}-{made}.{extension}"))
    }
}
