//! The control channel: a running window, driven from outside.
//!
//! JSON lines over TCP on `127.0.0.1`, off until `--control` asks for it, written in the shape of the
//! sound side's (`crates/session/src/control/`): a request is `{"id", "method", "params"}` and its reply
//! `{"id", "ok": true, "result"}` or `{"id", "ok": false, "error"}`; the methods are the tools' names.
//! Input is hostile: a line, the lines that are not JSON, the connections and the time a request may
//! take are all limited (`Limits`).
//!
//! A server answers through a `Handler`, so that what it does is tested with a handler of the test's own
//! and the window's handler is the only part that needs a window.

pub mod client;
pub mod lines;
pub mod port_file;
mod server;

pub use server::{ControlServer, Failure, Handler, Limits};
