//! Tiles: a hex map where each tile only has a kind (pasture, wood, lake, sea,
//! ditch, dike, ...), turned into a layout: merged regions with organic
//! outlines, what stands on the border where two kinds meet, lines of water,
//! raised ground and planted lanes that run through the tiles, tidal creeks in marshes, one
//! walking path with bridges and gates, and trees, pools, reeds and heather, and a height
//! over all of it. The layout is drawn as a vector outline, from above or tilted (from
//! above also as pieces of ground, `Layout::pieces`), and made into a 3D model, written
//! as a glTF binary (`Layout::glb`).
//!
//! No audio, no engine type, no Blender (the file opens in it, the crate does not know
//! it) and no dependency. A layout is a pure function of a map
//! and a seed: the same input gives the same bytes. See `README.md` beside
//! this crate for the model and the decisions in it.

mod api;
mod arrange;
#[cfg(test)]
mod counted;
mod drift;
mod edit;
#[cfg(test)]
mod fixtures;
mod flow;
mod glb;
mod grounds;
mod hay;
mod heights;
mod hex;
mod kinds;
mod landmark;
mod layout;
mod lift;
mod meet;
mod model;
mod parallel;
mod piece;
mod place;
mod point;
mod prop;
mod random;
mod share;
mod smoothing;
mod species;
mod standing;
mod start;
mod steps;
mod stretch;
mod svg;
mod water;
mod way;

/// The tests' program counts the bytes it holds when a measurement asks (`counted`).
#[cfg(test)]
#[global_allocator]
static COUNTED: counted::Counted = counted::Counted;

pub use api::{PatchSize, Picks, TileMap};
pub use drift::{Drift, Plant};
pub use grounds::{BedsAt, Grounds, SaltMarshFloor};
pub use hay::WINDROW_SPACING as HAY_WINDROW_SPACING;
pub use heights::Heights;
pub use kinds::{Beds, TileKind, TIDE_RANGE_METRES};
pub use landmark::{Bed, Landmark, LandmarkKind, Mound, GROYNE_SECTION_METRES};
pub use layout::{
    Ahead, CurrentTides, Kept, LaidAhead, Layout, SeaCurrent, ANGLED_TIDES, CURRENT_LEAST_STIRRING,
    CURRENT_WAVE_HEIGHT, UPSTREAM_AGES,
};
pub use lift::Lift;
pub use piece::Piece;
pub use place::Place;
pub use prop::{
    Prop, PropKind, NARROW_GATE_METRES, RAIL_BAY_METRES, STILE_METRES, WIDE_GATE_METRES,
    WIRE_BAY_METRES,
};
pub use smoothing::{smoothed_line, SMOOTHING_METRES};
pub use species::Species;
pub use standing::{Growth, StandingTree};
pub use start::{Coast, Start};
pub use steps::StepTimes;
pub use stretch::Stretch;
pub use svg::{Pieces, View};
pub use water::{Water, WaterKind};
pub use way::{Ruts, Way, WayKind};

use std::fmt;

/// Why a map could not be read or arranged. A message from reading a text
/// says on which line and column.
#[derive(Debug, Clone, PartialEq)]
pub struct TilesError {
    message: String,
}

impl TilesError {
    pub(crate) fn new(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
        }
    }
}

impl fmt::Display for TilesError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.message)
    }
}

impl std::error::Error for TilesError {}
