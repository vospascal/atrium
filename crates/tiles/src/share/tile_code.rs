//! What stands at a changed position, in bits: a kind (5 bits, 0 for no tile)
//! and, for a tile, a mark (2 bits: none, raised, lowered). The numbers of the
//! kinds are listed here and are not `TileKind::ALL`'s order, which may change
//! when a kind is added: a number in a code must never change meaning, so this
//! list only grows at its end, and a change to it raises `FORMAT_VERSION`
//! (`tests::the_kind_numbers_are_the_ones_the_first_codes_were_written_with`).

use super::bits::{BitReader, BitWriter};
use crate::api::Tile;
use crate::kinds::TileKind;
use crate::lift::Lift;
use crate::TilesError;

const KIND_BITS: u32 = 5;
const MARK_BITS: u32 = 2;

/// The kinds by the number they are written with, from 1.
pub(super) const KINDS: [TileKind; 23] = [
    TileKind::Pasture,
    TileKind::Meadow,
    TileKind::Hay,
    TileKind::Damp,
    TileKind::Crop,
    TileKind::Bulbs,
    TileKind::Orchard,
    TileKind::Wood,
    TileKind::Carr,
    TileKind::Heath,
    TileKind::Bog,
    TileKind::Sand,
    TileKind::Marsh,
    TileKind::Lake,
    TileKind::Sea,
    TileKind::Pond,
    TileKind::Stream,
    TileKind::Ditch,
    TileKind::Canal,
    TileKind::Dike,
    TileKind::Willows,
    TileKind::Chalk,
    TileKind::Slate,
];

const NO_MARK: u64 = 0;
const RAISED: u64 = 1;
const LOWERED: u64 = 2;

/// Writes the tile at a position, or `None` for no tile.
pub(super) fn write(writer: &mut BitWriter, tile: Option<Tile>) {
    let Some(tile) = tile else {
        writer.write(0, KIND_BITS);
        return;
    };
    let number = KINDS
        .iter()
        .position(|kind| *kind == tile.kind)
        .expect("every kind has a number") as u64
        + 1;
    writer.write(number, KIND_BITS);
    writer.write(
        match tile.lift {
            None => NO_MARK,
            Some(Lift::Raised) => RAISED,
            Some(Lift::Lowered) => LOWERED,
        },
        MARK_BITS,
    );
}

/// Reads the tile at a position: `Ok(None)` is no tile.
pub(super) fn read(reader: &mut BitReader) -> Result<Option<Tile>, TilesError> {
    let number = reader.read(KIND_BITS)?;
    if number == 0 {
        return Ok(None);
    }
    let kind = number
        .checked_sub(1)
        .and_then(|index| KINDS.get(index as usize))
        .copied()
        .ok_or_else(|| {
            TilesError::new(format!(
                "a changed tile has the number {number}, which is no kind of tile"
            ))
        })?;
    let lift = match reader.read(MARK_BITS)? {
        NO_MARK => None,
        RAISED => Some(Lift::Raised),
        LOWERED => Some(Lift::Lowered),
        other => {
            return Err(TilesError::new(format!(
                "a changed tile has the mark {other}, which is neither raised nor lowered"
            )))
        }
    };
    if let (Some(_), Some(water)) = (lift, Lift::refused_on(kind)) {
        return Err(TilesError::new(format!(
            "a changed {} tile is raised or lowered, but {water} cannot be",
            kind.name()
        )));
    }
    Ok(Some(Tile { kind, lift }))
}
