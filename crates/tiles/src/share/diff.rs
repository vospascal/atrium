//! Two maps as the tiles that differ: what to write down so that the start map
//! and the list make the crafted map again, and the other way round.

use std::collections::BTreeMap;

use super::format::Change;
use crate::api::{column_of, hex_at, Tile, TileMap};
use crate::TilesError;

type Tiles = BTreeMap<(u32, u32), Tile>;

/// Where each tile is, as row and column in the text form. A map's first row and column are 0.
fn positions(map: &TileMap) -> Tiles {
    map.tiles()
        .map(|(hex, tile)| ((hex.r as u32, column_of(hex) as u32), tile))
        .collect()
}

/// The tiles of `crafted` that are not as `start` has them, in the order of their positions: what
/// `crafted` has there, or `None` where it has no tile and `start` has one.
pub(super) fn changes(start: &TileMap, crafted: &TileMap) -> Vec<Change> {
    let (before, after) = (positions(start), positions(crafted));
    let mut changes = Vec::new();
    for position in before
        .keys()
        .chain(after.keys())
        .collect::<std::collections::BTreeSet<_>>()
    {
        let tile = after.get(position).copied();
        if before.get(position).copied() != tile {
            changes.push(Change {
                row: position.0,
                column: position.1,
                tile,
            });
        }
    }
    changes
}

/// How many columns wider than the start's the positions are, so that every change has a column.
pub(super) fn extra_width(changes: &[Change], columns: usize) -> u64 {
    let widest = changes
        .iter()
        .map(|change| u64::from(change.column) + 1)
        .max();
    widest.map_or(0, |widest| widest.saturating_sub(columns as u64))
}

/// `start` with the changes made, or why they cannot be: a change that leaves a tile as it was (a code
/// lists only tiles that differ) or a map with no tile left.
pub(super) fn apply(start: &TileMap, changes: &[Change]) -> Result<TileMap, TilesError> {
    let mut tiles = positions(start);
    for change in changes {
        let place = (change.row, change.column);
        if tiles.get(&place).copied() == change.tile {
            return Err(TilesError::new(format!(
                "the change at row {}, column {} leaves the tile as the start map has it: a code lists only the tiles that differ",
                change.row, change.column
            )));
        }
        match change.tile {
            Some(tile) => tiles.insert(place, tile),
            None => tiles.remove(&place),
        };
    }
    if tiles.is_empty() {
        return Err(TilesError::new(
            "the code stands for a map with no tiles: write at least one",
        ));
    }
    Ok(TileMap::from_tiles(
        tiles
            .into_iter()
            .map(|((row, column), tile)| (hex_at(row as i32, column as i32), tile))
            .collect(),
    ))
}
