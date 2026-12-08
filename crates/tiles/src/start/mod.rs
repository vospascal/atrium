//! A start map: a river that winds from the sand country into the sea, every
//! Dutch landscape only a few tiles wide, made from a size and a seed. One file
//! per landscape rule, asked in a fixed order by `dispatch`; the plan is made
//! in the plane (tile units, east and south), not in column indices, so the
//! mirrors and any size come free. See "Start maps" in `README.md`.

mod axis;
mod belts;
mod canal;
mod canvas;
mod coast;
mod dikes;
mod dispatch;
mod ditches;
mod dunes;
mod entry;
mod frame;
mod marsh;
mod noise;
mod places;
mod polder;
mod river;
mod sand_country;
mod stream;
#[cfg(test)]
mod tests;

pub use entry::Start;
pub(crate) use entry::START_VERSION;
