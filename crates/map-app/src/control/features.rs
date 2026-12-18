//! The places where water meets water, found from the generator's samples.
//!
//! The generator gives no list of them: `Pieces::water` gives, for each piece, a kind and a depth at
//! every metre. This lays those samples of the whole map on one grid, tells the kinds apart, and finds
//! where one kind touches another: each mouth (a lake, which is a river where it flows, meets the sea),
//! each place a line (stream, ditch, canal, creek) meets open water, a pond or a line of another kind,
//! each lake the sea does not reach and each pond. Pure, so it is tested without a window.
//!
//! What it cannot find is in `NOT_FOUND`: it is said to whoever asks, not left for them to discover.

use std::collections::HashMap;

use atrium_tiles::{Piece, Pieces, Water, WaterKind};
use serde::Serialize;

use super::probe::water_kind_name;

/// What the samples cannot say, as the `map` tool reports it.
pub const NOT_FOUND: [&str; 3] = [
    "a line that branches from a line of its own kind is one body of water here, so its junction is \
     not listed (only where two kinds meet are)",
    "where a bridge, a gate or a dam crosses water is not in the water's samples",
    "the generator's own idea of a mouth (a tile of river meeting a tile of sea) is not exposed; a \
     mouth here is where lake samples touch sea samples",
];

/// How far apart, in metres, two touching samples may be and still be one meeting.
const SAME_MEETING_METRES: i64 = 3;

/// What kind of place it is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum FeatureKind {
    /// A lake (a river where it flows) meets the sea.
    Mouth,
    /// A line meets a lake or the sea.
    LineMeetsOpenWater,
    /// A line meets a pond.
    LineMeetsPond,
    /// A line meets a line of another kind.
    LineMeetsLine,
    /// A lake the sea does not reach.
    ClosedLake,
    Pond,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Feature {
    pub feature: FeatureKind,
    /// Metres east and north: the middle of the meeting, or of the lake or pond.
    pub east: f64,
    pub north: f64,
    /// How wide the meeting is, or how wide the lake or pond (its box's diagonal), in metres.
    pub width: f64,
    /// The area of a lake or pond in square metres (a sample each).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub area: Option<f64>,
    pub kinds: Vec<&'static str>,
}

/// A sample's class: the kinds of `WaterKind`, 0 for none.
fn class_of(kind: WaterKind) -> u8 {
    match kind {
        WaterKind::Sea => 1,
        WaterKind::Lake => 2,
        WaterKind::Pond => 3,
        WaterKind::Stream => 4,
        WaterKind::Ditch => 5,
        WaterKind::Canal => 6,
        WaterKind::Creek => 7,
        WaterKind::Slufter => 8,
    }
}

fn kind_of(class: u8) -> WaterKind {
    match class {
        1 => WaterKind::Sea,
        2 => WaterKind::Lake,
        3 => WaterKind::Pond,
        4 => WaterKind::Stream,
        5 => WaterKind::Ditch,
        6 => WaterKind::Canal,
        7 => WaterKind::Creek,
        _ => WaterKind::Slufter,
    }
}

fn is_open(class: u8) -> bool {
    class == 1 || class == 2
}

fn is_line(class: u8) -> bool {
    class >= 4
}

/// The water samples of the whole map on one grid, a metre apart.
struct Grid {
    /// The grid column of metre east 0, and the grid row of metre south 0 (north 0).
    first_column: i64,
    first_row: i64,
    columns: usize,
    rows: usize,
    classes: Vec<u8>,
}

impl Grid {
    fn of(pieces: &Pieces) -> Option<Grid> {
        let side = Piece::SIDE as i64;
        let watery: Vec<(Piece, &Water)> = pieces
            .fingerprints()
            .filter_map(|(piece, _)| pieces.water(piece).map(|water| (piece, water)))
            .collect();
        let first_column = watery
            .iter()
            .map(|(piece, _)| i64::from(piece.column()))
            .min()?
            * side;
        let first_row = watery
            .iter()
            .map(|(piece, _)| i64::from(piece.row()))
            .min()?
            * side;
        let last_column = watery
            .iter()
            .map(|(piece, _)| i64::from(piece.column()))
            .max()?
            * side
            + side;
        let last_row = watery
            .iter()
            .map(|(piece, _)| i64::from(piece.row()))
            .max()?
            * side
            + side;
        let (columns, rows) = (
            (last_column - first_column) as usize,
            (last_row - first_row) as usize,
        );
        let mut classes = vec![0u8; columns * rows];
        // the last sample of a piece's side is the first of the next one: only the first 128 are read
        for (piece, water) in watery {
            for row in 0..side {
                for column in 0..side {
                    if let Some(kind) = water.kind(column as usize, row as usize) {
                        let x = i64::from(piece.column()) * side + column - first_column;
                        let y = i64::from(piece.row()) * side + row - first_row;
                        classes[y as usize * columns + x as usize] = class_of(kind);
                    }
                }
            }
        }
        Some(Grid {
            first_column,
            first_row,
            columns,
            rows,
            classes,
        })
    }

    fn class(&self, x: i64, y: i64) -> u8 {
        if x < 0 || y < 0 || x >= self.columns as i64 || y >= self.rows as i64 {
            0
        } else {
            self.classes[y as usize * self.columns + x as usize]
        }
    }

    /// Metres east and north of the middle of the sample at grid `x`, `y`.
    fn metres(&self, x: f64, y: f64) -> (f64, f64) {
        (x + self.first_column as f64, -(y + self.first_row as f64))
    }
}

/// Every meeting of waters and every lake and pond of the map, in a fixed order: by kind of place, then
/// from the north and the west.
pub fn water_features(pieces: &Pieces) -> Vec<Feature> {
    let Some(grid) = Grid::of(pieces) else {
        return Vec::new();
    };
    let mut features = meetings(&grid);
    features.extend(bodies(&grid));
    features.sort_by(|first, second| {
        (
            first.feature as u8,
            -first.north.round() as i64,
            first.east.round() as i64,
        )
            .cmp(&(
                second.feature as u8,
                -second.north.round() as i64,
                second.east.round() as i64,
            ))
    });
    features
}

/// The touching samples of two classes, grouped into places.
fn meetings(grid: &Grid) -> Vec<Feature> {
    // for each pair of classes (the lower first), the samples of the lower class that touch the higher
    let mut touching: HashMap<(u8, u8), Vec<(i64, i64)>> = HashMap::new();
    for y in 0..grid.rows as i64 {
        for x in 0..grid.columns as i64 {
            let class = grid.class(x, y);
            if class == 0 {
                continue;
            }
            let mut others = [0u8; 8];
            let mut count = 0;
            for (dx, dy) in [
                (-1, -1),
                (0, -1),
                (1, -1),
                (-1, 0),
                (1, 0),
                (-1, 1),
                (0, 1),
                (1, 1),
            ] {
                let other = grid.class(x + dx, y + dy);
                if other != 0 && other != class && !others[..count].contains(&other) {
                    others[count] = other;
                    count += 1;
                }
            }
            for &other in &others[..count] {
                if class < other {
                    touching.entry((class, other)).or_default().push((x, y));
                } else {
                    // the lower class's samples are those that touch; so are these, as a place
                    touching.entry((other, class)).or_default().push((x, y));
                }
            }
        }
    }
    let mut features = Vec::new();
    for ((low, high), samples) in touching {
        let Some(feature) = meeting_kind(low, high) else {
            continue;
        };
        for group in groups(&samples, SAME_MEETING_METRES) {
            features.push(place_of(
                grid,
                &group,
                feature,
                vec![
                    water_kind_name(kind_of(low)),
                    water_kind_name(kind_of(high)),
                ],
                None,
            ));
        }
    }
    features
}

fn meeting_kind(low: u8, high: u8) -> Option<FeatureKind> {
    if is_open(low) && is_open(high) {
        Some(FeatureKind::Mouth)
    } else if is_line(high) && is_open(low) {
        Some(FeatureKind::LineMeetsOpenWater)
    } else if is_line(high) && low == 3 {
        Some(FeatureKind::LineMeetsPond)
    } else if is_line(low) && is_line(high) {
        Some(FeatureKind::LineMeetsLine)
    } else {
        // a pond under open water: the generator lets the open water win, and nothing is there to see
        None
    }
}

/// The lakes the sea does not reach and the ponds.
fn bodies(grid: &Grid) -> Vec<Feature> {
    let mut seen = vec![false; grid.classes.len()];
    let mut features = Vec::new();
    for start_y in 0..grid.rows as i64 {
        for start_x in 0..grid.columns as i64 {
            let index = start_y as usize * grid.columns + start_x as usize;
            let class = grid.classes[index];
            if seen[index] || !(class == 2 || class == 3) {
                continue;
            }
            // the body: the samples of this class joined to this one
            let mut body = Vec::new();
            let mut touches_sea = false;
            let mut stack = vec![(start_x, start_y)];
            seen[index] = true;
            while let Some((x, y)) = stack.pop() {
                body.push((x, y));
                for dy in -1..=1 {
                    for dx in -1..=1 {
                        let (next_x, next_y) = (x + dx, y + dy);
                        let other = grid.class(next_x, next_y);
                        if other == 1 {
                            touches_sea = true;
                        }
                        if other == class {
                            let next = next_y as usize * grid.columns + next_x as usize;
                            if !seen[next] {
                                seen[next] = true;
                                stack.push((next_x, next_y));
                            }
                        }
                    }
                }
            }
            let (feature, name) = match class {
                2 if touches_sea => continue,
                2 => (FeatureKind::ClosedLake, "lake"),
                _ => (FeatureKind::Pond, "pond"),
            };
            features.push(place_of(
                grid,
                &body,
                feature,
                vec![name],
                Some(body.len() as f64),
            ));
        }
    }
    features
}

/// The middle and the width of a group of samples.
fn place_of(
    grid: &Grid,
    samples: &[(i64, i64)],
    feature: FeatureKind,
    kinds: Vec<&'static str>,
    area: Option<f64>,
) -> Feature {
    let count = samples.len() as f64;
    let (sum_x, sum_y) = samples.iter().fold((0.0, 0.0), |(x, y), sample| {
        (x + sample.0 as f64, y + sample.1 as f64)
    });
    let (mut least_x, mut least_y, mut most_x, mut most_y) =
        (i64::MAX, i64::MAX, i64::MIN, i64::MIN);
    for &(x, y) in samples {
        least_x = least_x.min(x);
        least_y = least_y.min(y);
        most_x = most_x.max(x);
        most_y = most_y.max(y);
    }
    let width = (((most_x - least_x + 1).pow(2) + (most_y - least_y + 1).pow(2)) as f64).sqrt();
    let (east, north) = grid.metres(sum_x / count, sum_y / count);
    Feature {
        feature,
        east: east.round(),
        north: north.round(),
        width: width.round(),
        area,
        kinds,
    }
}

/// The samples in groups: two samples within `reach` metres of each other (either way) are in one.
fn groups(samples: &[(i64, i64)], reach: i64) -> Vec<Vec<(i64, i64)>> {
    let mut parent: Vec<usize> = (0..samples.len()).collect();
    fn root(parent: &mut [usize], mut index: usize) -> usize {
        while parent[index] != index {
            parent[index] = parent[parent[index]];
            index = parent[index];
        }
        index
    }
    // cells of `reach` metres, so that each sample looks only at the nine cells round its own
    let mut cells: HashMap<(i64, i64), Vec<usize>> = HashMap::new();
    for (index, &(x, y)) in samples.iter().enumerate() {
        cells
            .entry((x.div_euclid(reach), y.div_euclid(reach)))
            .or_default()
            .push(index);
    }
    for (index, &(x, y)) in samples.iter().enumerate() {
        let (cell_x, cell_y) = (x.div_euclid(reach), y.div_euclid(reach));
        for dy in -1..=1 {
            for dx in -1..=1 {
                for &other in cells.get(&(cell_x + dx, cell_y + dy)).into_iter().flatten() {
                    let (other_x, other_y) = samples[other];
                    if (other_x - x).abs() <= reach && (other_y - y).abs() <= reach {
                        let (first, second) = (root(&mut parent, index), root(&mut parent, other));
                        parent[first] = second;
                    }
                }
            }
        }
    }
    let mut by_root: HashMap<usize, Vec<(i64, i64)>> = HashMap::new();
    for (index, &sample) in samples.iter().enumerate() {
        let found = root(&mut parent, index);
        by_root.entry(found).or_default().push(sample);
    }
    by_root.into_values().collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fixtures::large_pieces;

    #[test]
    #[ignore = "lays a map out with the generator, seconds each: cargo test -p atrium-map -- --ignored"]
    fn the_start_map_has_a_mouth_and_a_line_that_runs_into_open_water() {
        let features = water_features(large_pieces());
        let of = |kind: FeatureKind| {
            features
                .iter()
                .filter(|feature| feature.feature == kind)
                .count()
        };
        assert!(of(FeatureKind::Mouth) >= 1, "{features:?}");
        assert!(of(FeatureKind::LineMeetsOpenWater) >= 1, "{features:?}");
        assert!(features.iter().all(|feature| feature.width >= 1.0));
    }

    #[test]
    fn the_samples_are_grouped_by_reach() {
        let samples = [(0, 0), (1, 1), (3, 3), (20, 20), (21, 21)];
        let mut sizes: Vec<usize> = groups(&samples, 3).iter().map(Vec::len).collect();
        sizes.sort_unstable();
        assert_eq!(sizes, [2, 3]);
    }
}
