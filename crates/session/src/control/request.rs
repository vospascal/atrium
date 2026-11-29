//! One request, answered: on a thread of its own, within the time it is
//! allowed.
//!
//! A request runs on a worker thread, so a request that never returns (a
//! handler in the app that hangs) is answered `timeout` instead of holding
//! its caller. The worker is told to stop at its next look (a capture does);
//! one that cannot be interrupted finishes on its own and its answer is
//! dropped. A panic inside the request is an answer too. A connection and
//! `Engine::request` both answer this way, so a request means the same with or
//! without a socket.

use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, RecvTimeoutError};
use std::sync::Arc;

use serde_json::Value;

use super::dispatch::{self, RequestFailure};
use super::roots::Roots;
use super::Limits;
use crate::engine::Engine;

/// What `method` makes of `engine` with `params`, within the time `limits`
/// give it.
pub(super) fn answer(
    engine: &Arc<Engine>,
    roots: &Roots,
    limits: &Limits,
    method: &str,
    params: Value,
) -> Result<Value, RequestFailure> {
    let allowed = dispatch::allowed_time(method, &params, limits);
    let stopped = Arc::new(AtomicBool::new(false));
    let (done, outcome) = mpsc::channel();
    let worker = {
        let engine = engine.clone();
        let roots = roots.clone();
        let stopped = stopped.clone();
        let method = method.to_owned();
        std::thread::Builder::new()
            .name("atrium-control-request".into())
            .spawn(move || {
                let result = catch_unwind(AssertUnwindSafe(|| {
                    dispatch::call(&engine, &roots, &method, params, &stopped)
                }))
                .unwrap_or_else(|_| {
                    Err(RequestFailure::new("the request failed inside the session"))
                });
                let _ = done.send(result);
            })
    };
    if worker.is_err() {
        return Err(RequestFailure::new(
            "the session could not start a thread for the request",
        ));
    }
    match outcome.recv_timeout(allowed) {
        Ok(result) => result,
        Err(RecvTimeoutError::Timeout) => {
            stopped.store(true, Ordering::Relaxed);
            Err(RequestFailure::new("timeout"))
        }
        Err(RecvTimeoutError::Disconnected) => Err(RequestFailure::new("the request failed")),
    }
}
