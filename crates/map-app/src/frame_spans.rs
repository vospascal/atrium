//! What ran on the frame's thread, and how long: the parts of a frame that may cost more than a moment are
//! named where they run (`timed`), and the measuring of hitches (`bench/hitch.rs`) reads them. Nothing is
//! recorded until a thread asks for it, and then only its own.

use std::cell::RefCell;
use std::time::{Duration, Instant};

thread_local! {
    static SPANS: RefCell<Option<Vec<(&'static str, Duration)>>> = const { RefCell::new(None) };
}

/// From now on this thread's parts are kept until it reads them (`take`).
pub fn record() {
    SPANS.with(|spans| *spans.borrow_mut() = Some(Vec::new()));
}

/// Runs `work`, keeping how long it took under `name` if this thread records.
pub fn timed<Made>(name: &'static str, work: impl FnOnce() -> Made) -> Made {
    if SPANS.with(|spans| spans.borrow().is_none()) {
        return work();
    }
    let started = Instant::now();
    let made = work();
    let took = started.elapsed();
    SPANS.with(|spans| {
        if let Some(spans) = spans.borrow_mut().as_mut() {
            spans.push((name, took));
        }
    });
    made
}

/// The parts run since the last reading, in the order they ended.
pub fn take() -> Vec<(&'static str, Duration)> {
    SPANS.with(|spans| {
        spans
            .borrow_mut()
            .as_mut()
            .map(std::mem::take)
            .unwrap_or_default()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_thread_that_records_keeps_its_parts_and_a_reading_empties_them() {
        assert_eq!(timed("before", || 1), 1);
        assert!(take().is_empty());
        record();
        timed("shelter", || ());
        let names: Vec<_> = take().into_iter().map(|(name, _)| name).collect();
        assert_eq!(names, ["shelter"]);
        assert!(take().is_empty());
    }
}
