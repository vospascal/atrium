//! The bits of a code, in order, all numbers as `BitWriter::write_number`:
//!
//! | what | bits |
//! |---|---|
//! | format version | number |
//! | start version | number |
//! | columns of the start | number |
//! | rows of the start | number |
//! | seed of the start | number |
//! | reach north: how many rows north of the start's first the positions are counted | number |
//! | reach west: how many columns west of the start's first | number |
//! | reach east: how many columns east of the start's last | number |
//! | number of changes | number |
//! | each change: the gap from the one before, and the tile there | number, tile |
//! | the paths: the generated path erased, and the ways drawn (`way_code`) | bit, numbers |
//! | the days since a storm: 0 when the map does not say, else one more than the days | number |
//! | zeros up to a whole number of characters | 0 to 4 |
//! | checksum of everything above | 16 |
//!
//! A position is `(row + reach north) * width + (column + reach west)` with
//! `width = reach west + columns + reach east`, and
//! the changes are in the order of that number, so the first change's gap is its
//! position and every later one's is how many positions lie between it and the one
//! before (0 for the next). Row by row, a changed tile costs a gap of a few bits and
//! 7 bits of tile.

use super::bits::{BitReader, BitWriter};
use super::checksum::{checksum, CHECKSUM_BITS};
use super::tile_code;
use super::way_code::{self, Paths};
use crate::api::Tile;
use crate::start::START_VERSION;
use crate::TilesError;

use super::base32::{self, CHARACTER_BITS};

/// The version of this layout of bits. A code made by another one is refused.
pub(super) const FORMAT_VERSION: u64 = 4;

/// The most rows or columns a position can have: far beyond any map a person edits by hand, and
/// what keeps a position's arithmetic far from overflowing.
pub(super) const MOST_ROWS_OR_COLUMNS: u64 = 1 << 24;

/// The fewest bits of a code: the nine numbers of the header at their smallest, the paths at their
/// fewest (a bit and a number), the days since a storm, and the checksum.
const FEWEST_BITS: usize = 9 * 4 + 1 + 4 + 4 + CHECKSUM_BITS as usize;

/// A tile that differs from the start's: where it is, and what stands there (`None`: no tile).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Change {
    pub(super) row: i32,
    pub(super) column: i32,
    pub(super) tile: Option<Tile>,
}

/// How far beyond the start's rectangle the positions of a code are counted: a crafted map can
/// have grown to the north and the west (negative rows and columns) and to the east. South needs
/// no number, rows are counted as far as they go.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct Reach {
    pub(super) north: u64,
    pub(super) west: u64,
    pub(super) east: u64,
}

/// What a code holds.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Code {
    pub(super) format_version: u64,
    pub(super) start_version: u64,
    pub(super) columns: u64,
    pub(super) rows: u64,
    pub(super) seed: u64,
    pub(super) reach: Reach,
    /// In the order of their positions, no two at one.
    pub(super) changes: Vec<Change>,
    pub(super) paths: Paths,
    pub(super) days_since_storm: Option<u32>,
}

impl Code {
    fn width(&self) -> Option<u64> {
        self.columns
            .checked_add(self.reach.west)?
            .checked_add(self.reach.east)
            .filter(|width| *width > 0)
    }
}

/// The text of a code.
pub(super) fn encode(code: &Code) -> String {
    let mut writer = BitWriter::default();
    for number in [
        code.format_version,
        code.start_version,
        code.columns,
        code.rows,
        code.seed,
        code.reach.north,
        code.reach.west,
        code.reach.east,
        code.changes.len() as u64,
    ] {
        writer.write_number(number);
    }
    let width = code.width().expect("a code has a width to count in");
    let mut next = 0;
    for change in &code.changes {
        let row = (i64::from(change.row) + code.reach.north as i64) as u64;
        let column = (i64::from(change.column) + code.reach.west as i64) as u64;
        let position = row * width + column;
        writer.write_number(position - next);
        tile_code::write(&mut writer, change.tile);
        next = position + 1;
    }
    way_code::write(&mut writer, &code.paths);
    writer.write_number(code.days_since_storm.map_or(0, |days| u64::from(days) + 1));
    seal(writer)
}

/// The text of the bits written so far, with the zeros that make a whole number of characters and
/// the checksum that ends a code.
pub(super) fn seal(mut writer: BitWriter) -> String {
    let characters = (writer.len() + CHECKSUM_BITS as usize).div_ceil(CHARACTER_BITS);
    let padding = characters * CHARACTER_BITS - writer.len() - CHECKSUM_BITS as usize;
    writer.write(0, padding as u32);
    let mut bits = writer.into_bits();
    let sum = checksum(&bits);
    let mut tail = BitWriter::default();
    tail.write(u64::from(sum), CHECKSUM_BITS);
    bits.extend(tail.into_bits());
    base32::write(&bits)
}

/// The code a text holds, or why it is not one: a character that is not of a code, a text too short,
/// a checksum that does not match, a version this program does not read, or a change that
/// cannot be.
pub(super) fn decode(text: &str) -> Result<Code, TilesError> {
    let bits = base32::read(text)?;
    if bits.len() < FEWEST_BITS {
        return Err(TilesError::new(
            "the code is too short to be a share code: it is cut short or not a whole code",
        ));
    }
    let (body, tail) = bits.split_at(bits.len() - CHECKSUM_BITS as usize);
    let written = tail
        .iter()
        .fold(0u16, |sum, bit| (sum << 1) | u16::from(*bit));
    if checksum(body) != written {
        return Err(TilesError::new(
            "the checksum of the code does not match: a character was mistyped or the code is cut short",
        ));
    }
    let mut reader = BitReader::new(body);
    let format_version = reader.read_number()?;
    if format_version != FORMAT_VERSION {
        return Err(TilesError::new(format!(
            "this code was made by {} version of the share format (it is format {format_version}, this program reads format {FORMAT_VERSION}) and cannot be read",
            if format_version < FORMAT_VERSION { "an older" } else { "a newer" }
        )));
    }
    let start_version = reader.read_number()?;
    if start_version != START_VERSION {
        return Err(TilesError::new(format!(
            "this code was made by {} version of the start maps (start version {start_version}, this program has {START_VERSION}): the same size and seed no longer make the map it was made from, so the code cannot be read",
            if start_version < START_VERSION { "an older" } else { "a newer" }
        )));
    }
    let mut code = Code {
        format_version,
        start_version,
        columns: reader.read_number()?,
        rows: reader.read_number()?,
        seed: reader.read_number()?,
        reach: Reach {
            north: reader.read_number()?,
            west: reader.read_number()?,
            east: reader.read_number()?,
        },
        changes: Vec::new(),
        paths: Paths::default(),
        days_since_storm: None,
    };
    if [code.reach.north, code.reach.west, code.reach.east]
        .iter()
        .any(|reach| *reach >= MOST_ROWS_OR_COLUMNS)
    {
        return Err(too_far());
    }
    let count = reader.read_number()?;
    let mut next = 0u64;
    for _ in 0..count {
        let position = next
            .checked_add(reader.read_number()?)
            .ok_or_else(too_far)?;
        let width = code.width().ok_or_else(too_far)?;
        let (row, column) = (position / width, position % width);
        if row >= MOST_ROWS_OR_COLUMNS || column >= MOST_ROWS_OR_COLUMNS {
            return Err(too_far());
        }
        code.changes.push(Change {
            row: (row as i64 - code.reach.north as i64) as i32,
            column: (column as i64 - code.reach.west as i64) as i32,
            tile: tile_code::read(&mut reader)?,
        });
        next = position + 1;
    }
    code.paths = way_code::read(&mut reader)?;
    code.days_since_storm = match reader.read_number()? {
        0 => None,
        said => Some(u32::try_from(said - 1).map_err(|_| {
            TilesError::new(
                "the days since a storm in the code are too many to be a number of days",
            )
        })?),
    };
    let left = reader.rest();
    if left.len() >= CHARACTER_BITS || left.iter().any(|bit| *bit) {
        return Err(TilesError::new(
            "the code has more in it than it says: it is not a whole code",
        ));
    }
    Ok(code)
}

fn too_far() -> TilesError {
    TilesError::new(format!(
        "a changed tile lies where no map can have one: a map is at most {MOST_ROWS_OR_COLUMNS} rows and columns"
    ))
}
