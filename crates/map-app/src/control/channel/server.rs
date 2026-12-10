//! The server: an accepting thread, a thread for each connection, and the limits that keep a hostile
//! client from costing the window anything. The shape and the numbers are the sound side's
//! (`crates/session/src/control/`).

use std::io::{Read, Write};
use std::net::{Ipv4Addr, Shutdown, SocketAddr, TcpListener, TcpStream};
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::mpsc::{self, RecvTimeoutError};
use std::sync::Arc;
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use serde_json::{json, Map, Value};

/// What a connection may do before it is closed.
#[derive(Debug, Clone, Copy)]
pub struct Limits {
    /// The longest request line (bytes).
    pub line_bytes: usize,
    /// The line of this number that is not JSON closes the connection.
    pub garbage_lines: usize,
    /// Connections at once; one more is refused.
    pub connections: usize,
    /// How long a request may take before it is answered `timeout`.
    pub request: Duration,
    /// How long a started line may take to arrive.
    pub line: Duration,
    /// How long a connection may send nothing before it is closed.
    pub idle: Duration,
}

impl Limits {
    pub const STANDARD: Limits = Limits {
        line_bytes: 16 * 1024 * 1024,
        garbage_lines: 8,
        connections: 16,
        request: Duration::from_secs(60),
        line: Duration::from_secs(60),
        idle: Duration::from_secs(600),
    };
}

/// A request that did not succeed, and why.
#[derive(Debug, Clone, PartialEq)]
pub struct Failure {
    pub message: String,
}

impl Failure {
    pub fn new(message: impl Into<String>) -> Failure {
        Failure {
            message: message.into(),
        }
    }
}

/// What answers a request: the window, or a test's own. It is called on a thread of its own, so one that
/// never returns is answered `timeout` and the next request is read.
pub trait Handler: Send + Sync + 'static {
    fn handle(&self, method: &str, params: Value) -> Result<Value, Failure>;
}

struct Shared {
    handler: Arc<dyn Handler>,
    limits: Limits,
    stop: AtomicBool,
    connections: AtomicUsize,
}

/// A started server. Dropping it stops accepting and closes the connections.
pub struct ControlServer {
    port: u16,
    shared: Arc<Shared>,
    acceptor: Option<JoinHandle<()>>,
}

impl ControlServer {
    /// Listen on `127.0.0.1:port` (0 picks a free port), loopback only, and answer with `handler`.
    pub fn start(
        port: u16,
        handler: Arc<dyn Handler>,
        limits: Limits,
    ) -> Result<ControlServer, String> {
        let listener = TcpListener::bind(SocketAddr::from((Ipv4Addr::LOCALHOST, port)))
            .map_err(|why| format!("port {port}: {why}"))?;
        let port = listener.local_addr().map_err(|why| why.to_string())?.port();
        listener
            .set_nonblocking(true)
            .map_err(|why| why.to_string())?;
        let shared = Arc::new(Shared {
            handler,
            limits,
            stop: AtomicBool::new(false),
            connections: AtomicUsize::new(0),
        });
        let accepting = shared.clone();
        let acceptor = std::thread::Builder::new()
            .name("atrium-map-control".into())
            .spawn(move || accept(listener, accepting))
            .map_err(|why| why.to_string())?;
        Ok(ControlServer {
            port,
            shared,
            acceptor: Some(acceptor),
        })
    }

    pub fn port(&self) -> u16 {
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

const ACCEPT_POLL: Duration = Duration::from_millis(25);
const READ_POLL: Duration = Duration::from_millis(250);
const WRITE_TIMEOUT: Duration = Duration::from_secs(30);
const DRAIN_BYTES: usize = 64 * 1024 * 1024;
const DRAIN_TIME: Duration = Duration::from_secs(2);

fn accept(listener: TcpListener, shared: Arc<Shared>) {
    while !shared.stop.load(Ordering::Relaxed) {
        match listener.accept() {
            Ok((stream, _)) => {
                let connections = shared.connections.fetch_add(1, Ordering::Relaxed) + 1;
                if connections > shared.limits.connections {
                    shared.connections.fetch_sub(1, Ordering::Relaxed);
                    refuse(stream, &shared);
                    continue;
                }
                let serving = shared.clone();
                let spawned = std::thread::Builder::new()
                    .name("atrium-map-control-connection".into())
                    .spawn(move || {
                        serve(stream, &serving);
                        serving.connections.fetch_sub(1, Ordering::Relaxed);
                    });
                if spawned.is_err() {
                    shared.connections.fetch_sub(1, Ordering::Relaxed);
                }
            }
            Err(_) => std::thread::sleep(ACCEPT_POLL),
        }
    }
}

fn refuse(mut stream: TcpStream, shared: &Shared) {
    let _ = stream.set_nonblocking(false);
    let _ = stream.set_write_timeout(Some(WRITE_TIMEOUT));
    let reason = format!(
        "too many connections: at most {} at once",
        shared.limits.connections
    );
    let _ = write_line(&mut stream, &failure(&Value::Null, &reason));
    let _ = stream.shutdown(Shutdown::Both);
}

fn serve(mut stream: TcpStream, shared: &Arc<Shared>) {
    // an accepted stream inherits the listener's non-blocking mode on some systems
    if stream.set_nonblocking(false).is_err()
        || stream.set_read_timeout(Some(READ_POLL)).is_err()
        || stream.set_write_timeout(Some(WRITE_TIMEOUT)).is_err()
    {
        return;
    }
    let mut lines = Lines::new();
    let mut not_json = 0;
    loop {
        let line = match lines.next(&mut stream, shared) {
            Next::Line(line) => line,
            Next::TooLong => {
                let reason = format!("the line is longer than {} bytes", shared.limits.line_bytes);
                cut_off(&mut stream, &failure(&Value::Null, &reason));
                return;
            }
            Next::Idle => {
                cut_off(
                    &mut stream,
                    &failure(&Value::Null, "nothing was sent for too long"),
                );
                return;
            }
            Next::Closed => return,
        };
        let request: Value = match serde_json::from_slice(&line) {
            Ok(request) => request,
            Err(why) => {
                not_json += 1;
                let reply = failure(&Value::Null, &format!("not JSON: {why}"));
                if not_json >= shared.limits.garbage_lines {
                    cut_off(&mut stream, &reply);
                    return;
                }
                if write_line(&mut stream, &reply).is_err() {
                    return;
                }
                continue;
            }
        };
        if write_line(&mut stream, &answer(request, shared)).is_err() {
            return;
        }
    }
}

/// The reply to one request.
fn answer(request: Value, shared: &Arc<Shared>) -> Value {
    let id = request.get("id").cloned().unwrap_or(Value::Null);
    let Some(method) = request.get("method").and_then(Value::as_str) else {
        return failure(
            &id,
            "a request is {\"id\": …, \"method\": \"…\", \"params\": {…}}: it has no method",
        );
    };
    let params = request.get("params").cloned().unwrap_or(Value::Null);
    match run(shared, method, params) {
        Ok(result) => json!({"id": id, "ok": true, "result": result}),
        Err(failed) => failure(&id, &failed.message),
    }
}

/// The handler's answer, within the time a request may take; a panic in it is an answer too.
fn run(shared: &Arc<Shared>, method: &str, params: Value) -> Result<Value, Failure> {
    let (done, outcome) = mpsc::channel();
    let handler = shared.handler.clone();
    let method = method.to_owned();
    std::thread::Builder::new()
        .name("atrium-map-control-request".into())
        .spawn(move || {
            let result = catch_unwind(AssertUnwindSafe(|| handler.handle(&method, params)))
                .unwrap_or_else(|_| Err(Failure::new("the request failed inside the window")));
            let _ = done.send(result);
        })
        .map_err(|_| Failure::new("the window could not start a thread for the request"))?;
    match outcome.recv_timeout(shared.limits.request) {
        Ok(result) => result,
        Err(RecvTimeoutError::Timeout) => Err(Failure::new("timeout")),
        Err(RecvTimeoutError::Disconnected) => Err(Failure::new("the request failed")),
    }
}

fn failure(id: &Value, message: &str) -> Value {
    let mut reply = Map::new();
    reply.insert("id".into(), id.clone());
    reply.insert("ok".into(), Value::Bool(false));
    reply.insert("error".into(), Value::String(message.to_owned()));
    Value::Object(reply)
}

fn write_line(stream: &mut TcpStream, reply: &Value) -> std::io::Result<()> {
    let mut bytes = serde_json::to_vec(reply).map_err(std::io::Error::other)?;
    bytes.push(b'\n');
    stream.write_all(&bytes)?;
    stream.flush()
}

/// Send `reply`, close the sending side so the client reads it, and read what the client is still
/// sending for a moment: closing a socket with unread input resets it, and the client could lose the reply.
fn cut_off(stream: &mut TcpStream, reply: &Value) {
    if write_line(stream, reply).is_err() {
        return;
    }
    let _ = stream.shutdown(Shutdown::Write);
    let started = Instant::now();
    let mut drained = 0;
    let mut buffer = [0u8; 64 * 1024];
    while drained < DRAIN_BYTES && started.elapsed() < DRAIN_TIME {
        match stream.read(&mut buffer) {
            Ok(0) => break,
            Ok(read) => drained += read,
            Err(why)
                if matches!(
                    why.kind(),
                    std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut
                ) => {}
            Err(_) => break,
        }
    }
}

enum Next {
    Line(Vec<u8>),
    TooLong,
    Idle,
    Closed,
}

/// Lines from a stream, with their length and the time they take limited.
struct Lines {
    buffer: Vec<u8>,
    searched: usize,
    started: Option<Instant>,
    last_heard: Instant,
}

impl Lines {
    fn new() -> Lines {
        Lines {
            buffer: Vec::new(),
            searched: 0,
            started: None,
            last_heard: Instant::now(),
        }
    }

    fn next(&mut self, stream: &mut TcpStream, shared: &Shared) -> Next {
        let limit = shared.limits.line_bytes;
        let mut chunk = [0u8; 64 * 1024];
        loop {
            if let Some(end) = self.buffer[self.searched..]
                .iter()
                .position(|byte| *byte == b'\n')
                .map(|at| at + self.searched)
            {
                if end > limit {
                    return Next::TooLong;
                }
                let mut line: Vec<u8> = self.buffer.drain(..=end).collect();
                self.searched = 0;
                self.started = (!self.buffer.is_empty()).then(Instant::now);
                line.pop();
                if line.last() == Some(&b'\r') {
                    line.pop();
                }
                if line.iter().all(u8::is_ascii_whitespace) {
                    continue;
                }
                return Next::Line(line);
            }
            self.searched = self.buffer.len();
            if self.buffer.len() > limit {
                return Next::TooLong;
            }
            if shared.stop.load(Ordering::Relaxed) {
                return Next::Closed;
            }
            match stream.read(&mut chunk) {
                Ok(0) => return Next::Closed,
                Ok(read) => {
                    self.last_heard = Instant::now();
                    self.started.get_or_insert(self.last_heard);
                    self.buffer.extend_from_slice(&chunk[..read]);
                }
                Err(why)
                    if matches!(
                        why.kind(),
                        std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut
                    ) =>
                {
                    let late = match self.started {
                        Some(started) => started.elapsed() > shared.limits.line,
                        None => self.last_heard.elapsed() > shared.limits.idle,
                    };
                    if late {
                        return Next::Idle;
                    }
                }
                Err(_) => return Next::Closed,
            }
        }
    }
}
