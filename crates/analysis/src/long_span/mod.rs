//! How much a piece changes over tens of minutes, measured the same way for
//! a reference recording and a render, so the two compare by numbers.
//!
//! The file is cut into whole 30 s windows, none overlapping (what is left
//! after the last whole one is not measured). Each window gets, from its
//! channels' mean power spectrum (`window.rs`):
//!
//! - the **note profile**: power on each equal-tempered semitone, 40 Hz to
//!   4 kHz, scaled to unit length; from it the **tonal centre** (the
//!   strongest pitch class of the profile folded to twelve, and its share)
//!   and the **loudest octave**;
//! - the **tuning** (`tuning.rs`): the power-weighted median offset of its
//!   strongest spectral peaks from the nearest note, in cents;
//! - **LAeq** in the report's unit, the **centroid**, the **band balance**
//!   (sub, low, middle, air against the whole, dB) and the **onsets** a
//!   minute (the report's own detector, run on the window).
//!
//! Over the windows: how alike two of them are by how far apart they lie, on
//! the notes (cosine) and on the bands (dB) (`likeness.rs`); the matrix of
//! every pair kept; and the change points (`change_points.rs`).
//!
//! Windows are independent, so they are measured on threads, each holding one
//! window of each channel: the file is read in place, never copied whole.

mod change_points;
mod drift;
mod likeness;
mod summary;
#[cfg(test)]
mod tests;
mod tuning;
mod window;

use std::sync::atomic::{AtomicUsize, Ordering};

use crate::report::{LevelUnit, LongSpan, LongSpanWindow};
use crate::signal::{Calibration, Combination, Settings, Signal};
use window::{measure_window, Tables, FIRST_NOTE};

pub use summary::long_span_summary;
pub(crate) use summary::{clock, span_label, write_summary};

/// The window (s).
const WINDOW_SECONDS: f64 = 30.0;
/// A file shorter than this has no long span (s): eight windows, the least
/// that holds a change point's kernel.
const MINIMUM_SECONDS: f64 = 240.0;
/// Threads at most; each holds a window of each channel and the onset
/// detector's frames, a few tens of megabytes.
const MAXIMUM_THREADS: usize = 8;

/// How much `signal` changes over long spans: 30 s windows, how alike they
/// are by distance, the change points. None for a signal under four minutes.
/// The full [`analyse`](crate::analyse) report holds this too; this is for a
/// file too long to analyse whole.
pub fn long_span(signal: &Signal, settings: &Settings) -> Option<LongSpan> {
    (signal.seconds() >= MINIMUM_SECONDS).then(|| measure(signal, settings))
}

fn measure(signal: &Signal, settings: &Settings) -> LongSpan {
    let window_seconds = WINDOW_SECONDS;
    let calibration = Calibration::of(settings);
    let window_frames = (window_seconds * signal.sample_rate as f64).round() as usize;
    let count = signal.frames() / window_frames.max(1);
    let tables = Tables::new(
        signal.sample_rate,
        signal.channels,
        calibration,
        Combination::for_channels(signal.channels),
    );
    let windows = windows(signal, &tables, window_frames, window_seconds, count);
    let similarity = likeness::similarity_matrix(&windows);
    let (novelty, change_points) = change_points::find(&similarity, window_seconds);
    LongSpan {
        window_seconds,
        unit: if calibration.known {
            LevelUnit::SoundPressureLevel
        } else {
            LevelUnit::FullScale
        },
        first_note_midi: FIRST_NOTE as u8,
        likeness_by_lag: likeness::by_lag(&windows, &similarity, window_seconds),
        drift: drift::drift(&windows, window_seconds),
        windows,
        similarity,
        novelty,
        novelty_threshold: change_points::NOVELTY_THRESHOLD,
        change_points,
    }
}

/// Every window, in order, measured on as many threads as there are cores
/// (up to [`MAXIMUM_THREADS`]), each taking the next window as it finishes
/// one.
fn windows(
    signal: &Signal,
    tables: &Tables,
    window_frames: usize,
    window_seconds: f64,
    count: usize,
) -> Vec<LongSpanWindow> {
    let next = AtomicUsize::new(0);
    let threads = std::thread::available_parallelism()
        .map_or(1, usize::from)
        .min(MAXIMUM_THREADS)
        .min(count)
        .max(1);
    let mut measured: Vec<(usize, LongSpanWindow)> = std::thread::scope(|scope| {
        let workers: Vec<_> = (0..threads)
            .map(|_| {
                scope.spawn(|| {
                    let mut channels = vec![vec![0.0f32; window_frames]; signal.channels];
                    let mut done = Vec::new();
                    loop {
                        let index = next.fetch_add(1, Ordering::Relaxed);
                        if index >= count {
                            break done;
                        }
                        let first = index * window_frames;
                        for (channel, samples) in channels.iter_mut().enumerate() {
                            for (frame, sample) in samples.iter_mut().enumerate() {
                                *sample =
                                    signal.interleaved[(first + frame) * signal.channels + channel];
                            }
                        }
                        done.push((
                            index,
                            measure_window(
                                tables,
                                index as f64 * window_seconds,
                                window_seconds,
                                &channels,
                            ),
                        ));
                    }
                })
            })
            .collect();
        workers
            .into_iter()
            .flat_map(|worker| worker.join().expect("a window's measures do not panic"))
            .collect()
    });
    measured.sort_by_key(|(index, _)| *index);
    measured.into_iter().map(|(_, window)| window).collect()
}
