//! Sandbanks in a wide mouth (`layout/bars`): where a river meets the sea and is wide for its
//! depth, the water goes round long bars of sand.
//!
//! The rule is by number (`layout/bars/rule.rs`): here it is read on maps drawn by hand, a lake
//! strip of 1 to 12 hexes across that meets a sea, and on the start maps, which have a river that
//! leaves by a mouth 95 to 175 m wide.

use crate::fixtures::{laid_out, started_layouts};
use crate::kinds::{rules, Role, TileKind};
use crate::layout::bars::MIN_CHANNEL;
use crate::layout::{Chain, Layout};
use crate::point::Point;

fn is_open(ground: TileKind) -> bool {
    matches!(rules(ground).role, Role::OpenWater(_))
}

/// The sandbanks of a layout: the closed chains of sand in a lake that no hex of the map made, so
/// that they have no segments.
fn bars_of(layout: &Layout) -> Vec<&Chain> {
    layout
        .chains
        .iter()
        .filter(|chain| {
            chain.closed
                && chain.segments.is_empty()
                && chain.grounds == (TileKind::Sand, TileKind::Lake)
        })
        .collect()
}

/// The shores of land that a hex made: the sandbanks are left out.
fn shores_of(layout: &Layout) -> Vec<&Chain> {
    layout
        .chains
        .iter()
        .filter(|chain| is_open(chain.grounds.0) != is_open(chain.grounds.1))
        .filter(|chain| !chain.segments.is_empty())
        .collect()
}

fn mouths(layout: &Layout) -> Vec<&Chain> {
    layout
        .chains
        .iter()
        .filter(|chain| is_open(chain.grounds.0) && is_open(chain.grounds.1))
        .collect()
}

fn width_of(chain: &Chain) -> f64 {
    chain.line[0].distance(*chain.line.last().unwrap())
}

/// A lake that comes in at the west rim and a sea in the east, in a band `rows` hexes across.
fn band_map(rows: usize) -> &'static str {
    let mut text = String::new();
    for row in 0..rows + 4 {
        if row % 2 == 1 {
            text.push(' ');
        }
        let in_band = (2..rows + 2).contains(&row);
        let cells: Vec<&str> = (0..14)
            .map(|column| match (in_band, column < 8) {
                (false, _) => "pa",
                (true, true) => "la",
                (true, false) => "se",
            })
            .collect();
        text.push_str(&cells.join(" "));
        text.push('\n');
    }
    Box::leak(text.into_boxed_str())
}

/// The start maps of 30 by 26 tiles.
fn starts() -> impl Iterator<Item = (u64, &'static Layout)> {
    started_layouts()
        .iter()
        .filter(|started| (started.columns, started.rows) == (30, 26))
        .map(|started| (started.seed, &started.layout))
}

#[test]
fn a_mouth_has_bars_when_it_is_wide_for_its_depth_and_none_when_it_is_narrow() {
    // The width of the mouth in metres, as the hexes' warp makes it, and the number of bars it
    // gets from the rule (Crosato and Mosselman 2009) at the mean depth of its bed.
    let wanted = [
        (1, 17.0, 0),
        (2, 45.0, 0),
        (3, 66.0, 0),
        (4, 93.0, 1),
        (5, 120.0, 2),
        (8, 195.0, 2),
        (10, 247.0, 3),
        (12, 296.0, 3),
    ];
    for (rows, width, bars) in wanted {
        let layout = laid_out(band_map(rows), 3);
        let mouth = mouths(layout);
        assert_eq!(mouth.len(), 1, "{rows} rows");
        assert!(
            (width_of(mouth[0]) - width).abs() < 3.0,
            "{rows} rows: {} m wide",
            width_of(mouth[0])
        );
        assert_eq!(bars_of(layout).len(), bars, "{rows} rows, {width} m wide");
    }
}

#[test]
fn the_maps_with_no_mouth_have_no_bars() {
    for text in [
        "pa pa pa pa pa\n pa la la la pa\npa la la la pa\n pa la la la pa\npa pa pa pa pa\n",
        "pa pa pa pa pa\n pa se se se pa\npa se se se pa\n pa se se se pa\npa pa pa pa pa\n",
        "se se se pa pa\n se se se pa la\nse se pa pa la\n se se pa pa pa\nse pa pa pa pa\n",
    ] {
        assert!(bars_of(laid_out(text, 3)).is_empty(), "{text}");
    }
}

#[test]
fn the_start_maps_get_one_or_two_bars_in_the_mouth_of_their_river_by_seed() {
    // What the rule gives for each of them is two (95 to 175 m wide and 1.4 m deep is a mode of 1.7
    // to 3.1; four of the 20 by 16 maps have mouths under 100 m and get one). What is laid is two
    // where the water above the mouth has room for two bars with 8 m of water round each (abreast
    // or one behind the other), and one where it has not: three of the 36 start maps get fewer than
    // the rule.
    for (size, wanted) in [
        ((20, 16), [1, 2, 2, 1, 1, 1, 2, 2, 2, 2, 1, 1]),
        ((44, 36), [2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2]),
    ] {
        let counts: Vec<usize> = started_layouts()
            .iter()
            .filter(|started| (started.columns, started.rows) == size)
            .map(|started| bars_of(&started.layout).len())
            .collect();
        assert_eq!(counts, wanted, "{size:?}");
    }
    let counts: Vec<usize> = starts().map(|(_, layout)| bars_of(layout).len()).collect();
    assert_eq!(counts, [2, 2, 2, 2, 2, 2, 2, 2, 2, 1, 2, 2], "{counts:?}");
    for (seed, layout) in starts() {
        for bar in bars_of(layout) {
            // In the mouth and just above it: the lake's side of the mouth's border, at the
            // nearest 14 m from it and not farther than a bar's length behind another.
            let from_mouth = bar
                .line
                .iter()
                .map(|point| point.distance_to_line(&mouths(layout)[0].line, false))
                .fold(f64::INFINITY, f64::min);
            assert!(
                (13.0..250.0).contains(&from_mouth),
                "seed {seed}: the downstream tip is {from_mouth} m from the mouth"
            );
        }
    }
}

#[test]
fn a_bar_is_long_and_narrow_and_rounder_upstream() {
    for (seed, layout) in starts() {
        let mouth = mouths(layout)[0];
        let into_sea = {
            // The sea's side is the side of the mouth where the ground is sea.
            let middle = (mouth.line[0] + *mouth.line.last().unwrap()) * 0.5;
            let along = (*mouth.line.last().unwrap() - mouth.line[0]) * (1.0 / width_of(mouth));
            let normal = Point::new(-along.y, along.x);
            if layout.surface.ground(middle + normal * 20.0) == Some(TileKind::Sea) {
                normal
            } else {
                normal * -1.0
            }
        };
        for bar in bars_of(layout) {
            // Long: the extent along the flow against the widest across it. The flow is taken as
            // the direction from the nose to the tip, the two farthest points of the ring.
            let ring = &bar.line;
            let mut farthest = (0.0, ring[0], ring[0]);
            for one in ring {
                for other in ring {
                    if one.distance(*other) > farthest.0 {
                        farthest = (one.distance(*other), *one, *other);
                    }
                }
            }
            let (length, one, other) = farthest;
            let along = (other - one) * (1.0 / length);
            let across = Point::new(-along.y, along.x);
            let widest = ring
                .iter()
                .map(|point| (*point - one).x * across.x + (*point - one).y * across.y)
                .fold((f64::INFINITY, f64::NEG_INFINITY), |(low, high), value| {
                    (low.min(value), high.max(value))
                });
            let width = widest.1 - widest.0;
            let ratio = length / width;
            assert!(
                (3.5..10.0).contains(&ratio),
                "seed {seed}: {length} m long and {width} m across, {ratio} times"
            );
            // The tip, where it is drawn out, is the end that is the nearer the sea.
            let tip_side = |end: Point| (end - one).x * into_sea.x + (end - one).y * into_sea.y;
            let (tip, nose) = if tip_side(other) > 0.0 {
                (other, one)
            } else {
                (one, other)
            };
            // The bar is thinner a tenth of its length from the tip than a tenth from the nose.
            let breadth_near = |end: Point, toward: Point| {
                let at = end + (toward - end) * 0.1;
                let slice: Vec<f64> = ring
                    .iter()
                    .filter(|point| {
                        let along_by = ((**point - end).x * (toward - end).x
                            + (**point - end).y * (toward - end).y)
                            / length;
                        (along_by - 0.1 * length).abs() < 2.0
                    })
                    .map(|point| (*point - at).x * across.x + (*point - at).y * across.y)
                    .collect();
                slice.iter().cloned().fold(f64::NEG_INFINITY, f64::max)
                    - slice.iter().cloned().fold(f64::INFINITY, f64::min)
            };
            assert!(
                breadth_near(tip, nose) < breadth_near(nose, tip),
                "seed {seed}: {} against {}",
                breadth_near(tip, nose),
                breadth_near(nose, tip)
            );
        }
    }
}

#[test]
fn every_bar_has_water_all_round_it_with_a_channel_of_8_m_on_each_side() {
    let mut bars = 0;
    for started in started_layouts() {
        let layout = &started.layout;
        let shores = shores_of(layout);
        let lines: Vec<_> = layout
            .lines
            .iter()
            .filter(|line| line.family.is_water())
            .collect();
        let all = bars_of(layout);
        for (index, bar) in all.iter().enumerate() {
            bars += 1;
            let label = format!("{}x{} seed {}", started.columns, started.rows, started.seed);
            for point in &bar.line {
                let to_shore = shores
                    .iter()
                    .map(|chain| point.distance_to_line(&chain.line, chain.closed))
                    .fold(f64::INFINITY, f64::min);
                assert!(
                    to_shore >= MIN_CHANNEL - 1e-6,
                    "{label}: {to_shore} m to the shore"
                );
                for (other_index, other) in all.iter().enumerate() {
                    if other_index != index {
                        let to_bar = point.distance_to_line(&other.line, true);
                        assert!(to_bar >= MIN_CHANNEL - 1e-6, "{label}: {to_bar} m to a bar");
                    }
                }
                for line in &lines {
                    let to_line = point.distance_to_line(&line.points, line.closed);
                    assert!(
                        to_line >= line.width / 2.0 + MIN_CHANNEL - 1e-6,
                        "{label}: {to_line} m to a line of water"
                    );
                }
            }
            // Every metre of the way round, 1.5, 4 and 7 m out from the bar is water of the lake.
            for (index, from) in bar.line.iter().enumerate() {
                let to = bar.line[(index + 1) % bar.line.len()];
                let length = from.distance(to);
                let outward = Point::new(to.y - from.y, from.x - to.x) * (1.0 / length);
                for step in 0..length.ceil() as usize {
                    let point = *from + (to - *from) * (step as f64 / length.ceil());
                    for out in [1.5, 4.0, 7.0] {
                        let there = point + outward * out;
                        assert_eq!(
                            layout.surface.ground(there),
                            Some(TileKind::Lake),
                            "{label}: {out} m out from {point:?}"
                        );
                        assert!(
                            layout.surface.height(there).unwrap() < 0.0,
                            "{label}: dry {out} m out from {point:?}"
                        );
                    }
                }
            }
        }
    }
    assert!(bars > 30, "{bars} bars");
}

#[test]
fn a_bar_is_sand_a_few_decimetres_over_the_water_and_the_water_round_it_is_shallow() {
    for (seed, layout) in starts() {
        for bar in bars_of(layout) {
            // The crest: the farthest inside the bar. 0.3 m over the water, and nowhere higher.
            let mut crest: f64 = 0.0;
            let mut samples = 0;
            let (low, high) = bar.line.iter().fold(
                (
                    Point::new(f64::INFINITY, f64::INFINITY),
                    Point::new(f64::NEG_INFINITY, f64::NEG_INFINITY),
                ),
                |(low, high), point| {
                    (
                        Point::new(low.x.min(point.x), low.y.min(point.y)),
                        Point::new(high.x.max(point.x), high.y.max(point.y)),
                    )
                },
            );
            let mut north = low.y;
            while north <= high.y {
                let mut east = low.x;
                while east <= high.x {
                    let point = Point::new(east, north);
                    if point.inside(std::slice::from_ref(&bar.line)) {
                        let height = layout.surface.height(point).unwrap();
                        assert!(
                            (0.0..=0.3 + 1e-9).contains(&height),
                            "seed {seed}: {height} m"
                        );
                        crest = crest.max(height);
                        samples += 1;
                    }
                    east += 1.0;
                }
                north += 1.0;
            }
            assert!(samples > 100, "seed {seed}: {samples}");
            assert!(
                (crest - 0.3).abs() < 1e-3,
                "seed {seed}: the crest is {crest} m"
            );
            // The shallows: at 1 m out the water is a few decimetres deep at the most, and at 4 m out
            // no deeper than the deepest bed (the lake's is 1.5 m, 0.2 m for each metre; a line of
            // water that arrives deepens it a little, so the slope is not exactly the bed's).
            for (index, from) in bar.line.iter().enumerate() {
                let to = bar.line[(index + 1) % bar.line.len()];
                let length = from.distance(to);
                let outward = Point::new(to.y - from.y, from.x - to.x) * (1.0 / length);
                let middle = (*from + to) * 0.5;
                let depth_at = |out: f64| -layout.surface.height(middle + outward * out).unwrap();
                assert!(
                    depth_at(1.0) > 0.0 && depth_at(1.0) < 0.3,
                    "seed {seed}: {}",
                    depth_at(1.0)
                );
                assert!(depth_at(4.0) < 1.5, "seed {seed}: {}", depth_at(4.0));
            }
        }
    }
}

#[test]
fn the_water_does_not_flow_through_a_bar_and_a_section_across_the_bars_carries_what_the_mouth_does()
{
    let (mut sections, mut still) = (0, 0);
    for (seed, layout) in starts() {
        let mouth = mouths(layout)[0];
        // What goes out to sea through the mouth's border: speed along its normal into the sea,
        // times depth, over each quarter metre of it.
        let first = mouth.line[0];
        let last = *mouth.line.last().unwrap();
        let along = (last - first) * (1.0 / first.distance(last));
        let mut into_sea = Point::new(-along.y, along.x);
        let middle = (first + last) * 0.5;
        if layout.surface.ground(middle + into_sea * 20.0) != Some(TileKind::Sea) {
            into_sea = into_sea * -1.0;
        }
        let through = |line: &[Point], normal: Point| {
            let mut total = 0.0;
            for pair in line.windows(2) {
                let length = pair[0].distance(pair[1]);
                let steps = (length / 0.25).ceil() as usize;
                for step in 0..steps {
                    let point =
                        pair[0] + (pair[1] - pair[0]) * ((step as f64 + 0.5) / steps as f64);
                    if layout.surface.ground(point) == Some(TileKind::Lake) {
                        let speed = layout.lakes.velocity(point);
                        let depth = -layout.surface.height(point).unwrap().min(0.0);
                        total += (speed[0] * normal.x + speed[1] * normal.y)
                            * depth
                            * (length / steps as f64);
                    }
                }
            }
            total
        };
        // 3 m inside the lake, where the ground is the lake's and not on the border itself.
        let inside: Vec<Point> = mouth
            .line
            .iter()
            .map(|point| *point - into_sea * 3.0)
            .collect();
        let at_the_mouth = through(&inside, into_sea);
        assert!(
            at_the_mouth > 20.0,
            "seed {seed}: {at_the_mouth} m3/s out to sea"
        );
        for bar in bars_of(layout) {
            // No water goes through the sand: 5 m in from its shore (more than a cell of the
            // grid, which is 4 m, so that the reading does not reach the water beside it) the
            // field is still.
            let (mut inside, mut moving) = (0, 0);
            let (low, high) = bar.line.iter().fold(
                (
                    Point::new(f64::INFINITY, f64::INFINITY),
                    Point::new(f64::NEG_INFINITY, f64::NEG_INFINITY),
                ),
                |(low, high), point| {
                    (
                        Point::new(low.x.min(point.x), low.y.min(point.y)),
                        Point::new(high.x.max(point.x), high.y.max(point.y)),
                    )
                },
            );
            let mut north = low.y;
            while north <= high.y {
                let mut east = low.x;
                while east <= high.x {
                    let probe = Point::new(east, north);
                    if probe.inside(std::slice::from_ref(&bar.line))
                        && probe.distance_to_line(&bar.line, true) >= 5.0
                    {
                        inside += 1;
                        let speed = layout.lakes.velocity(probe);
                        if speed[0].hypot(speed[1]) > 1e-9 {
                            moving += 1;
                        }
                    }
                    east += 1.0;
                }
                north += 1.0;
            }
            assert!(moving == 0, "seed {seed}: {moving} of {inside}");
            still += inside;
            // A section across the lake through the middle of the bar, square to the flow (which is
            // the way along the bar), as far as the land on each side.
            let ring = &bar.line;
            let centre = ring
                .iter()
                .fold(Point::default(), |sum, other| sum + *other)
                * (1.0 / ring.len() as f64);
            let mut farthest = (0.0, ring[0], ring[0]);
            for one in ring {
                for other in ring {
                    if one.distance(*other) > farthest.0 {
                        farthest = (one.distance(*other), *one, *other);
                    }
                }
            }
            let flow = (farthest.2 - farthest.1) * (1.0 / farthest.0);
            // Towards the sea.
            let flow = if flow.x * into_sea.x + flow.y * into_sea.y >= 0.0 {
                flow
            } else {
                flow * -1.0
            };
            let across = Point::new(-flow.y, flow.x);
            let walk = |direction: f64| {
                let mut out = 0.0;
                while out < 400.0 {
                    let point = centre + across * (direction * (out + 0.25));
                    match layout.surface.ground(point) {
                        Some(TileKind::Lake) | Some(TileKind::Sand) => out += 0.25,
                        _ => break,
                    }
                }
                out
            };
            let (left, right) = (walk(-1.0), walk(1.0));
            let section = [centre - across * left, centre + across * right];
            let carried = through(&section, flow);
            // The worst of the start maps is 8.3 % (most are within 4 %): the mouth's own line is read
            // 3 m inside it, where the cells at the banks are coarse, and a section through a bar
            // is only as square to the flow as the bar is long. (It was 7.7 % until the water shaped
            // a channel through the mouth, `height/scour.rs`, whose sides are coarse for the cells.)
            assert!(
                (carried - at_the_mouth).abs() / at_the_mouth < 0.11,
                "seed {seed}: {carried} m3/s across the bars against {at_the_mouth} at the mouth"
            );
            sections += 1;
        }
    }
    assert!(
        sections >= 10 && still > 200,
        "{sections} sections, {still} samples of still sand"
    );
}

#[test]
fn an_edit_of_a_tile_far_from_the_mouth_leaves_the_bars_where_they_are() {
    use crate::api::TileMap;
    use crate::Place;
    let started = started_layouts()
        .iter()
        .find(|started| (started.columns, started.rows, started.seed) == (30, 26, 3))
        .unwrap();
    let before: Vec<Vec<Point>> = bars_of(&started.layout)
        .iter()
        .map(|bar| bar.line.clone())
        .collect();
    assert_eq!(before.len(), 2);
    let mouth = mouths(&started.layout)[0];
    let edit = |map: TileMap| Layout::new(&map, 3);
    // The tiles of the map's far corner from the mouth (the river comes in at the other side).
    for place in [Place::new(1, 1), Place::new(3, 25)] {
        let edited = edit(started.map.painted(place, TileKind::Wood));
        let after: Vec<Vec<Point>> = bars_of(&edited)
            .iter()
            .map(|bar| bar.line.clone())
            .collect();
        assert_eq!(
            after, before,
            "{place:?}, the mouth is at {:?}",
            mouth.line[0]
        );
    }
}

#[test]
fn a_bar_is_drawn_as_sand_with_the_edge_of_a_beach_and_no_plant_stands_on_it() {
    for (seed, layout) in starts().take(4) {
        let pieces = layout.pieces();
        for bar in bars_of(layout) {
            let centre = bar
                .line
                .iter()
                .fold(Point::default(), |sum, other| sum + *other)
                * (1.0 / bar.line.len() as f64);
            assert!(centre.inside(std::slice::from_ref(&bar.line)) || bar.line.len() > 3);
            // The beach's edge is in the piece's drawing, so a bar is covered by the fingerprint.
            let piece = crate::piece::Piece::at(bar.line[0].x, bar.line[0].y);
            let svg = pieces.svg(piece).expect("a piece with a bar has a drawing");
            assert!(svg.contains("#f3ead0"), "seed {seed}: no beach edge");
            assert!(svg.contains("pattern-sand"), "seed {seed}: no sand fill");
            // No reed or tree on the sand.
            for reed in &layout.reeds {
                assert!(
                    !reed.inside(std::slice::from_ref(&bar.line)),
                    "seed {seed}: a reed on a bar"
                );
            }
            for tree in &layout.trees {
                assert!(
                    !tree.point.inside(std::slice::from_ref(&bar.line)),
                    "seed {seed}: a tree on a bar"
                );
            }
        }
    }
}
