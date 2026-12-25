//! The session: what every voice will do, decided ahead of time.
//!
//! The audio thread does not decide when a voice sounds or what it says. A
//! [`Plan`] decides that from the scene's seed and each entity's id, ahead of
//! the clock, the way a video player buffers. A [`Planner`] runs it, on its own
//! thread or stepped by the caller, and hands the audio thread only what is due
//! in the next fraction of a second, so a change is heard almost at once and
//! nothing planned further ahead has to be taken back.
//!
//! The plan holds decisions, not sound. Every device that plays the same plan
//! hears the same take at the same moment, each from its own position.
//!
//! What is decided is a pure function of the rhythms, the seed and the time
//! window, so it is tested without a sound device. For the same reason a
//! scene rendered to a file, or advanced by a program, steps the same planner
//! ([`Planner::stepped`]) in step with its blocks instead of on a thread, and
//! hears the same takes.

mod clock;
mod conditions;
mod due;
mod perching;
mod rhythm;
mod runner;
mod session;
mod story;
mod voice;

pub use clock::Clock;
pub use conditions::{conditions_of_weather, Condition, Conditions, Follow, Target};
pub use due::{Due, Scheduled};
pub use perching::{Perching, PlannedFlight, Spot, SPEED_LIMITS, STAY_LIMITS_SECONDS};
pub use rhythm::{LevelSpread, Rests, Rhythm, TakeRhythm};
pub use runner::Planner;
pub use session::Plan;
pub use story::{Story, Weather, PREVAILING_WIND_FROM};
pub use voice::Planned;
