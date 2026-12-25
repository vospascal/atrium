//! The weather: one state for the whole map, which everything that is drawn reads. Wind, cloud, rain, the air's
//! warmth and damp, and what follows from them: how far one sees, the fog, the dew and how wet the land is.
//!
//! Where it comes from is a model (`weather_at`): a seed, a day and an hour give the whole of it, the same each
//! time. A hand can hold any of its values (`Pins`), and the rest goes on following the model. A world keeps the
//! two together, and its moment, in `Running`; `forecast` writes the hours to come as text. The kinds of day and
//! the order they come in are this module's own: nothing outside it knows them.
//!
//! The figures and their sources are in the README, "The weather over time".

mod bolt;
mod chance;
mod damp;
mod dew;
mod fog;
mod forecast;
mod ground_water;
mod kinds;
mod lightning;
mod over_time;
mod pins;
mod quantity;
mod rain_on;
mod running;
mod sequence;
mod shower;
mod sight;
mod state;
mod thunderstorm;
mod wetting;
mod words;

#[cfg(test)]
mod tests;

pub use bolt::{Bolt, BOLT_POINTS};
pub use forecast::forecast;
pub use ground_water::{dries, GroundWater, UNDER_WET};
pub use lightning::{lightning_to_come, Flash, MOST_TOLD_SECONDS};
pub use over_time::{weather_at, Moment, LAST_DAY};
pub use pins::Pins;
pub use quantity::Quantity;
pub use rain_on::{FallsOn, RainOn};
pub use running::Running;
#[cfg(test)]
pub use shower::cell_cloud;
pub use shower::{shower_constants, ShowerWords, Showers};
pub use state::{Weather, OKTAS};
pub use thunderstorm::A_USUAL_MAP;
pub use words::AirWords;
