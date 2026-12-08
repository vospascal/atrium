//! What the path may do in a hex: whether it can enter, what that costs, and
//! the rule for crossing water lines.
//!
//! What entering a hex costs is the walk cost of the ground at the door it is
//! entered by. A line hex has a ground for each of its sides, so a hex of a
//! water line costs what the land at the door it is entered by costs, plus the
//! bridge.
//!
//! The path may not follow a water line, only cross it. A water-line hex has
//! two line directions `a` and `b`, which split the other four directions into
//! two arcs; the path may enter and leave only through doors that are not line
//! directions, and through doors in different arcs. A line the path may walk
//! along (a dike, a lane) has no such rule: the path may run along it or across it.

use std::collections::BTreeSet;

use crate::hex::{opposite, Hex};
use crate::kinds::{rules, Role, TileKind};
use crate::layout::ground::Grounds;
use crate::layout::links::Links;

/// What a water-line hex adds to the cost of crossing it, for the bridge.
const BRIDGE_COST: f64 = 2.0;

/// Where the path is: a hex, and the door it came in by (`None` at the start).
pub(super) type State = (Hex, Option<usize>);

pub(super) struct Terrain<'a> {
    grounds: &'a Grounds,
    links: &'a Links,
}

impl<'a> Terrain<'a> {
    pub(super) fn new(grounds: &'a Grounds, links: &'a Links) -> Terrain<'a> {
        Terrain { grounds, links }
    }

    /// Whether the hex is a water line (a stream, a ditch, a canal).
    pub(super) fn is_water_line(&self, hex: Hex) -> bool {
        self.links
            .get(hex)
            .is_some_and(|line_hex| line_hex.rules.family.is_water())
    }

    /// What entering `hex` costs before the ground at its door is known: the
    /// walk cost of a land hex, of a line the path may walk along; for a water line only the
    /// bridge, to which the ground at the door is added. `None` when the path
    /// never enters it: open water, a pond, a ground with no walk cost (marsh),
    /// a line hex where three lines meet.
    fn cost_by_kind(&self, hex: Hex) -> Option<f64> {
        let kind = self.grounds.kind(hex)?;
        match rules(kind).role {
            Role::Ground(_) => rules(kind).walk_cost,
            Role::OpenWater(_) | Role::Pool(_) => None,
            Role::Line(line) => {
                if self.links.get(hex)?.is_junction() {
                    return None;
                }
                if line.family.is_walkable() {
                    rules(kind).walk_cost
                } else {
                    Some(BRIDGE_COST)
                }
            }
        }
    }

    /// Whether the path ever enters `hex`: a water-line hex that is not a
    /// junction counts, though it can be entered only through some doors.
    pub(super) fn is_enterable(&self, hex: Hex) -> bool {
        self.cost_by_kind(hex).is_some()
    }

    /// The walk cost of the ground at the door of `hex` in `direction`.
    fn cost_at_door(&self, hex: Hex, direction: usize) -> Option<f64> {
        let ground = self.grounds.at_door(hex, direction)?;
        rules(ground).walk_cost
    }

    /// What entering `hex` by the door `entry` costs: `None` when the path may
    /// not. A water-line hex costs the walk cost of the ground at that door,
    /// plus the bridge.
    fn entering_cost(&self, hex: Hex, entry: usize) -> Option<f64> {
        let by_kind = self.cost_by_kind(hex)?;
        if self.is_water_line(hex) {
            Some(self.cost_at_door(hex, entry)? + by_kind)
        } else {
            Some(by_kind)
        }
    }

    /// The least a step can cost, which A* needs to stay exact.
    pub(super) fn cheapest_step() -> f64 {
        TileKind::ALL
            .into_iter()
            .filter_map(|kind| rules(kind).walk_cost)
            .fold(f64::INFINITY, f64::min)
    }

    /// Whether the path, having come into `hex` by door `entry`, may leave it
    /// by door `exit`. Only a water-line hex restricts it.
    fn may_leave(&self, hex: Hex, entry: Option<usize>, exit: usize) -> bool {
        if !self.is_water_line(hex) {
            return true;
        }
        let (Some(entry), Some(line_hex)) = (entry, self.links.get(hex)) else {
            return false;
        };
        let directions = line_hex.directions();
        let &[lower, upper] = directions.as_slice() else {
            return false;
        };
        if directions.contains(&entry) || directions.contains(&exit) {
            return false;
        }
        let arc = |direction: usize| direction > lower && direction < upper;
        arc(entry) != arc(exit)
    }

    /// Whether the path may come into `hex` by door `entry`.
    fn may_enter(&self, hex: Hex, entry: usize) -> bool {
        match self.links.get(hex) {
            Some(line_hex) if line_hex.rules.family.is_water() => {
                !line_hex.directions().contains(&entry)
            }
            Some(_) | None => true,
        }
    }

    /// The steps from `state`: the direction, the state it leads to, what it costs.
    pub(super) fn steps(&self, state: State) -> Vec<(usize, State, f64)> {
        let (hex, entry) = state;
        (0..6)
            .filter_map(|direction| {
                let next = hex.neighbour(direction);
                let back = opposite(direction);
                if !(self.may_leave(hex, entry, direction) && self.may_enter(next, back)) {
                    return None;
                }
                let cost = self.entering_cost(next, back)?;
                Some((direction, (next, Some(back)), cost))
            })
            .collect()
    }

    /// Every hex the path can reach from `start`.
    pub(super) fn reachable(&self, start: Hex) -> BTreeSet<Hex> {
        let mut seen: BTreeSet<State> = BTreeSet::from([(start, None)]);
        let mut frontier = vec![(start, None)];
        while let Some(state) = frontier.pop() {
            for (_, next, _) in self.steps(state) {
                if seen.insert(next) {
                    frontier.push(next);
                }
            }
        }
        seen.into_iter().map(|(hex, _)| hex).collect()
    }
}
