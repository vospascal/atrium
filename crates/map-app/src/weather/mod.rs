//! The weather: one state for the whole map, which everything that is drawn reads. Wind, cloud, rain, the air's
//! warmth and damp, and what follows from them: how far one sees, the fog, the dew and how wet the land is.
//!
//! Where it comes from is a model (`weather_at`): a seed, a day and an hour give the whole of it, the same each
//! time. A hand can hold any of its values (`Pins`), and the rest goes on following the model. A world keeps the
//! two together, and its moment, in `Running`; `forecast` writes the hours to come as text. The kinds of day and
//! the order they come in are this module's own: nothing outside it knows them.
//!
//! The figures and their sources are in the README, "The weather over time".

mod chance;
mod damp;
mod dew;
mod fog;
mod forecast;
mod kinds;
mod over_time;
mod pins;
mod quantity;
mod running;
mod sequence;
mod sight;
mod state;
mod wetting;
mod words;

#[cfg(test)]
mod tests;

pub use forecast::forecast;
pub use over_time::{weather_at, Moment, LAST_DAY};
pub use pins::Pins;
pub use quantity::Quantity;
pub use running::Running;
pub use state::{Weather, OKTAS};
pub use words::AirWords;
