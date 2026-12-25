//! Earshot: from a map and a place, what is heard there, as a short list of beds with a bearing,
//! a width, a distance and a level in dB(A). No audio, no graphics, no device. The laws, their
//! sources and what is by ear are in `README.md` beside this crate.

mod air;
mod api;
mod earshot;
mod near;
mod rain;
mod shore;
mod surf;
#[cfg(test)]
mod tests;
mod wind;

pub use api::{Air, Bed, BedKind, Listener, Sea};
pub use earshot::Earshot;
