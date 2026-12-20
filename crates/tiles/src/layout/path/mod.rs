//! The paths: the walking path the generator makes, one way across the map from a rim hex to
//! another over the cheapest ground, and the ways a person drew (`drawn`). Each has a gate where
//! it goes through a fence or a hedge and a bridge where it crosses a water line.
//!
//! The path is a line of hexes first: it enters a hex, goes through its centre
//! and leaves by a door; along a dike it walks the dike's crest from door to door (`crests`). A gate belongs to a door between two grounds, found
//! by structure. A bridge over a winding line that turns at the hex's centre
//! is found by structure too (the hex's warped centre); over a straight line,
//! or a line that crosses between doors 120 degrees apart, it is found by
//! intersecting the path with the line, see `crossings`. The search state includes the door a
//! hex was entered by, because a water line may only be crossed, never followed:
//! see `terrain`.

mod crests;
pub(super) mod crossings;
mod drawn;
mod ends;
mod measure;
mod search;
mod terrain;
#[cfg(test)]
mod tests;
mod walking;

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

pub(crate) use measure::{Earlier, Ground, Measured};

use walking::too_steep;
pub(crate) use walking::{steepest, STEEPEST};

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
    /// Whether a person drew it: it is where it was drawn, over whatever ground is there.
    pub(crate) drawn: bool,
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

/// What the generated path is laid in: the grounds, the lines and borders it crosses, and the ground
/// it walks on.
#[derive(Clone, Copy)]
struct World<'a> {
    grounds: &'a Grounds,
    links: &'a Links,
    lines: &'a [Line],
    chains: &'a [Chain],
    ground: &'a Ground<'a>,
}

/// The walking path the generator makes over `ground`, and what walking each hex was measured to
/// cost, for the layout after an edit; no path when no two rim hexes can be joined.
pub(crate) fn build(
    grounds: &Grounds,
    links: &Links,
    lines: &[Line],
    chains: &[Chain],
    ground: &Ground,
    seed: u64,
) -> (Option<Path>, Measured) {
    let (mut terrain, measured) = Terrain::new(grounds, links, lines, ground);
    let world = World {
        grounds,
        links,
        lines,
        chains,
        ground,
    };
    // The ends are those the map's kinds give it, chosen on level ground, wherever the path can still
    // join them; else those chosen on the ground as it is. Many pairs of rim hexes are equally far
    // apart and the seed picks one by its place in the list of those that can be joined, so a door
    // too steep anywhere on the map lengthened or shortened that list and moved the ends, and the
    // whole path with them, to the other side of the map (the 20x16 start map of seed 4 went from
    // its south to its north when the dikes' crests were measured, its old ends as joinable as before).
    let level = ends::choose(&terrain.on_the_level(), grounds, seed);
    let path = found(&mut terrain, &world, level, |terrain| {
        ends::choose(terrain, grounds, seed)
    });
    (path, measured)
}

/// The path over `terrain` between the ends `first`, when it joins them, or else between the ends
/// `otherwise` chooses on it, kept for the rounds after while it still joins them (`build`).
fn found(
    terrain: &mut Terrain,
    world: &World,
    first: Option<(Hex, Hex)>,
    otherwise: impl Fn(&Terrain) -> Option<(Hex, Hex)>,
) -> Option<Path> {
    let mut wanted = first;
    // The search measures the ground along the straight lines from centre to door; the line laid is a
    // curve through them, smoothed, and on a sharp edge (where sand meets heath) a stretch of it can be
    // steeper. So the line laid is measured too, and the door each too steep stretch is nearest is
    // closed and the path is found again: each round closes a door at least, so it ends. (Closing one
    // door a round took six rounds of 4 ms after a painted tile on the 70x70 start map.)
    loop {
        let joined = wanted
            .filter(|(start, end)| {
                ends::leaves_the_map(terrain, world.grounds, *start)
                    && ends::leaves_the_map(terrain, world.grounds, *end)
            })
            .and_then(|(start, end)| search::cheapest(terrain, start, end));
        let hexes = match joined {
            Some(hexes) => hexes,
            None => {
                let (start, end) = otherwise(terrain)?;
                wanted = Some((start, end));
                search::cheapest(terrain, start, end)?
            }
        };
        let path = lay(terrain, world, hexes)?;
        let steep = too_steep(&path.line, world.ground.height);
        if steep.is_empty() {
            return Some(path);
        }
        // every door a too steep stretch is nearest, in one round
        let mut doors: Vec<(Hex, usize)> = steep
            .into_iter()
            .map(|point| nearest_door(&path, point, world.ground.warp))
            .collect();
        doors.sort_unstable();
        doors.dedup();
        for (hex, direction) in doors {
            terrain.close(hex, direction);
        }
    }
}

/// The door of `path` whose stretch of the line, from the centre of a hex through the door, warped,
/// is nearest `point`: the door between two of its hexes, or an end's door on the rim.
fn nearest_door(path: &Path, point: Point, warp: &Warp) -> (Hex, usize) {
    let (first, last) = (path.hexes[0], path.hexes[path.hexes.len() - 1]);
    let rim = |hex: Hex, end: Point| {
        (0..6)
            .min_by(|one, other| {
                let door = |direction: usize| warp.apply(door_point(hex.door_key(direction)));
                door(*one)
                    .distance(end)
                    .total_cmp(&door(*other).distance(end))
            })
            .map(|direction| (hex, direction))
            .expect("a hex has doors")
    };
    let mut doors = vec![rim(first, path.line[0])];
    for pair in path.hexes.windows(2) {
        doors.push((pair[0], toward(pair[0], pair[1])));
    }
    doors.push(rim(last, path.line[path.line.len() - 1]));
    let half = |(hex, direction): (Hex, usize)| {
        let (centre, door) = (hex.centre(), door_point(hex.door_key(direction)));
        let points: Vec<Point> = (0..=8)
            .map(|step| warp.apply(centre + (door - centre) * (f64::from(step) / 8.0)))
            .collect();
        let beyond = hex.neighbour(direction);
        let back: Vec<Point> = (0..=8)
            .map(|step| {
                warp.apply(beyond.centre() + (door - beyond.centre()) * (f64::from(step) / 8.0))
            })
            .collect();
        point
            .distance_to_line(&points, false)
            .min(point.distance_to_line(&back, false))
    };
    doors
        .into_iter()
        .min_by(|one, other| half(*one).total_cmp(&half(*other)))
        .expect("a path has two ends")
}

/// The direction from `from` to its neighbour `to`.
fn toward(from: Hex, to: Hex) -> usize {
    (0..6)
        .find(|direction| from.neighbour(*direction) == to)
        .expect("neighbours")
}

/// The path through `hexes`, the line laid through their centres and doors, warped and smoothed,
/// with its gates and bridges.
fn lay(terrain: &Terrain, world: &World, hexes: Vec<Hex>) -> Option<Path> {
    let World {
        grounds,
        links,
        lines,
        chains,
        ground,
    } = *world;
    let warp = ground.warp;
    let (start, end) = (hexes[0], hexes[hexes.len() - 1]);
    let first_next = hexes[1];
    let last_before = hexes[hexes.len() - 2];

    // an end leaves the map by a door on the rim it may walk to
    let directions_to_rim = |hex: Hex| -> Vec<usize> {
        (0..6)
            .filter(|direction| {
                grounds.on_rim(hex, *direction) && terrain.walks_to(hex, *direction)
            })
            .collect()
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
    let warped: Vec<Point> = sampled
        .points
        .iter()
        .map(|point| warp.apply(*point))
        .collect();
    // along a dike the path walks on its crest: the line's own course from door to door takes the
    // place of the curve through the hex's centre (`crests`)
    let mut line = Vec::with_capacity(warped.len());
    let mut at_control = Vec::with_capacity(sampled.at_control.len());
    let mut from = 0;
    for (index, hex) in hexes.iter().enumerate() {
        let crest = match (
            index.checked_sub(1).map(|before| hexes[before]),
            hexes.get(index + 1),
        ) {
            (Some(before), Some(next)) => {
                terrain.crest(*hex, toward(*hex, before), toward(*hex, *next))
            }
            _ => None,
        };
        let Some(crest) = crest else {
            continue;
        };
        let (entry, exit) = (
            sampled.at_control[2 * index],
            sampled.at_control[2 * index + 2],
        );
        for control_index in at_control.len()..2 * index {
            at_control.push(line.len() + sampled.at_control[control_index] - from);
        }
        line.extend_from_slice(&warped[from..entry]);
        at_control.push(line.len());
        line.extend_from_slice(&crest[..crest.len() - 1]);
        // the centre stands where the crest is halfway
        at_control.push(line.len() - (crest.len() - 1) / 2);
        from = exit;
    }
    for control_index in at_control.len()..sampled.at_control.len() {
        at_control.push(line.len() + sampled.at_control[control_index] - from);
    }
    line.extend_from_slice(&warped[from..]);

    let mut crossings = Vec::new();
    // where the smoothed line is held, in order along it: at its bridges and gates, and along every
    // dike it walks on from door to door, so it stays on the dike's line and is not pulled off it
    let mut held: Vec<Vec<Point>> = Vec::new();
    for (index, hex) in hexes.iter().enumerate() {
        if grounds.kind(*hex) == Some(TileKind::Dike) {
            let (entry, exit) = (at_control[2 * index], at_control[2 * index + 2]);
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
        drawn: false,
    })
}
