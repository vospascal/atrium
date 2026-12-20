//! A way a person drew on the map, as a path of the layout: its line is its points as given, with no
//! warp, the hexes are those the line passes through, and its gates and bridges are found by
//! where the line crosses a fence, a hedge or a water line (`crossings::along_line`).

use crate::hex::Hex;
use crate::layout::chains::Chain;
use crate::layout::lines::Line;
use crate::point::Point;
use crate::way::Way;

use super::crossings;
use super::Path;

/// How far apart, in metres, the hexes along a way are looked for: far less than a hex is wide, so
/// no hex the line crosses is missed except one it only clips by a corner.
const HEX_STEP: f64 = 0.5;

pub(in crate::layout) fn drawn(way: &Way, lines: &[Line], chains: &[Chain]) -> Path {
    let line = way.line();
    Path {
        kind: way.kind(),
        hexes: hexes_along(&line),
        crossings: crossings::along_line(&line, lines, chains),
        line,
        drawn: true,
    }
}

/// The hexes a line passes through, in order, each once for as long as the line stays in it.
fn hexes_along(line: &[Point]) -> Vec<Hex> {
    let mut hexes: Vec<Hex> = Vec::new();
    let mut note = |point: Point| {
        let hex = Hex::containing(point);
        if hexes.last() != Some(&hex) {
            hexes.push(hex);
        }
    };
    note(line[0]);
    for pair in line.windows(2) {
        let steps = (pair[0].distance(pair[1]) / HEX_STEP).ceil() as usize;
        for step in 1..=steps {
            note(pair[0] + (pair[1] - pair[0]) * (step as f64 / steps as f64));
        }
    }
    hexes
}
