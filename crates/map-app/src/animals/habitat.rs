//! Where on a piece of ground an animal may be: which samples of the metre grid are pasture it can graze, which
//! are water it can swim on, and which of each hang together. Pure: from what the generator says of the piece.
//!
//! An animal stays on its samples by keeping a disk round each place it goes to clear (`clear`), so a land
//! animal never gets onto water, a path, a dike or another ground, nor through a fence, and a water bird never
//! onto land. The side
//! of a piece is kept clear of too: a herd belongs to one piece, so a painted piece changes only its own.

use atrium_tiles::{Heights, Piece, Pieces, PropKind, TileKind, WaterKind};

use crate::plants;

/// Samples along a side, both sides counted.
pub const ACROSS: usize = Heights::ACROSS;

/// A sample an animal can graze.
pub const GRAZE: u8 = 1;
/// A sample a water bird can swim on.
pub const SWIM: u8 = 2;

/// How much water a bird swims in at least, in metres.
const SWIM_DEPTH: f32 = 0.1;
/// How far off a path's bare earth and a tree's trunk and a landmark's middle an animal keeps, in metres (by
/// eye: a length of it).
const OFF_PATH: f32 = 1.0;
const OFF_TRUNK: f64 = 1.0;
const OFF_LANDMARK: f64 = 3.0;
/// How far to either side of a fence, a gate or a stile no sample is grazed: over half the diagonal of a sample's
/// square, so that no run of samples leaks through the line, at whatever slant it lies.
const OFF_FENCE: f64 = 0.75;
/// How far from a field's samples water counts as beside it, in samples.
const BESIDE: isize = 6;
/// Half the diagonal of a sample's square: a disk is clear if every sample within its radius and this is, so
/// that the sample nearest any point of it is among them.
const SAMPLE_REACH: f32 = 0.71;

/// What the generator says of one sample.
#[derive(Debug, Clone, Copy, Default)]
pub struct Sample {
    /// Pasture free for an animal: no water, path, dike, pool, reed, trunk or landmark.
    pub graze: bool,
    /// The depth of fresh water here, where a bird could swim.
    pub swim: Option<f32>,
}

/// One connected ground or water of a piece.
#[derive(Debug, Clone, PartialEq)]
pub struct Part {
    /// Its samples that are this piece's own (not the east and south sides, which are the next piece's).
    pub samples: u32,
    /// The least hash over its samples of where they are in the world: a name it keeps through a change that
    /// does not take that sample.
    pub key: u64,
    /// The samples on it, as `row * ACROSS + column`.
    pub cells: Vec<u32>,
    /// For a field: the waters within `BESIDE` of it (labels of `Habitat::waters`).
    pub beside: Vec<u16>,
}

/// The samples of one kind that hang together, side by side.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Parts {
    /// Which part each sample is on: its index in `parts` plus 1, 0 for none.
    pub labels: Vec<u16>,
    pub parts: Vec<Part>,
}

impl Parts {
    pub fn label(&self, column: usize, row: usize) -> u16 {
        self.labels[row * ACROSS + column]
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Habitat {
    /// The north-west corner, metres east and north.
    corner: (f64, f64),
    flags: Vec<u8>,
    /// The depth of the water at each sample in centimetres, at most 255.
    depths: Vec<u8>,
    pub fields: Parts,
    pub waters: Parts,
}

impl Habitat {
    /// From what `sample` says of each sample, `column` metres east and `row` metres south of `corner`.
    pub fn new(corner: (f64, f64), sample: impl Fn(usize, usize) -> Sample) -> Habitat {
        let mut flags = vec![0; ACROSS * ACROSS];
        let mut depths = vec![0; ACROSS * ACROSS];
        for row in 0..ACROSS {
            for column in 0..ACROSS {
                let index = row * ACROSS + column;
                let told = sample(column, row);
                if told.graze {
                    flags[index] |= GRAZE;
                }
                if let Some(depth) = told.swim {
                    flags[index] |= SWIM;
                    depths[index] = (depth * 100.0).clamp(0.0, 255.0) as u8;
                }
            }
        }
        let waters = connected(corner, &flags, SWIM);
        let mut fields = connected(corner, &flags, GRAZE);
        for part in &mut fields.parts {
            let mut beside = Vec::new();
            for &cell in &part.cells {
                let (column, row) = (cell as usize % ACROSS, cell as usize / ACROSS);
                // a look in the eight directions, a few steps each, is enough to find water beside a field
                for (across, down) in [
                    (1, 0),
                    (-1, 0),
                    (0, 1),
                    (0, -1),
                    (1, 1),
                    (1, -1),
                    (-1, 1),
                    (-1, -1),
                ] {
                    for step in 1..=BESIDE {
                        let column = column as isize + across * step;
                        let row = row as isize + down * step;
                        if !(0..ACROSS as isize).contains(&column)
                            || !(0..ACROSS as isize).contains(&row)
                        {
                            break;
                        }
                        let label = waters.label(column as usize, row as usize);
                        if label != 0 && !beside.contains(&label) {
                            beside.push(label);
                        }
                    }
                }
            }
            beside.sort_unstable();
            part.beside = beside;
        }
        Habitat {
            corner,
            flags,
            depths,
            fields,
            waters,
        }
    }

    /// The habitat of a piece, or `None` where the generator says nothing of its ground or there is neither
    /// pasture nor water to swim on.
    pub fn of(pieces: &Pieces, piece: Piece) -> Option<Habitat> {
        let grounds = pieces.grounds(piece)?;
        let water = pieces.water(piece);
        let corner = piece.corner();
        let off_path = plants::from_the_path(pieces.paths(piece), corner);
        let reed = plants::round_the_reeds(pieces.reeds(piece), corner);
        let mut taken = vec![false; ACROSS * ACROSS];
        let mut keep_off = |east: f64, north: f64, radius: f64| {
            let column = east - corner.0;
            let row = corner.1 - north;
            let span = |at: f64| {
                let low = (at - radius).floor().max(0.0) as usize;
                let high = ((at + radius).ceil().max(0.0) as usize).min(ACROSS - 1);
                low..=high
            };
            for y in span(row) {
                for x in span(column) {
                    if (x as f64 - column).hypot(y as f64 - row) <= radius {
                        taken[y * ACROSS + x] = true;
                    }
                }
            }
        };
        // the trees and landmarks of the pieces round this one too: a crown's trunk may stand just over a side
        for column_step in -1..=1 {
            for row_step in -1..=1 {
                let near = Piece::new(piece.column() + column_step, piece.row() + row_step);
                for tree in pieces.trees(near) {
                    keep_off(tree.east(), tree.north(), OFF_TRUNK);
                }
                for landmark in pieces.landmarks(near) {
                    keep_off(landmark.east(), landmark.north(), OFF_LANDMARK);
                }
            }
        }
        // fences, gates and stiles bound a field, and no bird swims through a bridge's deck
        let mut fenced = vec![false; ACROSS * ACROSS];
        let mut bridged = vec![false; ACROSS * ACROSS];
        for column_step in -1..=1 {
            for row_step in -1..=1 {
                let near = Piece::new(piece.column() + column_step, piece.row() + row_step);
                for prop in pieces.props(near) {
                    let (marked, reach) = match prop.kind() {
                        PropKind::Post
                        | PropKind::RailBay
                        | PropKind::WireBay
                        | PropKind::Gate
                        | PropKind::Stile => (&mut fenced, OFF_FENCE),
                        PropKind::Bridge | PropKind::PlankBridge => {
                            (&mut bridged, prop.width() / 2.0 + OFF_FENCE)
                        }
                    };
                    mark_line(marked, corner, prop.from(), prop.to(), reach);
                }
            }
        }
        let habitat = Habitat::new(corner, |column, row| {
            let index = row * ACROSS + column;
            let water_here = water.and_then(|water| water.kind(column, row));
            let swim = match water_here {
                Some(
                    WaterKind::Lake
                    | WaterKind::Pond
                    | WaterKind::Stream
                    | WaterKind::Ditch
                    | WaterKind::Canal,
                ) => water
                    .map(|water| water.depth(column, row))
                    .filter(|depth| *depth >= SWIM_DEPTH && !bridged[index]),
                _ => None,
            };
            let graze = grounds.at(column, row) == Some(TileKind::Pasture)
                && water_here.is_none()
                && !grounds.on_a_dike(column, row)
                && !grounds.in_a_pool(column, row)
                && !reed[index]
                && !taken[index]
                && !fenced[index]
                && off_path[index] >= OFF_PATH;
            Sample { graze, swim }
        });
        (!habitat.fields.parts.is_empty() || !habitat.waters.parts.is_empty()).then_some(habitat)
    }

    pub fn corner(&self) -> (f64, f64) {
        self.corner
    }

    /// The sample nearest a point, if the point is on the piece.
    fn nearest(&self, east: f64, north: f64) -> Option<usize> {
        let column = (east - self.corner.0).round();
        let row = (self.corner.1 - north).round();
        let within = 0.0..ACROSS as f64;
        (within.contains(&column) && within.contains(&row))
            .then(|| row as usize * ACROSS + column as usize)
    }

    /// Whether the sample nearest the point is of `mask`.
    pub fn at(&self, east: f64, north: f64, mask: u8) -> bool {
        self.nearest(east, north)
            .is_some_and(|index| self.flags[index] & mask != 0)
    }

    /// The depth of the water at a point, mixed between the samples round it, 0 on land.
    pub fn depth(&self, east: f64, north: f64) -> f32 {
        let last = (ACROSS - 1) as f64;
        let column = (east - self.corner.0).clamp(0.0, last);
        let row = (self.corner.1 - north).clamp(0.0, last);
        let (left, top) = (column.floor() as usize, row.floor() as usize);
        let (right, bottom) = ((left + 1).min(ACROSS - 1), (top + 1).min(ACROSS - 1));
        let (across, down) = ((column - left as f64) as f32, (row - top as f64) as f32);
        let at = |column: usize, row: usize| f32::from(self.depths[row * ACROSS + column]) / 100.0;
        let north_side = at(left, top) + (at(right, top) - at(left, top)) * across;
        let south_side = at(left, bottom) + (at(right, bottom) - at(left, bottom)) * across;
        north_side + (south_side - north_side) * down
    }

    /// Whether every sample within `radius` of the point is of `mask`, and the whole disk on the piece.
    pub fn clear(&self, east: f64, north: f64, radius: f32, mask: u8) -> bool {
        let column = (east - self.corner.0) as f32;
        let row = (self.corner.1 - north) as f32;
        let last = (ACROSS - 1) as f32;
        if column < radius || row < radius || column > last - radius || row > last - radius {
            return false;
        }
        let reach = radius + SAMPLE_REACH;
        for y in (row - reach).max(0.0).ceil() as usize..=((row + reach).min(last).floor() as usize)
        {
            for x in (column - reach).max(0.0).ceil() as usize
                ..=((column + reach).min(last).floor() as usize)
            {
                if (x as f32 - column).hypot(y as f32 - row) <= reach
                    && self.flags[y * ACROSS + x] & mask == 0
                {
                    return false;
                }
            }
        }
        true
    }

    /// Whether a disk of `radius` can go straight from one point to the other with every sample under it of
    /// `mask`.
    pub fn corridor(&self, from: (f64, f64), to: (f64, f64), radius: f32, mask: u8) -> bool {
        let length = (to.0 - from.0).hypot(to.1 - from.1);
        let steps = (length / 0.5).ceil().max(1.0) as usize;
        (0..=steps).all(|step| {
            let share = step as f64 / steps as f64;
            self.clear(
                from.0 + (to.0 - from.0) * share,
                from.1 + (to.1 - from.1) * share,
                radius,
                mask,
            )
        })
    }
}

/// Marks the samples within `reach` of the straight way from `from` to `to`.
fn mark_line(
    marked: &mut [bool],
    corner: (f64, f64),
    from: (f64, f64),
    to: (f64, f64),
    reach: f64,
) {
    // in samples: east of the corner and south of it
    let at = |point: (f64, f64)| (point.0 - corner.0, corner.1 - point.1);
    let (from, to) = (at(from), at(to));
    let span = |one: f64, other: f64| {
        let low = (one.min(other) - reach).max(0.0).ceil() as usize;
        let high = (one.max(other) + reach).min((ACROSS - 1) as f64).floor();
        (high >= 0.0).then_some(low..=high as usize)
    };
    let (Some(columns), Some(rows)) = (span(from.0, to.0), span(from.1, to.1)) else {
        return;
    };
    let along = (to.0 - from.0, to.1 - from.1);
    let length = along.0 * along.0 + along.1 * along.1;
    for row in rows {
        for column in columns.clone() {
            let point = (column as f64 - from.0, row as f64 - from.1);
            let share = if length > 0.0 {
                ((point.0 * along.0 + point.1 * along.1) / length).clamp(0.0, 1.0)
            } else {
                0.0
            };
            if (point.0 - along.0 * share).hypot(point.1 - along.1 * share) <= reach {
                marked[row * ACROSS + column] = true;
            }
        }
    }
}

/// The hash of a place in the world, as parts are named by.
pub fn place_hash(east: i64, north: i64) -> u64 {
    mix(mix(east as u64 ^ 0x5851_f42d_4c95_7f2d) ^ north as u64)
}

/// The finaliser of splitmix64.
pub fn mix(mut value: u64) -> u64 {
    value = value.wrapping_add(0x9E37_79B9_7F4A_7C15);
    value = (value ^ (value >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    value = (value ^ (value >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    value ^ (value >> 31)
}

/// The samples of `mask` that hang together side by side.
fn connected(corner: (f64, f64), flags: &[u8], mask: u8) -> Parts {
    let mut labels = vec![0u16; ACROSS * ACROSS];
    let mut parts: Vec<Part> = Vec::new();
    let mut stack = Vec::new();
    for start in 0..ACROSS * ACROSS {
        if flags[start] & mask == 0 || labels[start] != 0 {
            continue;
        }
        let Ok(label) = u16::try_from(parts.len() + 1) else {
            break;
        };
        let mut part = Part {
            samples: 0,
            key: u64::MAX,
            cells: Vec::new(),
            beside: Vec::new(),
        };
        labels[start] = label;
        stack.push(start);
        while let Some(at) = stack.pop() {
            let (column, row) = (at % ACROSS, at / ACROSS);
            part.cells.push(at as u32);
            if column + 1 < ACROSS && row + 1 < ACROSS {
                part.samples += 1;
            }
            part.key = part.key.min(place_hash(
                (corner.0 + column as f64).round() as i64,
                (corner.1 - row as f64).round() as i64,
            ));
            let neighbours = [
                (column > 0).then(|| at - 1),
                (column + 1 < ACROSS).then(|| at + 1),
                (row > 0).then(|| at - ACROSS),
                (row + 1 < ACROSS).then(|| at + ACROSS),
            ];
            for next in neighbours.into_iter().flatten() {
                if flags[next] & mask != 0 && labels[next] == 0 {
                    labels[next] = label;
                    stack.push(next);
                }
            }
        }
        part.cells.sort_unstable();
        parts.push(part);
    }
    Parts { labels, parts }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Pasture west of x = 40, water from 40 to 50, pasture past it, a path across row 100.
    fn scene() -> Habitat {
        Habitat::new((0.0, 0.0), |column, row| Sample {
            graze: !(40..=50).contains(&column) && !(99..=101).contains(&row),
            swim: (40..=50).contains(&column).then_some(1.0),
        })
    }

    #[test]
    fn a_disk_is_clear_only_where_every_sample_under_it_is() {
        let habitat = scene();
        assert!(habitat.clear(20.0, -20.0, 2.0, GRAZE));
        assert!(!habitat.clear(38.0, -20.0, 2.0, GRAZE), "over the water");
        assert!(!habitat.clear(20.0, -98.0, 2.0, GRAZE), "over the path");
        assert!(!habitat.clear(1.0, -20.0, 2.0, GRAZE), "over the side");
        assert!(habitat.clear(45.0, -20.0, 2.0, SWIM));
        assert!(!habitat.clear(41.0, -20.0, 2.0, SWIM));
        assert!(!habitat.corridor((20.0, -20.0), (80.0, -20.0), 0.5, GRAZE));
        assert!(habitat.corridor((20.0, -20.0), (80.0, -20.0), 0.5, GRAZE | SWIM));
    }

    #[test]
    fn what_water_or_a_path_parts_is_two_fields_and_each_says_what_water_is_beside_it() {
        let habitat = scene();
        // the water parts west from east, the path the top from the bottom
        assert_eq!(habitat.fields.parts.len(), 4);
        assert_eq!(habitat.waters.parts.len(), 1);
        assert_eq!(habitat.fields.parts[0].beside, vec![1]);
        let area: u32 = habitat.fields.parts.iter().map(|part| part.samples).sum();
        assert_eq!(area, (128 - 11) * (128 - 3));
    }

    #[test]
    fn a_fence_at_any_slant_parts_a_pasture_in_two() {
        // from one side of the piece to the other, level, upright and across at several slants
        let fences = [
            ((0.0, -64.0), (128.0, -64.0)),
            ((64.0, 0.0), (64.0, -128.0)),
            ((0.0, 0.0), (128.0, -128.0)),
            ((0.0, -10.3), (128.0, -71.9)),
            ((31.7, 0.0), (44.2, -128.0)),
        ];
        for (from, to) in fences {
            let mut fenced = vec![false; ACROSS * ACROSS];
            mark_line(&mut fenced, (0.0, 0.0), from, to, OFF_FENCE);
            let habitat = Habitat::new((0.0, 0.0), |column, row| Sample {
                graze: !fenced[row * ACROSS + column],
                swim: None,
            });
            // a part of a few samples cut off in a corner is no field
            let fields = habitat.fields.parts.iter().filter(|part| part.samples > 50);
            assert_eq!(fields.count(), 2, "{from:?} to {to:?}");
        }
    }
}
