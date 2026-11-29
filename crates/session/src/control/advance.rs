//! Moving a stepped session on in pieces, so a request can be stopped part
//! way and a capture's tap is read before it can fill.

use std::sync::atomic::{AtomicBool, Ordering};

use super::dispatch::RequestFailure;
use crate::engine::Engine;

/// The most a script step or a capture may advance at once (s): an hour,
/// so one request cannot keep the machine busy for ever.
pub(super) const MOST_SECONDS: f64 = 3600.0;

/// The most frames of audio one piece holds (about a second at 48 kHz): half
/// what the output tap keeps, so the tap is read between pieces before it can
/// drop a block.
const PIECE_FRAMES: usize = 48_000;
/// The most blocks one piece holds: the tap's header ring is sized for a
/// block of 32 frames, so a session with tiny blocks gets short pieces.
const PIECE_BLOCKS: usize = 2_000;

/// The most frames of the stepped `engine` to advance between two looks at
/// the output tap: whole blocks, so that advancing in pieces renders the
/// blocks one call would, and only the last block of all may be partial.
pub(super) fn piece_frames(engine: &Engine) -> usize {
    let block = engine.stepped_block_frames().unwrap_or(1);
    (PIECE_FRAMES / block).clamp(1, PIECE_BLOCKS) * block
}

/// Advance the stepped `engine` by `frames`, a piece at a time. Stops with an
/// error when `stopped` is set.
pub(super) fn advance(
    engine: &Engine,
    frames: usize,
    stopped: &AtomicBool,
) -> Result<(), RequestFailure> {
    let piece = piece_frames(engine);
    let mut left = frames;
    while left > 0 {
        if stopped.load(Ordering::Relaxed) {
            return Err(RequestFailure::new(
                "the request ran out of time and was stopped",
            ));
        }
        let now = left.min(piece);
        engine.advance_frames(now);
        left -= now;
    }
    Ok(())
}

/// The frames `seconds` come to at the output's rate, if it is a length a
/// request may advance.
pub(super) fn frames_in(seconds: f64, sample_rate: u32) -> Result<usize, RequestFailure> {
    if !(seconds.is_finite() && seconds > 0.0) {
        return Err(RequestFailure::new("seconds is a number more than 0"));
    }
    if seconds > MOST_SECONDS {
        return Err(RequestFailure::new(format!(
            "seconds is at most {MOST_SECONDS} (a request cannot advance more at once)"
        )));
    }
    Ok((seconds * f64::from(sample_rate)).round() as usize)
}
