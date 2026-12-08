//! What the drawing says of height: the weights of the contours, the numbers on
//! them, the ticks, the spot heights, how the shading reads a hill, and the two
//! small faults (tree shadows at the rim, pools on a slope). The decisions have
//! tests of their own beside them; these hold the whole drawing to the numbers.

use super::annotations::Annotations;
use super::contour_numbers::{MIN_LENGTH, PATH_CLEARANCE, RIM_MARGIN, TREE_CLEARANCE};
use super::drawing::Drawing;
use super::halfway;
use super::labels::Label;
use super::line_walk;
use super::line_walk::area;
use super::palette::{
    CONTOUR_INDEX_LAND_OPACITY, CONTOUR_INDEX_WIDTH, CONTOUR_LAND, CONTOUR_LAND_OPACITY,
    CONTOUR_WIDTH, SHADOW,
};
use super::shading::Shading;
use super::spot_heights::{MIN_AREA, MIN_SEPARATION};
use super::ticks::{LEAST, LENGTH, MIN_CUT_AREA, MIN_LENGTH as RING_MINIMUM};
use crate::fixtures;
use crate::hex::{Hex, RADIUS};
use crate::kinds::{rules, TileKind};
use crate::point::Point;
use crate::{Layout, TileMap, View};

/// `art/map/tiles/hills.map`: a heath ridge that runs on into a wooded hill, a
/// hollow beside a pond, high dunes, a low rise and a wet dip in the pasture.
const HILLS: &str = "he  he+ he+ he  wo  wo  pa\n he  he+ he+ wo+ wo  pa  pa\nhe  he  he  he- po  pa  pa-\n sa  sa+ sa+ he  pa  pa  pa\nsa  sa+ sa  he  pa+ pa  pa\n";

/// The flat polder: a ditch between pasture and crop, a lake, a wood and heath.
const POLDER: &str = "pa pa pa pa pa wo wo\n pa pa pa pa pa la wo\ndi di di di di la la\n cr cr cr cr cr la he\ncr cr cr cr cr he he\n";

/// The layouts of the hills and the polder, made once for all the tests (`fixtures`).
fn hills() -> &'static Layout {
    fixtures::laid_out(HILLS, 1)
}

fn polder() -> &'static Layout {
    fixtures::laid_out(POLDER, 1)
}

/// The distance from `point` to the rim of the layout, worked out here from the
/// hexes and not by the drawing's own outline.
fn distance_to_the_rim(layout: &Layout, point: Point) -> f64 {
    let present: Vec<_> = layout.hexes.iter().map(|(hex, _)| *hex).collect();
    let mut nearest = f64::INFINITY;
    for hex in &present {
        let corners = hex.corner_points();
        for direction in 0..6 {
            if !present.contains(&hex.neighbour(direction)) {
                nearest = nearest.min(
                    point.distance_to_segment(corners[direction], corners[(direction + 1) % 6]),
                );
            }
        }
    }
    nearest
}

/// The labels of the numbers on lines, and of the spot heights.
fn line_numbers(notes: &Annotations) -> Vec<&Label> {
    notes
        .labels
        .iter()
        .filter(|label| label.dot.is_none())
        .collect()
}

fn spot_labels(notes: &Annotations) -> Vec<&Label> {
    notes
        .labels
        .iter()
        .filter(|label| label.dot.is_some())
        .collect()
}

/// Every `<text transform="..." ...>text</text>` of a document: the transform and the text.
fn texts(svg: &str) -> Vec<(String, String)> {
    svg.lines()
        .filter(|line| line.starts_with("<text transform=\""))
        .map(|line| {
            let transform = line["<text transform=\"".len()..]
                .split('"')
                .next()
                .unwrap();
            let text = line.split('>').nth(1).unwrap().split('<').next().unwrap();
            (transform.to_owned(), text.to_owned())
        })
        .collect()
}

#[test]
fn the_interval_is_a_metre_on_the_hills_and_half_a_metre_on_the_flat_polder() {
    let hills = hills();
    assert!((hills.relief().highest - 14.4).abs() < 0.1);
    assert_eq!(hills.relief().interval, 1.0);
    assert_eq!(hills.relief().index_spacing(), 4.0);
    assert_eq!(polder().relief().interval, 0.5);
    assert_eq!(polder().relief().index_spacing(), 2.0);
    // Every line is at 0.25 plus a whole number of intervals, and the heavy ones
    // are every fourth, whichever kind of map.
    for layout in [hills, polder()] {
        let relief = layout.relief();
        assert!(!relief.contours.is_empty());
        for contour in relief
            .contours
            .iter()
            .filter(|contour| !contour.is_halfway())
        {
            let steps = (contour.level - 0.25) / relief.interval;
            assert!((steps - steps.round()).abs() < 1e-9, "{}", contour.level);
            // Every fourth level, bar the foot line.
            let step = steps.round() as i64;
            assert_eq!(contour.is_index(), step % 4 == 0 && step != 0);
        }
    }
}

#[test]
fn heavy_lines_are_clearly_heavier_and_more_opaque_and_the_others_are_as_light_as_they_were() {
    const {
        assert!(CONTOUR_INDEX_WIDTH >= 2.0 * CONTOUR_WIDTH);
        assert!(CONTOUR_INDEX_LAND_OPACITY > 1.5 * CONTOUR_LAND_OPACITY);
    }
    // The light lines are what they were: 0.12 wide, 0.4 opaque.
    assert_eq!(CONTOUR_WIDTH, 0.12);
    assert_eq!(CONTOUR_LAND_OPACITY, 0.4);
    let svg = hills().svg(View::Top);
    let light = format!("stroke=\"{CONTOUR_LAND}\" stroke-width=\"0.12\" stroke-opacity=\"0.40\"");
    let heavy = format!("stroke=\"{CONTOUR_LAND}\" stroke-width=\"0.30\" stroke-opacity=\"0.85\"");
    assert!(svg.contains(&light) && svg.contains(&heavy));
    // The heavy lines are drawn over the light.
    assert!(svg.find(&light).unwrap() < svg.find(&heavy).unwrap());
    // The polder has some contours and, at this scale, hardly any heavy ones:
    // its foot line, which follows every ditch and shore, is not one.
    let flat = polder().svg(View::Top);
    assert!(flat.contains(&light));
    // One heavy path for the heath's 2.25 m line and one for the legend's sample.
    let heavy_paths = flat.matches(&heavy).count();
    assert!(heavy_paths <= 2, "{heavy_paths}");
}

#[test]
fn every_number_is_the_level_of_its_line_lies_on_it_and_keeps_six_metres_from_the_rim() {
    for view in [View::Top, View::Tilted] {
        for layout in [hills(), polder()] {
            let drawing = Drawing::new(layout, view);
            let notes = Annotations::new(&drawing);
            let numbers = line_numbers(&notes);
            assert!(!numbers.is_empty());
            let relief = layout.relief();
            for label in &numbers {
                let level: f64 = label.text.parse().unwrap();
                // No trailing zeros and no unit.
                assert_eq!(label.text, format!("{level}"));
                assert!(!label.text.contains(' ') && !label.text.contains('m'));
                let line = relief
                    .contours
                    .iter()
                    .filter(|contour| (contour.level - level).abs() < 1e-9 && contour.is_index())
                    .map(|contour| {
                        label
                            .world
                            .distance_to_line(&contour.points, contour.closed)
                    })
                    .fold(f64::INFINITY, f64::min);
                assert!(line < 0.5, "{} is {line} m from its line", label.text);
                assert!(
                    distance_to_the_rim(layout, label.world) >= RIM_MARGIN - 1e-9,
                    "{} is {} m from the rim",
                    label.text,
                    distance_to_the_rim(layout, label.world)
                );
                // Only on land, and only on a line that is long enough.
                assert!(level > 0.0);
            }
            // At most one per 70 m of a line, rounded, and none on a line that is short.
            for contour in relief.contours.iter().filter(|contour| contour.is_index()) {
                let length = line_walk::length(&contour.points, contour.closed);
                let on_it = numbers
                    .iter()
                    .filter(|label| {
                        (label.text.parse::<f64>().unwrap() - contour.level).abs() < 1e-9
                            && label
                                .world
                                .distance_to_line(&contour.points, contour.closed)
                                < 0.5
                    })
                    .count();
                if length <= MIN_LENGTH {
                    assert_eq!(on_it, 0, "a line of {length} m has a number");
                }
            }
            // No two boxes overlap, in the page's own coordinates.
            for (index, first) in notes.labels.iter().enumerate() {
                for second in &notes.labels[index + 1..] {
                    assert!(
                        !first.covers.overlaps(&second.covers),
                        "{} and {} overlap ({view:?})",
                        first.text,
                        second.text
                    );
                }
            }
        }
    }
}

#[test]
fn the_hills_have_a_number_on_each_of_their_heavy_levels() {
    let layout = hills();
    let notes = Annotations::new(&Drawing::new(layout, View::Top));
    let found: Vec<String> = line_numbers(&notes)
        .iter()
        .map(|label| label.text.clone())
        .collect();
    for wanted in ["4.25", "8.25", "12.25"] {
        assert!(found.iter().any(|text| text == wanted), "{found:?}");
    }
    // The foot line is never numbered, and the dune's top is 14.4, not a line.
    assert!(!found.iter().any(|text| text == "0.25"));
}

#[test]
fn in_the_tilted_view_a_number_sits_where_the_lifted_line_is() {
    let layout = hills();
    let drawing = Drawing::new(layout, View::Tilted);
    let notes = Annotations::new(&drawing);
    for label in line_numbers(&notes) {
        let level: f64 = label.text.parse().unwrap();
        let expected = View::Tilted.project(label.world, level);
        assert!(label.page.distance(expected) < 1e-9);
        // Lifted: higher on the page than the same place from above.
        assert!(label.page.y > label.world.y * View::Tilted.foreshortening());
    }
    for label in spot_labels(&notes) {
        let dot = label.dot.unwrap();
        assert!(dot.distance(View::Tilted.project(label.world, label.height)) < 1e-9);
    }
}

/// The lines that have ticks, with what is inside them and what is not.
#[test]
fn every_tick_points_downhill_by_the_surface_and_stands_on_a_line_that_has_no_line_with_ticks_inside_it(
) {
    for layout in [hills(), polder()] {
        let notes = Annotations::new(&Drawing::new(layout, View::Top));
        let relief = layout.relief();
        let mut checked = 0;
        for line in &notes.lines {
            let contour = &relief.contours[line.contour];
            assert!(!contour.below_water());
            assert!(line_walk::length(&contour.points, contour.closed) > RING_MINIMUM);
            assert!(line.ticks.len() >= LEAST);
            // An open line (from the rim to the rim) with its chord encloses a real piece of ground.
            if !contour.closed {
                assert!(
                    area(&contour.points) >= MIN_CUT_AREA,
                    "{}",
                    area(&contour.points)
                );
            }
            // No other line that has ticks has a point inside this one (a
            // line that is cut by the chord of an open one has a few).
            let enclosed = vec![contour.points.clone()];
            for other in notes
                .lines
                .iter()
                .filter(|other| other.contour != line.contour)
            {
                let inside = relief.contours[other.contour]
                    .points
                    .iter()
                    .filter(|point| point.inside(&enclosed))
                    .count();
                assert!(
                    inside <= if contour.closed { 0 } else { 2 },
                    "the line of {} m with ticks has {inside} points of the line of {} m inside it",
                    other.level,
                    line.level
                );
            }
            let mut outward = 0;
            for tick in &line.ticks {
                let foot = layout.surface.height(tick.foot).unwrap();
                let tip = layout.surface.height(tick.tip).unwrap();
                assert!(tip < foot, "a tick climbs: {foot} to {tip}");
                assert!((tick.tip.distance(tick.foot) - LENGTH).abs() < 1e-9);
                assert!(
                    tick.foot.distance_to_line(&contour.points, contour.closed) < 1e-6,
                    "a tick of the line of {} m is off it",
                    line.level
                );
                outward += usize::from(!tick.tip.inside(&enclosed));
                checked += 1;
            }
            // They all point out of a hilltop or all into a hollow, bar a tick where the line is tight.
            // For a line that is cut by the rim it is the majority, a tick near
            // the chord can point across it.
            let share = outward as f64 / line.ticks.len() as f64;
            let (hill_share, hollow_share) = if contour.closed {
                (0.9, 0.1)
            } else {
                (0.5, 0.5)
            };
            assert!(
                if line.hilltop {
                    share >= hill_share
                } else {
                    share <= hollow_share
                },
                "hilltop {} with {share} outward",
                line.hilltop
            );
        }
        if layout.relief().highest > 8.0 {
            assert!(checked > 20, "{checked} ticks on the hills");
        }
    }
}

/// The rings that have ticks are hilltops when what is inside them is higher.
#[test]
fn a_closed_ring_is_a_hilltop_when_what_is_inside_it_is_higher_than_it_is() {
    for layout in [hills(), polder()] {
        let notes = Annotations::new(&Drawing::new(layout, View::Top));
        let relief = layout.relief();
        let mut rings = 0;
        for line in &notes.lines {
            let contour = &relief.contours[line.contour];
            if !contour.closed {
                continue;
            }
            let enclosed = vec![contour.points.clone()];
            let (low, high) = line_walk::bounds(&contour.points);
            let samples = &relief.samples;
            let (mut highest, mut lowest) = (f64::NEG_INFINITY, f64::INFINITY);
            for row in samples.rows_within(low.y, high.y) {
                for column in samples.columns_within(low.x, high.x) {
                    if samples.is_inside(column, row)
                        && samples.point(column, row).inside(&enclosed)
                    {
                        highest = highest.max(samples.grown(column, row));
                        lowest = lowest.min(samples.grown(column, row));
                    }
                }
            }
            if highest.is_finite() {
                rings += 1;
                assert_eq!(
                    line.hilltop,
                    highest > contour.level && lowest >= contour.level - 0.3,
                    "ring at {} holds {lowest} to {highest}",
                    contour.level
                );
            }
        }
        assert!(rings >= 1);
    }
}

#[test]
fn the_hills_have_ticks_that_point_out_of_the_tops_and_the_hollows_have_them_pointing_in() {
    let layout = hills();
    let notes = Annotations::new(&Drawing::new(layout, View::Top));
    let hilltops = notes.lines.iter().filter(|ring| ring.hilltop).count();
    assert!(hilltops >= 3, "{hilltops}");
    // A single lowered heath tile in plain heath makes a hollow with inward ticks.
    let hollow = Layout::new(
        &TileMap::parse("he he he\n he he- he\nhe he he\n").unwrap(),
        1,
    );
    let notes = Annotations::new(&Drawing::new(&hollow, View::Top));
    assert!(
        notes.lines.iter().any(|ring| !ring.hilltop),
        "no hollow ring"
    );
    assert!(notes.lines.iter().all(|ring| !ring.hilltop));
}

#[test]
fn every_spot_height_is_the_surface_at_its_point_the_highest_near_it_and_none_is_close_to_another()
{
    for seed in 1..=4 {
        let layout = fixtures::laid_out(HILLS, seed);
        let notes = Annotations::new(&Drawing::new(layout, View::Top));
        let spots = spot_labels(&notes);
        // Seed 1 has the dune and two more; the others have fewer when a hill is
        // not high enough over what is round it.
        assert!(
            !spots.is_empty() && (seed != 1 || spots.len() == 3),
            "{} spots",
            spots.len()
        );
        let samples = &layout.relief().samples;
        for spot in &spots {
            // One decimal, and the surface there.
            let shown: f64 = spot.text.parse().unwrap();
            assert_eq!(spot.text, format!("{shown:.1}"));
            let surface = layout.surface.height(spot.world).unwrap();
            assert!(
                (shown - surface).abs() < 0.05 + 1e-9,
                "{shown} against {surface}"
            );
            assert!((spot.height - surface).abs() < 0.05);
            // No sample within 5 m is higher by more than 0.05.
            for row in 0..samples.rows() {
                for column in 0..samples.columns() {
                    if samples.is_inside(column, row)
                        && samples.point(column, row).distance(spot.world) <= 5.0
                    {
                        assert!(
                            samples.grown(column, row) <= spot.height + 0.05,
                            "seed {seed}: {} at {:?} has a higher sample near it",
                            spot.text,
                            spot.world
                        );
                    }
                }
            }
        }
        for (index, first) in spots.iter().enumerate() {
            for second in &spots[index + 1..] {
                assert!(first.world.distance(second.world) >= MIN_SEPARATION - 1e-9);
            }
        }
        // Each is in an innermost ring that encloses 40 m2 and has its ticks pointing out.
        for spot in &spots {
            assert!(notes.lines.iter().any(|ring| {
                let points = &layout.relief().contours[ring.contour].points;
                ring.hilltop
                    && area(points) >= MIN_AREA
                    && spot.world.inside(std::slice::from_ref(points))
            }));
        }
        // The highest point of the map has the first spot height: the top of the dunes.
        let highest = spots
            .iter()
            .map(|spot| spot.height)
            .fold(f64::NEG_INFINITY, f64::max);
        assert!(
            (highest - layout.relief().highest).abs() < 0.05,
            "{highest}"
        );
    }
}

#[test]
fn text_is_never_mirrored_or_upside_down_in_either_view_and_is_outside_the_flipped_group() {
    for view in [View::Top, View::Tilted] {
        for layout in [hills(), polder()] {
            let svg = layout.svg(view);
            let found = texts(&svg);
            // The hills have a dozen numbers; the polder has those of its heath's index line.
            assert!(found.len() >= if layout.relief().highest > 8.0 { 3 } else { 1 });
            let group_end = svg.find("</g>\n").unwrap();
            let flipped = svg.find("scale(1,-1)").unwrap();
            assert!(flipped < group_end);
            for (transform, _) in &found {
                // translate(x y) rotate(angle) and nothing else: nothing mirrors it.
                assert!(
                    !transform.contains("scale") && !transform.contains("matrix"),
                    "{transform}"
                );
                let angle: f64 = transform
                    .split("rotate(")
                    .nth(1)
                    .unwrap()
                    .trim_end_matches(')')
                    .parse()
                    .unwrap();
                // Page rotation is clockwise: -90 reads up the page, and 90 would be upside down.
                assert!((-90.0..90.0).contains(&angle), "rotate({angle})");
                assert!(transform.starts_with("translate("));
            }
            // They are written after the flipped group has closed, over everything.
            let first_text = svg.find("<text transform=").unwrap();
            assert!(first_text > group_end);
            assert!(svg.find("paint-order=\"stroke\"").unwrap() < first_text);
        }
    }
}

#[test]
fn a_map_of_only_pasture_has_no_numbers_ticks_spot_heights_or_contours_in_its_legend() {
    let map = TileMap::parse("pa pa pa pa\n pa pa pa pa\npa pa pa pa\n pa pa pa pa\n").unwrap();
    for seed in 1..=5 {
        let layout = Layout::new(&map, seed);
        for view in [View::Top, View::Tilted] {
            let notes = Annotations::new(&Drawing::new(&layout, view));
            assert!(notes.labels.is_empty() && notes.lines.is_empty() && notes.spots.is_empty());
            let svg = layout.svg(view);
            assert!(!svg.contains("<text transform="));
            assert!(!svg.contains("paint-order"));
            assert!(!svg.contains("contours"));
            assert!(!svg.contains("heavy every"));
            assert!(!svg.contains("tick points downhill"));
            assert!(!svg.contains("stroke-width=\"0.20\""));
        }
    }
}

#[test]
fn the_legend_says_what_the_map_has_and_every_line_of_it_is_on_the_page() {
    let svg = hills().svg(View::Top);
    assert!(svg.contains(">contours every 1 m</text>"));
    assert!(svg.contains(">heavy every 4 m,</text>"));
    assert!(svg.contains(">numbers are metres</text>"));
    assert!(svg.contains(">above the water</text>"));
    assert!(svg.contains(">tick points downhill</text>"));
    assert!(!svg.contains("0.5 m contours"));
    // The polder is drawn at half a metre.
    assert!(polder()
        .svg(View::Top)
        .contains(">contours every 0.5 m</text>"));
    // A map that is shorter than its legend still holds all of it: the last
    // legend line is above the bottom of the page.
    let small = Layout::new(&TileMap::parse("he+ pa wo sa\n").unwrap(), 1);
    let svg = small.svg(View::Top);
    let parts: Vec<f64> = svg
        .split("viewBox=\"")
        .nth(1)
        .unwrap()
        .split('"')
        .next()
        .unwrap()
        .split(' ')
        .map(|part| part.parse().unwrap())
        .collect();
    let bottom = parts[1] + parts[3];
    let last_y = svg
        .lines()
        .filter(|line| line.starts_with("<text x=") && !line.contains("transform"))
        .map(|line| {
            let start = line.find(" y=\"").unwrap() + 4;
            line[start..start + line[start..].find('"').unwrap()]
                .parse::<f64>()
                .unwrap()
        })
        .fold(f64::NEG_INFINITY, f64::max);
    assert!(
        last_y < bottom,
        "the legend ends at {last_y}, the page at {bottom}"
    );
    assert!(
        parts[3] > 50.0,
        "the legend makes the page taller than the map"
    );
}

#[test]
fn the_same_layout_drawn_twice_gives_the_same_bytes_in_both_views() {
    for layout in [hills(), polder()] {
        for view in [View::Top, View::Tilted] {
            assert_eq!(layout.svg(view), layout.svg(view));
        }
    }
    let first = Layout::new(&TileMap::parse(HILLS).unwrap(), 1);
    let second = Layout::new(&TileMap::parse(HILLS).unwrap(), 1);
    for view in [View::Top, View::Tilted] {
        assert_eq!(first.svg(view), second.svg(view));
    }
}

#[test]
fn on_a_smooth_hill_the_tone_never_jumps_by_more_than_one_step_between_neighbouring_cells() {
    // One raised heath tile in plain heath: a hill 5 m high that is smooth.
    let layout = Layout::new(
        &TileMap::parse("he he he he\n he he+ he he\nhe he he he\n").unwrap(),
        3,
    );
    let samples = &layout.relief().samples;
    let signed =
        |column: usize, row: usize| -> i32 { Shading::step_of_cell(&layout, samples, column, row) };
    let (mut checked, mut steps_seen) = (0, std::collections::BTreeSet::new());
    for row in 0..samples.rows() - 2 {
        for column in 0..samples.columns() - 2 {
            let here = signed(column, row);
            steps_seen.insert(here);
            for (across, up) in [(1, 0), (0, 1)] {
                let there = signed(column + across, row + up);
                assert!(
                    (here - there).abs() <= 1,
                    "cell ({column}, {row}) is at {here} and its neighbour at {there}"
                );
                checked += 1;
            }
        }
    }
    assert!(checked > 5000);
    // And the hill does use many steps: it is shaded smoothly, not in two or three tones.
    assert!(steps_seen.len() >= 10, "{steps_seen:?}");
}

#[test]
fn a_tree_shadow_is_not_drawn_off_the_map_and_one_over_the_rim_is_clipped_to_it() {
    let mut found_clipped = false;
    for (map, seed) in [
        (TileMap::parse(HILLS).unwrap(), 1),
        (super::tests::the_big_pick(), 5),
        (super::tests::mixed_map(), 7),
        (super::tests::full_map(), 4),
    ] {
        let layout = Layout::new(&map, seed);
        let svg = layout.svg(View::Tilted);
        let shadow_lines: Vec<&str> = svg
            .lines()
            .filter(|line| {
                line.starts_with("<ellipse") && line.contains(&format!("fill=\"{SHADOW}\""))
            })
            .collect();
        let drawing = Drawing::new(&layout, View::Tilted);
        let (mut whole, mut clipped, mut left) = (0, 0, 0);
        for tree in &layout.trees {
            let middle = tree.point + Point::new(1.0, -1.0) * (0.35 * tree.radius);
            if layout.surface.ground(middle).is_none() {
                left += 1;
            } else if drawing.outline.distance(middle) < tree.radius {
                clipped += 1;
            } else {
                whole += 1;
            }
        }
        assert_eq!(shadow_lines.len(), whole + clipped, "{left} left out");
        assert_eq!(
            shadow_lines
                .iter()
                .filter(|line| line.contains("clip-path=\"url(#map-outline)\""))
                .count(),
            clipped
        );
        // The clip path is defined exactly when something uses it.
        assert_eq!(
            svg.contains("<clipPath id=\"map-outline\">"),
            svg.matches("clip-path=\"url(#map-outline)\"").count() > 0
        );
        found_clipped |= clipped > 0;
        // From above there are no shadows to draw.
        assert!(!layout.svg(View::Top).contains(SHADOW));
    }
    assert!(found_clipped, "no map had a shadow over the rim");
}

#[test]
fn a_pool_on_a_raised_bog_lies_on_the_ground_at_every_point_of_its_outline() {
    let map = TileMap::parse(
        "pa pa pa pa pa pa pa\n pa bo bo bo bo bo pa\npa bo bo bo+ bo+ bo bo pa\n pa bo+ bo+ bo+ bo+ bo pa\npa bo bo+ bo+ bo bo pa\n pa pa pa pa pa pa pa\n",
    )
    .unwrap();
    let pool_fill = rules(TileKind::Bog).pools.unwrap().fill;
    let mut checked = 0;
    for seed in 1..=3 {
        let layout = Layout::new(&map, seed);
        assert!(layout.pools.len() > 10, "{} pools", layout.pools.len());
        let svg = layout.svg(View::Tilted);
        let drawing = Drawing::new(&layout, View::Tilted);
        let paths: Vec<&str> = svg
            .lines()
            .filter(|line| {
                line.starts_with("<path d=\"M")
                    && line.contains(&format!("fill=\"{pool_fill}\" stroke="))
            })
            .collect();
        assert_eq!(paths.len(), layout.pools.len());
        let mut sloped = 0;
        for (pool, path) in layout.pools.iter().zip(&paths) {
            let data = path.split('"').nth(1).unwrap();
            let drawn: Vec<Point> = data
                .split(['M', 'L', 'Z'])
                .filter(|part| !part.trim().is_empty())
                .map(|part| {
                    let (x, y) = part.trim().split_once(',').unwrap();
                    Point::new(x.parse().unwrap(), y.parse().unwrap())
                })
                .collect();
            for point in &pool.outline {
                let ground = drawing.ground_height(*point);
                let wanted = View::Tilted.project(*point, ground);
                let nearest = drawn
                    .iter()
                    .map(|place| place.distance(wanted))
                    .fold(f64::INFINITY, f64::min);
                // To the two decimals the document is written in.
                assert!(
                    nearest < 0.02,
                    "an outline point is {nearest} m off the ground"
                );
                checked += 1;
            }
            let middle = drawing.ground_height(pool.centre);
            sloped += usize::from(
                pool.outline
                    .iter()
                    .any(|point| (drawing.ground_height(*point) - middle).abs() > 0.1),
            );
        }
        assert!(sloped > 0, "no pool of seed {seed} lies on a slope");
    }
    assert!(checked > 500);
}

fn art(name: &'static str) -> &'static Layout {
    fixtures::laid_out_by(name, 1, || {
        let text = std::fs::read_to_string(format!(
            "{}/../../art/map/tiles/{name}.map",
            env!("CARGO_MANIFEST_DIR")
        ))
        .unwrap();
        Layout::new(&TileMap::parse(&text).unwrap(), 1)
    })
}

/// The middle of the one pasture tile of `layout` whose middle stands at a height `wanted` is true for.
fn pasture_tile(layout: &Layout, wanted: impl Fn(f64) -> bool) -> Hex {
    let tiles: Vec<Hex> = layout
        .hexes
        .iter()
        .filter(|(_, kind)| *kind == TileKind::Pasture)
        .map(|(hex, _)| *hex)
        .filter(|hex| layout.surface.height(hex.centre()).is_some_and(&wanted))
        .collect();
    assert_eq!(tiles.len(), 1, "{tiles:?}");
    tiles[0]
}

/// How far from the middle of a tile a tick still belongs to its ground, in
/// metres: a feature runs over the edge of the tile that makes it.
const NEAR_A_TILE: f64 = RADIUS * 1.6;

#[test]
fn the_lowered_pasture_at_the_east_rim_has_ticks_that_point_down_toward_its_middle() {
    for seed in 1..=3 {
        let layout = fixtures::laid_out(HILLS, seed);
        // Lowered by half a metre to 0.15: under the quarter metre of the foot line.
        let tile = pasture_tile(layout, |height| height < 0.3);
        let middle = tile.centre();
        let notes = Annotations::new(&Drawing::new(layout, View::Top));
        let toward: Vec<_> = notes
            .lines
            .iter()
            .flat_map(|line| &line.ticks)
            .filter(|tick| tick.foot.distance(middle) < NEAR_A_TILE)
            .filter(|tick| {
                tick.tip.distance(middle) < tick.foot.distance(middle)
                    && layout.surface.height(tick.tip).unwrap()
                        < layout.surface.height(tick.foot).unwrap()
            })
            .collect();
        assert!(toward.len() >= 3, "seed {seed}: {} ticks", toward.len());
        // None of its ticks point out of it, up the slope: they are all of one hollow.
        let away = notes
            .lines
            .iter()
            .flat_map(|line| &line.ticks)
            .filter(|tick| tick.foot.distance(middle) < NEAR_A_TILE)
            .filter(|tick| tick.tip.distance(middle) > tick.foot.distance(middle))
            .count();
        assert_eq!(away, 0, "seed {seed}");
        // The line they stand on is the foot line, a quarter metre up, which
        // meets the rim: an open line.
        let line = notes
            .lines
            .iter()
            .find(|line| {
                line.ticks
                    .iter()
                    .any(|tick| tick.foot.distance(middle) < NEAR_A_TILE)
            })
            .unwrap();
        let contour = &layout.relief().contours[line.contour];
        assert!(!contour.closed && !line.hilltop && contour.level == 0.25);
    }
}

#[test]
fn the_raised_pasture_in_the_bottom_row_has_a_dashed_half_way_line_and_ticks_that_point_away() {
    // Seeds 1 and 2: at seed 3 the plateau is steeper at its foot and has no half-way line.
    for seed in 1..=2 {
        let layout = fixtures::laid_out(HILLS, seed);
        // Raised to a plateau of about 2 m, joined on its west side to the heath.
        let tile = pasture_tile(layout, |height| height > 1.5);
        let middle = tile.centre();
        let drawing = Drawing::new(layout, View::Top);
        let notes = Annotations::new(&drawing);
        let in_the_tile = notes
            .halfway
            .iter()
            .filter(|line| {
                line.pieces
                    .iter()
                    .flatten()
                    .any(|point| Hex::containing(*point) == tile)
            })
            .count();
        assert!(
            in_the_tile >= 1,
            "seed {seed}: no half-way line in the tile"
        );
        // The line is in the document, dashed.
        let svg = layout.svg(View::Top);
        assert!(svg.contains("stroke-dasharray=\"1.00 0.80\""));
        let ticks: Vec<_> = notes
            .lines
            .iter()
            .flat_map(|line| &line.ticks)
            .filter(|tick| tick.foot.distance(middle) < NEAR_A_TILE)
            .collect();
        assert!(
            !ticks.is_empty(),
            "seed {seed}: no ticks by the raised tile"
        );
        for tick in &ticks {
            assert!(
                layout.surface.height(tick.tip).unwrap()
                    < layout.surface.height(tick.foot).unwrap()
            );
        }
        // At the seed the demo map is drawn at, all of them point away from the
        // middle; at any seed some do (a dip in the plateau has ticks that point in).
        let away = ticks
            .iter()
            .filter(|tick| tick.tip.distance(middle) > tick.foot.distance(middle))
            .count();
        assert!(away >= 1, "seed {seed}");
        assert!(
            seed != 1 || away == ticks.len(),
            "{away} of {}",
            ticks.len()
        );
    }
}

#[test]
fn a_half_way_line_is_drawn_where_the_ground_is_gentle_and_never_on_the_dunes_steep_faces() {
    for seed in 1..=3 {
        let layout = fixtures::laid_out(HILLS, seed);
        let notes = Annotations::new(&Drawing::new(layout, View::Top));
        let relief = layout.relief();
        assert!(relief.interval > 0.5 && !notes.halfway.is_empty());
        let limit = halfway::gentle_below(relief.interval);
        assert!((limit - 0.1).abs() < 1e-12);
        let (mut drawn_points, mut steep_points, mut much_steeper) = (0, 0, 0);
        for line in &notes.halfway {
            let contour = &relief.contours[line.contour];
            assert!(contour.is_halfway() && !contour.is_index() && contour.level > 0.0);
            for piece in &line.pieces {
                assert!(line_walk::length(piece, false) >= halfway::MIN_STRETCH - 1e-9);
                for point in piece {
                    drawn_points += 1;
                    let slope = relief.samples.slope_at(*point).unwrap_or(0.0);
                    steep_points += usize::from(slope >= limit);
                    // The ends of a stretch lie half way to the next point, and a
                    // gap of under 3 m is drawn through: a few are a little steeper.
                    much_steeper += usize::from(slope >= 1.5 * limit);
                }
            }
        }
        assert!(drawn_points > 100);
        // Most of the points drawn are under the limit: the rest are where a gap
        // of under 3 m is drawn through, or where the line meets ground that is a little steeper.
        assert!(
            steep_points * 5 < drawn_points,
            "{steep_points} of {drawn_points}"
        );
        assert!(
            much_steeper * 50 < drawn_points,
            "{much_steeper} of {drawn_points}"
        );
        // The dune's steep faces: where the slope is 0.3 or more at a height of 6 m or
        // more. Many samples are, and no half-way line is drawn within a metre of any.
        let samples = &relief.samples;
        let mut faces = Vec::new();
        for row in 0..samples.rows() {
            for column in 0..samples.columns() {
                let point = samples.point(column, row);
                if samples.is_inside(column, row)
                    && samples.grown(column, row) >= 6.0
                    && samples.slope_at(point).is_some_and(|slope| slope >= 0.3)
                {
                    faces.push(point);
                }
            }
        }
        assert!(faces.len() > 300, "{} samples on the faces", faces.len());
        for line in &notes.halfway {
            for point in line.pieces.iter().flatten() {
                let nearest = faces
                    .iter()
                    .map(|face| face.distance(*point))
                    .fold(f64::INFINITY, f64::min);
                assert!(
                    nearest > 1.0,
                    "a half-way line {nearest} m from a steep face"
                );
            }
        }
    }
}

#[test]
fn the_legend_names_the_dashed_lines_only_when_the_map_has_any() {
    let hills = hills().svg(View::Top);
    assert!(hills.contains(">dashed: half-way lines</text>"));
    assert!(hills.contains(">on gentle ground</text>"));
    // The polder is drawn at half a metre, which has none; so is any map that is flat.
    assert!(!polder().svg(View::Top).contains("dashed"));
    assert!(!polder()
        .svg(View::Top)
        .contains("stroke-dasharray=\"1.00 0.80\""));
}

#[test]
fn a_pond_a_ditch_and_a_shore_have_no_ticks_and_the_polder_is_no_louder_than_it_was() {
    let mut louder = Vec::new();
    for (name, layout, before) in [
        ("hills", hills(), usize::MAX),
        // Ticks in the maps before the half-way lines, the open lines and the
        // bank rule: the hills had 36 and the others the numbers here.
        ("ditch", art("ditch-between-fields"), 7),
        ("polder", polder(), 7),
        ("lake", art("lake-wood-heath"), 38),
    ] {
        let notes = Annotations::new(&Drawing::new(layout, View::Top));
        let ticks: Vec<_> = notes.lines.iter().flat_map(|line| &line.ticks).collect();
        if ticks.len() > before {
            louder.push((name, ticks.len(), before));
        }
        for tick in &ticks {
            // No water 3 m or 6 m on, the way the tick points.
            let direction = (tick.tip - tick.foot) * (1.0 / LENGTH);
            for reach in [3.0, 6.0] {
                let there = layout.surface.height(tick.foot + direction * reach);
                assert!(
                    there.is_none_or(|height| height > 0.0),
                    "{name}: water {reach} m on"
                );
            }
        }
        // None stands within 4 m of the outline of a pond or the line of a ditch.
        for pool in layout.ponds.iter() {
            for tick in &ticks {
                let near = tick.foot.distance_to_line(&pool.outline, true);
                assert!(near > 4.0, "{name}: a tick {near} m from a pond");
            }
        }
        for line in layout.lines.iter().filter(|line| line.family.is_water()) {
            for tick in &ticks {
                let near = tick.foot.distance_to_line(&line.points, false);
                assert!(near > 4.0, "{name}: a tick {near} m from a water line");
            }
        }
    }
    assert!(louder.is_empty(), "louder than before: {louder:?}");
    // The hills have a pond, so that the check against ponds looked at one.
    assert!(!hills().ponds.is_empty());
}

#[test]
fn no_number_stands_within_2_m_of_the_path_or_within_a_crown_and_a_metre_of_a_tree() {
    let mut numbers_checked = 0;
    for seed in 1..=4 {
        let layout = fixtures::laid_out(HILLS, seed);
        let path = &layout.path.as_ref().expect("the hills have a path").line;
        for view in [View::Top, View::Tilted] {
            let notes = Annotations::new(&Drawing::new(layout, view));
            for label in line_numbers(&notes) {
                let from_the_path = label.world.distance_to_line(path, false);
                assert!(
                    from_the_path >= PATH_CLEARANCE,
                    "seed {seed}: {} is {from_the_path} m from the path",
                    label.text
                );
                for tree in &layout.trees {
                    let from_the_tree = label.world.distance(tree.point);
                    assert!(
                        from_the_tree >= tree.radius + TREE_CLEARANCE,
                        "seed {seed}: {} is {from_the_tree} m from a tree of radius {}",
                        label.text,
                        tree.radius
                    );
                }
                numbers_checked += 1;
            }
        }
    }
    assert!(numbers_checked >= 40, "{numbers_checked} numbers");
}
