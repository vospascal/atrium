//! The paths: the walking path the generator makes, one way across the map from a rim hex to
//! another over the cheapest ground, and the ways a person drew (`drawn`). Each has a gate where
//! it goes through a fence or a hedge and a bridge where it crosses a water line.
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
mod drawn;
mod ends;
mod search;
mod terrain;

use crate::hex::{door_point, most_opposite, Hex};
use crate::kinds::{rules, Role, TileKind};
use crate::layout::chains::Chain;
use crate::layout::curve;
use crate::layout::ground::Grounds;
use crate::layout::lines::{passes_through_centre, Line};
use crate::layout::links::Links;
use crate::layout::warp::Warp;
use crate::point::Point;
use crate::smoothing;
use crate::way::WayKind;

use terrain::Terrain;

pub(super) use drawn::drawn;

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
    /// What sort of path it is, which says how wide it is and how it is drawn.
    pub(crate) kind: WayKind,
    /// The hexes the path goes through, from start to end.
    pub(crate) hexes: Vec<Hex>,
    /// The line: the generated path's warped line, a drawn way's points as they were given.
    pub(crate) line: Vec<Point>,
    pub(crate) crossings: Vec<Crossing>,
}

impl Path {
    /// How wide the path is, in metres, without its edge.
    pub(crate) fn width(&self) -> f64 {
        self.kind.width()
    }

    /// The lines of a track's two ruts, each half their spacing to one side of the path's line, or none
    /// for a path that is bare across its width.
    pub(crate) fn ruts(&self) -> Option<[Vec<Point>; 2]> {
        let half = self.kind.ruts()?.apart / 2.0;
        Some([beside(&self.line, half), beside(&self.line, -half)])
    }
}

/// The line `offset` metres to the left of `line` (to the right for a negative offset), each point moved
/// square to the line's way there. A path's line is smooth and bends over metres, far more than a rut is
/// off it, so the moved line does not fold over itself.
fn beside(line: &[Point], offset: f64) -> Vec<Point> {
    (0..line.len())
        .map(|index| {
            let (before, after) = (
                line[index.saturating_sub(1)],
                line[(index + 1).min(line.len() - 1)],
            );
            let along = after - before;
            let length = along.length();
            if length == 0.0 {
                return line[index];
            }
            line[index] + Point::new(-along.y, along.x) * (offset / length)
        })
        .collect()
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
    let sampled = curve::sample(&control, false);
    let line: Vec<Point> = sampled
        .points
        .into_iter()
        .map(|point| warp.apply(point))
        .collect();

    let mut crossings = Vec::new();
    // where the smoothed line is held, in order along it: at its bridges and gates, and along every
    // dike it walks on from door to door, so it stays on the dike's line and is not pulled off it
    let mut held: Vec<Vec<Point>> = Vec::new();
    for (index, hex) in hexes.iter().enumerate() {
        if grounds.kind(*hex) == Some(TileKind::Dike) {
            let (entry, exit) = (
                sampled.at_control[2 * index],
                sampled.at_control[2 * index + 2],
            );
            held.push(line[entry..=exit].to_vec());
        }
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
            held.push(vec![point]);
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
                held.push(vec![point]);
            }
        }
    }

    // the line through the centres and doors turns within a few metres where it changes hexes; smoothed
    // as every path is, and held where it must not move
    let line = smoothing::smoothed_through(&line, &held);

    Some(Path {
        kind: WayKind::Footpath,
        hexes,
        line,
        crossings,
    })
}
