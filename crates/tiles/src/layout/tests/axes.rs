//! A line of tiles looks the same whichever of the three axes of the hex grid
//! it runs along: along a row the doors of its hexes are on one straight line,
//! and in a column that zigzags (two moves 60 degrees apart, one after the
//! other) so they are too. These tests run each line along all three axes of
//! the rows and all three of the zigzags, and a narrow line into a wide one the
//! same way.

use std::collections::BTreeMap;

use super::*;
use crate::hex::opposite;
use crate::layout::links::Links;
use crate::parallel::in_parallel;

fn lines_of(layout: &Layout, kind: TileKind) -> Vec<&Line> {
    layout
        .lines
        .iter()
        .filter(|line| line.kind == kind)
        .collect()
}

/// The moves of the six patterns a line of tiles can run along: a row in each
/// of the three directions, and a zigzag of two moves in each of the three
/// ways (north-south, and the two that are turned by 120 degrees).
const PATTERNS: [&[usize]; 6] = [&[0], &[1], &[2], &[1, 2], &[3, 4], &[5, 0]];

/// `count` hexes from `start`, each the next move of `pattern` on from the one before.
fn run_of(start: Hex, pattern: &[usize], count: usize) -> Vec<Hex> {
    let mut hexes = vec![start];
    for step in 1..count {
        let last = *hexes.last().unwrap();
        hexes.push(last.neighbour(pattern[(step - 1) % pattern.len()]));
    }
    hexes
}

/// How far `point` is from the infinite line through `first` and `last`.
fn off_the_line(point: Point, first: Point, last: Point) -> f64 {
    let along = last - first;
    ((point - first).x * along.y - (point - first).y * along.x).abs() / along.length()
}

/// The length of a polyline.
fn length_of(points: &[Point]) -> f64 {
    points
        .windows(2)
        .map(|pair| pair[0].distance(pair[1]))
        .sum()
}

#[test]
fn a_canal_or_a_ditch_of_eight_tiles_is_one_dead_straight_line_along_every_axis() {
    for kind in [TileKind::Canal, TileKind::Ditch] {
        for pattern in PATTERNS {
            let special: Vec<(Hex, TileKind)> = run_of(Hex::new(0, 0), pattern, 8)
                .into_iter()
                .map(|hex| (hex, kind))
                .collect();
            let map = surrounded(&special).0;
            for seed in 1..=3 {
                let layout = Layout::new(&map, seed);
                let lines = lines_of(&layout, kind);
                assert_eq!(lines.len(), 1, "{kind:?} along {pattern:?}, seed {seed}");
                let points = &lines[0].points;
                let (first, last) = (points[0], *points.last().unwrap());
                for point in points {
                    let off = off_the_line(*point, first, last);
                    assert!(
                        off < 0.01,
                        "{kind:?} along {pattern:?}, seed {seed}: {off} m off the line"
                    );
                }
            }
        }
    }
}

#[test]
fn a_dike_down_a_column_wanders_by_the_warp_only_not_by_the_zigzag_of_the_tiles() {
    // The warp moves a point by at most 3.0 + 0.8 m along each axis. A dike that
    // went through every centre of a zigzag would swing 7.4 m either side of it.
    let bound = (3.0f64 + 0.8) * std::f64::consts::SQRT_2;
    for pattern in PATTERNS {
        let special: Vec<(Hex, TileKind)> = run_of(Hex::new(0, 0), pattern, 8)
            .into_iter()
            .map(|hex| (hex, TileKind::Dike))
            .collect();
        let map = surrounded(&special).0;
        for seed in 1..=4 {
            let layout = Layout::new(&map, seed);
            let dikes = lines_of(&layout, TileKind::Dike);
            assert_eq!(dikes.len(), 1, "along {pattern:?}, seed {seed}");
            let control = &dikes[0].control;
            let (first, last) = (control[0], *control.last().unwrap());
            // The control points of a zigzag are all doors, on the line.
            if pattern.len() == 2 {
                for point in control {
                    assert!(off_the_line(*point, first, last) < 0.01);
                }
            }
            // On the north-south column the warp's own limit across the line is 3.8 m.
            let limit = if pattern == [1, 2] { 3.8 + 1e-9 } else { bound };
            for point in &dikes[0].points {
                let off = off_the_line(*point, first, last);
                assert!(off <= limit, "along {pattern:?}, seed {seed}: {off} m off");
            }
        }
    }
}

/// A ditch row `count` tiles long on each side of the canal tile `crossing`,
/// along `direction`, and the canal's tiles.
fn crossing_of(pattern: &[usize], ditch_direction: usize) -> (Vec<(Hex, TileKind)>, Hex) {
    let canal = run_of(Hex::new(0, 0), pattern, 9);
    let crossing = canal[4];
    let mut special: Vec<(Hex, TileKind)> = canal
        .into_iter()
        .map(|hex| (hex, TileKind::Canal))
        .collect();
    for sign in [0, 3] {
        let mut hex = crossing;
        for _ in 0..4 {
            hex = hex.neighbour((ditch_direction + sign) % 6);
            special.push((hex, TileKind::Ditch));
        }
    }
    (special, crossing)
}

/// The zigzags of the canal and the row a ditch crosses each at right angles.
const CROSSINGS: [(&[usize], usize); 3] = [(&[1, 2], 0), (&[3, 4], 2), (&[5, 0], 4)];

#[test]
fn a_ditch_that_crosses_a_zigzag_canal_makes_one_crossing_whichever_way_the_canal_runs() {
    // One canal line, and a ditch line on each side of it; each ditch is joined
    // to one canal tile only, the one straight ahead of it, so there is no loop
    // round a tile of the canal and no stub.
    for (pattern, ditch_direction) in CROSSINGS {
        let (special, crossing) = crossing_of(pattern, ditch_direction);
        let (map, at) = surrounded(&special);
        let crossing = at[special
            .iter()
            .position(|(hex, _)| *hex == crossing)
            .unwrap()];
        for seed in 1..=3 {
            let links = Links::new(&map, seed);
            for sign in [0, 3] {
                let next_to = crossing.neighbour((ditch_direction + sign) % 6);
                let canal_links: Vec<usize> = (0..6)
                    .filter(|door| links.get(next_to).unwrap().links.contains(door))
                    .filter(|door| map.kind_at(next_to.neighbour(*door)) == Some(TileKind::Canal))
                    .collect();
                assert_eq!(
                    canal_links.len(),
                    1,
                    "along {pattern:?}, seed {seed}: the ditch tile is linked to {canal_links:?}"
                );
                assert_eq!(
                    next_to.neighbour(canal_links[0]),
                    crossing,
                    "along {pattern:?}, seed {seed}: the link is not the one straight ahead"
                );
            }
            let layout = Layout::new(&map, seed);
            let canals = lines_of(&layout, TileKind::Canal);
            let ditches = lines_of(&layout, TileKind::Ditch);
            assert_eq!(canals.len(), 1, "along {pattern:?}, seed {seed}");
            // One ditch line on each side of the canal.
            assert_eq!(ditches.len(), 2, "along {pattern:?}, seed {seed}");
            for line in layout.lines.iter() {
                assert!(!line.closed, "along {pattern:?}, seed {seed}");
                assert!(
                    length_of(&line.points) >= crate::hex::SPACING / 2.0,
                    "along {pattern:?}, seed {seed}: a line {:.1} m long",
                    length_of(&line.points)
                );
            }
            // Each ditch ends on the canal's line, to a hundredth of a metre.
            for ditch in &ditches {
                let ends = [ditch.points[0], *ditch.points.last().unwrap()];
                let on_canal = ends
                    .iter()
                    .filter(|end: &&Point| end.distance_to_line(&canals[0].points, false) < 0.01)
                    .count();
                assert_eq!(on_canal, 1, "along {pattern:?}, seed {seed}");
            }
        }
    }
}

#[test]
fn the_column_map_is_one_canal_one_dike_and_a_ditch_on_each_side_of_the_canal_in_each_row() {
    let map = TileMap::parse(COLUMN).unwrap();
    for seed in [3, 1, 2] {
        let layout = Layout::new(&map, seed);
        let canals = lines_of(&layout, TileKind::Canal);
        assert_eq!(canals.len(), 1, "seed {seed}");
        assert_eq!(lines_of(&layout, TileKind::Dike).len(), 1, "seed {seed}");
        // Rule C: a ditch that runs into the canal ends on it, so a row of ditch
        // tiles across the canal is a ditch line west of it and another east of
        // it, never one line that crosses it: five in all, the lone tile on the
        // top row and two on each of the other two rows.
        let ditches = lines_of(&layout, TileKind::Ditch);
        assert_eq!(ditches.len(), 5, "seed {seed}");
        let mut per_row: BTreeMap<i64, usize> = BTreeMap::new();
        for ditch in &ditches {
            *per_row.entry(ditch.points[0].y.round() as i64).or_default() += 1;
        }
        assert_eq!(
            per_row.values().copied().collect::<Vec<usize>>(),
            [2, 2, 1],
            "seed {seed}: {per_row:?}"
        );
        for line in &layout.lines {
            assert!(!line.closed, "seed {seed}");
            assert!(
                length_of(&line.points) >= crate::hex::SPACING / 2.0,
                "seed {seed}: a line {:.1} m long",
                length_of(&line.points)
            );
        }
        // Every ditch that ends at the canal ends within a hundredth of a metre of it.
        let meeting: Vec<&&Line> = ditches
            .iter()
            .filter(|ditch| {
                [ditch.points[0], *ditch.points.last().unwrap()]
                    .iter()
                    .any(|end: &Point| end.distance_to_line(&canals[0].points, false) < 5.0)
            })
            .collect();
        assert_eq!(meeting.len(), 4, "seed {seed}");
        for ditch in meeting {
            let nearest = [ditch.points[0], *ditch.points.last().unwrap()]
                .into_iter()
                .map(|end: Point| end.distance_to_line(&canals[0].points, false))
                .fold(f64::INFINITY, f64::min);
            assert!(nearest < 0.01, "seed {seed}: {nearest} m off the canal");
        }
    }
}

/// A canal down a column, ditches across it and a dike beside it.
const COLUMN: &str = "pa pa di pa cn pa pa dk pa\n pa pa pa cn pa pa dk pa pa\ndi di di di cn di di dk pa\n pa pa pa cn pa pa dk pa pa\npa pa pa pa cn pa pa dk pa\n di di di cn di di dk pa pa\npa pa pa pa cn pa pa dk pa\n pa pa pa cn pa pa dk pa pa\n";

#[test]
fn with_pasture_on_one_side_of_a_canal_and_meadow_on_the_other_the_border_runs_along_the_canal() {
    // The six patterns are laid out at the same time.
    in_parallel(&PATTERNS, |pattern| {
        let pattern = *pattern;
        let canal = run_of(Hex::new(6, 10), pattern, 8);
        let middle: f64 = canal.iter().map(|hex| hex.centre().x).sum::<f64>() / canal.len() as f64;
        let across = |hex: &Hex| {
            // Which side of the canal's overall course a hex is on.
            let first = canal[0].centre();
            let last = canal[canal.len() - 1].centre();
            let along = last - first;
            let to = hex.centre() - first;
            to.x * along.y - to.y * along.x
        };
        let mut tiles = BTreeMap::new();
        for r in 0..22 {
            for q in -12..12 {
                let hex = Hex::new(q, r);
                let kind = if canal.contains(&hex) {
                    TileKind::Canal
                } else if across(&hex) < 0.0 || (across(&hex) == 0.0 && hex.centre().x < middle) {
                    TileKind::Pasture
                } else {
                    TileKind::Meadow
                };
                tiles.insert(hex, Tile::plain(kind));
            }
        }
        let map = TileMap::from_tiles(tiles);
        for seed in 1..=1 {
            let layout = Layout::new(&map, seed);
            let canals = lines_of(&layout, TileKind::Canal);
            assert_eq!(canals.len(), 1, "along {pattern:?}");
            let canal_line = canals[0];
            let between: Vec<&Chain> = layout
                .chains
                .iter()
                .filter(|chain| {
                    let grounds = [chain.grounds.0, chain.grounds.1];
                    grounds.contains(&TileKind::Pasture) && grounds.contains(&TileKind::Meadow)
                })
                .collect();
            // Where the two grounds meet beside the canal, the border is the canal's own points.
            let along_canal: Vec<&&Chain> = between
                .iter()
                .filter(|chain| chain.border.is_none())
                .collect();
            assert!(!along_canal.is_empty(), "along {pattern:?}, seed {seed}");
            let mut covered = 0.0;
            let (first, last) = (canal_line.points[0], *canal_line.points.last().unwrap());
            for chain in &along_canal {
                for point in &chain.line {
                    assert!(
                        off_the_line(*point, first, last) < 0.01,
                        "along {pattern:?}, seed {seed}: the border is off the canal's straight course"
                    );
                    assert!(
                        point.distance_to_line(&canal_line.points, false) <= canal_line.width,
                        "along {pattern:?}, seed {seed}: the border is {:.1} m from the canal",
                        point.distance_to_line(&canal_line.points, false)
                    );
                }
                covered += length_of(&chain.line);
            }
            // The border runs along the canal's whole length (less the two end hexes,
            // where the canal runs out into one ground), and every other border
            // between the two grounds is a free one, as far from the canal as the
            // field's own edge, which is the same two grounds meeting beyond the canal's ends.
            assert!(
                covered > 0.6 * length_of(&canal_line.points),
                "along {pattern:?}, seed {seed}: {covered:.0} m of border along a canal of {:.0} m",
                length_of(&canal_line.points)
            );
            for chain in between.iter().filter(|chain| chain.border.is_some()) {
                for point in &chain.line {
                    // A free border starts and ends at the canal's ends: it never
                    // follows the old zigzag, which is where the canal's tile
                    // centres were, so it stays clear of them.
                    for hex in &canal[1..canal.len() - 1] {
                        assert!(
                            point.distance(hex.centre()) > 1.0,
                            "along {pattern:?}, seed {seed}: a free border through a canal tile's centre"
                        );
                    }
                }
            }
        }
    });
}

#[test]
fn a_tail_that_would_turn_off_a_zigzag_goes_on_along_the_line_through_its_doors() {
    // The hex before the last has doors 120 degrees apart; the last one's tail
    // is the door that carries the line straight on, not the opposite one.
    let pattern: &[usize] = &[1, 2];
    let special: Vec<(Hex, TileKind)> = run_of(Hex::new(0, 0), pattern, 3)
        .into_iter()
        .map(|hex| (hex, TileKind::Canal))
        .collect();
    let (map, at) = surrounded(&special);
    let links = Links::new(&map, 1);
    let last = links.get(at[2]).unwrap();
    // The last hex is entered by its south-east door, from the hex it came from.
    assert_eq!(last.links, [opposite(2)]);
    assert_ne!(last.tails, [2], "the opposite door turns off the column");
    // The next move of the zigzag, north-east: door 1 is straight above door 5.
    assert_eq!(last.tails, [1]);
    let (entry, tail) = (door(at[2], 5), door(at[2], 1));
    assert!((entry.x - tail.x).abs() < 1e-9);
}

#[test]
fn maps_packed_with_lines_of_every_width_lay_out_whole_and_every_narrow_line_ends_on_the_wide_one()
{
    // Narrow lines run into wide ones in every way a packed map can make: a ditch
    // into a canal that bends past it, into a stream, into the end of a canal,
    // into a junction. The regions still add up to the hexes (the borders along
    // the lines and the arms into the joints are consistent) and a ditch that
    // touches a canal tile ends on the canal's line.
    let mixed = [
        TileKind::Stream,
        TileKind::Ditch,
        TileKind::Ditch,
        TileKind::Canal,
        TileKind::Canal,
        TileKind::Pond,
        TileKind::Lake,
        TileKind::Pasture,
        TileKind::Meadow,
        TileKind::Crop,
    ];
    // Mostly canals and ditches, so that rings, forks and crossings are common.
    let dense = [
        TileKind::Ditch,
        TileKind::Canal,
        TileKind::Canal,
        TileKind::Canal,
        TileKind::Pasture,
        TileKind::Meadow,
    ];
    let hex_area = 3.0 * 3f64.sqrt() / 2.0 * crate::hex::RADIUS * crate::hex::RADIUS;
    // The 400 maps are laid out at the same time, each counting the narrow lines it checked.
    let jobs: Vec<(&[TileKind], u64)> = [&mixed[..], &dense[..]]
        .into_iter()
        .flat_map(|kinds| (0..200).map(move |seed| (kinds, seed)))
        .collect();
    let landed: usize = in_parallel(&jobs, |(kinds, seed)| {
        let (kinds, seed) = (*kinds, *seed);
        let mut landed = 0;
        let mut random = crate::random::Random::new(seed);
        let tiles = crate::hex::spiral(30)
            .into_iter()
            .map(|hex| (hex, Tile::plain(kinds[random.below(kinds.len())])))
            .collect();
        let map = TileMap::from_tiles(tiles);
        let links = Links::new(&map, seed);
        let layout = Layout::new(&map, seed);
        let total: f64 = layout.regions.iter().map(region_area).sum();
        let wanted = map.hexes().count() as f64 * hex_area;
        assert!(
            (total - wanted).abs() / wanted < 0.001,
            "seed {seed}:\n{map}{total} against {wanted}"
        );
        for (hex, line_hex) in links.hexes() {
            for door in line_hex.own_links() {
                let beside = hex.neighbour(door);
                let Some(wide) = links.get(beside) else {
                    continue;
                };
                if !wide.feeders.contains(&opposite(door)) {
                    continue;
                }
                // The narrow line that leaves `hex` by `door` ends on a line of the wider kind.
                let narrow: Vec<&Line> = layout
                    .lines
                    .iter()
                    .filter(|line| line.kind == line_hex.kind)
                    .filter(|line| {
                        line.stretches.iter().any(|stretch| {
                            stretch.hex == hex
                                && (stretch.entry == Some(door) || stretch.exit == Some(door))
                        })
                    })
                    .collect();
                assert_eq!(narrow.len(), 1, "seed {seed}:\n{map}");
                let ends = [narrow[0].points[0], *narrow[0].points.last().unwrap()];
                assert!(
                    layout
                        .lines
                        .iter()
                        .filter(|line| line.kind == wide.kind)
                        .any(|line| ends.iter().any(|end| {
                            end.distance_to_line(&line.points, line.closed) < 0.01
                                && line.points.iter().any(|vertex| vertex.distance(*end) < 0.01)
                        })),
                    "seed {seed}: a {:?} that runs into {:?} does not end on a vertex of it:\n{map}",
                    line_hex.kind,
                    wide.kind
                );
                landed += 1;
            }
        }
        landed
    })
    .into_iter()
    .sum();
    assert!(
        landed > 60,
        "only {landed} narrow lines run into wider ones"
    );
}
