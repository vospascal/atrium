//! The tiles being made: a kind and a mark for every hex of the map, and which
//! hexes a rule has *claimed*, so that the rules that come after (the ditches)
//! leave them alone.

use std::collections::{BTreeMap, BTreeSet};

use crate::api::{Tile, TileMap};
use crate::hex::Hex;
use crate::kinds::TileKind;
use crate::lift::Lift;

use super::frame::Frame;

pub(super) struct Canvas {
    frame: Frame,
    tiles: BTreeMap<Hex, Tile>,
    claimed: BTreeSet<Hex>,
}

impl Canvas {
    /// Every hex of the frame, pasture.
    pub(super) fn new(frame: Frame) -> Canvas {
        let tiles = frame
            .hexes()
            .into_iter()
            .map(|hex| (hex, Tile::plain(TileKind::Pasture)))
            .collect();
        Canvas {
            frame,
            tiles,
            claimed: BTreeSet::new(),
        }
    }

    pub(super) fn frame(&self) -> &Frame {
        &self.frame
    }

    /// The kind at `hex`, or `None` outside the map.
    pub(super) fn kind(&self, hex: Hex) -> Option<TileKind> {
        self.tiles.get(&hex).map(|tile| tile.kind)
    }

    /// Makes `hex` a plain tile of `kind`. Outside the map nothing happens.
    pub(super) fn paint(&mut self, hex: Hex, kind: TileKind) {
        if let Some(tile) = self.tiles.get_mut(&hex) {
            *tile = Tile::plain(kind);
        }
    }

    /// Makes `hex` a tile of `kind` that is raised or lowered. Water cannot be
    /// (the text form refuses it), so on water the mark is left off.
    pub(super) fn paint_marked(&mut self, hex: Hex, kind: TileKind, lift: Lift) {
        let lift = Lift::refused_on(kind).is_none().then_some(lift);
        if let Some(tile) = self.tiles.get_mut(&hex) {
            *tile = Tile { kind, lift };
        }
    }

    /// Paints `kind`, raised when `raised`.
    pub(super) fn paint_raised_if(&mut self, hex: Hex, kind: TileKind, raised: bool) {
        if raised {
            self.paint_marked(hex, kind, Lift::Raised);
        } else {
            self.paint(hex, kind);
        }
    }

    /// Paints `kind` and keeps the later rules off the tile.
    pub(super) fn claim(&mut self, hex: Hex, kind: TileKind) {
        if self.tiles.contains_key(&hex) {
            self.paint(hex, kind);
            self.claimed.insert(hex);
        }
    }

    /// Paints `kind`, raised when `raised`, and keeps the later rules off the
    /// tile, unless an earlier rule has claimed it: the places give way to the
    /// dikes and the water, which were laid first.
    pub(super) fn claim_free(&mut self, hex: Hex, kind: TileKind, raised: bool) {
        if self.tiles.contains_key(&hex) && !self.claimed.contains(&hex) {
            self.paint_raised_if(hex, kind, raised);
            self.claimed.insert(hex);
        }
    }

    pub(super) fn is_claimed(&self, hex: Hex) -> bool {
        self.claimed.contains(&hex)
    }

    pub(super) fn into_map(self) -> TileMap {
        TileMap::from_tiles(self.tiles)
    }
}
