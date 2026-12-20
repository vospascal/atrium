//! The belts that run north to south, from the sea to the east rim, and how wide
//! each is. Widths scale gently with the width of the map; the seed moves each
//! within bounds so no two maps have the same order of bands at the same place.
//!
//! West to east: sea, beach, foredune (one tile each), the dunes behind them,
//! a wood belt, the polders, and in the eastern third the sand country. The
//! bulb fields are a band inside the polders, inland, with grass on both sides.

use super::super::frame::{Frame, Site};
use super::super::noise::{field, Dice};

const SALT_BELTS: u64 = 0x42454C54;
const SALT_COAST: u64 = 0x434F4153;

/// The polder that lies between the bulb fields and the wood belt, in tiles at least, so that
/// the bulbs are fields among the grass and not the first thing behind the dunes.
const GRASS_BEFORE_BULBS: f64 = 2.0;
/// The polder left between the bulb fields and the sand country, in tiles at least.
const GRASS_AFTER_BULBS: f64 = 1.5;

/// The beach, and the tile of sand behind it that the foredune stands on, are one tile wide each
/// (the foredune is the height's, not a mark: `layout/height/foredune.rs`).
pub(super) const BEACH: f64 = 1.0;
pub(super) const FOREDUNE: f64 = 1.0;

#[derive(Clone, Debug)]
pub(super) struct Belts {
    seed: u64,
    /// The x of the shore, before the coast wobbles.
    sea: f64,
    wobble: f64,
    /// Where the dunes end and the wood belt begins.
    pub(super) dune_end: f64,
    /// Where the wood belt ends and the polders begin.
    pub(super) wood_end: f64,
    /// Where the bulb fields of a polder begin: inland, with grass between them and the wood belt.
    pub(super) bulb_start: f64,
    /// Where the bulb fields of a polder end. Not after `bulb_start` on a polder too narrow for
    /// them, which then has none.
    pub(super) bulb_end: f64,
    /// Where the polders end and the sand country begins.
    pub(super) sand_start: f64,
}

impl Belts {
    pub(super) fn draw(frame: &Frame, seed: u64) -> Belts {
        let mut dice = Dice::new(seed, SALT_BELTS);
        let width = f64::from(frame.columns());
        // About a tenth of the width each, never under two tiles.
        let tenth = (0.1 * width).max(2.0);
        let sea = tenth + dice.between(-0.2, 0.6);
        let dune_width = tenth + dice.between(-0.3, 0.4);
        let dune_end = sea + BEACH + FOREDUNE + dune_width;
        let wood = ((width / 20.0).clamp(1.0, 1.6) + dice.between(-0.2, 0.4)).clamp(1.0, 2.0);
        let wood_end = dune_end + wood;
        let sand_start = width * dice.between(0.64, 0.70);
        // The bulb fields begin about a third of the way into the polder and are about a tenth of
        // the map wide, with polder left on both sides of them.
        let polder_width = sand_start - wood_end;
        let bulb_start =
            wood_end + (polder_width * dice.between(0.30, 0.42)).max(GRASS_BEFORE_BULBS);
        let bulb_end =
            (bulb_start + tenth + dice.between(-0.5, 0.8)).min(sand_start - GRASS_AFTER_BULBS);
        Belts {
            seed,
            sea,
            wobble: 0.22 * sea,
            dune_end,
            wood_end,
            bulb_start,
            bulb_end,
            sand_start,
        }
    }

    /// The x of the shore at `y`: it wobbles gently along the coast.
    pub(super) fn coast(&self, y: f64) -> f64 {
        let wave = field(self.seed, SALT_COAST, 9.0, Site::new(0.0, y)) * 2.0 - 1.0;
        self.sea + self.wobble * wave
    }

    /// Where the sea is on average, for the mouth of the river to widen toward.
    pub(super) fn mean_coast(&self) -> f64 {
        self.sea
    }

    /// The foredune ends and the dunes behind it begin.
    pub(super) fn dunes_start(&self, y: f64) -> f64 {
        self.coast(y) + BEACH + FOREDUNE
    }
}
