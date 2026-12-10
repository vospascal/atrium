//! The window's end of the control channel: the handler the server calls on its own threads, which hands
//! each request to the thread that owns the window and waits for the answer.

use std::sync::mpsc;
use std::sync::Mutex;
use std::time::Duration;

use serde_json::Value;
use winit::event_loop::EventLoopProxy;

use crate::control::channel::{Failure, Handler};
use crate::workers::{ControlRequest, Event};

/// How long the window may take to answer before the request is given up on; a little under the server's
/// own limit, so that this is the answer a client reads.
const WINDOW_ANSWERS_WITHIN: Duration = Duration::from_secs(55);

pub struct WindowHandler {
    proxy: Mutex<EventLoopProxy<Event>>,
}

impl WindowHandler {
    pub fn new(proxy: EventLoopProxy<Event>) -> WindowHandler {
        WindowHandler {
            proxy: Mutex::new(proxy),
        }
    }
}

impl Handler for WindowHandler {
    fn handle(&self, method: &str, params: Value) -> Result<Value, Failure> {
        let (reply, answer) = mpsc::channel();
        let request = ControlRequest {
            method: method.to_owned(),
            params,
            reply,
        };
        {
            let proxy = self
                .proxy
                .lock()
                .map_err(|_| Failure::new("the window's proxy is poisoned"))?;
            proxy
                .send_event(Event::Control(request))
                .map_err(|_| Failure::new("the window has closed"))?;
        }
        answer
            .recv_timeout(WINDOW_ANSWERS_WITHIN)
            .map_err(|_| Failure::new("the window did not answer in time"))?
    }
}
