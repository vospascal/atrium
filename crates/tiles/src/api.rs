//! The map: which hexes exist, what kind each is and whether it is raised or
//! lowered, its text form, and the request that arranges a map from picks.

use std::collections::BTreeMap;
use std::fmt;

use crate::hex::Hex;
use crate::kinds::{rules, TileKind};
use crate::lift::Lift;
use crate::place::Place;
use crate::way::{Way, WAY_WORD};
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
/// It need not be connected. A map has a place on the grid: a map read from
/// text, started from a seed or arranged from picks lies in its corner (its
/// first row is row 0, its first column column 0), and a change by hand
/// leaves every other tile where it was, so a map can grow to the north and
/// the west of its corner and its tiles there have negative rows and columns.
/// A map also holds the paths a person drew (`ways`), whether it has the path the generator
/// makes, how many days it is since a storm (`days_since_storm`, which the muis of its beaches
/// follow) and the heights it is told of its ground (`heights`). Two maps are equal when they have the
/// same tiles at the same places, the same ways, heights and the same say about the generated path and
/// about the storm.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TileMap {
    tiles: BTreeMap<Hex, Tile>,
    /// The paths drawn on the map, in the order they were drawn.
    ways: Vec<Way>,
    /// Whether the map has the path the generator makes: true until a person erases it.
    generated_path: bool,
    /// How many days it is since a storm, if the map says: the bar and the muis of a sandy beach
    /// follow it (`layout/height/bar_state.rs`). `None`: not said, the beach as the generator makes it.
    days_since_storm: Option<u32>,
    /// The height of the ground of some tiles, in centimetres, read from a survey: a tile with a number
    /// stands as a hill of that height in place of its kind's `rise` times the seeded factor
    /// (`layout/lifts.rs`). A number belongs to the tile and not to its kind: it stays through any change
    /// of kind (`with_tiles`), water included, where it is not used (water stands at 0) and comes back
    /// when the tile is ground again. Only a tile that is not there has none, so a text never holds a
    /// number on no tile.
    heights: BTreeMap<Hex, u32>,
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
    ///
    /// A map that does not lie in its corner says where it lies in a line
    /// before its first row: `at <row> <column>`, the place of the first
    /// token of the first row (`at -2 -1`). Without that line the map is
    /// moved to its corner, unless it has ways: their points are metres on the grid, so a
    /// map with ways stays where it is read.
    ///
    /// After the rows come the lines about the paths: one line for each way drawn on the map,
    /// `way footpath 12.3,-30.5 18.2,-34.0` (a kind, then points east,north in metres), and
    /// the line `path off` when the path the generator makes was erased. A line `storm 5` says it is
    /// five days since a storm (a whole number of days, once), which the bar and the muis of a sandy
    /// beach follow; it too comes after the rows, in any order with the paths.
    ///
    /// A line `height <row> <column> <metres>` after the rows gives the ground of a tile a height
    /// (`height 40 17 12.5`, the place as the rows are counted, the metres from 0): in place of its kind's
    /// rise it stands that high (`TileMap::heights`). The tile must be there (on water the number is kept and not used), and the number is
    /// from 0 up to 1000. A map with such lines stays where it is read, as one with ways does: the
    /// numbers say rows and columns of the text.
    pub fn parse(text: &str) -> Result<TileMap, TilesError> {
        TileMap::read(text, false)
    }

    /// The map from its text form with every tile at the row and column the text writes it at, even when
    /// the rows start with a row of no hexes: the places a `height` line names, for a command that writes
    /// such lines for a map that has none yet. `parse` moves a map with no ways and no heights to its corner.
    pub fn parse_where_written(text: &str) -> Result<TileMap, TilesError> {
        TileMap::read(text, true)
    }

    fn read(text: &str, where_written: bool) -> Result<TileMap, TilesError> {
        let mut tiles = BTreeMap::new();
        let mut heights: Vec<(usize, i32, i32, u32)> = Vec::new();
        let mut ways = Vec::new();
        let mut generated_path = true;
        let mut days_since_storm = None;
        let mut row = 0;
        let mut origin: Option<(i32, i32)> = None;
        let mut after_rows = false;
        for (line_index, line) in text.lines().enumerate() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let first_word = line.split_whitespace().next();
            if first_word == Some(WAY_WORD)
                || first_word == Some(PATH_WORD)
                || first_word == Some(STORM_WORD)
                || first_word == Some(HEIGHT_WORD)
            {
                if row == 0 {
                    return Err(TilesError::new(format!(
                        "line {}: `{line}` comes before the first row: write the paths after the rows",
                        line_index + 1
                    )));
                }
                after_rows = true;
                if first_word == Some(WAY_WORD) {
                    ways.push(Way::read(line).map_err(|why| {
                        TilesError::new(format!("line {}: {why}", line_index + 1))
                    })?);
                } else if first_word == Some(HEIGHT_WORD) {
                    let (row, column, centimetres) = read_height(line).map_err(|why| {
                        TilesError::new(format!("line {}: {why}", line_index + 1))
                    })?;
                    heights.push((line_index + 1, row, column, centimetres));
                } else if first_word == Some(STORM_WORD) {
                    if days_since_storm.is_some() {
                        return Err(TilesError::new(format!(
                            "line {}: `{line}`: the days since a storm are said once",
                            line_index + 1
                        )));
                    }
                    days_since_storm = Some(read_storm(line).map_err(|why| {
                        TilesError::new(format!("line {}: {why}", line_index + 1))
                    })?);
                } else if line == PATH_OFF {
                    generated_path = false;
                } else {
                    return Err(TilesError::new(format!(
                        "line {}: `{line}` is not a line about the path: the only one is `{PATH_OFF}`",
                        line_index + 1
                    )));
                }
                continue;
            }
            if after_rows {
                return Err(TilesError::new(format!(
                    "line {}: `{line}` comes after a line about the paths: write the rows first",
                    line_index + 1
                )));
            }
            if row == 0 && origin.is_none() {
                if let Some(place) = read_origin(line) {
                    origin = Some(place.map_err(|why| {
                        TilesError::new(format!("line {}: {why}", line_index + 1))
                    })?);
                    continue;
                }
            }
            let (first_row, first_column) = origin.unwrap_or((0, 0));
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
                tiles.insert(hex_at(first_row + row, first_column + column), tile);
            }
            row += 1;
        }
        if tiles.is_empty() {
            return Err(TilesError::new(format!(
                "the map has no hexes: write at least one tile; the known codes are {}",
                known_codes()
            )));
        }
        let mut held = BTreeMap::new();
        for (line, row, column, centimetres) in heights {
            let hex = hex_at(row, column);
            if !tiles.contains_key(&hex) {
                return Err(TilesError::new(format!(
                    "line {line}: there is no tile at row {row}, column {column} to have a height"
                )));
            }
            if held.insert(hex, centimetres).is_some() {
                return Err(TilesError::new(format!(
                    "line {line}: the tile at row {row}, column {column} has a height already"
                )));
            }
        }
        let map = if where_written || origin.is_some() || !ways.is_empty() || !held.is_empty() {
            TileMap::at_their_places(tiles)
        } else {
            TileMap::from_tiles(tiles)
        };
        Ok(TileMap {
            ways,
            generated_path,
            days_since_storm,
            heights: held,
            ..map
        })
    }

    /// A map of tiles that stay where they are on the grid, with no ways and the generated
    /// path: a text that says where it lies. There must be at least one tile.
    pub(crate) fn at_their_places(tiles: BTreeMap<Hex, Tile>) -> TileMap {
        TileMap {
            tiles,
            ways: Vec::new(),
            generated_path: true,
            days_since_storm: None,
            heights: BTreeMap::new(),
        }
    }

    /// This map with `tiles` in place of its own, its ways, its say about the generated path and the
    /// storm and its heights kept: what a change of a tile by hand gives. A height stays with its tile
    /// whatever its kind, water included (it is not used there, and is again when the tile is ground): an
    /// edit of a kind changes no height, only a tile that is no longer there loses its number. There must be
    /// at least one tile.
    pub(crate) fn with_tiles(&self, tiles: BTreeMap<Hex, Tile>) -> TileMap {
        let heights = self
            .heights
            .iter()
            .filter(|(hex, _)| tiles.contains_key(hex))
            .map(|(hex, centimetres)| (*hex, *centimetres))
            .collect();
        TileMap {
            tiles,
            ways: self.ways.clone(),
            generated_path: self.generated_path,
            days_since_storm: self.days_since_storm,
            heights,
        }
    }

    /// This map with `ways` in place of its own.
    pub(crate) fn with_ways(&self, ways: Vec<Way>) -> TileMap {
        TileMap {
            tiles: self.tiles.clone(),
            ways,
            generated_path: self.generated_path,
            days_since_storm: self.days_since_storm,
            heights: self.heights.clone(),
        }
    }

    /// The map without the path the generator makes. Its text says so (`path off`), so the path
    /// does not come back when the map is read again.
    pub fn without_generated_path(&self) -> TileMap {
        TileMap {
            generated_path: false,
            ..self.clone()
        }
    }

    /// This map with `days` since a storm in place of its own: `None` takes the say away, and the
    /// beach is as the generator makes it. The bar and the muis of a sandy beach follow it: just after
    /// a storm the bar lies further out with few, wide muis; some days later many cut it; after weeks
    /// of calm most are filled in and the bar has welded onto the beach.
    pub fn with_days_since_storm(&self, days: Option<u32>) -> TileMap {
        TileMap {
            days_since_storm: days,
            ..self.clone()
        }
    }

    /// How many days it is since a storm, if the map says (`storm <days>` in its text).
    pub fn days_since_storm(&self) -> Option<u32> {
        self.days_since_storm
    }

    /// Every tile, as the place the text form counts it and its kind, in a fixed order. A `height` line
    /// can name any of them.
    pub fn places(&self) -> impl Iterator<Item = (Place, TileKind)> + '_ {
        self.tiles
            .iter()
            .map(|(hex, tile)| (Place::of(*hex), tile.kind))
    }

    /// The heights the map says of its ground, in metres, tile by tile in a fixed order (`height` lines).
    pub(crate) fn heights(&self) -> impl Iterator<Item = (Hex, f64)> + '_ {
        self.heights
            .iter()
            .map(|(hex, centimetres)| (*hex, f64::from(*centimetres) / 100.0))
    }

    /// `text` with a `height` line for each of `heights` (a place and metres from 0, to a centimetre), after
    /// everything else it says: the rest of the text, its rows and comments included, stays as it is, and so does
    /// every `height` line of a place not in `heights` (a tile that is water now keeps its number). A line for a
    /// place in `heights` is replaced. A number out of range is refused as `parse` refuses it.
    pub fn set_height_lines(text: &str, heights: &[(Place, f64)]) -> Result<String, TilesError> {
        let mut replaced: String = text
            .lines()
            .filter(|line| {
                let mut words = line.split_whitespace();
                if words.next() != Some(HEIGHT_WORD) {
                    return true;
                }
                let place = words
                    .next()
                    .zip(words.next())
                    .and_then(|(row, column)| Some((row.parse().ok()?, column.parse().ok()?)));
                !place.is_some_and(|(row, column)| {
                    heights
                        .iter()
                        .any(|(set, _)| (set.row(), set.column()) == (row, column))
                })
            })
            .map(|line| format!("{line}\n"))
            .collect();
        for (place, metres) in heights {
            let centimetres = centimetres_of(*metres).map_err(|why| {
                TilesError::new(format!(
                    "the height of row {}, column {}: {why}",
                    place.row(),
                    place.column()
                ))
            })?;
            replaced.push_str(&height_line(Place::of(place.hex()), centimetres));
            replaced.push('\n');
        }
        Ok(replaced)
    }

    /// The paths drawn on the map, in the order they were drawn.
    pub fn ways(&self) -> &[Way] {
        &self.ways
    }

    /// Whether the map has the path the generator makes. It does until it is erased
    /// (`without_generated_path`).
    pub fn has_generated_path(&self) -> bool {
        self.generated_path
    }

    /// A map from tiles anywhere on the grid, moved to its corner. There must be at least one.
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
        TileMap::at_their_places(
            moved_rows
                .into_iter()
                .map(|(hex, tile)| (Hex::new(hex.q - first_column, hex.r), tile))
                .collect(),
        )
    }

    pub(crate) fn kind_at(&self, hex: Hex) -> Option<TileKind> {
        self.tiles.get(&hex).map(|tile| tile.kind)
    }

    pub(crate) fn tile_at(&self, hex: Hex) -> Option<Tile> {
        self.tiles.get(&hex).copied()
    }

    /// The tiles by hex, a copy for a change by hand to work on.
    pub(crate) fn tile_table(&self) -> BTreeMap<Hex, Tile> {
        self.tiles.clone()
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
/// The word that starts the line saying where a map lies. No kind has this code (a test holds that).
pub(crate) const ORIGIN_WORD: &str = "at";
/// The word that starts the line about the path the generator makes, and the whole line that says it was
/// erased. No kind has this code either.
const PATH_WORD: &str = "path";
const PATH_OFF: &str = "path off";
/// The word that starts the line saying how many days it is since a storm: `storm 5`. No kind has this
/// code either.
pub(crate) const STORM_WORD: &str = "storm";

/// The word that starts a line giving a tile's ground a height: `height 40 17 12.5`. No kind has this code either.
pub(crate) const HEIGHT_WORD: &str = "height";
/// The highest ground a line may give, in metres: well over any in the Netherlands, so a typo of a digit is caught.
const HIGHEST_GROUND: f64 = 1000.0;

/// A height in metres as whole centimetres, or why it cannot be one.
fn centimetres_of(metres: f64) -> Result<u32, String> {
    if !metres.is_finite() || !(0.0..=HIGHEST_GROUND).contains(&metres) {
        return Err(format!(
            "{metres} is not from 0 to {HIGHEST_GROUND} metres: nothing stands below the water, which is 0"
        ));
    }
    Ok((metres * 100.0).round() as u32)
}

/// The row, column and centimetres a line `height <row> <column> <metres>` says, or what is wrong with it.
fn read_height(line: &str) -> Result<(i32, i32, u32), String> {
    let words: Vec<&str> = line.split_whitespace().skip(1).collect();
    let wrong = || {
        format!(
            "`{line}` does not give a tile a height: write `{HEIGHT_WORD} <row> <column> <metres>`, as in `{HEIGHT_WORD} 40 17 12.5`"
        )
    };
    let [row, column, metres] = words.as_slice() else {
        return Err(wrong());
    };
    let (Ok(row), Ok(column), Ok(metres)) = (
        row.parse::<i32>(),
        column.parse::<i32>(),
        metres.parse::<f64>(),
    ) else {
        return Err(wrong());
    };
    Ok((
        row,
        column,
        centimetres_of(metres).map_err(|why| format!("`{line}`: {why}"))?,
    ))
}

/// The line that gives the tile at `place` the height of `centimetres`.
fn height_line(place: Place, centimetres: u32) -> String {
    format!(
        "{HEIGHT_WORD} {} {} {}.{:02}",
        place.row(),
        place.column(),
        centimetres / 100,
        centimetres % 100
    )
}

/// The days a line `storm <days>` says, or what is wrong with it.
fn read_storm(line: &str) -> Result<u32, String> {
    let mut words = line.split_whitespace().skip(1);
    match (words.next().map(str::parse::<u32>), words.next()) {
        (Some(Ok(days)), None) => Ok(days),
        _ => Err(format!(
            "`{line}` does not say how many days it is since a storm: write `{STORM_WORD} <days>`, a whole number, as in `{STORM_WORD} 5`"
        )),
    }
}

/// Where the line says the map lies, if it is such a line: `at <row> <column>`.
/// `None` for any other line; an error for a line that starts with the word
/// and does not go on with two whole numbers.
fn read_origin(line: &str) -> Option<Result<(i32, i32), String>> {
    let mut words = line.split_whitespace();
    if words.next() != Some(ORIGIN_WORD) {
        return None;
    }
    let numbers: Vec<Option<i32>> = words.map(|word| word.parse().ok()).collect();
    Some(match numbers.as_slice() {
        [Some(row), Some(column)] => Ok((*row, *column)),
        _ => Err(format!(
            "`{line}` does not say where the map lies: write `{ORIGIN_WORD} <row> <column>`, two whole numbers, as in `{ORIGIN_WORD} -2 -1`"
        )),
    })
}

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
    /// always was. The ways follow the rows, a line each, then `path off` if the
    /// generated path was erased, then `storm <days>` if the map says so, then a `height` line for each
    /// tile that has one; a map with heights says where it lies, as one with ways does.
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let rows = self.tiles.keys().map(|hex| hex.r);
        let (first_row, last_row) = (rows.clone().min().unwrap_or(0), rows.max().unwrap_or(0));
        let columns = self.tiles.keys().map(|hex| column_of(*hex));
        let (first_column, last_column) = (
            columns.clone().min().unwrap_or(0),
            columns.max().unwrap_or(0),
        );
        // A map in its corner is written as it always was; one that is not says where it lies, and
        // so does one with ways, whose points are metres on the grid.
        if (first_row, first_column) != (0, 0) || !self.ways.is_empty() || !self.heights.is_empty()
        {
            writeln!(formatter, "{ORIGIN_WORD} {first_row} {first_column}")?;
        }
        let marked = self.lifted().next().is_some();
        let (indent, padding) = if marked { ("  ", 3) } else { (" ", 2) };
        for row in first_row..=last_row {
            let mut line = String::new();
            if row & 1 == 1 {
                line.push_str(indent);
            }
            for column in first_column..=last_column {
                if column > first_column {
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
        for way in &self.ways {
            writeln!(formatter, "{way}")?;
        }
        if !self.generated_path {
            writeln!(formatter, "{PATH_OFF}")?;
        }
        if let Some(days) = self.days_since_storm {
            writeln!(formatter, "{STORM_WORD} {days}")?;
        }
        let mut heights: Vec<(Place, u32)> = self
            .heights
            .iter()
            .map(|(hex, centimetres)| (Place::of(*hex), *centimetres))
            .collect();
        heights.sort();
        for (place, centimetres) in heights {
            writeln!(formatter, "{}", height_line(place, centimetres))?;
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

    const WITH_HEIGHTS: &str = "# an island\n..  ..  ..\n  pa  sa+ la\npa  wo  se\nheight 1 0 0.35\nheight 2 1 12.5\nheight 1 1 7\n";

    #[test]
    fn height_lines_are_read_to_the_centimetre_in_place_and_written_back_the_same() {
        let map = TileMap::parse(WITH_HEIGHTS).unwrap();
        // the first row holds no tile and the map stays where it is read, as one with ways does
        assert_eq!(map.kind_at(hex_at(1, 0)), Some(TileKind::Pasture));
        let mut heights: Vec<_> = map
            .heights()
            .map(|(hex, metres)| (Place::of(hex), metres))
            .collect();
        heights.sort_by_key(|(place, _)| *place);
        assert_eq!(
            heights,
            [
                (Place::new(1, 0), 0.35),
                (Place::new(1, 1), 7.0),
                (Place::new(2, 1), 12.5)
            ]
        );
        let written = map.to_string();
        assert!(written.starts_with("at 1 0\n"), "{written}");
        assert!(written.ends_with("height 2 1 12.50\n"), "{written}");
        assert_eq!(TileMap::parse(&written).unwrap(), map);
        // a map without them is moved to its corner and written as it always was
        let plain = TileMap::parse("..  pa\npa  pa\n").unwrap();
        assert!(!plain.to_string().contains("height") && !plain.to_string().contains("at "));
    }

    #[test]
    fn a_height_line_that_is_wrong_says_which_line_and_why() {
        for (text, wanted) in [
            ("pa pa\nheight 0 0\n", "does not give a tile a height"),
            ("pa pa\nheight 0 0 high\n", "does not give a tile a height"),
            ("pa pa\nheight 0 0 -0.5\n", "nothing stands below the water"),
            ("pa pa\nheight 0 0 5000\n", "is not from 0 to 1000"),
            ("pa pa\nheight 0 0 NaN\n", "is not from 0 to 1000"),
            (
                "pa pa\nheight 4 0 3\n",
                "there is no tile at row 4, column 0",
            ),
            (
                "pa pa\nheight 0 0 3\nheight 0 0 4\n",
                "has a height already",
            ),
            ("height 0 0 3\npa pa\n", "comes before the first row"),
        ] {
            let message = TileMap::parse(text).unwrap_err().to_string();
            assert!(message.contains(wanted), "{text:?}: {message}");
        }
    }

    #[test]
    fn a_height_stays_with_its_tile_through_any_edit_of_its_kind_water_included() {
        let map = TileMap::parse(WITH_HEIGHTS).unwrap();
        let place = Place::new(2, 1);
        let heights = |map: &TileMap| map.heights().count();
        assert_eq!(heights(&map), 3);
        let wood = map.painted(place, TileKind::Heath);
        assert_eq!(wood.heights().count(), 3);
        assert!(wood
            .heights()
            .any(|(hex, metres)| hex == place.hex() && metres == 12.5));
        let marked = map.marked(place, Some(Lift::Raised)).unwrap();
        assert_eq!(marked.heights().count(), 3);
        // water keeps it too (it is not used there), and the ground it was painted from has it back
        let flooded = map.painted(place, TileKind::Lake);
        assert_eq!(flooded.heights().count(), 3);
        let dry = flooded.painted(place, TileKind::Pasture);
        assert_eq!(
            dry.heights().collect::<Vec<_>>(),
            map.heights().collect::<Vec<_>>()
        );
        // written, a map with a number on water parses again
        assert!(flooded.to_string().contains("height 2 1 12.50"));
        assert_eq!(TileMap::parse(&flooded.to_string()).unwrap(), flooded);
        // a tile that is taken away takes its number with it
        assert_eq!(map.erased(Place::new(1, 1)).unwrap().heights().count(), 2);
    }

    #[test]
    fn setting_the_height_lines_of_a_text_keeps_its_rows_comments_and_the_lines_of_other_tiles() {
        let text = "# keep me\n..  ..\npa  sa\npath off\nheight 1 0 9\n";
        let replaced =
            TileMap::set_height_lines(text, &[(Place::new(1, 0), 1.234), (Place::new(1, 1), 0.0)])
                .unwrap();
        assert_eq!(
            replaced,
            "# keep me\n..  ..\npa  sa\npath off\nheight 1 0 1.23\nheight 1 1 0.00\n"
        );
        let map = TileMap::parse(&replaced).unwrap();
        assert_eq!(map.heights().count(), 2);
        assert!(!map.has_generated_path());
        // the line of a tile that is not among those set stays, as it is
        let kept = TileMap::set_height_lines(text, &[(Place::new(1, 1), 2.0)]).unwrap();
        assert!(kept.contains("height 1 0 9\n") && kept.ends_with("height 1 1 2.00\n"));
        assert!(TileMap::set_height_lines(text, &[(Place::new(1, 0), -1.0)]).is_err());
        // read where written, a map with no lines yet is at the places its rows say
        let in_place = TileMap::parse_where_written("..  ..\npa  sa\n").unwrap();
        assert_eq!(in_place.kind_at(hex_at(1, 0)), Some(TileKind::Pasture));
        assert_eq!(
            TileMap::parse("..  ..\npa  sa\n")
                .unwrap()
                .kind_at(hex_at(0, 0)),
            Some(TileKind::Pasture)
        );
    }
}
