//! The walking path: one way across the map from a rim hex to another, over
//! the cheapest ground, with a gate where it goes through a fence or a hedge
//! and a bridge where it crosses a water line.
//!
//! The path is a line of hexes first: it enters a hex, goes through its centre
//! and leaves by a door. A gate belongs to a door between two grounds, found
//! by structure. A bridge over a winding line that turns at the hex's centre
//! is found by structure too (the hex's warped centre); over a straight line,
//! or a line that crosses between doors 120 degrees apart, it is found by
//! intersecting the path with the line, see `crossings`. The search state includes the door a
//! hex was entered by, because a water line may only be crossed, never followed:
//! see `terrain`.

pub(super) mod crossings;
mod ends;
mod search;
mod terrain;

use crate::hex::{door_point, most_opposite, Hex};
use crate::kinds::{rules, Role};
use crate::layout::chains::Chain;
use crate::layout::curve;
use crate::layout::ground::Grounds;
use crate::layout::lines::{passes_through_centre, Line};
use crate::layout::links::Links;
use crate::layout::warp::Warp;
use crate::point::Point;

use terrain::Terrain;

/// How wide the path is, in metres.
pub(crate) const PATH_WIDTH: f64 = 1.4;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum CrossingKind {
    Gate,
    /// A bridge over water this wide, in metres.
    Bridge {
        width: f64,
    },
}

/// A gate or a bridge, where it is and which way the path runs there.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Crossing {
    pub(crate) kind: CrossingKind,
    pub(crate) point: Point,
    /// A unit vector along the path.
    pub(crate) direction: Point,
}

#[derive(Debug)]
pub(crate) struct Path {
    /// The hexes the path goes through, from start to end.
    pub(crate) hexes: Vec<Hex>,
    /// The warped line.
    pub(crate) line: Vec<Point>,
    pub(crate) crossings: Vec<Crossing>,
}

pub(crate) fn build(
    grounds: &Grounds,
    links: &Links,
    lines: &[Line],
    chains: &[Chain],
    warp: &Warp,
    seed: u64,
) -> Option<Path> {
    let terrain = Terrain::new(grounds, links);
    let (start, end) = ends::choose(&terrain, grounds, seed)?;
    let hexes = search::cheapest(&terrain, start, end)?;
    let first_next = hexes[1];
    let last_before = hexes[hexes.len() - 2];

    let directions_to_rim = |hex: Hex| -> Vec<usize> {
        (0..6)
            .filter(|direction| grounds.on_rim(hex, *direction))
            .collect()
    };
    let toward = |from: Hex, to: Hex| {
        (0..6)
            .find(|direction| from.neighbour(*direction) == to)
            .expect("neighbours")
    };
    let start_door = most_opposite(&directions_to_rim(start), toward(start, first_next))?;
    let end_door = most_opposite(&directions_to_rim(end), toward(end, last_before))?;

    // The centre of hex `index` is control point `1 + 2 * index`, and the door
    // from it to the next hex `2 + 2 * index`.
    let mut control = vec![door_point(start.door_key(start_door))];
    for (index, hex) in hexes.iter().enumerate() {
        control.push(hex.centre());
        if let Some(next) = hexes.get(index + 1) {
            control.push(door_point(hex.door_key(toward(*hex, *next))));
        }
    }
    control.push(door_point(end.door_key(end_door)));

    let moved: Vec<Point> = control.iter().map(|point| warp.apply(*point)).collect();
    let along = |index: usize| {
        let direction = moved[index + 1] - moved[index - 1];
        let length = direction.length();
        if length == 0.0 {
            Point::new(1.0, 0.0)
        } else {
            direction * (1.0 / length)
        }
    };
    let line: Vec<Point> = curve::sample(&control, false)
        .points
        .into_iter()
        .map(|point| warp.apply(point))
        .collect();

    let mut crossings = Vec::new();
    for (index, hex) in hexes.iter().enumerate() {
        if let (true, Some(Role::Line(water))) = (
            terrain.is_water_line(*hex),
            grounds.kind(*hex).map(|kind| rules(kind).role),
        ) {
            let at = 1 + 2 * index;
            let doors = links.get(*hex).map(|line_hex| line_hex.own_directions());
            let through_centre = matches!(
                doors.as_deref(),
                Some(&[first, second]) if passes_through_centre(first, second, water.straight)
            );
            // A winding line that turns at the centre passes through the warped
            // centre, as the path does; any other has to be found by intersection.
            let (point, direction) = if water.straight {
                crossings::bridge_on_line(*hex, &line, lines.iter().filter(|line| line.straight))
                    .unwrap_or((moved[at], along(at)))
            } else if through_centre {
                (moved[at], along(at))
            } else {
                let kind = grounds.kind(*hex);
                crossings::bridge_on_line(
                    *hex,
                    &line,
                    lines.iter().filter(|line| Some(line.kind) == kind),
                )
                .unwrap_or((moved[at], along(at)))
            };
            crossings.push(Crossing {
                kind: CrossingKind::Bridge { width: water.width },
                point,
                direction,
            });
        }
        if let Some(next) = hexes.get(index + 1) {
            let door = toward(*hex, *next);
            if crossings::needs_gate(grounds, links, *hex, door) {
                let at = 2 + 2 * index;
                // The gate is in the fence or the hedge, which no longer runs
                // through the door but wherever it was smoothed or made straight to.
                let (point, direction) =
                    crossings::gate_on_border(chains, *hex, door, &line, moved[at])
                        .unwrap_or((moved[at], along(at)));
                crossings.push(Crossing {
                    kind: CrossingKind::Gate,
                    point,
                    direction,
                });
            }
        }
    }

    Some(Path {
        hexes,
        line,
        crossings,
    })
}
