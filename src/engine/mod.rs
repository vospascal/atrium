//! Audio engine internals: scene graph, command queue, telemetry, the newest-
//! value slot it travels in, the output tap, and profiling.

pub mod edit;
/// Audio-thread allocation tracking. Only available with `--features memprof`.
#[cfg(feature = "memprof")]
pub mod memprof;
pub mod newest_value;
/// Zero-cost profiling spans (`profile_span!` macro). See module docs for usage.
pub mod profiler;
pub mod scene;
pub mod tap;
pub mod telemetry;
