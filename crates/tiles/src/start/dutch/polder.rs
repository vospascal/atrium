//! The polders behind the dikes, one on each bank: fields in parcels bounded by
//! ditches. The ditches of a polder run along one axis of the hex grid, every
//! third line (`ditches.rs`), so a parcel is the strip between two ditches and
//! four tiles long; the parcel's kind is a roll of the seed's mix. The bulb
//! fields are parcels in a band inland (`Belts::bulb_start`), among the grass:
//! the user's call, "tulip fields are mostly not close to the beach, they are
//! more inland near grass fields". (An earlier rule put them in the strip
//! nearest the dunes, as in the Bollenstreek, and the picture read as tulips
//! behind the beach.)
//!
//! A parcel is one kind from ditch to ditch and end to end (Pascal 2026-12-18, of bulb fields
//! with a ditch through their middle that stopped half way to the next, cut off aslant by the
//! band: "there mostly full fields"). Its strip is a ditch's line and the two lines after it,
//! which was any three lines, so a ditch ran through the middle of two parcels in three; and a
//! parcel is in the bulb band if any of it is, which was asked of each tile.

use crate::hex::Hex;
use crate::kinds::TileKind;
use crate::random::cell_unit;

use super::super::axis::Axis;
use super::super::canvas::Canvas;
use super::super::frame::{Frame, Side, Site};
use super::super::noise::Dice;
use super::belts::Belts;
use super::river::River;

const SALT_POLDER: u64 = 0x504F4C44;
const SALT_PARCELS: u64 = 0x50415243;

/// How many tiles apart the ditches lie, and how long a parcel is along them.
pub(super) const DITCH_SPACING: i32 = 3;
const PARCEL_LENGTH: i32 = 4;
/// How far every tile of a parcel of bulbs lies from the wood belt and from the sand country, in tiles at least.
const CLEAR_OF_THE_BELTS: f64 = 1.0;

/// The kinds a parcel can be and how much of the polder each is, before they are scaled.
const MIX: [(TileKind, f64, f64); 5] = [
    (TileKind::Pasture, 0.35, 0.50),
    (TileKind::Meadow, 0.20, 0.30),
    (TileKind::Hay, 0.10, 0.20),
    (TileKind::Damp, 0.05, 0.12),
    (TileKind::Crop, 0.03, 0.10),
];

#[derive(Clone, Debug)]
pub(super) struct Polder {
    pub(super) side: Side,
    pub(super) axis: Axis,
    /// Which of the three lines in a row of lines carries a ditch.
    pub(super) ditch_offset: i32,
    seed: u64,
    weights: [f64; 5],
    /// The share of the parcels in the bulb band that are bulbs; the others are the polder's mix.
    bulb_share: f64,
}

impl Polder {
    fn draw(side: Side, forbidden: Option<Axis>, seed: u64) -> Polder {
        let salt = SALT_POLDER + if side == Side::North { 0 } else { 1 };
        let mut dice = Dice::new(seed, salt);
        let axes: Vec<Axis> = Axis::ALL
            .into_iter()
            .filter(|axis| Some(*axis) != forbidden)
            .collect();
        let axis = axes[dice.below(axes.len())];
        let ditch_offset = dice.below(DITCH_SPACING as usize) as i32;
        let weights = MIX.map(|(_, low, high)| dice.between(low, high));
        let bulb_share = match side {
            Side::North => dice.between(0.55, 0.85),
            Side::South => dice.between(0.40, 0.75),
        };
        Polder {
            side,
            axis,
            ditch_offset,
            seed: seed.wrapping_add(salt),
            weights,
            bulb_share,
        }
    }

    /// Whether the ditch line of this polder runs through `hex`: every third line along the axis.
    pub(super) fn is_ditch_line(&self, hex: Hex) -> bool {
        self.axis.index(hex).rem_euclid(DITCH_SPACING) == self.ditch_offset
    }

    /// Whether a site is in this polder: between the wood belt and the sand country, on its bank.
    pub(super) fn contains(&self, site: Site, belts: &Belts, river: &River) -> bool {
        site.x >= belts.wood_end && site.x < belts.sand_start && river.side_of(site) == self.side
    }

    /// The parcel a hex is in: which strip between two ditches (a ditch's line and the two after it),
    /// and which stretch of four tiles along it.
    fn parcel(&self, hex: Hex) -> (i32, i32) {
        (
            (self.axis.index(hex) - self.ditch_offset).div_euclid(DITCH_SPACING),
            self.axis.along(hex).div_euclid(PARCEL_LENGTH),
        )
    }

    /// The roll of the parcel a hex is in: the same for every hex of it.
    fn parcel_roll(&self, hex: Hex) -> f64 {
        let (strip, stretch) = self.parcel(hex);
        cell_unit(
            self.seed,
            i64::from(strip),
            i64::from(stretch),
            SALT_PARCELS,
        )
    }

    /// Every hex of the parcel `hex` is in: its ditch's line and its two lines of field, end to end.
    fn parcel_hexes(&self, hex: Hex) -> impl Iterator<Item = Hex> + '_ {
        let (strip, stretch) = self.parcel(hex);
        (0..DITCH_SPACING).flat_map(move |line| {
            (0..PARCEL_LENGTH).map(move |along| {
                self.axis.hex(
                    strip * DITCH_SPACING + self.ditch_offset + line,
                    stretch * PARCEL_LENGTH + along,
                )
            })
        })
    }

    fn parcel_kind(&self, roll: f64) -> TileKind {
        let total: f64 = self.weights.iter().sum();
        let mut left = roll * total;
        for ((kind, _, _), weight) in MIX.iter().zip(self.weights) {
            if left < weight {
                return *kind;
            }
            left -= weight;
        }
        TileKind::Pasture
    }
}

/// The two polders, north and south. The canal of the north one runs along an
/// axis that its ditches do not.
pub(super) fn draw(canal_axis: Option<Axis>, seed: u64) -> [Polder; 2] {
    [
        Polder::draw(Side::North, canal_axis, seed),
        Polder::draw(Side::South, None, seed),
    ]
}

/// The kind of field the polder's parcel has at `hex`: a parcel that reaches into the bulb band is
/// bulbs by the polder's share, and every other parcel is a roll of the seed's mix.
fn field(polder: &Polder, hex: Hex, frame: &Frame, belts: &Belts) -> TileKind {
    let roll = polder.parcel_roll(hex);
    // a parcel that reaches into the bulb band is in it, all of it, if all of it lies a tile clear of the wood
    // belt and of the sand country, so no bulb field is beside them
    let sites: Vec<Site> = polder
        .parcel_hexes(hex)
        .map(|hex| frame.site(hex))
        .collect();
    let in_the_band = sites
        .iter()
        .any(|site| site.x >= belts.bulb_start && site.x < belts.bulb_end);
    let site = frame.site(hex);
    let clear = site.x >= belts.wood_end + CLEAR_OF_THE_BELTS
        && site.x < belts.sand_start - CLEAR_OF_THE_BELTS;
    if !in_the_band || !clear {
        return polder.parcel_kind(roll);
    }
    if roll < polder.bulb_share {
        TileKind::Bulbs
    } else {
        // The roll is reused, rescaled, so that a parcel is one kind.
        polder.parcel_kind((roll - polder.bulb_share) / (1.0 - polder.bulb_share))
    }
}

/// The field a polder has at `hex`, or `None` where no polder is (the river, the belts, the sand
/// country). It is what `paint_fields` paints before the places and the ditches are laid over it.
pub(super) fn field_at(
    polders: &[Polder; 2],
    hex: Hex,
    frame: &Frame,
    belts: &Belts,
    river: &River,
) -> Option<TileKind> {
    polders
        .iter()
        .find(|polder| polder.contains(frame.site(hex), belts, river))
        .map(|polder| field(polder, hex, frame, belts))
}

pub(super) fn paint_fields(
    canvas: &mut Canvas,
    polders: &[Polder; 2],
    belts: &Belts,
    river: &River,
) {
    let frame = *canvas.frame();
    for hex in frame.hexes() {
        if let Some(kind) = field_at(polders, hex, &frame, belts, river) {
            canvas.paint(hex, kind);
        }
    }
}
