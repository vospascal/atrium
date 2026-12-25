//! The control channel: a running session, driven from outside.
//!
//! JSON lines over TCP on `127.0.0.1`, off until `Engine::start_control`. An
//! agent in a terminal sends the commands the app sends, asks what the
//! session is, records and measures what it plays, and, through the app's
//! `UiControl`, sees and presses the app, while the person listens. The
//! protocol is in the crate README ("Control channel").
//!
//! Input is hostile: a line, the lines that are not JSON, the connections
//! and the time a request may take are all limited (`Limits`).

mod advance;
mod capture;
mod connection;
mod dispatch;
mod request;
mod roots;

use std::net::{Ipv4Addr, SocketAddr, TcpListener};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Weak};
use std::thread::JoinHandle;
use std::time::Duration;

use crate::api::EngineError;
use crate::engine::{lock, Engine, Serving};
use crate::ui_control::UiControl;
pub use dispatch::RequestFailure;
pub use roots::Roots;

/// What a connection may do before it is closed.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Limits {
    /// The longest request line (bytes).
    pub(crate) line_bytes: usize,
    /// The line of this number that is not JSON closes the connection.
    pub(crate) garbage_lines: usize,
    /// Connections at once; one more is refused.
    pub(crate) connections: usize,
    /// How long a request may take before it is answered `timeout`. A capture
    /// is allowed its own length on top.
    pub(crate) request: Duration,
    /// How long a started line may take to arrive.
    pub(crate) line: Duration,
    /// How long a connection may send nothing before it is closed.
    pub(crate) idle: Duration,
}

impl Limits {
    pub(crate) const STANDARD: Self = Self {
        line_bytes: 16 * 1024 * 1024,
        garbage_lines: 8,
        connections: 16,
        request: Duration::from_secs(60),
        line: Duration::from_secs(60),
        idle: Duration::from_secs(600),
    };
}

/// What the accepting thread and every connection share.
pub(super) struct Shared {
    /// The session, held weakly: the session owns the server, so a strong
    /// reference here would keep it alive for ever.
    engine: Weak<Engine>,
    roots: Roots,
    limits: Limits,
    stop: AtomicBool,
    connections: AtomicUsize,
}

/// A started server. Dropping it stops accepting and closes the connections.
pub(crate) struct ControlServer {
    port: u16,
    shared: Arc<Shared>,
    acceptor: Option<JoinHandle<()>>,
}

impl ControlServer {
    /// Listen on `127.0.0.1:port` (0 picks a free port) for requests to
    /// `engine`.
    fn start(
        engine: &Arc<Engine>,
        port: u16,
        roots: Roots,
        limits: Limits,
    ) -> Result<Self, EngineError> {
        let listener = TcpListener::bind(SocketAddr::from((Ipv4Addr::LOCALHOST, port)))
            .map_err(|error| EngineError::Refused(format!("port {port}: {error}")))?;
        let port = listener
            .local_addr()
            .map_err(|error| EngineError::Internal(error.to_string()))?
            .port();
        listener
            .set_nonblocking(true)
            .map_err(|error| EngineError::Internal(error.to_string()))?;
        let shared = Arc::new(Shared {
            engine: Arc::downgrade(engine),
            roots,
            limits,
            stop: AtomicBool::new(false),
            connections: AtomicUsize::new(0),
        });
        let accepting = shared.clone();
        let acceptor = std::thread::Builder::new()
            .name("atrium-control".into())
            .spawn(move || accept(listener, accepting))
            .map_err(|error| EngineError::Internal(error.to_string()))?;
        Ok(Self {
            port,
            shared,
            acceptor: Some(acceptor),
        })
    }

    pub(crate) fn port(&self) -> u16 {
        self.port
    }
}

impl Drop for ControlServer {
    fn drop(&mut self) {
        self.shared.stop.store(true, Ordering::Relaxed);
        if let Some(acceptor) = self.acceptor.take() {
            let _ = acceptor.join();
        }
    }
}

/// How often the accepting thread looks for a new connection and for a stop.
const ACCEPT_POLL: Duration = Duration::from_millis(25);

fn accept(listener: TcpListener, shared: Arc<Shared>) {
    while !shared.stop.load(Ordering::Relaxed) {
        match listener.accept() {
            Ok((stream, _)) => {
                let connections = shared.connections.fetch_add(1, Ordering::Relaxed) + 1;
                if connections > shared.limits.connections {
                    shared.connections.fetch_sub(1, Ordering::Relaxed);
                    connection::refuse(stream, &shared);
                    continue;
                }
                let serving = shared.clone();
                let spawned = std::thread::Builder::new()
                    .name("atrium-control-connection".into())
                    .spawn(move || {
                        connection::serve(stream, &serving);
                        serving.connections.fetch_sub(1, Ordering::Relaxed);
                    });
                if spawned.is_err() {
                    shared.connections.fetch_sub(1, Ordering::Relaxed);
                }
            }
            Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {
                std::thread::sleep(ACCEPT_POLL);
            }
            Err(_) => std::thread::sleep(ACCEPT_POLL),
        }
    }
}

impl Engine {
    /// Answer one request as the control channel does, with no socket: the
    /// same methods (`engine.execute`, `engine.script`, `engine.query`,
    /// `capture`, …), the same checks of the files it names against `roots`,
    /// the same limits of time, the same answer. For a program that holds the
    /// session itself and wants what a client of the channel would get, such
    /// as `atrium-cli mcp`. Rust only.
    pub fn request(
        self: &Arc<Self>,
        roots: &Roots,
        method: &str,
        params: serde_json::Value,
    ) -> Result<serde_json::Value, RequestFailure> {
        request::answer(self, roots, &Limits::STANDARD, method, params)
    }

    /// `capture` of a stepped session whose host moves the scene as it plays,
    /// as a map with a weather does: `before` runs before every
    /// `step_seconds`. `params` and the answer are the method's; the frames
    /// captured come with it, interleaved. It has no limit of time. Rust only.
    pub fn capture_in_steps(
        self: &Arc<Self>,
        roots: &Roots,
        params: &serde_json::Value,
        step_seconds: f64,
        before: &mut dyn FnMut(),
    ) -> Result<(serde_json::Value, Vec<f32>), RequestFailure> {
        capture::capture_in_steps(self, roots, params, step_seconds, before)
    }
}

#[uniffi::export]
impl Engine {
    /// Let a program on this machine drive the session over JSON lines on
    /// `127.0.0.1:port` (0 picks a free port). Returns the port. Off until
    /// this is called; local only. The protocol is in the crate README.
    ///
    /// A file a request names must lie inside `read_root` (to read) or
    /// `write_root` (to write): each a folder that exists. By default the
    /// repository may be read and its `target/` written.
    pub fn start_control(
        self: Arc<Self>,
        port: u16,
        read_root: Option<String>,
        write_root: Option<String>,
    ) -> Result<u16, EngineError> {
        let mut control = lock(&self.control);
        if let Some(running) = control.as_ref() {
            return Err(EngineError::Refused(format!(
                "the control channel is already on port {}",
                running.port
            )));
        }
        let roots = Roots::new(read_root, write_root)?;
        let server = ControlServer::start(&self, port, roots, Limits::STANDARD)?;
        let port = server.port();
        *control = Some(Serving {
            port,
            _server: Box::new(server),
        });
        Ok(port)
    }

    /// Close the control channel and its connections. Does nothing if it is
    /// not on.
    pub fn stop_control(&self) {
        // Dropped outside the lock: it waits for the accepting thread.
        let stopped = lock(&self.control).take();
        drop(stopped);
    }

    /// Where the control channel's `ui.*` requests go: the app's handler, or
    /// with `None` nowhere, and they are answered `no UI is attached`.
    pub fn set_ui_control(&self, handler: Option<Arc<dyn UiControl>>) {
        *lock(&self.ui_control) = handler;
    }
}

#[cfg(test)]
mod tests;
