//! Two maps as the tiles that differ: what to write down so that the start map
//! and the list make the crafted map again, and the other way round.

use std::collections::BTreeMap;

use super::format::{Change, Reach};
use crate::api::{column_of, hex_at, Tile, TileMap};
use crate::TilesError;

type Tiles = BTreeMap<(i32, i32), Tile>;

/// Where each tile is, as row and column in the text form. A start map's first row and column
/// are 0; a crafted map may have grown north and west of that, into negative rows and columns.
fn positions(map: &TileMap) -> Tiles {
    map.tiles()
        .map(|(hex, tile)| ((hex.r, column_of(hex)), tile))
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

/// How far beyond the start's rectangle the positions are counted, so that every change has a
/// row and a column that is not negative: rows north of row 0, columns west of column 0, and
/// columns east of the start's last.
pub(super) fn reach(changes: &[Change], columns: usize) -> Reach {
    let beyond = |furthest: Option<i64>| furthest.map_or(0, |furthest| furthest.max(0) as u64);
    Reach {
        north: beyond(changes.iter().map(|change| -i64::from(change.row)).max()),
        west: beyond(changes.iter().map(|change| -i64::from(change.column)).max()),
        east: beyond(
            changes
                .iter()
                .map(|change| i64::from(change.column) + 1 - columns as i64)
                .max(),
        ),
    }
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
    // The tiles stay where the code says they are: a crafted map has its place on the grid.
    Ok(TileMap::at_their_places(
        tiles
            .into_iter()
            .map(|((row, column), tile)| (hex_at(row, column), tile))
            .collect(),
    ))
}
