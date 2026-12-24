//! The kind of ground under each sample of a piece: what a consumer needs to
//! know what grows where (grass on a pasture, heather on a heath), on the same
//! grid of metres as the heights.
//!
//! It is the layout's own answer (`Surface::ground`), the one the heights and
//! the fills of the drawing are made from, so a plant a consumer puts on a
//! pasture stands on what the drawing shows as pasture. With it, on a crop,
//! how far each sample is from the nearest tramline of its field
//! (`layout/fields.rs`), so a consumer leaves the wheel tracks bare.

use crate::heights::Heights;
use crate::kinds::{LineFamily, TileKind};
use crate::layout::Layout;
use crate::layout::Line;
use crate::piece::Piece;
use crate::point::Point;

/// The kind of ground under a piece, a sample every metre, on the sides of the
/// piece too: the sample at (`column`, `row`) is the ground at the point
/// `column` metres east and `row` metres south of `Piece::corner`, as
/// `Heights` has them. Water is a ground too (a lake, the sea), and a line of
/// water or a pond has the ground of its banks.
#[derive(Debug, Clone, PartialEq)]
pub struct Grounds {
    /// Row by row from the north side; `None` outside the map.
    kinds: Vec<Option<TileKind>>,
    /// How far each sample is from the middle of the nearest tramline, signed, in steps of `TRAMLINE_STEP`
    /// metres from `-TRAMLINE_TOLD` (0 to 250), `NO_FIELD` for a sample in no field; empty for a piece with
    /// no crop.
    tramlines: Vec<u8>,
    /// Whether each sample is in a harvested field; empty for a piece with no crop.
    harvested: Vec<bool>,
    /// Which way the drill rows of the field each sample is in run, `NO_ROWS` where it is in none; empty for a
    /// piece with no crop.
    crop_rows: Vec<u8>,
    /// What each sample is of a planted field of bulbs: `NO_BULB_FIELD` in none, else which way across its
    /// beds lie (`Grounds::BED_DIRECTIONS` steps) and, `PLANTED` more, that a bed is planted there; empty for a
    /// piece with no bulbs.
    beds: Vec<u16>,
    /// Whether each sample is on a dike, its crest or its slopes; empty for a piece no dike reaches.
    diked: Vec<bool>,
    /// Whether each sample is in a pool of a bog or damp ground (water the generator gives no depth); empty for a
    /// piece no pool reaches.
    pooled: Vec<bool>,
    /// How much of each sample is a groyne's stones, in 255ths; empty for a piece no groyne reaches.
    stones: Vec<u8>,
    /// What each sample of a salt marsh's floor is, `None` off one; empty for a piece no salt marsh reaches.
    salt_marsh: Vec<Option<SaltMarshFloor>>,
    /// How much of each sample is a strand of shale, shingle and weed, and how much of the sea's bed there is
    /// mud, each in 255ths; empty for a piece no sheltered shore of the sea reaches.
    strand: Vec<u8>,
    mud: Vec<u8>,
    /// The rock that lies bare at each sample at a hard-rock cliff's foot, `None` where none does; empty for a
    /// piece none reaches.
    foot_rock: Vec<Option<TileKind>>,
}

/// The step a sample's distance to a tramline is held in, in metres: from `-TRAMLINE_TOLD` to `TRAMLINE_TOLD`
/// in 250 steps.
const TRAMLINE_STEP: f64 = 2.0 * Grounds::TRAMLINE_TOLD / 250.0;
/// What a sample in no planted field of bulbs holds, and what is added to a direction where a bed is planted.
const NO_BULB_FIELD: u16 = u16::MAX;
const PLANTED: u16 = 0x4000;

/// What a sample of a salt marsh's floor is (`Grounds::salt_marsh`): salt meadow with drifts of sea lavender in
/// flower, and on a slufter the sea's bare sand by its mouth.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct SaltMarshFloor {
    sand: u8,
    sea_lavender: u8,
}

impl SaltMarshFloor {
    /// How much of it is the sea's bare sand, from 0 to 1: all by a slufter's mouth, none on the salt meadow.
    pub fn sand(self) -> f32 {
        f32::from(self.sand) / 255.0
    }

    /// How far it is in a drift of sea lavender, from 0 to 1, where it is salt meadow.
    pub fn sea_lavender(self) -> f32 {
        f32::from(self.sea_lavender) / 255.0
    }
}

/// What a sample of a planted field of bulbs is (`Grounds::beds`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BedsAt {
    /// Which way across the beds of its field lie: so many steps of `Grounds::BED_DIRECTIONS` in a half turn,
    /// from east counter-clockwise (`Grounds::bed_across`).
    pub direction: u16,
    /// Whether a bed is planted here; where not, it is the headland's bare soil.
    pub planted: bool,
}
const NO_FIELD: u8 = u8::MAX;
/// In `crop_rows`, a sample in no field of a crop.
const NO_ROWS: u8 = u8::MAX;

impl Grounds {
    /// How many samples there are along a side: both ends are counted.
    pub const ACROSS: usize = Heights::ACROSS;
    /// How many ways across the beds of a field of bulbs can lie: so many steps in a half turn.
    pub const BED_DIRECTIONS: u16 = crate::layout::BED_DIRECTIONS;
    /// How far from a tramline's middle a distance is told, in metres: past it, only that it is far.
    pub const TRAMLINE_TOLD: f64 = crate::layout::TRAMLINE_TOLD;
    /// How many steps a half turn is cut into for `crop_rows`.
    pub const ROW_DIRECTIONS: u8 = crate::layout::ROW_DIRECTIONS;

    /// How far the sample `column` from the west side and `row` from the north side is from the middle of
    /// the nearest tramline of its field, in metres, signed (below 0 on one side of it) and up to
    /// `TRAMLINE_TOLD` either way; `None` where it is in no field of a crop (a corner too small for
    /// tramlines is in none). Signed so that it runs straight through the middle, and a consumer can
    /// interpolate it between samples without rounding off the wheel tracks.
    pub fn tramline(&self, column: usize, row: usize) -> Option<f64> {
        if column >= Grounds::ACROSS || row >= Grounds::ACROSS {
            return None;
        }
        let step = *self.tramlines.get(row * Grounds::ACROSS + column)?;
        (step != NO_FIELD).then(|| f64::from(step) * TRAMLINE_STEP - Grounds::TRAMLINE_TOLD)
    }

    /// Whether the sample `column` from the west side and `row` from the north side is in a harvested field
    /// of a crop: stubble, its straw rolled into bales (`LandmarkKind::RoundBale`). Only a field with
    /// tramlines is harvested, as only a field a track reaches is worked.
    pub fn harvested(&self, column: usize, row: usize) -> bool {
        column < Grounds::ACROSS
            && row < Grounds::ACROSS
            && self
                .harvested
                .get(row * Grounds::ACROSS + column)
                .copied()
                .unwrap_or(false)
    }

    /// Which way the drill rows of the crop field at the sample `column` from the west side and `row` from the
    /// north side run, along its long way: so many steps of `Grounds::ROW_DIRECTIONS` in a half turn,
    /// counter-clockwise from east. `None` where it is in no field of a crop.
    pub fn crop_rows(&self, column: usize, row: usize) -> Option<u8> {
        if column >= Grounds::ACROSS || row >= Grounds::ACROSS {
            return None;
        }
        let way = *self.crop_rows.get(row * Grounds::ACROSS + column)?;
        (way != NO_ROWS).then_some(way)
    }

    /// Whether the sample `column` from the west side and `row` from the north side is on a dike: its crest or
    /// its slopes down to its foot. Its ground is the land's beside it (`Grounds::at`), as its height rises from
    /// it, but what grows on a field does not grow up a dike (Pascal 2026-12-18: "tulips now run up the dyke ..
    /// which is weird net would never do"): a dike is grass.
    pub fn on_a_dike(&self, column: usize, row: usize) -> bool {
        column < Grounds::ACROSS
            && row < Grounds::ACROSS
            && self
                .diked
                .get(row * Grounds::ACROSS + column)
                .copied()
                .unwrap_or(false)
    }

    /// How much of the sample `column` from the west side and `row` from the north side is the stones of a groyne
    /// (strekdam), 0 to 1: a dam of stones from a sandy beach's high-water line out into the sea, square to the
    /// shore, part of the sea's bed as the heights have it, so the sea covers it at high water and the falling
    /// tide uncovers it. All of its crest, fading out down its sides to the sand at their foot. Its ground is the
    /// sea's. A groyne of wooden poles is no stones: it is a landmark (`LandmarkKind::GroynePoles`).
    pub fn groyne_stones(&self, column: usize, row: usize) -> f32 {
        if column >= Grounds::ACROSS || row >= Grounds::ACROSS {
            return 0.0;
        }
        self.stones
            .get(row * Grounds::ACROSS + column)
            .map_or(0.0, |share| f32::from(*share) / 255.0)
    }

    /// Whether the sample `column` from the west side and `row` from the north side is on a salt marsh: a marsh on a
    /// shore of the sea, whose water is salt, or a slufter, a marsh that drains to the sea through a gap in the dunes (a
    /// zwin), whose floor is the sea's sand by its mouth and lies about high water, the sea coming in over the
    /// lowest of it (Pascal 2026-12-18: "Slufter does fill with sea water also it's mostly sand", of De Slufter on
    /// Texel). Its ground is the marsh's (`Grounds::at`), but no reed grows on it.
    pub fn in_a_salt_marsh(&self, column: usize, row: usize) -> bool {
        self.salt_marsh(column, row).is_some()
    }

    /// What the sample `column` from the west side and `row` from the north side is on a salt marsh's floor, or
    /// `None` off one (`in_a_salt_marsh`).
    pub fn salt_marsh(&self, column: usize, row: usize) -> Option<SaltMarshFloor> {
        if column >= Grounds::ACROSS || row >= Grounds::ACROSS {
            return None;
        }
        self.salt_marsh
            .get(row * Grounds::ACROSS + column)
            .copied()
            .flatten()
    }

    /// The kind of rock that lies bare at the sample `column` from the west side and `row` from the north side
    /// at the foot of a hard-rock cliff (a rib or an islet in the sea, the floor of a gully, a boulder on a cove's
    /// sand), if any. Its ground stays what `at` says.
    pub fn foot_rock(&self, column: usize, row: usize) -> Option<TileKind> {
        if column >= Grounds::ACROSS || row >= Grounds::ACROSS {
            return None;
        }
        self.foot_rock
            .get(row * Grounds::ACROSS + column)
            .copied()
            .flatten()
    }

    /// How much of the sample `column` from the west side and `row` from the north side is a strand of shale,
    /// shingle and weed, 0 to 1: the upper shore of a creek of the sea where a wood comes down to it, between the
    /// first trunks a metre up from the high-water line and the mud the tide uncovers a few metres down from it,
    /// as along the creeks of the Helford. Its ground is the wood's above the line and the sea's below it.
    pub fn strand(&self, column: usize, row: usize) -> f32 {
        if column >= Grounds::ACROSS || row >= Grounds::ACROSS {
            return 0.0;
        }
        self.strand
            .get(row * Grounds::ACROSS + column)
            .map_or(0.0, |share| f32::from(*share) / 255.0)
    }

    /// How much of the sea's bed at the sample `column` from the west side and `row` from the north side is mud
    /// and not sand, 0 to 1: mud where it is sheltered from the open sea, as a ria's creeks are, which the tide
    /// uncovers at low water; sand where the waves work it. Nothing off the sea. A river's bed is mud too, which a
    /// consumer has from the share of each water across a mouth (`WaterKind`'s, the sea's share).
    pub fn sea_mud(&self, column: usize, row: usize) -> f32 {
        if column >= Grounds::ACROSS || row >= Grounds::ACROSS {
            return 0.0;
        }
        self.mud
            .get(row * Grounds::ACROSS + column)
            .map_or(0.0, |share| f32::from(*share) / 255.0)
    }

    /// Whether the sample `column` from the west side and `row` from the north side is in a pool of a bog or of
    /// damp ground: the drawing's water, which the water's field does not hold (it has no depth), so a consumer
    /// that grows plants where there is no water asks here too.
    pub fn in_a_pool(&self, column: usize, row: usize) -> bool {
        column < Grounds::ACROSS
            && row < Grounds::ACROSS
            && self
                .pooled
                .get(row * Grounds::ACROSS + column)
                .copied()
                .unwrap_or(false)
    }

    /// What the sample `column` from the west side and `row` from the north side is of a field of bulbs, or
    /// `None` where it is in none: not bulbs, the bank along water, a path or a dike, where the field ends, or a
    /// corner too small to plant. In a field a bed of bulbs is planted there, or it is the headland of bare soil
    /// round the beds and at their ends.
    pub fn beds(&self, column: usize, row: usize) -> Option<BedsAt> {
        if column >= Grounds::ACROSS || row >= Grounds::ACROSS {
            return None;
        }
        let told = *self.beds.get(row * Grounds::ACROSS + column)?;
        (told != NO_BULB_FIELD).then_some(BedsAt {
            direction: told % PLANTED,
            planted: told >= PLANTED,
        })
    }

    /// The way across the beds that is `direction` steps (`BedsAt::direction`), of length 1: its part east and
    /// its part north. A point's metres east times the one plus its metres north times the other, over a bed's
    /// width (`TileKind::beds`), is a whole number at each edge between two beds, and the bed from `n` to
    /// `n + 1` has the `n`th of the beds' colours, again and again: the beds of every field are counted from the
    /// map's own corner.
    pub fn bed_across(direction: u16) -> (f64, f64) {
        let across = crate::layout::bed_across(direction);
        (across.x, across.y)
    }

    /// The ground at the sample `column` from the west side and `row` from the
    /// north side, or `None` outside the map and beyond the last column or row.
    pub fn at(&self, column: usize, row: usize) -> Option<TileKind> {
        if column >= Grounds::ACROSS || row >= Grounds::ACROSS {
            return None;
        }
        self.kinds[row * Grounds::ACROSS + column]
    }

    /// Whether a crop or bulbs grow under any sample: then the tramlines or the beds are noted, which are of
    /// the field as its water and paths cut it.
    pub(crate) fn has_fields(&self) -> bool {
        self.kinds.contains(&Some(TileKind::Crop)) || self.kinds.contains(&Some(TileKind::Bulbs))
    }

    /// Whether the ground under every sample is what it is in `other`.
    pub(crate) fn same_kinds(&self, other: &Grounds) -> bool {
        self.kinds == other.kinds
    }

    /// The grounds under `piece` of a layout.
    pub(crate) fn over(piece: Piece, layout: &Layout) -> Grounds {
        let (east, north) = piece.corner();
        let mut kinds = Vec::with_capacity(Grounds::ACROSS * Grounds::ACROSS);
        for row in 0..Grounds::ACROSS {
            for column in 0..Grounds::ACROSS {
                let point = Point::new(
                    east + column as f64 * Heights::STEP,
                    north - row as f64 * Heights::STEP,
                );
                kinds.push(layout.surface.ground(point));
            }
        }
        let (tramlines, harvested, crop_rows) = if kinds.contains(&Some(TileKind::Crop)) {
            let fields = layout.fields();
            let crop_rows = kinds
                .iter()
                .enumerate()
                .map(|(sample, kind)| {
                    let (column, row) = (sample % Grounds::ACROSS, sample / Grounds::ACROSS);
                    let point = Point::new(
                        east + column as f64 * Heights::STEP,
                        north - row as f64 * Heights::STEP,
                    );
                    (*kind == Some(TileKind::Crop))
                        .then(|| fields.rows_way(point))
                        .flatten()
                        .unwrap_or(NO_ROWS)
                })
                .collect();
            let (tramlines, harvested) = kinds
                .iter()
                .enumerate()
                .map(|(sample, kind)| {
                    let (column, row) = (sample % Grounds::ACROSS, sample / Grounds::ACROSS);
                    let point = Point::new(
                        east + column as f64 * Heights::STEP,
                        north - row as f64 * Heights::STEP,
                    );
                    let distance = (*kind == Some(TileKind::Crop))
                        .then(|| fields.tramline(point))
                        .flatten();
                    let step = distance.map_or(NO_FIELD, |distance| {
                        ((distance + Grounds::TRAMLINE_TOLD) / TRAMLINE_STEP)
                            .round()
                            .clamp(0.0, 250.0) as u8
                    });
                    (step, distance.is_some() && fields.harvested(point))
                })
                .unzip();
            (tramlines, harvested, crop_rows)
        } else {
            (Vec::new(), Vec::new(), Vec::new())
        };
        let beds = if kinds.contains(&Some(TileKind::Bulbs)) {
            let fields = layout.bulb_fields();
            kinds
                .iter()
                .enumerate()
                .map(|(sample, kind)| {
                    let (column, row) = (sample % Grounds::ACROSS, sample / Grounds::ACROSS);
                    let point = Point::new(
                        east + column as f64 * Heights::STEP,
                        north - row as f64 * Heights::STEP,
                    );
                    (*kind == Some(TileKind::Bulbs))
                        .then(|| fields.at(point))
                        .flatten()
                        .map_or(NO_BULB_FIELD, |at| {
                            at.direction + if at.planted { PLANTED } else { 0 }
                        })
                })
                .collect()
        } else {
            Vec::new()
        };
        let side = (Grounds::ACROSS - 1) as f64 * Heights::STEP;
        // whether a stretch of a line comes within `reach` of the piece's square
        let in_reach = |points: &[Point], reach: f64| {
            points.windows(2).any(|ends| {
                let (from, to) = (ends[0], ends[1]);
                from.x.max(to.x) + reach >= east
                    && from.x.min(to.x) - reach <= east + side
                    && from.y.min(to.y) - reach <= north
                    && from.y.max(to.y) + reach >= north - side
            })
        };
        let dikes: Vec<(&Line, f64)> = layout
            .lines
            .iter()
            .filter_map(|line| match line.family {
                LineFamily::Raised(ridge) => Some((line, line.width / 2.0 + ridge.slope_width())),
                LineFamily::Water(_) | LineFamily::Planted(_) => None,
            })
            .filter(|(line, reach)| in_reach(&line.points, *reach))
            .collect();
        let diked = if dikes.is_empty() {
            Vec::new()
        } else {
            (0..Grounds::ACROSS * Grounds::ACROSS)
                .map(|sample| {
                    let (column, row) = (sample % Grounds::ACROSS, sample / Grounds::ACROSS);
                    let point = Point::new(
                        east + column as f64 * Heights::STEP,
                        north - row as f64 * Heights::STEP,
                    );
                    dikes.iter().any(|(line, reach)| {
                        point.distance_to_line(&line.points, line.closed) <= *reach
                    })
                })
                .collect()
        };
        let near: Vec<_> = layout
            .pools
            .iter()
            .filter(|pool| {
                let reach = pool.reach();
                pool.centre.x + reach >= east
                    && pool.centre.x - reach <= east + side
                    && pool.centre.y - reach <= north
                    && pool.centre.y + reach >= north - side
            })
            .collect();
        let pooled = if near.is_empty() {
            Vec::new()
        } else {
            (0..Grounds::ACROSS * Grounds::ACROSS)
                .map(|sample| {
                    let (column, row) = (sample % Grounds::ACROSS, sample / Grounds::ACROSS);
                    let point = Point::new(
                        east + column as f64 * Heights::STEP,
                        north - row as f64 * Heights::STEP,
                    );
                    near.iter().any(|pool| pool.contains(point))
                })
                .collect()
        };
        let stones = if layout.surface.groynes_reach(
            Point::new(east, north - side),
            Point::new(east + side, north),
        ) {
            (0..Grounds::ACROSS * Grounds::ACROSS)
                .map(|sample| {
                    let (column, row) = (sample % Grounds::ACROSS, sample / Grounds::ACROSS);
                    let share = layout.surface.groyne_stones(Point::new(
                        east + column as f64 * Heights::STEP,
                        north - row as f64 * Heights::STEP,
                    ));
                    (share * 255.0).round() as u8
                })
                .collect()
        } else {
            Vec::new()
        };
        let salt_marsh = if layout.surface.salt_marshes_reach(
            Point::new(east, north - side),
            Point::new(east + side, north),
        ) {
            (0..Grounds::ACROSS * Grounds::ACROSS)
                .map(|sample| {
                    let (column, row) = (sample % Grounds::ACROSS, sample / Grounds::ACROSS);
                    let point = Point::new(
                        east + column as f64 * Heights::STEP,
                        north - row as f64 * Heights::STEP,
                    );
                    let share = |share: f64| (share * 255.0).round() as u8;
                    layout
                        .surface
                        .salt_marsh_floor(point)
                        .map(|(sand, sea_lavender)| SaltMarshFloor {
                            sand: share(sand),
                            sea_lavender: share(sea_lavender),
                        })
                })
                .collect()
        } else {
            Vec::new()
        };
        let (strand, mud) = if layout.surface.sheltered_shores_reach(
            Point::new(east, north - side),
            Point::new(east + side, north),
        ) {
            let share = |share: f64| (share * 255.0).round() as u8;
            kinds
                .iter()
                .enumerate()
                .map(|(sample, kind)| {
                    let (column, row) = (sample % Grounds::ACROSS, sample / Grounds::ACROSS);
                    let point = Point::new(
                        east + column as f64 * Heights::STEP,
                        north - row as f64 * Heights::STEP,
                    );
                    let mud = if *kind == Some(TileKind::Sea) {
                        layout.surface.sea_mud(point)
                    } else {
                        0.0
                    };
                    (share(layout.surface.strand(point)), share(mud))
                })
                .unzip()
        } else {
            (Vec::new(), Vec::new())
        };
        let mut foot_rock: Vec<Option<TileKind>> = Vec::new();
        for sample in 0..Grounds::ACROSS * Grounds::ACROSS {
            let (column, row) = (sample % Grounds::ACROSS, sample / Grounds::ACROSS);
            let rock = layout.surface.foot_rock(Point::new(
                east + column as f64 * Heights::STEP,
                north - row as f64 * Heights::STEP,
            ));
            if rock.is_some() && foot_rock.is_empty() {
                foot_rock = vec![None; Grounds::ACROSS * Grounds::ACROSS];
            }
            if let Some(found) = foot_rock.get_mut(sample) {
                *found = rock;
            }
        }
        Grounds {
            foot_rock,
            kinds,
            tramlines,
            harvested,
            crop_rows,
            beds,
            diked,
            pooled,
            stones,
            salt_marsh,
            strand,
            mud,
        }
    }

    /// How many bytes the samples hold.
    pub(crate) fn held_bytes(&self) -> usize {
        std::mem::size_of_val(self.kinds.as_slice())
            + self.tramlines.len()
            + self.harvested.len()
            + self.crop_rows.len()
            + std::mem::size_of_val(self.beds.as_slice())
            + self.diked.len()
            + self.pooled.len()
            + self.stones.len()
            + std::mem::size_of_val(self.salt_marsh.as_slice())
            + self.strand.len()
            + self.mud.len()
            + std::mem::size_of_val(self.foot_rock.as_slice())
    }

    /// `hash` with these grounds mixed in, for a piece's fingerprint.
    pub(crate) fn mixed_into(&self, hash: u64) -> u64 {
        let hash = self.kinds.iter().fold(hash, |hash, kind| {
            let number = kind.map_or(0, |kind| kind as u64 + 1);
            (hash ^ number).wrapping_mul(0x0000_0100_0000_01b3)
        });
        let hash = self.tramlines.iter().fold(hash, |hash, step| {
            (hash ^ u64::from(*step)).wrapping_mul(0x0000_0100_0000_01b3)
        });
        let hash = self.crop_rows.iter().fold(hash, |hash, way| {
            (hash ^ u64::from(*way)).wrapping_mul(0x0000_0100_0000_01b3)
        });
        let hash = self.harvested.iter().fold(hash, |hash, harvested| {
            (hash ^ u64::from(*harvested)).wrapping_mul(0x0000_0100_0000_01b3)
        });
        let hash = self.beds.iter().fold(hash, |hash, told| {
            (hash ^ u64::from(*told)).wrapping_mul(0x0000_0100_0000_01b3)
        });
        let hash = self.diked.iter().fold(hash, |hash, diked| {
            (hash ^ u64::from(*diked)).wrapping_mul(0x0000_0100_0000_01b3)
        });
        let hash = self.pooled.iter().fold(hash, |hash, pooled| {
            (hash ^ u64::from(*pooled)).wrapping_mul(0x0000_0100_0000_01b3)
        });
        let hash = self.stones.iter().fold(hash, |hash, stones| {
            (hash ^ u64::from(*stones)).wrapping_mul(0x0000_0100_0000_01b3)
        });
        let hash = self.salt_marsh.iter().fold(hash, |hash, salt_marsh| {
            let number = salt_marsh.map_or(0, |floor| {
                1 + (u64::from(floor.sand) << 8) + (u64::from(floor.sea_lavender) << 16)
            });
            (hash ^ number).wrapping_mul(0x0000_0100_0000_01b3)
        });
        let hash = self.foot_rock.iter().fold(hash, |hash, rock| {
            let number = rock.map_or(0, |kind| kind as u64 + 1);
            (hash ^ number).wrapping_mul(0x0000_0100_0000_01b3)
        });
        let mix = |hash: u64, bits: u64| (hash ^ bits).wrapping_mul(0x0000_0100_0000_01b3);
        // the length of each too, so a piece with none differs from one with a strand of nothing
        [&self.strand, &self.mud]
            .into_iter()
            .fold(hash, |hash, shares| {
                shares
                    .iter()
                    .fold(mix(hash, shares.len() as u64), |hash, share| {
                        mix(hash, u64::from(*share))
                    })
            })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fixtures::laid_out;

    /// A lake, land beside it, a raised heath and a dune, laid out at seed 3.
    const MAP: &str =
        "la la pa pa he+ sa+\n la la pa pa he+ sa+\nla pa pa di pa pa\n pa pa pa di pa pa\n";

    #[test]
    fn a_sample_is_on_a_dike_from_the_foot_of_one_slope_to_the_foot_of_the_other() {
        let layout = laid_out(
            "cr cr dk pa pa\n cr cr dk pa pa\ncr cr dk pa pa\n cr cr dk pa pa\n",
            3,
        );
        let dike = layout
            .lines
            .iter()
            .find(|line| matches!(line.family, LineFamily::Raised(_)))
            .expect("the map has a dike");
        let LineFamily::Raised(ridge) = dike.family else {
            unreachable!()
        };
        let reach = dike.width / 2.0 + ridge.slope_width();
        let (mut on, mut off) = (0, 0);
        for (piece, _) in layout.pieces().fingerprints() {
            let grounds = Grounds::over(piece, layout);
            let (east, north) = piece.corner();
            for row in (0..Grounds::ACROSS).step_by(3) {
                for column in (0..Grounds::ACROSS).step_by(3) {
                    let point = Point::new(east + column as f64, north - row as f64);
                    let distance = point.distance_to_line(&dike.points, dike.closed);
                    // a hair either side of the foot is left to rounding
                    if distance < reach - 0.01 {
                        assert!(grounds.on_a_dike(column, row), "{point:?} {distance}");
                        on += 1;
                    } else if distance > reach + 0.01 {
                        assert!(!grounds.on_a_dike(column, row), "{point:?} {distance}");
                        off += 1;
                    }
                }
            }
        }
        assert!(on > 100 && off > 1000, "{on} on, {off} off");
    }

    #[test]
    fn a_sample_has_the_ground_the_layout_has_at_its_point_and_none_outside_the_map() {
        let layout = laid_out(MAP, 3);
        let piece = Piece::at(60.0, -30.0);
        let grounds = Grounds::over(piece, layout);
        let (east, north) = piece.corner();
        let mut kinds = std::collections::BTreeSet::new();
        let mut outside = 0;
        for row in (0..Grounds::ACROSS).step_by(7) {
            for column in (0..Grounds::ACROSS).step_by(7) {
                let point = Point::new(east + column as f64, north - row as f64);
                assert_eq!(grounds.at(column, row), layout.surface.ground(point));
                match grounds.at(column, row) {
                    Some(kind) => {
                        kinds.insert(kind);
                    }
                    None => outside += 1,
                }
            }
        }
        assert!(kinds.contains(&TileKind::Pasture), "{kinds:?}");
        assert!(kinds.len() > 1, "more than one ground: {kinds:?}");
        assert!(outside > 0, "the piece reaches past the map");
        assert_eq!(grounds.at(Grounds::ACROSS, 0), None);
    }

    #[test]
    fn two_pieces_that_share_a_side_hold_the_same_grounds_along_it_and_a_changed_ground_a_changed_hash(
    ) {
        let layout = laid_out(MAP, 3);
        let west = Piece::at(60.0, -30.0);
        let east = Piece::new(west.column() + 1, west.row());
        let (first, second) = (Grounds::over(west, layout), Grounds::over(east, layout));
        for row in 0..Grounds::ACROSS {
            assert_eq!(first.at(Grounds::ACROSS - 1, row), second.at(0, row));
        }
        let mut other = first.clone();
        let changed = other
            .kinds
            .iter_mut()
            .find(|kind| **kind == Some(TileKind::Pasture))
            .expect("the piece has pasture");
        *changed = Some(TileKind::Heath);
        assert_ne!(first.mixed_into(7), other.mixed_into(7));
        assert_eq!(first.mixed_into(7), first.clone().mixed_into(7));
    }
}
