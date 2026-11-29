//! One connection: lines in, replies out, and the limits that keep a hostile
//! client from costing the session anything.
//!
//! A request runs on a worker thread of its own, so a request that never
//! returns (a handler in the app that hangs) is answered `timeout` instead of
//! holding the connection, and the next request is read. The worker is told to
//! stop at its next look (a capture does); one that cannot be interrupted
//! finishes on its own and its answer is dropped.

use std::io::{Read, Write};
use std::net::{Shutdown, TcpStream};
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, RecvTimeoutError};
use std::sync::Arc;
use std::time::{Duration, Instant};

use serde_json::{json, Map, Value};

use super::dispatch::{self, Failure};
use super::Shared;

/// How often a blocked read wakes to look at the clock and at a stop.
const READ_POLL: Duration = Duration::from_secs(1);
/// How long a reply may take to be written to a client that does not read.
const WRITE_TIMEOUT: Duration = Duration::from_secs(30);
/// What is read and thrown away after a connection is refused or cut off, so
/// that the client reads the reason before the connection closes, and for
/// how long.
const DRAIN_BYTES: usize = 64 * 1024 * 1024;
const DRAIN_TIME: Duration = Duration::from_secs(2);

/// Answer a connection that is one too many, and close it.
pub(super) fn refuse(mut stream: TcpStream, shared: &Shared) {
    let _ = stream.set_write_timeout(Some(WRITE_TIMEOUT));
    let reason = format!(
        "too many connections: at most {} at once",
        shared.limits.connections
    );
    let _ = write_line(&mut stream, &failure(&Value::Null, &reason, None));
    let _ = stream.shutdown(Shutdown::Both);
}

/// Serve `stream` until it closes, is cut off, or the server stops.
pub(super) fn serve(mut stream: TcpStream, shared: &Arc<Shared>) {
    if stream.set_read_timeout(Some(READ_POLL)).is_err()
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
                cut_off(&mut stream, &failure(&Value::Null, &reason, None));
                return;
            }
            Next::Idle => {
                cut_off(
                    &mut stream,
                    &failure(&Value::Null, "nothing was sent for too long", None),
                );
                return;
            }
            Next::Closed => return,
        };
        let request: Value = match serde_json::from_slice(&line) {
            Ok(request) => request,
            Err(error) => {
                not_json += 1;
                let reply = failure(&Value::Null, &format!("not JSON: {error}"), None);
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
        let reply = answer(request, shared);
        if write_line(&mut stream, &reply).is_err() {
            return;
        }
    }
}

/// The reply to one request: from its worker, or `timeout`.
fn answer(request: Value, shared: &Arc<Shared>) -> Value {
    let id = request.get("id").cloned().unwrap_or(Value::Null);
    let Some(method) = request.get("method").and_then(Value::as_str) else {
        return failure(
            &id,
            "a request is {\"id\": …, \"method\": \"…\", \"params\": {…}}: it has no method",
            None,
        );
    };
    let method = method.to_owned();
    let params = request.get("params").cloned().unwrap_or(Value::Null);
    let Some(engine) = shared.engine.upgrade() else {
        return failure(&id, "the session has ended", None);
    };
    let allowed = dispatch::allowed_time(&method, &params, &shared.limits);
    let stopped = Arc::new(AtomicBool::new(false));
    let (done, outcome) = mpsc::channel();
    let worker = {
        let shared = shared.clone();
        let stopped = stopped.clone();
        let method = method.clone();
        std::thread::Builder::new()
            .name("atrium-control-request".into())
            .spawn(move || {
                let result = catch_unwind(AssertUnwindSafe(|| {
                    dispatch::call(&engine, &shared, &method, params, &stopped)
                }))
                .unwrap_or_else(|_| Err(Failure::new("the request failed inside the session")));
                let _ = done.send(result);
            })
    };
    if worker.is_err() {
        return failure(
            &id,
            "the session could not start a thread for the request",
            None,
        );
    }
    match outcome.recv_timeout(allowed) {
        Ok(Ok(result)) => json!({"id": id, "ok": true, "result": result}),
        Ok(Err(failed)) => failure(&id, &failed.message, Some(failed.extra)),
        Err(RecvTimeoutError::Timeout) => {
            stopped.store(true, Ordering::Relaxed);
            failure(&id, "timeout", None)
        }
        Err(RecvTimeoutError::Disconnected) => failure(&id, "the request failed", None),
    }
}

/// `{"id": …, "ok": false, "error": …}`, with any extra fields beside them.
fn failure(id: &Value, message: &str, extra: Option<Map<String, Value>>) -> Value {
    let mut reply = Map::new();
    reply.insert("id".into(), id.clone());
    reply.insert("ok".into(), Value::Bool(false));
    reply.insert("error".into(), Value::String(message.to_owned()));
    for (key, value) in extra.into_iter().flatten() {
        reply.entry(key).or_insert(value);
    }
    Value::Object(reply)
}

fn write_line(stream: &mut TcpStream, reply: &Value) -> std::io::Result<()> {
    let mut bytes = serde_json::to_vec(reply).map_err(std::io::Error::other)?;
    bytes.push(b'\n');
    stream.write_all(&bytes)?;
    stream.flush()
}

/// Send `reply`, close the sending side so the client reads it and then sees
/// the connection end, and read what the client is still sending for a
/// moment: closing a socket with unread input resets the connection, and the
/// client could lose the reply.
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
            Err(error)
                if matches!(
                    error.kind(),
                    std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut
                ) => {}
            Err(_) => break,
        }
    }
}

/// What reading the next line came to.
enum Next {
    Line(Vec<u8>),
    /// A line past the limit, or a start of one with no end within it.
    TooLong,
    /// Nothing sent for too long, or a started line that did not finish.
    Idle,
    /// The client closed, or the server is stopping.
    Closed,
}

/// Lines from a stream, with their length and the time they take limited.
struct Lines {
    buffer: Vec<u8>,
    /// Bytes of `buffer` already searched for the end of a line.
    searched: usize,
    /// When the bytes waiting began to arrive, if some are waiting.
    started: Option<Instant>,
    /// When anything last arrived.
    last_heard: Instant,
}

impl Lines {
    fn new() -> Self {
        Self {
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
                Err(error)
                    if matches!(
                        error.kind(),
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
