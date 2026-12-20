//! The cliffs and what lies over them: slate from the shore inland in a band, raised behind the
//! cliff (24 m and 10 m a ring: one ring is a cliff of 34 m, seven the north coast's 94 m), the
//! headland all raised; behind the slate a belt of heath with hills, the coast of the mines (the
//! sketch `docs/sketches/cornwall-tin-coast-wide.png`).

use crate::kinds::TileKind;

use super::super::brow::Brow;
use super::super::canvas::Canvas;
use super::super::frame::{Frame, Site};
use super::super::noise::{field, Dice};
use super::shore::Shore;

const SALT_CLIFFS: u64 = 0x434F_434C;
const SALT_INLAND: u64 = 0x434F_494E;
const SALT_EDGE: u64 = 0x434F_4544;
const SALT_HEATH: u64 = 0x434F_4854;
const SALT_HILLS: u64 = 0x434F_484C;

/// The fewest and the most rings of raised slate behind the cliff.
const FEWEST_RINGS: f64 = 1.0;
const MOST_RINGS: f64 = 7.0;
/// The plain slate left behind the raised band, in tiles at least.
const PLAIN_BEHIND: f64 = 1.5;

#[derive(Clone, Debug)]
pub(super) struct Cliffs {
    seed: u64,
    /// How wide the slate is behind the shore, and the heath behind the slate, in tiles, before
    /// they wobble.
    slate: f64,
    heath: f64,
    brow: Brow,
}

impl Cliffs {
    pub(super) fn draw(frame: &Frame, seed: u64) -> Cliffs {
        let mut dice = Dice::new(seed, SALT_CLIFFS);
        let width = f64::from(frame.columns());
        let slate = (width * dice.between(0.18, 0.24)).clamp(5.0, 14.0);
        let most = (slate - PLAIN_BEHIND).clamp(FEWEST_RINGS, MOST_RINGS);
        Cliffs {
            seed,
            slate,
            heath: (width * dice.between(0.08, 0.13)).clamp(2.0, 8.0),
            brow: Brow::draw(&mut dice, frame.extent_y(), FEWEST_RINGS, most),
        }
    }

    /// How far behind the shore the slate ends at a site.
    pub(super) fn slate_ends(&self, site: Site) -> f64 {
        self.slate + 1.5 * (field(self.seed, SALT_INLAND, 8.0, site) * 2.0 - 1.0)
    }

    /// The slate and the heath, wherever land is.
    pub(super) fn paint(&self, canvas: &mut Canvas, shore: &Shore) {
        let frame = *canvas.frame();
        for hex in frame.hexes() {
            let site = frame.site(hex);
            if shore.on_the_headland(site) {
                canvas.paint_raised_if(hex, TileKind::Slate, true);
                continue;
            }
            let behind = site.x - shore.at(site.y);
            let slate_ends = self.slate_ends(site);
            if behind < 0.0 {
                continue;
            }
            if behind < slate_ends {
                let edge = field(self.seed, SALT_EDGE, 5.0, site) - 0.5;
                canvas.paint_raised_if(
                    hex,
                    TileKind::Slate,
                    behind < self.brow.rings(site.y) + edge,
                );
            } else if behind
                < slate_ends + self.heath * (0.6 + 0.8 * field(self.seed, SALT_HEATH, 7.0, site))
            {
                canvas.paint_raised_if(
                    hex,
                    TileKind::Heath,
                    field(self.seed, SALT_HILLS, 5.0, site) > 0.55,
                );
            }
        }
    }
}
