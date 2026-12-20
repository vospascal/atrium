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
//!
//! What a step from a hex to the next costs is that cost times how much longer the ground between
//! their centres takes to walk than the flat (`walking`): the line from the one's centre to the door
//! and on to the other's (along a dike, its crest), warped as the path's line is, each half costed by
//! its grade past 1 in 10 by Tobler's hiking function, and the step is not taken where a stretch of it
//! 2 m long is steeper than a person walks. Each hex's six half steps are measured once when the table
//! is made (`measure`). On the flat the factor is 1 to the bit, so the path of a map with no slopes is
//! what it was before the ground was asked.
//!
//! The rules are read from the grounds and the links once, into a table with a place for every hex
//! of the box the map fits in, and a search asks the table. (A search asks about every door of
//! every hex, and each answer used to be looked up in the maps of the grounds and the links, and
//! what was seen was kept in a sorted set: finding the path's ends on a map of a hundred thousand
//! tiles took half a minute.)

use crate::hex::{opposite, Hex};
use crate::kinds::{rules, Role, TileKind};
use crate::layout::ground::Grounds;
use crate::layout::lines::Line;
use crate::layout::links::Links;
use crate::point::Point;

use super::crests::Crests;
use super::measure::{measure, Ground, Measured};
use super::walking::Walked;

/// What a water-line hex adds to the cost of crossing it, for the bridge.
const BRIDGE_COST: f64 = 2.0;

/// Where the path is: a hex, and the door it came in by (`None` at the start).
pub(super) type State = (Hex, Option<usize>);

/// How many states a hex has: one for each door it can be entered by, and the start's.
const STATES: usize = 7;

/// What the path may do in one hex.
#[derive(Clone, Copy)]
struct Rules {
    /// Whether the path ever enters the hex.
    enterable: bool,
    water_line: bool,
    /// What coming in by each door costs; `None` where the path may not.
    entering: [Option<f64>; 6],
    leaving: Leaving,
    /// What walking from the centre to each door costs; `None` where it is steeper than a person
    /// walks, and in a hex the path never enters.
    halves: [Option<Walked>; 6],
}

/// How the path may leave a hex.
#[derive(Clone, Copy)]
enum Leaving {
    /// By any door: the hex is no water line.
    Free,
    /// Across the water line whose two directions these are: by a door that is not one of them,
    /// in the other arc than the door it came in by.
    Across(usize, usize),
    /// Not at all: a water line that does not have two directions.
    Never,
}

/// A hex the map does not have.
const NO_HEX: Rules = Rules {
    enterable: false,
    water_line: false,
    entering: [None; 6],
    leaving: Leaving::Free,
    halves: [None; 6],
};

/// Reads the rules of a hex from the grounds and the links.
struct Reading<'a> {
    grounds: &'a Grounds,
    links: &'a Links,
}

#[derive(Clone)]
pub(super) struct Terrain {
    /// The lowest `q` and `r` of the map, and how many of each the box it fits in has.
    low: (i32, i32),
    columns: usize,
    rows: usize,
    /// The rules of every hex of the box, row by row.
    rules: Vec<Rules>,
    /// The crests of the raised lines, which the path walks along on them.
    crests: Crests,
}

/// The hexes a flood reached.
pub(super) struct Reached<'a> {
    terrain: &'a Terrain,
    hexes: Vec<bool>,
}

impl Reached<'_> {
    pub(super) fn contains(&self, hex: Hex) -> bool {
        self.terrain
            .place(hex)
            .is_some_and(|place| self.hexes[place])
    }
}

impl Terrain {
    /// The table of `grounds` and `links`, with the half steps of every hex the path may enter
    /// measured on `ground` (along a raised line of `lines`, on its crest), and those measures, for
    /// the layout after an edit.
    pub(super) fn new(
        grounds: &Grounds,
        links: &Links,
        lines: &[Line],
        ground: &Ground,
    ) -> (Terrain, Measured) {
        let reading = Reading { grounds, links };
        let (mut low, mut high) = ((i32::MAX, i32::MAX), (i32::MIN, i32::MIN));
        for (hex, _) in grounds.kinds() {
            low = (low.0.min(hex.q), low.1.min(hex.r));
            high = (high.0.max(hex.q), high.1.max(hex.r));
        }
        let size = |low: i32, high: i32| usize::try_from(high - low + 1).unwrap_or(0);
        let mut terrain = Terrain {
            low,
            columns: size(low.0, high.0),
            rows: size(low.1, high.1),
            rules: Vec::new(),
            crests: Crests::new(lines),
        };
        terrain.rules = vec![NO_HEX; terrain.columns * terrain.rows];
        for (hex, _) in grounds.kinds() {
            let place = terrain.place(hex).expect("the box holds every hex");
            terrain.rules[place] = reading.rules(hex);
        }
        let entered: Vec<Hex> = grounds
            .kinds()
            .map(|(hex, _)| hex)
            .filter(|hex| terrain.rules(*hex).enterable)
            .collect();
        let measured = measure(&entered, ground, &terrain.crests);
        for hex in entered {
            let place = terrain.place(hex).expect("the box holds every hex");
            terrain.rules[place].halves = measured.of(hex).expect("measured").walked;
        }
        (terrain, measured)
    }

    /// The table as it reads on level ground: every half step of a hex the path may enter is walked,
    /// at the cost of its ground alone.
    pub(super) fn on_the_level(&self) -> Terrain {
        let mut level = self.clone();
        for rules in &mut level.rules {
            if rules.enterable {
                rules.halves = [Some(Walked {
                    run: 1.0,
                    time: 1.0,
                }); 6];
            }
        }
        level
    }

    /// Where `hex` is in the table; `None` outside the box the map fits in.
    fn place(&self, hex: Hex) -> Option<usize> {
        let column = usize::try_from(hex.q - self.low.0).ok()?;
        let row = usize::try_from(hex.r - self.low.1).ok()?;
        (column < self.columns && row < self.rows).then(|| row * self.columns + column)
    }

    fn rules(&self, hex: Hex) -> &Rules {
        self.place(hex).map_or(&NO_HEX, |place| &self.rules[place])
    }

    /// How many states the table has: a search keeps what it knows of a state at `number_of` it.
    pub(super) fn state_count(&self) -> usize {
        self.rules.len() * STATES
    }

    /// The number of a state of a hex of the map.
    pub(super) fn number_of(&self, state: State) -> usize {
        let place = self.place(state.0).expect("a state is of a hex of the map");
        place * STATES + state.1.unwrap_or(STATES - 1)
    }

    /// The state with `number`.
    pub(super) fn state_of(&self, number: usize) -> State {
        let (place, door) = (number / STATES, number % STATES);
        let hex = Hex::new(
            self.low.0 + (place % self.columns) as i32,
            self.low.1 + (place / self.columns) as i32,
        );
        (hex, (door < STATES - 1).then_some(door))
    }

    /// Whether the hex is a water line (a stream, a ditch, a canal).
    pub(super) fn is_water_line(&self, hex: Hex) -> bool {
        self.rules(hex).water_line
    }

    /// Whether the path ever enters `hex`: a water-line hex that is not a
    /// junction counts, though it can be entered only through some doors.
    pub(super) fn is_enterable(&self, hex: Hex) -> bool {
        self.rules(hex).enterable
    }

    /// What coming into `hex` by `door` costs by its ground, before the slope: for the tests.
    #[cfg(test)]
    pub(super) fn entering(&self, hex: Hex, door: usize) -> Option<f64> {
        self.rules(hex).entering[door]
    }

    /// The crest the path walks through `hex` from door `entry` to door `exit`, when a raised line
    /// passes through it by those doors (`Crests::walk`).
    pub(super) fn crest(&self, hex: Hex, entry: usize, exit: usize) -> Option<Vec<Point>> {
        self.crests.walk(hex, entry, exit)
    }

    /// Whether the path may walk from the centre of `hex` to its door in `direction`: not where
    /// the ground is too steep, or the door was closed.
    pub(super) fn walks_to(&self, hex: Hex, direction: usize) -> bool {
        self.rules(hex).halves[direction].is_some()
    }

    /// Closes the door of `hex` in `direction`, both ways: the line laid through it was too steep.
    pub(super) fn close(&mut self, hex: Hex, direction: usize) {
        for (hex, direction) in [
            (hex, direction),
            (hex.neighbour(direction), opposite(direction)),
        ] {
            if let Some(place) = self.place(hex) {
                self.rules[place].halves[direction] = None;
            }
        }
    }

    /// The least a step can cost, which A* needs to stay exact: walking a slope only adds to it.
    pub(super) fn cheapest_step() -> f64 {
        TileKind::ALL
            .into_iter()
            .filter_map(|kind| rules(kind).walk_cost)
            .fold(f64::INFINITY, f64::min)
    }

    /// The steps from `state`: the state each leads to and what it costs.
    pub(super) fn steps(&self, state: State) -> impl Iterator<Item = (State, f64)> + '_ {
        let (hex, entry) = state;
        let leaving = self.rules(hex).leaving;
        (0..6).filter_map(move |direction| {
            let may_leave = match leaving {
                Leaving::Free => true,
                Leaving::Never => false,
                Leaving::Across(lower, upper) => entry.is_some_and(|entry| {
                    let on_the_line = |door: usize| door == lower || door == upper;
                    let arc = |door: usize| door > lower && door < upper;
                    !on_the_line(entry) && !on_the_line(direction) && arc(entry) != arc(direction)
                }),
            };
            if !may_leave {
                return None;
            }
            let next = hex.neighbour(direction);
            let back = opposite(direction);
            let cost = self.rules(next).entering[back]?;
            let walked = self.rules(hex).halves[direction]?.factor(self.rules(next).halves[back]?);
            Some(((next, Some(back)), cost * walked))
        })
    }

    /// Every hex the path can reach from `start`, which is a hex of the map.
    pub(super) fn reachable(&self, start: Hex) -> Reached<'_> {
        let mut seen = vec![false; self.state_count()];
        seen[self.number_of((start, None))] = true;
        let mut frontier = vec![(start, None)];
        while let Some(state) = frontier.pop() {
            for (next, _) in self.steps(state) {
                let number = self.number_of(next);
                if !seen[number] {
                    seen[number] = true;
                    frontier.push(next);
                }
            }
        }
        Reached {
            terrain: self,
            hexes: seen
                .chunks(STATES)
                .map(|states| states.contains(&true))
                .collect(),
        }
    }
}

impl Reading<'_> {
    fn rules(&self, hex: Hex) -> Rules {
        let mut entering = [None; 6];
        for (door, cost) in entering.iter_mut().enumerate() {
            if self.may_enter(hex, door) {
                *cost = self.entering_cost(hex, door);
            }
        }
        Rules {
            enterable: self.cost_by_kind(hex).is_some(),
            water_line: self.is_water_line(hex),
            entering,
            leaving: self.leaving(hex),
            halves: [None; 6],
        }
    }

    /// Whether the hex is a water line (a stream, a ditch, a canal).
    fn is_water_line(&self, hex: Hex) -> bool {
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

    /// How the path, having come into `hex`, may leave it. Only a water-line hex restricts it.
    fn leaving(&self, hex: Hex) -> Leaving {
        if !self.is_water_line(hex) {
            return Leaving::Free;
        }
        match self.links.get(hex).map(|line_hex| line_hex.directions()) {
            Some(directions) => match directions.as_slice() {
                &[lower, upper] => Leaving::Across(lower, upper),
                _ => Leaving::Never,
            },
            None => Leaving::Never,
        }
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
}
