//! The control surface of the map app: tools an agent uses to see and drive what a person sees.
//!
//! Commands first (`commands/`): each tool is one implementation against `World`, reached three ways
//! that share it: the control channel of a running window (`channel/`, `--control`), a headless world
//! (the command line's own offscreen renderer on a map it is given, `headless.rs`), and MCP over
//! standard input and output (`mcp.rs`, `atrium-map mcp`) with `atrium-map call` as the same tools from a
//! shell. The model is the sound side's (`docs/mcp.md`, `crates/session/src/control/`,
//! `crates/cli/src/mcp/`); see the README for what a shared crate would need.

pub mod channel;
pub mod command;
pub mod commands;
pub mod context;
pub mod features;
pub mod keys;
pub mod mcp;
pub mod probe;
pub mod roots;
pub mod snapshot;
pub mod survey;
pub mod timber;
pub mod world;

#[cfg(test)]
mod tests;
