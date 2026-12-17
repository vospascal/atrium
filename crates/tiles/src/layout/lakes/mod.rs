//! Which way the open water of a lake moves, and how fast: a velocity field
//! over the world for each lake the water runs through.
//!
//! A lake is a basin of cells of 4 m (`grid`); `basin` reads the cells, their depth and
//! what lies past each from the surface; `stretches` says which stretch of rim the
//! lake reaches is where a river comes in and which is where it leaves; `solve` finds
//! the depth-averaged ideal flow through it, and `field` turns that into a field
//! that can be asked at any point. `build` decides, once in `Layout::new`, which of
//! the lakes carry water, from the directions the lines were given
//! (`layout/flow`): a lake with no outlet stands still.

mod basin;
mod build;
mod field;
mod grid;
mod rim;
mod solve;
mod stretches;

pub(crate) use basin::film;
pub(crate) use build::{Lakes, Memo, Solves};
pub(crate) use field::Field;

#[cfg(test)]
mod tests;
