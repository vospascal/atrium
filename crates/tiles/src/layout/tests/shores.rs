//! What the tests of the foredune and of the swales share: strips of ground
//! by open water, on every side of a map, and lines straight inland from a shore.

use super::*;

/// Which side of a map the water is on.
#[derive(Debug, Clone, Copy)]
pub(super) enum Side {
    North,
    South,
    West,
    East,
}

pub(super) const SIDES: [Side; 4] = [Side::North, Side::South, Side::West, Side::East];

/// A map with `water` rows (or columns, for the west and east) of one kind of open
/// water along `side`, then `ground` rows of the next kind, then `behind` rows of
/// the third. A map is twelve hexes along the shore and as deep as all of them.
pub(super) fn strip_map(
    side: Side,
    layers: [(TileKind, usize); 3],
    along: usize,
) -> (String, TileMap) {
    let depth: usize = layers.iter().map(|(_, count)| count).sum();
    let (rows, columns) = match side {
        Side::North | Side::South => (depth, along),
        Side::West | Side::East => (along, depth),
    };
    let mut text = String::new();
    for row in 0..rows {
        if row % 2 == 1 {
            text.push_str("  ");
        }
        for column in 0..columns {
            let step = match side {
                Side::North => row,
                Side::South => rows - 1 - row,
                Side::West => column,
                Side::East => columns - 1 - column,
            };
            let mut left = step;
            let mut code = "";
            for (kind, count) in layers {
                if left < count {
                    code = crate::kinds::rules(kind).code;
                    break;
                }
                left -= count;
            }
            text.push_str(code);
            text.push(' ');
        }
        text.push('\n');
    }
    let map = TileMap::parse(&text).expect("a strip map reads");
    (text, map)
}

/// A line straight inland from a point of a shore: the height at every half
/// metre along it, each with its true distance from the shore (the shore is wavy,
/// so that is not the length walked).
pub(super) struct Inland {
    pub(super) start: Point,
    pub(super) direction: Point,
    /// The distance from the shore and the height, from the shore inland; it ends where the map does.
    pub(super) samples: Vec<(f64, f64)>,
}

impl Inland {
    /// The height where the distance from the shore is `metres`: that of the sample nearest to it.
    pub(super) fn height(&self, metres: f64) -> f64 {
        self.samples
            .iter()
            .min_by(|first, second| {
                (first.0 - metres)
                    .abs()
                    .total_cmp(&(second.0 - metres).abs())
            })
            .expect("a line has samples")
            .1
    }

    /// The distance from the shore and the height of the highest sample between `from` and `to` metres.
    pub(super) fn crest(&self, from: f64, to: f64) -> (f64, f64) {
        self.samples
            .iter()
            .filter(|(metres, _)| (from..=to).contains(metres))
            .copied()
            .max_by(|first, second| first.1.total_cmp(&second.1))
            .expect("a line has samples in range")
    }
}

/// A unit vector across the line at `index` of `points`, to its left, taken from
/// the points `reach` metres before and after it: the shore is wavy, and a normal
/// of its own small wiggle would send a line along the beach.
fn smoothed_across(points: &[Point], index: usize, closed: bool) -> Point {
    let along = smoothed_along(points, index, closed);
    Point::new(-along.y, along.x) * (1.0 / along.length())
}

/// The direction of the line at `index` of `points`, from the points 30 m before and after it.
pub(super) fn smoothed_along(points: &[Point], index: usize, closed: bool) -> Point {
    const REACH: f64 = 30.0;
    let count = points.len();
    let walk = |step: isize| {
        let mut at = index;
        let mut walked = 0.0;
        while walked < REACH {
            let next = at as isize + step;
            let next = if closed {
                next.rem_euclid(count as isize) as usize
            } else if next < 0 || next >= count as isize {
                break;
            } else {
                next as usize
            };
            walked += points[next].distance(points[at]);
            at = next;
        }
        points[at]
    };
    let along = walk(1) - walk(-1);
    along * (1.0 / along.length())
}

/// Lines straight inland from the shores of the open water `water` that has
/// `ground` beside it, from points of the shore about `spacing` metres apart and at
/// least `from_rim` metres from the rim, `length` metres long.
pub(super) fn inland_lines(
    layout: &Layout,
    water: TileKind,
    ground: TileKind,
    spacing: f64,
    from_rim: f64,
    length: f64,
) -> Vec<Inland> {
    let (low, high) = layout.bounds;
    let mut lines = Vec::new();
    let shores: Vec<&Chain> = layout
        .chains
        .iter()
        .filter(|chain| chain.grounds.0 == water || chain.grounds.1 == water)
        .collect();
    for chain in &shores {
        let mut next = 0.0;
        let mut walked = 0.0;
        for index in 1..chain.line.len().saturating_sub(1) {
            walked += chain.line[index].distance(chain.line[index - 1]);
            let start = chain.line[index];
            let near_rim = start.x - low.x < from_rim
                || high.x - start.x < from_rim
                || start.y - low.y < from_rim
                || high.y - start.y < from_rim;
            if walked < next || near_rim {
                continue;
            }
            next = walked + spacing;
            let normal = smoothed_across(&chain.line, index, chain.closed);
            let toward_ground =
                |sign: f64| layout.surface.ground(start + normal * (sign * 6.0)) == Some(ground);
            let direction = if toward_ground(1.0) {
                normal
            } else if toward_ground(-1.0) {
                normal * -1.0
            } else {
                continue;
            };
            let samples: Vec<(f64, f64)> = (0..=(length * 2.0) as usize)
                .map_while(|step| {
                    let point = start + direction * (step as f64 / 2.0);
                    let height = layout.surface.height(point)?;
                    let distance = shores
                        .iter()
                        .map(|chain| point.distance_to_line(&chain.line, chain.closed))
                        .fold(f64::INFINITY, f64::min);
                    Some((distance, height))
                })
                .collect();
            if samples.len() as f64 > length * 2.0 {
                lines.push(Inland {
                    start,
                    direction,
                    samples,
                });
            }
        }
    }
    lines
}
