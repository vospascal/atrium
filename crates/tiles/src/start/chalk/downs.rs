//! The downs: chalk from the shore to where the low farmland begins, raised in a band behind
//! the cliff (16 m and 12 m a ring: two rings are a cliff of 40 m, seven Dover's 100 m) and in
//! hills behind that.

use crate::kinds::TileKind;
use crate::lift::Lift;

use super::super::brow::Brow;
use super::super::canvas::Canvas;
use super::super::frame::{Frame, Site};
use super::super::noise::{field, Dice};
use super::shore::Shore;
use super::slip::Slip;

const SALT_DOWNS: u64 = 0x4348_444E;
const SALT_INLAND: u64 = 0x4348_494E;
const SALT_EDGE: u64 = 0x4348_4544;
const SALT_HILLS: u64 = 0x4348_484C;

/// The fewest and the most rings of raised chalk behind the cliff: 16 m and 12 m a ring are a
/// cliff of 40 m and of Dover's 100 m.
const FEWEST_RINGS: f64 = 2.0;
const MOST_RINGS: f64 = 7.0;
/// The plain chalk left behind the raised band, in tiles at least.
const PLAIN_BEHIND: f64 = 2.5;
/// The downs behind the cliff's band roll: raised where the hills' noise is high, in patches some
/// 200 m across, from this many tiles behind the band. A strip of plain chalk up to three tiles
/// wide between raised ones is a dry valley (`layout/valleys.rs`), so the hills keep four off the
/// band and the cliff's height stays the band's own.
const HILLS_BEHIND: f64 = 4.0;
const HILLS_ACROSS: f64 = 7.0;
const HILLS_FROM: f64 = 0.58;
/// How far the downs' inland edge swings either way, as a share of the map's width, and over what
/// share of the coast's length.
const EDGE_SWING: f64 = 0.05;
const EDGE_SWING_OVER: f64 = 0.35;

#[derive(Clone, Debug)]
pub(super) struct Downs {
    seed: u64,
    /// The x where the chalk ends and the farmland begins, before it wobbles.
    inland: f64,
    /// How far the inland edge swings, in tiles, and over how many along the coast.
    swing: f64,
    swing_over: f64,
    /// The raised band behind the cliff.
    brow: Brow,
}

impl Downs {
    pub(super) fn draw(frame: &Frame, shore: &Shore, seed: u64) -> Downs {
        let mut dice = Dice::new(seed, SALT_DOWNS);
        let inland = shore.sea + f64::from(frame.columns()) * dice.between(0.42, 0.5);
        let most =
            (inland - shore.sea - shore.bay_depth - PLAIN_BEHIND).clamp(FEWEST_RINGS, MOST_RINGS);
        let brow = Brow::draw(&mut dice, frame.extent_y(), FEWEST_RINGS, most);
        Downs {
            seed,
            inland,
            swing: (EDGE_SWING * f64::from(frame.columns())).max(1.2),
            swing_over: (EDGE_SWING_OVER * frame.extent_y()).max(9.0),
            brow,
        }
    }

    /// The x where the chalk ends at `y`.
    pub(super) fn end(&self, y: f64) -> f64 {
        let wave = field(self.seed, SALT_INLAND, self.swing_over, Site::new(0.0, y)) * 2.0 - 1.0;
        self.inland + self.swing * wave
    }

    /// How many rings of raised chalk stand behind the cliff at `y`.
    pub(super) fn rings(&self, y: f64) -> f64 {
        self.brow.rings(y)
    }

    /// The chalk: lowered where it has slipped, raised in the band behind the cliff, and behind
    /// that plain with raised hills.
    pub(super) fn paint(&self, canvas: &mut Canvas, shore: &Shore, slip: &Slip) {
        let frame = *canvas.frame();
        for hex in frame.hexes() {
            let site = frame.site(hex);
            let behind_the_shore = site.x - shore.at(site.y);
            if behind_the_shore < 0.0 || site.x >= self.end(site.y) {
                continue;
            }
            let behind_the_cliff = behind_the_shore - slip.width(site.y);
            let edge = field(self.seed, SALT_EDGE, 5.0, site) - 0.5;
            if behind_the_cliff < 0.0 {
                canvas.paint_marked(hex, TileKind::Chalk, Lift::Lowered);
            } else {
                let behind_the_band = behind_the_cliff - self.rings(site.y);
                let hill = behind_the_band > HILLS_BEHIND
                    && field(self.seed, SALT_HILLS, HILLS_ACROSS, site) > HILLS_FROM;
                canvas.paint_raised_if(hex, TileKind::Chalk, behind_the_band < edge || hill);
            }
        }
    }
}
