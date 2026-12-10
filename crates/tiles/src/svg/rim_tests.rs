//! What a line draws ends flat at the rim of the map, in both views.
//!
//! A line that runs off the map ends on the rim with a round cap and a width,
//! and both stick out past the rim unless the layer is clipped to the map's
//! outline. The clip is one definition (`outline::clip_definition`): from above
//! the outline of the hexes, tilted the rim at the height of the ground there.

use super::annotations::Annotations;
use super::drawing::Drawing;
use super::layers::Seen;
use super::outline::{Outline, CLIP_ID};
use super::sheet::Group;
use super::whole::group_text;
use super::{flow_arrows, layers};
use std::collections::BTreeSet;

use crate::fixtures::{laid_out, started_layouts};
use crate::hex::Hex;
use crate::parallel::in_parallel;
use crate::{Layout, View};

/// A canal that runs off the map at the top and a path that runs off it on two sides.
const CANAL: &str = "pa cn pa\n pa cn pa\npa cn pa\n pa pa pa\n";

/// What every layer a line draws makes, by name, as it is written.
fn layers_of(layout: &Layout, view: View) -> Vec<(&'static str, String)> {
    let drawing = Drawing::new(layout, view);
    let notes = Annotations::new(&drawing);
    let written = |layer: Option<Group>| layer.as_ref().map(group_text).unwrap_or_default();
    vec![
        (
            "water lines",
            written(layers::water_lines(&drawing, Seen::Whole)),
        ),
        ("dikes", written(layers::dikes(&drawing))),
        ("lanes", written(layers::lanes(&drawing))),
        ("reeds", written(layers::reeds(&drawing))),
        ("flow chevrons", written(flow_arrows::arrows(&drawing))),
        (
            "contours on land",
            written(layers::contours(&drawing, false)),
        ),
        (
            "contours under water",
            written(layers::contours(&drawing, true)),
        ),
        ("half-way lines", written(notes.halfway_lines(&drawing))),
        ("ticks", written(notes.ticks(&drawing))),
        ("path", written(layers::path(&drawing))),
    ]
}

/// Whether `layer` is one group, clipped to the map, round everything it draws.
fn is_clipped(layer: &str) -> bool {
    let opening = format!("<g clip-path=\"url(#{CLIP_ID})\">\n");
    layer.starts_with(&opening)
        && layer.ends_with("</g>\n")
        && layer.matches("<g").count() == 1
        && layer.matches("</g>").count() == 1
}

#[test]
fn every_layer_a_line_draws_is_clipped_to_the_map_in_both_views() {
    let mut seen: std::collections::BTreeSet<&str> = std::collections::BTreeSet::new();
    let started = |columns: usize, rows: usize, seed: u64| {
        &started_layouts()
            .iter()
            .find(|started| (started.columns, started.rows, started.seed) == (columns, rows, seed))
            .expect("a start map")
            .layout
    };
    // The cost is the relief of each map (the contours are most of it), so each is drawn in one
    // view, and the small canal map in both, all four at the same time.
    let drawn: [(&Layout, View); 4] = [
        (started(44, 36, 2), View::Top),
        (started(30, 26, 11), View::Tilted),
        (laid_out(CANAL, 1), View::Top),
        (laid_out(CANAL, 1), View::Tilted),
    ];
    for (layers, (_, view)) in in_parallel(&drawn, |(layout, view)| layers_of(layout, *view))
        .into_iter()
        .zip(drawn)
    {
        for (name, layer) in layers {
            if layer.is_empty() {
                continue;
            }
            seen.insert(name);
            assert!(is_clipped(&layer), "{name}, {view:?}");
        }
    }
    // The document defines the clip once, and the layers point at it.
    for view in [View::Top, View::Tilted] {
        let svg = laid_out(CANAL, 1).svg(view);
        assert_eq!(svg.matches("<clipPath id=\"map-outline\">").count(), 1);
        assert!(svg.contains(&format!("clip-path=\"url(#{CLIP_ID})\"")));
    }
    for name in [
        "water lines",
        "reeds",
        "flow chevrons",
        "contours on land",
        "path",
    ] {
        assert!(seen.contains(name), "no map had {name}: {seen:?}");
    }
}

#[test]
fn no_point_of_a_line_is_outside_the_map_and_the_top_view_box_is_the_maps() {
    // The caps and widths that stick out past the rim are the clip's business;
    // what is held here is that no line has a point off the map, and that the
    // page is as large as the hexes and the margin, and not larger.
    for started in started_layouts().iter().filter(|started| {
        (started.columns, started.rows) == (44, 36) && started.seed == 2
            || (started.columns, started.rows) == (30, 26)
    }) {
        let layout = &started.layout;
        let in_the_map: BTreeSet<Hex> = layout.hexes.iter().map(|(hex, _)| *hex).collect();
        for line in &layout.lines {
            for point in &line.points {
                assert!(
                    in_a_hex(&in_the_map, *point),
                    "seed {}: a {:?} line has a point at {point:?} off the map",
                    started.seed,
                    line.kind
                );
            }
        }
    }
    let canal = laid_out(CANAL, 1);
    assert!(canal.lines.iter().any(|line| line
        .points
        .iter()
        .any(|point| outline_distance(canal, *point) < 1e-6)));
    // The top view box was this before the lines were clipped, and the clip
    // does not move it. Tilted, the box holds what was projected, which the
    // clip's own rim adds nothing to here.
    let top = canal.svg(View::Top);
    assert!(
        top.contains("viewBox=\"-68.72 -23.00 163.04 122.48\" width=\"978.24\" height=\"734.89\""),
        "{}",
        top.lines().next().unwrap()
    );
    let tilted = canal.svg(View::Tilted);
    assert!(
        tilted
            .contains("viewBox=\"-68.72 -19.38 163.04 99.24\" width=\"978.24\" height=\"595.42\""),
        "{}",
        tilted.lines().next().unwrap()
    );
}

/// Whether `point` is in a hex of the map or on its edge: a door on the rim is. A point is in the
/// hex that contains it or on the edge it shares with a neighbour, so those are the ones looked at.
fn in_a_hex(in_the_map: &BTreeSet<Hex>, point: crate::point::Point) -> bool {
    let nearest = Hex::containing(point);
    std::iter::once(nearest)
        .chain(nearest.neighbours())
        .filter(|hex| in_the_map.contains(hex))
        .any(|hex| {
            let corners = hex.corner_points();
            point.inside(&[corners.to_vec()]) || point.distance_to_line(&corners, true) < 1e-6
        })
}

fn outline_distance(layout: &Layout, point: crate::point::Point) -> f64 {
    Outline::new(layout).distance(point)
}
