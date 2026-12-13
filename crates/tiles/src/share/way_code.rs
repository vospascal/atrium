//! The paths of a map in bits, after its tiles: whether the generated path is erased (a bit), how
//! many ways are drawn (a number), and each way: its kind (a number by the frozen `WAY_KINDS`), how
//! many points it has beyond two (a number), and its points in whole decimetres, as the map keeps them.
//!
//! The first point is written as it is, the second as the step from the first, and every later one as
//! how much its step differs from the step before. A drawn way is smoothed and has a point every metre
//! (`smoothing.rs`), so a step is about the step before it and the difference is most often nothing
//! or a decimetre. These numbers are written in groups of one bit (`BEND_BITS`): 0 is 2 bits, a
//! decimetre either way 4. Measured on 596 m of drawn ways: a character (5 bits) a metre, where groups
//! of two bits took 1.25 and the code's usual three 1.64. A number that may be negative is folded first
//! (`fold`): 0, -1, 1, -2, 2 ... become 0, 1, 2, 3, 4 ...

use super::bits::{BitReader, BitWriter};
use crate::way::{Way, WayKind};
use crate::TilesError;

/// The kinds of way by the number they are written with, from 0. The list only grows at its end,
/// and a change to it raises `FORMAT_VERSION`, as the tiles' `KINDS`.
pub(super) const WAY_KINDS: [WayKind; 2] = [WayKind::Footpath, WayKind::Track];

/// The most ways a code holds, and the most points a way: far beyond what a person draws, and what
/// keeps a mistyped number from asking for a vast list.
const MOST_WAYS: u64 = 1 << 16;
/// The bits of a group of a point's numbers: one, as most are 0 (above).
const BEND_BITS: u32 = 1;
const MOST_POINTS: u64 = 1 << 20;

/// What a code says of the paths.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct Paths {
    /// Whether the map has the path the generator makes erased.
    pub(super) generated_erased: bool,
    pub(super) ways: Vec<Way>,
}

pub(super) fn write(writer: &mut BitWriter, paths: &Paths) {
    writer.write(u64::from(paths.generated_erased), 1);
    writer.write_number(paths.ways.len() as u64);
    for way in &paths.ways {
        let kind = WAY_KINDS
            .iter()
            .position(|kind| *kind == way.kind())
            .expect("every kind of way has a number in a code");
        writer.write_number(kind as u64);
        let points = way.decimetres();
        writer.write_number(points.len() as u64 - 2);
        // the point before and the step to it, as `read` has them
        let mut last: Option<(i64, i64)> = None;
        let mut step: Option<(i64, i64)> = None;
        for &(east, north) in points {
            let point = (i64::from(east), i64::from(north));
            let written = match (last, step) {
                (None, _) => point,
                (Some(last), None) => (point.0 - last.0, point.1 - last.1),
                (Some(last), Some(step)) => (point.0 - last.0 - step.0, point.1 - last.1 - step.1),
            };
            writer.write_number_in(fold(written.0), BEND_BITS);
            writer.write_number_in(fold(written.1), BEND_BITS);
            step = last.map(|last| (point.0 - last.0, point.1 - last.1));
            last = Some(point);
        }
    }
}

pub(super) fn read(reader: &mut BitReader) -> Result<Paths, TilesError> {
    let generated_erased = reader.read(1)? == 1;
    let count = reader.read_number()?;
    if count > MOST_WAYS {
        return Err(TilesError::new(format!(
            "the code says it has {count} ways: a code holds at most {MOST_WAYS}"
        )));
    }
    let mut ways = Vec::new();
    for _ in 0..count {
        let number = reader.read_number()?;
        let kind = usize::try_from(number)
            .ok()
            .and_then(|number| WAY_KINDS.get(number))
            .ok_or_else(|| {
                TilesError::new(format!(
                    "{number} is not the number of a kind of way: a code knows {} kinds",
                    WAY_KINDS.len()
                ))
            })?;
        let beyond_two = reader.read_number()?;
        if beyond_two > MOST_POINTS {
            return Err(TilesError::new(format!(
                "the code says a way has {} points: a way has at most {MOST_POINTS}",
                beyond_two.saturating_add(2)
            )));
        }
        let mut points: Vec<(i32, i32)> = Vec::new();
        let mut step: Option<(i64, i64)> = None;
        for _ in 0..beyond_two + 2 {
            let written = (
                unfold(reader.read_number_in(BEND_BITS)?),
                unfold(reader.read_number_in(BEND_BITS)?),
            );
            let point = match (points.last(), step) {
                (None, _) => written,
                (Some(&(east, north)), None) => {
                    (i64::from(east) + written.0, i64::from(north) + written.1)
                }
                (Some(&(east, north)), Some(step)) => (
                    i64::from(east) + step.0 + written.0,
                    i64::from(north) + step.1 + written.1,
                ),
            };
            let (east, north) = (
                i32::try_from(point.0).map_err(|_| off_the_map())?,
                i32::try_from(point.1).map_err(|_| off_the_map())?,
            );
            if let Some(&(last_east, last_north)) = points.last() {
                step = Some((
                    point.0 - i64::from(last_east),
                    point.1 - i64::from(last_north),
                ));
            }
            points.push((east, north));
        }
        ways.push(Way::from_decimetres(*kind, points)?);
    }
    Ok(Paths {
        generated_erased,
        ways,
    })
}

fn off_the_map() -> TilesError {
    TilesError::new("a point of a way in the code is not a place on a map")
}

/// A whole number that may be negative as one that is not: 0, -1, 1, -2, 2 ... as 0, 1, 2, 3, 4 ...
fn fold(value: i64) -> u64 {
    ((value << 1) ^ (value >> 63)) as u64
}

fn unfold(value: u64) -> i64 {
    ((value >> 1) as i64) ^ -((value & 1) as i64)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_number_folds_to_one_that_is_not_negative_and_back() {
        for (value, folded) in [(0, 0), (-1, 1), (1, 2), (-2, 3), (2, 4)] {
            assert_eq!(fold(value), folded);
            assert_eq!(unfold(folded), value);
        }
        for value in [i64::from(i32::MIN), i64::from(i32::MAX), 123_456, -98_765] {
            assert_eq!(unfold(fold(value)), value);
        }
    }

    #[test]
    fn the_numbers_of_the_kinds_of_way_are_the_ones_the_first_codes_were_written_with() {
        assert_eq!(WAY_KINDS, [WayKind::Footpath, WayKind::Track]);
    }
}
