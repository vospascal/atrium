//! The river: a centre line that bends from the east rim to the sea, two tiles
//! wide inland and widening over the dune belt into a mouth. The centre line
//! runs through a row of *knots*, alternately north and south of the middle, each
//! with a length and a height of its own drawn from the seed, and is eased from
//! knot to knot with a smoothstep: so the size and the length of its bends and
//! where they fall are the seed's. It uses only arithmetic and a square root,
//! not a sine, so every machine bends it alike.
//!
//! Everything that lies *along* the river (the marsh, the dikes, the forelands)
//! asks for the `bank_distance`: how far a site is from the bank, across the
//! stream, negative in the water.

use crate::kinds::TileKind;

use super::super::canvas::Canvas;
use super::super::frame::{Frame, Side, Site};
use super::super::noise::Dice;
use super::belts::Belts;

const SALT_BENDS: u64 = 0x42454E44;

/// Half the width of the river inland, in tile units: two tiles wide.
const INLAND_HALF_WIDTH: f64 = 0.9;

#[derive(Clone, Debug)]
pub(super) struct River {
    /// The bends: `(x, y)` of each knot, west to east, from before the west rim to past the east rim.
    knots: Vec<(f64, f64)>,
    /// How much wider the mouth is than the river inland, each side.
    mouth_extra: f64,
    /// Where the river starts to widen, and where the sea is.
    mouth_start: f64,
    sea_edge: f64,
    /// East of this x the river is a lake; west of it, the sea.
    sea_limit: f64,
}

impl River {
    pub(super) fn draw(frame: &Frame, belts: &Belts, seed: u64) -> River {
        let mut dice = Dice::new(seed, SALT_BENDS);
        let extent = frame.extent_y();
        let width = f64::from(frame.columns());
        // The north bank has the marsh and the large polder: the river runs a little south of the middle.
        let middle = extent * dice.between(0.50, 0.56);
        let amplitude = extent * dice.between(0.10, 0.15);
        let bend_length = width * dice.between(0.28, 0.42);
        let mut knots = Vec::new();
        let mut x = -bend_length * dice.unit();
        let mut north = dice.flip();
        while knots
            .last()
            .is_none_or(|(last, _)| *last <= frame.extent_x())
        {
            let bend = amplitude * dice.between(0.55, 1.0) * if north { -1.0 } else { 1.0 };
            knots.push((x, middle + bend));
            x += bend_length * dice.between(0.8, 1.25);
            north = !north;
        }
        River {
            knots,
            mouth_extra: (0.13 * f64::from(frame.rows())).min(4.5),
            mouth_start: belts.wood_end + 1.5,
            sea_edge: belts.mean_coast(),
            sea_limit: belts.dune_end - 1.0,
        }
    }

    /// The y of the middle of the river at `x`.
    pub(super) fn centre(&self, x: f64) -> f64 {
        let after = self
            .knots
            .iter()
            .position(|(knot_x, _)| *knot_x > x)
            .unwrap_or(self.knots.len() - 1)
            .max(1);
        let ((west_x, west_y), (east_x, east_y)) = (self.knots[after - 1], self.knots[after]);
        let along = ((x - west_x) / (east_x - west_x)).clamp(0.0, 1.0);
        west_y + (east_y - west_y) * along * along * (3.0 - 2.0 * along)
    }

    /// Half the width across the stream at `x`, in tile units.
    pub(super) fn half_width(&self, x: f64) -> f64 {
        let along_mouth =
            ((self.mouth_start - x) / (self.mouth_start - self.sea_edge)).clamp(0.0, 1.0);
        INLAND_HALF_WIDTH + self.mouth_extra * along_mouth
    }

    /// How much longer the way up the bank is than the way across, `sqrt(1 + slope^2)`:
    /// a distance across the stream is that much more in y.
    pub(super) fn slant(&self, x: f64) -> f64 {
        let step = 0.1;
        let slope = (self.centre(x + step) - self.centre(x - step)) / (2.0 * step);
        (1.0 + slope * slope).sqrt()
    }

    /// How far a site is from the bank, across the stream: negative in the water.
    pub(super) fn bank_distance(&self, site: Site) -> f64 {
        (site.y - self.centre(site.x)).abs() / self.slant(site.x) - self.half_width(site.x)
    }

    pub(super) fn side_of(&self, site: Site) -> Side {
        if site.y < self.centre(site.x) {
            Side::North
        } else {
            Side::South
        }
    }

    /// The canonical y that lies `distance` from the bank on `side` at `x`.
    pub(super) fn offset_y(&self, side: Side, x: f64, distance: f64) -> f64 {
        self.centre(x) + side.sign() * (self.half_width(x) + distance) * self.slant(x)
    }

    pub(super) fn is_water(&self, site: Site) -> bool {
        self.bank_distance(site) < 0.0
    }

    /// The water of the river at a site: the sea over the dune belt, a lake inland.
    fn water_at(&self, site: Site) -> Option<TileKind> {
        self.is_water(site).then_some(if site.x < self.sea_limit {
            TileKind::Sea
        } else {
            TileKind::Lake
        })
    }

    pub(super) fn paint(&self, canvas: &mut Canvas) {
        let frame = *canvas.frame();
        for hex in frame.hexes() {
            if let Some(kind) = self.water_at(frame.site(hex)) {
                canvas.claim(hex, kind);
            }
        }
    }
}
