//! Earshot: from a map and a place, what is heard there, as a short list of beds with a bearing,
//! a width, a distance and a level in dB(A), and the creatures that are heard over them. No audio, no graphics, no device. The laws, their
//! sources and what is by ear are in `README.md` beside this crate.

mod air;
mod api;
mod bearings;
mod calls;
mod choice;
mod earshot;
mod grid;
mod gust;
mod line;
mod near;
mod rain;
mod reeds;
mod shore;
mod singers;
mod stand;
mod stream;
mod surf;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_near;
#[cfg(test)]
mod tests_voices;
mod voices;
mod wind;
mod wood;

pub use api::{Air, Bed, BedKind, Caller, Listener, Nearest, Sea, Voice, VoiceKind};
pub use choice::Held;
pub use earshot::Earshot;
pub use voices::{HeldVoices, MOST_VOICES};
