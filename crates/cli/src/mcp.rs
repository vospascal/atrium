//! `atrium-cli mcp`: the Model Context Protocol over standard input and output,
//! so an agent can drive, render and measure Atrium.
//!
//! The server is a thin translation: every tool is a command, a query, a
//! request to the control channel, or the analyser (`tools`). It runs in one
//! of two ways: headless, with a stepped session of a scene the agent opens,
//! or bridged to a running app or player over its control channel. Either
//! way it refuses to start without the two roots every file is held to.
//! `docs/mcp.md` is the user-facing description.

mod arguments;
mod base64;
mod context;
mod lines;
mod prompt;
mod protocol;
mod tools;

use atrium_session::Roots;

use crate::client::Connection;
use arguments::{parse, USAGE};
use context::Context;
use protocol::Server;

/// `atrium-cli mcp`: the arguments after the subcommand. The exit code.
pub fn main(arguments: &[String]) -> i32 {
    if arguments
        .iter()
        .any(|argument| argument == "--help" || argument == "-h")
    {
        print!("{USAGE}");
        return 0;
    }
    let arguments = match parse(arguments) {
        Ok(arguments) => arguments,
        Err(message) => {
            eprintln!("atrium-cli mcp: {message}\n\n{USAGE}");
            return 2;
        }
    };
    let roots = match Roots::new(Some(arguments.read_root), Some(arguments.write_root)) {
        Ok(roots) => roots,
        Err(error) => {
            eprintln!("atrium-cli mcp: {error}");
            return 2;
        }
    };
    eprintln!(
        "atrium-cli mcp: files may be read inside {} and written inside {}",
        roots.read_root().display(),
        roots.write_root().display()
    );
    let context = match arguments.connect {
        Some(port) => match Connection::open(port) {
            Ok(connection) => Context::bridged(roots, port, connection),
            Err(message) => {
                eprintln!("atrium-cli mcp: {message}; serving a headless session instead");
                Context::headless(roots)
            }
        },
        None => Context::headless(roots),
    };
    eprintln!("atrium-cli mcp: {}", context.mode());
    let mut server = Server::new(context);
    let stdin = std::io::stdin();
    let stdout = std::io::stdout();
    match server.serve(stdin.lock(), stdout.lock()) {
        Ok(()) => 0,
        Err(error) => {
            eprintln!("atrium-cli mcp: {error}");
            1
        }
    }
}
