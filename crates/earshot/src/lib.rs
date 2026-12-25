//! Earshot: from a map and a place, what is heard there, as a short list of beds with a bearing,
//! a width, a distance and a level in dB(A). No audio, no graphics, no device. The laws, their
//! sources and what is by ear are in `README.md` beside this crate.

mod air;
mod api;
mod bearings;
mod choice;
mod earshot;
mod grid;
mod gust;
mod line;
mod near;
mod rain;
mod reeds;
mod shore;
mod stand;
mod stream;
mod surf;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_near;
mod wind;
mod wood;

pub use api::{Air, Bed, BedKind, Listener, Nearest, Sea};
pub use choice::Held;
pub use earshot::Earshot;
