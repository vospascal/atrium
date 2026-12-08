//! The map: which hexes exist, what kind each is and whether it is raised or
//! lowered, its text form, and the request that arranges a map from picks.

use std::collections::BTreeMap;
use std::fmt;

use crate::hex::Hex;
use crate::kinds::{rules, TileKind};
use crate::lift::Lift;
use crate::TilesError;

/// What one hex of a map is: its kind and, for land and the raised and planted
/// lines, whether it is raised or lowered.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Tile {
    pub(crate) kind: TileKind,
    pub(crate) lift: Option<Lift>,
}

impl Tile {
    pub(crate) fn plain(kind: TileKind) -> Tile {
        Tile { kind, lift: None }
    }
}

/// Which hexes exist, the kind of each and whether it is raised or lowered.
/// It need not be connected. Two maps are equal when they have the same shape,
/// kinds and marks, wherever they were written on the grid: a map is always
/// moved so that its first row is row 0 and its first column column 0.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TileMap {
    tiles: BTreeMap<Hex, Tile>,
}

/// The column of a hex in the text form ("odd-r": odd rows sit half a hex to the right).
pub(crate) fn column_of(hex: Hex) -> i32 {
    hex.q + (hex.r - (hex.r & 1)) / 2
}

pub(crate) fn hex_at(row: i32, column: i32) -> Hex {
    Hex::new(column - (row - (row & 1)) / 2, row)
}

impl TileMap {
    /// The map from its text form: one line per row, the top row north, one
    /// token per column separated by white space. A token is the two-character
    /// code of a kind (`pa` pasture, `wo` wood, `la` lake, ...) or `..` for no
    /// hex. A code may be followed, with no space, by `+` (the tile is raised)
    /// or `-` (it is lowered): `he+`, `pa-`. Open water, ponds and water lines
    /// cannot be raised or lowered. Odd rows sit half a hex to the right.
    /// Blank lines and lines that start with `#` are skipped and do not count
    /// as rows.
    pub fn parse(text: &str) -> Result<TileMap, TilesError> {
        let mut tiles = BTreeMap::new();
        let mut row = 0;
        for (line_index, line) in text.lines().enumerate() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            for (column_index, token) in line.split_whitespace().enumerate() {
                if token == NO_HEX {
                    continue;
                }
                let tile = read_token(token).map_err(|why| {
                    TilesError::new(format!(
                        "line {}, column {}: `{token}` is not a tile{why}",
                        line_index + 1,
                        column_index + 1,
                    ))
                })?;
                let column = i32::try_from(column_index).map_err(|_| {
                    TilesError::new(format!("line {}: too many columns", line_index + 1))
                })?;
                tiles.insert(hex_at(row, column), tile);
            }
            row += 1;
        }
        if tiles.is_empty() {
            return Err(TilesError::new(format!(
                "the map has no hexes: write at least one tile; the known codes are {}",
                known_codes()
            )));
        }
        Ok(TileMap::from_tiles(tiles))
    }

    /// A map from tiles anywhere on the grid, moved to the origin. There must be at least one.
    pub(crate) fn from_tiles(tiles: BTreeMap<Hex, Tile>) -> TileMap {
        let first_row = tiles.keys().map(|hex| hex.r).min().unwrap_or(0);
        let moved_rows: Vec<(Hex, Tile)> = tiles
            .into_iter()
            .map(|(hex, tile)| (Hex::new(hex.q, hex.r - first_row), tile))
            .collect();
        let first_column = moved_rows
            .iter()
            .map(|(hex, _)| column_of(*hex))
            .min()
            .unwrap_or(0);
        TileMap {
            tiles: moved_rows
                .into_iter()
                .map(|(hex, tile)| (Hex::new(hex.q - first_column, hex.r), tile))
                .collect(),
        }
    }

    pub(crate) fn kind_at(&self, hex: Hex) -> Option<TileKind> {
        self.tiles.get(&hex).map(|tile| tile.kind)
    }

    /// Every hex and its kind, in a fixed order.
    pub(crate) fn hexes(&self) -> impl Iterator<Item = (Hex, TileKind)> + '_ {
        self.tiles.iter().map(|(hex, tile)| (*hex, tile.kind))
    }

    /// Every hex and its tile, in a fixed order.
    pub(crate) fn tiles(&self) -> impl Iterator<Item = (Hex, Tile)> + '_ {
        self.tiles.iter().map(|(hex, tile)| (*hex, *tile))
    }

    /// The raised and lowered hexes and their marks, in a fixed order.
    pub(crate) fn lifted(&self) -> impl Iterator<Item = (Hex, Lift)> + '_ {
        self.tiles
            .iter()
            .filter_map(|(hex, tile)| tile.lift.map(|lift| (*hex, lift)))
    }
}

/// How the text form writes a hex that is not there.
const NO_HEX: &str = "..";

/// The tile a token writes, or what is wrong with it, as the end of a message
/// that starts "`token` is not a tile".
fn read_token(token: &str) -> Result<Tile, String> {
    if let Some(kind) = TileKind::from_code(token) {
        return Ok(Tile::plain(kind));
    }
    let mut characters = token.chars();
    let marked = characters
        .next_back()
        .and_then(|mark| Lift::from_mark(mark).map(|lift| (lift, characters.as_str())));
    if let Some((lift, code)) = marked {
        if code == NO_HEX {
            return Err(format!(
                "; a place with no tile cannot be raised or lowered, write `{NO_HEX}`"
            ));
        }
        if let Some(kind) = TileKind::from_code(code) {
            return match Lift::refused_on(kind) {
                Some(water) => Err(format!(
                    ": {water} cannot be raised or lowered; write `{code}`"
                )),
                None => Ok(Tile {
                    kind,
                    lift: Some(lift),
                }),
            };
        }
    }
    let hint = if token == "." {
        "; no hex is written `..`, with two dots"
    } else if token.contains(['+', '-']) {
        "; a mark is one `+` (raised) or `-` (lowered) straight after the code, as in `he+` or `pa-`"
    } else {
        ""
    };
    Err(format!("{hint}; the known codes are {}", known_codes()))
}

fn known_codes() -> String {
    let mut text = String::new();
    for kind in TileKind::ALL {
        let rules = rules(kind);
        text.push_str(&format!("{} ({}), ", rules.code, rules.name));
    }
    text.push_str(&format!("{NO_HEX} (no hex)"));
    text
}

impl fmt::Display for TileMap {
    /// The text form: `parse` of it gives an equal map. A map with a raised or
    /// lowered tile is written with every column three characters wide, so the
    /// marks line up and a person can edit it; one without is written as it
    /// always was.
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let last_row = self.tiles.keys().map(|hex| hex.r).max().unwrap_or(0);
        let last_column = self
            .tiles
            .keys()
            .map(|hex| column_of(*hex))
            .max()
            .unwrap_or(0);
        let marked = self.lifted().next().is_some();
        let (indent, padding) = if marked { ("  ", 3) } else { (" ", 2) };
        for row in 0..=last_row {
            let mut line = String::new();
            if row & 1 == 1 {
                line.push_str(indent);
            }
            for column in 0..=last_column {
                if column > 0 {
                    line.push(' ');
                }
                let mut token = String::new();
                match self.tiles.get(&hex_at(row, column)) {
                    Some(tile) => {
                        token.push_str(rules(tile.kind).code);
                        token.extend(tile.lift.map(Lift::mark));
                    }
                    None => token.push_str(NO_HEX),
                }
                line.push_str(&format!("{token:<padding$}"));
            }
            formatter.write_str(line.trim_end())?;
            formatter.write_str("\n")?;
        }
        Ok(())
    }
}

/// How the land kinds are arranged by `TileMap::arranged`. Water, ponds and
/// lines are arranged the same way in both: they stay whole.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum PatchSize {
    /// Each land kind is one compact patch wherever the board allows. Real
    /// terrain does not change every thirty metres.
    #[default]
    Calm,
    /// Each land kind is split into patches of three to five tiles, each grown
    /// from a start of its own, so the kinds are scattered about the map.
    Mixed,
}

/// What `TileMap::arranged` is asked for: how many tiles of each kind, how
/// many of the land tiles are raised or lowered, and how big the patches of
/// land are. The same picks and seed give the same map, whatever the order of
/// the kinds.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Picks {
    pub(crate) kinds: Vec<(TileKind, usize)>,
    pub(crate) raised: usize,
    pub(crate) lowered: usize,
    pub(crate) patches: PatchSize,
}

impl Picks {
    /// That many tiles of each kind, with no hills and calm patches.
    pub fn new(kinds: &[(TileKind, usize)]) -> Picks {
        Picks {
            kinds: kinds.to_vec(),
            raised: 0,
            lowered: 0,
            patches: PatchSize::Calm,
        }
    }

    /// Raises this many land tiles, in groups that mostly stand where the
    /// land is high: heath, sand and wood.
    pub fn raised(mut self, count: usize) -> Picks {
        self.raised = count;
        self
    }

    /// Lowers this many land tiles, in groups, mostly where the land is high enough to have a hollow.
    pub fn lowered(mut self, count: usize) -> Picks {
        self.lowered = count;
        self
    }

    /// How big the patches of land are.
    pub fn patches(mut self, size: PatchSize) -> Picks {
        self.patches = size;
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn kinds_of(map: &TileMap) -> Vec<TileKind> {
        map.hexes().map(|(_, kind)| kind).collect()
    }

    #[test]
    fn parsing_places_odd_rows_half_a_hex_to_the_right() {
        let map = TileMap::parse("pa pa\n la la\npa pa\n").unwrap();
        assert_eq!(map.tiles.len(), 6);
        // Column 0 of row 1 is half a hex right of column 0 of row 0, and the
        // hexes at row 0 column 0 and row 1 column 0 are neighbours.
        let top = hex_at(0, 0);
        let below = hex_at(1, 0);
        assert_eq!(top.distance(below), 1);
        assert_eq!(map.kind_at(below), Some(TileKind::Lake));
        assert!(top.centre().x < below.centre().x);
        assert_eq!(hex_at(2, 0).distance(below), 1);
    }

    #[test]
    fn a_map_with_gaps_and_an_odd_first_row_round_trips() {
        for text in [
            "# a comment\n\nla .. wo\n pa .. cr\nhe .. .. pa\n",
            ".. ..\n pa pa\n",
            ".. .. pa\n",
            ".. .. ..\n .. la ..\nwo .. ..\n",
            "pa\n",
        ] {
            let map = TileMap::parse(text).unwrap();
            let written = map.to_string();
            assert_eq!(
                TileMap::parse(&written).unwrap(),
                map,
                "{text:?} written as {written:?}"
            );
            assert_eq!(TileMap::parse(&written).unwrap().to_string(), written);
        }
    }

    #[test]
    fn a_map_with_all_twenty_kinds_and_a_gap_round_trips() {
        let mut text = String::new();
        for (index, kind) in TileKind::ALL.iter().enumerate() {
            text.push_str(rules(*kind).code);
            text.push(if index % 5 == 4 { '\n' } else { ' ' });
            if index == 6 {
                text.push_str(".. ");
            }
        }
        let map = TileMap::parse(&text).unwrap();
        assert_eq!(map.hexes().count(), TileKind::ALL.len());
        let mut found = kinds_of(&map);
        found.sort();
        assert_eq!(found, TileKind::ALL);
        let written = map.to_string();
        assert!(written.contains(".."));
        assert_eq!(TileMap::parse(&written).unwrap(), map);
        assert_eq!(TileMap::parse(&written).unwrap().to_string(), written);
    }

    #[test]
    fn display_moves_the_map_to_its_corner_and_indents_odd_rows() {
        assert_eq!(
            TileMap::parse(".. ..\n pa pa\n").unwrap().to_string(),
            "pa pa\n"
        );
        assert_eq!(TileMap::parse(".. .. pa\n").unwrap().to_string(), "pa\n");
        assert_eq!(
            TileMap::parse("la wo\n pa he\n").unwrap().to_string(),
            "la wo\n pa he\n"
        );
        assert_eq!(
            TileMap::parse("la .. cr\n .. pa\n").unwrap().to_string(),
            "la .. cr\n .. pa ..\n"
        );
    }

    #[test]
    fn maps_written_in_other_places_are_equal() {
        let first = TileMap::parse("la pa\n he cr\n").unwrap();
        // The same shape, moved right and down by whole columns and rows.
        let moved = TileMap::parse(".. .. la pa\n .. .. he cr\n").unwrap();
        assert_eq!(first, moved);
        let moved_down = TileMap::parse(".. ..\n.. ..\nla pa\n he cr\n").unwrap();
        assert_eq!(first, moved_down);
        // A different kind in one place is a different map.
        assert_ne!(first, TileMap::parse("la pa\n he he\n").unwrap());
        assert_eq!(kinds_of(&first).len(), 4);
    }

    #[test]
    fn an_unknown_code_names_its_line_and_column() {
        let error = TileMap::parse("pa pa\n\n# skipped\n pa xx\n").unwrap_err();
        let message = error.to_string();
        assert!(message.contains("line 4"), "{message}");
        assert!(message.contains("column 2"), "{message}");
        assert!(message.contains("`xx`"), "{message}");
        assert!(message.contains("la (lake)"), "{message}");
        // A word, and the old one-letter codes, are not tiles either.
        let error = TileMap::parse("pasture").unwrap_err();
        assert!(error.to_string().contains("line 1, column 1"));
        let error = TileMap::parse("pa w\n").unwrap_err();
        assert!(error.to_string().contains("line 1, column 2"));
    }

    #[test]
    fn one_dot_alone_is_an_error_that_says_what_to_write() {
        let error = TileMap::parse("pa pa\n pa .\n").unwrap_err();
        let message = error.to_string();
        assert!(message.contains("line 2, column 2"), "{message}");
        assert!(message.contains("`.` is not a tile"), "{message}");
        assert!(message.contains("`..`"), "{message}");
    }

    #[test]
    fn a_map_without_hexes_is_an_error() {
        for text in ["", "\n\n", "# nothing\n", ".. .. ..\n.. ..\n"] {
            let error = TileMap::parse(text).unwrap_err();
            assert!(error.to_string().contains("no hexes"), "{text:?}");
        }
    }

    // Raised and lowered tiles.

    #[test]
    fn a_mark_follows_the_code_and_is_kept_with_the_tile() {
        let map = TileMap::parse("he+ pa- wo\n dk+ wi- cr\n").unwrap();
        let lifted: Vec<(Hex, Lift)> = map.lifted().collect();
        assert_eq!(
            lifted,
            [
                (hex_at(0, 0), Lift::Raised),
                (hex_at(1, 0), Lift::Raised),
                (hex_at(0, 1), Lift::Lowered),
                (hex_at(1, 1), Lift::Lowered),
            ]
        );
        // Kinds are as they are without the marks.
        let plain = TileMap::parse("he pa wo\n dk wi cr\n").unwrap();
        assert!(map.hexes().eq(plain.hexes()));
        assert_eq!(plain.lifted().count(), 0);
    }

    #[test]
    fn two_maps_that_differ_only_in_a_mark_are_not_equal() {
        let plain = TileMap::parse("he he\n").unwrap();
        let raised = TileMap::parse("he+ he\n").unwrap();
        let lowered = TileMap::parse("he- he\n").unwrap();
        let other = TileMap::parse("he he+\n").unwrap();
        for (first, second) in [
            (&plain, &raised),
            (&raised, &lowered),
            (&plain, &lowered),
            (&raised, &other),
        ] {
            assert_ne!(first, second);
        }
        assert_eq!(raised, TileMap::parse(".. he+ he\n").unwrap());
    }

    #[test]
    fn a_map_with_marks_is_written_with_columns_three_wide_and_round_trips_twice() {
        let map = TileMap::parse("he he+ pa-\n he he he\nla .. dk+\n").unwrap();
        let written = map.to_string();
        assert_eq!(written, "he  he+ pa-\n  he  he  he\nla  ..  dk+\n");
        assert_eq!(TileMap::parse(&written).unwrap(), map);
        assert_eq!(TileMap::parse(&written).unwrap().to_string(), written);
        // The marks line up: the characters in a column are three apart and
        // no line ends in a space.
        for line in written.lines() {
            assert_eq!(line, line.trim_end());
        }
        // A map without marks is written as it always was.
        let plain = TileMap::parse("he he pa\n he he he\nla .. dk\n").unwrap();
        assert_eq!(plain.to_string(), "he he pa\n he he he\nla .. dk\n");
    }

    #[test]
    fn every_mark_of_every_markable_kind_round_trips() {
        for kind in TileKind::ALL {
            let code = rules(kind).code;
            for mark in ["+", "-"] {
                let text = format!("{code}{mark} pa\n");
                let parsed = TileMap::parse(&text);
                if Lift::refused_on(kind).is_some() {
                    assert!(parsed.is_err(), "{text}");
                } else {
                    let map = parsed.unwrap();
                    assert_eq!(TileMap::parse(&map.to_string()).unwrap(), map);
                    assert_eq!(map.lifted().count(), 1, "{text}");
                }
            }
        }
    }

    #[test]
    fn water_cannot_be_raised_or_lowered_and_the_error_says_so_where_it_is() {
        for (token, water) in [
            ("la+", "open water"),
            ("se-", "open water"),
            ("po+", "a pond"),
            ("st-", "a water line"),
            ("di+", "a water line"),
            ("cn-", "a water line"),
        ] {
            let error = TileMap::parse(&format!("pa pa\n pa {token}\n")).unwrap_err();
            let message = error.to_string();
            assert!(message.contains("line 2, column 2"), "{message}");
            assert!(
                message.contains(&format!("`{token}` is not a tile")),
                "{message}"
            );
            assert!(
                message.contains(&format!("{water} cannot be raised or lowered")),
                "{message}"
            );
            assert!(
                message.contains(&format!("write `{}`", &token[..2])),
                "{message}"
            );
        }
    }

    #[test]
    fn a_doubled_mark_a_mark_in_front_and_a_mark_on_nothing_are_not_tiles() {
        for token in [
            "he++", "he+-", "he-+", "+he", "-he", "he +", "h+e", "he+x", "..+", "..-", "+", "-",
        ] {
            let Err(error) = TileMap::parse(&format!("pa {token}\n")) else {
                // "he +" is the tile `he` and a stray `+`, which is not a tile.
                panic!("{token} was read");
            };
            let message = error.to_string();
            assert!(message.contains("line 1"), "{token}: {message}");
            assert!(message.contains("is not a tile"), "{token}: {message}");
        }
        let message = TileMap::parse("pa he++\n").unwrap_err().to_string();
        assert!(
            message.contains("column 2") && message.contains("`he++`"),
            "{message}"
        );
        assert!(
            message.contains("`+` (raised) or `-` (lowered)"),
            "{message}"
        );
        let message = TileMap::parse("pa ..+\n").unwrap_err().to_string();
        assert!(message.contains("write `..`"), "{message}");
    }
}
