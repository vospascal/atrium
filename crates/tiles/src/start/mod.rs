//! A start map: a whole coast landscape made from a size and a seed, where hand
//! crafting begins. One folder per coast (`Coast`), found by the one `match` in
//! `dispatch`; each plans in the plane (tile units, east and south), not in column
//! indices, so the mirrors and any size come free. See "Start maps" in `README.md`.

mod axis;
mod brow;
mod canvas;
mod chalk;
mod cornish;
mod dispatch;
mod dutch;
mod entry;
mod frame;
mod line;
mod noise;
#[cfg(test)]
mod tests;

pub use entry::{Coast, Start};
