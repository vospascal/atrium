//! What a tool call is run against: a headless world held by this process, or the running window over its
//! control channel; and the roots every file is held to. The MCP server and `atrium-map call` both run
//! their tools through it, so the two cannot differ.

use serde_json::Value;

use super::channel::client::Connection;
use super::commands::{self, Tool, ToolError};
use super::roots::Roots;
use super::world::World;

enum Backend {
    /// A world of this process: the command line's own offscreen renderer on a map it was given.
    Headless(Box<dyn World>),
    /// The running window. The connection is made again when the window has closed it.
    Bridged {
        port: u16,
        connection: Option<Connection>,
    },
}

pub struct Context {
    roots: Roots,
    backend: Backend,
}

impl Context {
    pub fn headless(roots: Roots, world: Box<dyn World>) -> Context {
        Context {
            roots,
            backend: Backend::Headless(world),
        }
    }

    /// Bridged to the window on `port`; the connection is made now, so a port nothing answers on is found
    /// at once and not at the first call.
    pub fn bridged(roots: Roots, port: u16) -> Result<Context, String> {
        let connection = Connection::open(port)?;
        Ok(Context {
            roots,
            backend: Backend::Bridged {
                port,
                connection: Some(connection),
            },
        })
    }

    pub fn roots(&self) -> &Roots {
        &self.roots
    }

    /// What the server says of how it is driving, for the agent and the log.
    pub fn mode(&self) -> String {
        match &self.backend {
            Backend::Headless(world) => format!(
                "headless: a map of its own ({}) drawn by the command line's offscreen renderer; nothing is on screen",
                world.source_description()
            ),
            Backend::Bridged { port, .. } => format!("bridged to the window on 127.0.0.1:{port}: what you do shows there"),
        }
    }

    pub fn call(&mut self, tool: Tool, arguments: Value) -> Result<Value, ToolError> {
        if !tool.needs_world() {
            return commands::call_without_world(tool, &self.roots, arguments);
        }
        match &mut self.backend {
            Backend::Headless(world) => {
                commands::call(tool, world.as_mut(), &self.roots, arguments)
            }
            Backend::Bridged { port, connection } => {
                if connection.is_none() {
                    *connection = Some(Connection::open(*port).map_err(ToolError::failed)?);
                }
                let asked = connection
                    .as_mut()
                    .expect("a connection was just made")
                    .ask(tool.name(), arguments);
                match asked {
                    Ok(result) => Ok(result),
                    Err(message) => {
                        // an error the window gave leaves the connection as it is; one of the connection
                        // itself drops it, and the next call makes a new one
                        if message.contains("closed")
                            || message.contains("no reply")
                            || message.contains("not JSON")
                        {
                            *connection = None;
                        }
                        Err(ToolError::failed(message))
                    }
                }
            }
        }
    }
}
