//! Which way a line goes through its hex.
//!
//! A hex of a line kind has *links*: the doors through which the line goes on
//! into the next hex. They are found in five steps:
//!
//! 1. *Candidates*: every line links to every adjacent line of its own family
//!    and a water line links to every adjacent pond.
//! 2. *One way in*: a line tile that touches a line of a wider kind it joins
//!    (a ditch beside a canal) is linked to exactly one tile of each run of
//!    such tiles it touches, and the one it keeps is the one most nearly
//!    straight ahead of its own run. A run is tiles of that kind that touch
//!    the line tile and each other (a canal that zigzags past a ditch touches
//!    two or three of its tiles at once). So a ditch that crosses or meets a
//!    canal makes one crossing or one T, never a loop round a tile of the
//!    canal and never a stub left over from one. The rule is: of the tiles of
//!    the wider run the line tile touches, keep the link whose door is the
//!    fewest sixty-degree steps from the door opposite one of the line tile's
//!    other links (its run goes straight on there); a line tile with no other
//!    link, or an equal score, keeps the link to the tile whose own line runs
//!    straight through it (two opposite links of its own kind), then the
//!    least pair of hexes, so the choice does not depend on the order the
//!    hexes were looked at.
//! 3. *Thinning*: of three hexes that all touch each other, if all three pairs
//!    are linked, one link goes, so that no triangle of links survives. The
//!    one that goes is the link between two kinds, then one to a pond, then
//!    one between two of a kind; among equals the one that leaves more hexes
//!    running straight; among equals still the greatest pair.
//! 4. *Open water*: a water line with fewer than two links of its own takes
//!    links to adjacent open water until it has two, the most opposite first.
//!    A line that runs along a lake is not joined to it tile after tile; it
//!    runs into open water at its end.
//! 5. *Tails*: a line always crosses its hex from door to door, so a hex with
//!    one link of its own also has a *tail*, the opposite door (where the line
//!    ends, or runs off the map), and a hex with none has two tails on one
//!    axis, chosen by the hash of the hex and the seed.
//!
//! A link between two kinds of one family is not the same on both sides. The
//! *narrower* kind's hex has it as a link of its own: its line goes on through
//! that door and runs into the wider line. The *wider* kind's hex has it as a
//! *feeder*: it stays a link (so a hex with a ditch and two canal tiles beside
//! it has three links), but it is not a direction of the hex's own line, which
//! goes door to door as if the narrow line were not there. A hex is a
//! junction, with an arm for each link, only when three or more of its *own*
//! links meet. Equal widths of two kinds would have no feeder: both are links
//! of their own and the hex is a junction as before.

use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet};

use crate::api::TileMap;
use crate::hex::{door_point, most_opposite, opposite, Hex};
use crate::kinds::{rules, LineRules, Role, TileKind};
use crate::random::cell_hash;

const SALT_AXIS: u64 = 0x6c69_6e65_0001;

/// A link between two adjacent hexes: the pair, the smaller hex first.
type Pair = (Hex, Hex);

/// The line directions of one hex.
#[derive(Clone, Debug)]
pub(crate) struct LineHex {
    pub(crate) kind: TileKind,
    pub(crate) rules: LineRules,
    /// The doors the line goes on through, in direction order: its own links
    /// and the feeders.
    pub(crate) links: Vec<usize>,
    /// The links through which a narrower line of the same family runs into
    /// this hex. They are not directions of this hex's own line.
    pub(crate) feeders: Vec<usize>,
    /// The doors where its own line ends: the opposite of the one own link, or
    /// two on one axis when there is none; none when there are two or more.
    pub(crate) tails: Vec<usize>,
}

impl LineHex {
    /// The doors the hex's own line goes on through: its links but the feeders.
    pub(crate) fn own_links(&self) -> Vec<usize> {
        self.links
            .iter()
            .filter(|door| !self.feeders.contains(door))
            .copied()
            .collect()
    }

    /// The doors the hex's own line crosses by, own links and tails, in
    /// direction order: two, unless the hex has arms.
    pub(crate) fn own_directions(&self) -> Vec<usize> {
        let mut directions: Vec<usize> = self.own_links();
        directions.extend(&self.tails);
        directions.sort_unstable();
        directions
    }

    /// Every door a line uses in the hex, the feeders as well, in direction
    /// order: the doors that cut the hex into sides.
    pub(crate) fn directions(&self) -> Vec<usize> {
        let mut directions: Vec<usize> = self.links.iter().chain(&self.tails).copied().collect();
        directions.sort_unstable();
        directions
    }

    /// Whether three or more of the hex's own links meet here, so that its
    /// line is one arm per link from the centre and not one pass.
    pub(crate) fn has_arms(&self) -> bool {
        self.links.len() - self.feeders.len() >= 3
    }

    /// A hex where three or more lines meet, feeders counted: no path goes through it.
    pub(crate) fn is_junction(&self) -> bool {
        self.links.len() >= 3
    }
}

/// Whether a line of kind `narrow` runs into a line of kind `wide` and not the
/// other way round: the families join and `wide` is the wider of two different
/// kinds.
pub(crate) fn feeds(narrow: (TileKind, LineRules), wide: (TileKind, LineRules)) -> bool {
    narrow.0 != wide.0 && narrow.1.family.joins(wide.1.family) && narrow.1.width < wide.1.width
}

#[derive(Debug)]
pub(crate) struct Links {
    hexes: BTreeMap<Hex, LineHex>,
}

impl Links {
    pub(crate) fn new(map: &TileMap, seed: u64) -> Links {
        let mut linked = candidates(map);
        one_way_in(map, &mut linked);
        thin(map, &mut linked);
        let mut hexes = BTreeMap::new();
        for (hex, kind) in map.hexes() {
            let Role::Line(line_rules) = rules(kind).role else {
                continue;
            };
            let linked_doors: Vec<usize> = (0..6)
                .filter(|direction| linked.contains(&pair(hex, hex.neighbour(*direction))))
                .collect();
            let feeders: Vec<usize> = linked_doors
                .iter()
                .filter(|direction| {
                    line_of(map, hex.neighbour(**direction))
                        .is_some_and(|narrow| feeds(narrow, (kind, line_rules)))
                })
                .copied()
                .collect();
            let mut own: Vec<usize> = linked_doors
                .iter()
                .filter(|door| !feeders.contains(door))
                .copied()
                .collect();
            if line_rules.family.is_water() {
                take_open_water(map, hex, &mut own);
            }
            let axis =
                (cell_hash(seed, i64::from(hex.q), i64::from(hex.r), SALT_AXIS) % 3) as usize;
            let (own, feeders, tails) = settle(own, feeders, axis);
            let mut links = own;
            links.extend(&feeders);
            links.sort_unstable();
            hexes.insert(
                hex,
                LineHex {
                    kind,
                    rules: line_rules,
                    links,
                    feeders,
                    tails,
                },
            );
        }
        let continued: Vec<(Hex, usize)> = hexes
            .iter()
            .filter_map(|(hex, line_hex)| {
                let own = line_hex.own_links();
                let [only] = own.as_slice() else {
                    return None;
                };
                continuing_tail(&hexes, *hex, line_hex, *only)
                    .filter(|tail| !line_hex.feeders.contains(tail))
                    .map(|tail| (*hex, tail))
            })
            .collect();
        for (hex, tail) in continued {
            if let Some(line_hex) = hexes.get_mut(&hex) {
                line_hex.tails = vec![tail];
            }
        }
        Links { hexes }
    }

    /// The line directions of `hex`, if it is a line hex.
    pub(crate) fn get(&self, hex: Hex) -> Option<&LineHex> {
        self.hexes.get(&hex)
    }

    /// Every line hex, in a fixed order.
    pub(crate) fn hexes(&self) -> impl Iterator<Item = (Hex, &LineHex)> + '_ {
        self.hexes.iter().map(|(hex, line_hex)| (*hex, line_hex))
    }
}

fn pair(first: Hex, second: Hex) -> Pair {
    if first <= second {
        (first, second)
    } else {
        (second, first)
    }
}

/// Every pair of adjacent hexes that could be linked: two lines of one family,
/// and a water line and a pond.
fn candidates(map: &TileMap) -> BTreeSet<Pair> {
    let mut linked = BTreeSet::new();
    for (hex, kind) in map.hexes() {
        let Role::Line(line_rules) = rules(kind).role else {
            continue;
        };
        for neighbour in hex.neighbours() {
            let Some(beside) = map.kind_at(neighbour) else {
                continue;
            };
            let joins = match rules(beside).role {
                Role::Line(other) => line_rules.family.joins(other.family),
                Role::Pool(_) => line_rules.family.is_water(),
                Role::Ground(_) | Role::OpenWater(_) => false,
            };
            if joins {
                linked.insert(pair(hex, neighbour));
            }
        }
    }
    linked
}

/// The own links, feeders and tails of a hex once its links are found. The
/// doors where the line's own course ends (its tails) must not be doors a
/// narrower line runs in by: where one is, that link is a link of the hex's own
/// line after all (as between two kinds of one width), and the two lines end
/// at the shared door.
fn settle(
    mut own: Vec<usize>,
    mut feeders: Vec<usize>,
    axis: usize,
) -> (Vec<usize>, Vec<usize>, Vec<usize>) {
    loop {
        let tails = match own.as_slice() {
            [only] => vec![opposite(*only)],
            [] => {
                let chosen = (0..3)
                    .map(|step| (axis + step) % 3)
                    .find(|candidate| {
                        !feeders.contains(candidate) && !feeders.contains(&(candidate + 3))
                    })
                    .unwrap_or(axis);
                vec![chosen, chosen + 3]
            }
            _ => Vec::new(),
        };
        let stuck: Vec<usize> = feeders
            .iter()
            .filter(|door| tails.contains(door))
            .copied()
            .collect();
        if stuck.is_empty() {
            return (own, feeders, tails);
        }
        feeders.retain(|door| !stuck.contains(door));
        own.extend(stuck);
        own.sort_unstable();
    }
}

/// Where the last hex of a line ends, when the hex before it crosses by two
/// doors 120 degrees apart: the door that carries the line straight on, which
/// is the one of the two doors 120 degrees from the link that the chord
/// between the doors of the hex before it points at. In a column of tiles the
/// doors all lie on one straight line, and the end must not turn off it. `None`
/// where the hex before is anything else (a bend, a straight run, an end, a
/// junction, a pond): the end is the opposite door then.
fn continuing_tail(
    hexes: &BTreeMap<Hex, LineHex>,
    hex: Hex,
    line_hex: &LineHex,
    link: usize,
) -> Option<usize> {
    let before = hex.neighbour(link);
    let behind = hexes.get(&before)?;
    if behind.kind != line_hex.kind || behind.has_arms() {
        return None;
    }
    let door_back = opposite(link);
    let directions = behind.own_directions();
    let other = *directions.iter().find(|door| **door != door_back)?;
    if directions.len() != 2 || !matches!((other + 6 - door_back) % 6, 2 | 4) {
        return None;
    }
    let chord = door_point(before.door_key(door_back)) - door_point(before.door_key(other));
    let entry = door_point(hex.door_key(link));
    [(link + 2) % 6, (link + 4) % 6]
        .into_iter()
        .map(|tail| {
            let across = door_point(hex.door_key(tail)) - entry;
            let along = across.x * chord.x + across.y * chord.y;
            (tail, along / (across.length() * chord.length()))
        })
        .max_by(|one, other| one.1.total_cmp(&other.1))
        .map(|(tail, _)| tail)
}

/// The kind and rules of the line at `hex`; `None` for anything else.
fn line_of(map: &TileMap, hex: Hex) -> Option<(TileKind, LineRules)> {
    let kind = map.kind_at(hex)?;
    line_rules_of(kind).map(|line_rules| (kind, line_rules))
}

fn line_rules_of(kind: TileKind) -> Option<LineRules> {
    match rules(kind).role {
        Role::Line(line_rules) => Some(line_rules),
        Role::Ground(_) | Role::OpenWater(_) | Role::Pool(_) => None,
    }
}

/// How many sixty-degree steps apart two doors are, 0 to 3.
fn turn(first: usize, second: usize) -> usize {
    let difference = (first + 6 - second % 6) % 6;
    difference.min(6 - difference)
}

/// Whether the line at `hex` runs straight through it by its links to hexes of
/// its own kind: exactly two of them, on opposite doors.
fn runs_straight(map: &TileMap, linked: &BTreeSet<Pair>, hex: Hex) -> bool {
    let kind = map.kind_at(hex);
    let own: Vec<usize> = (0..6)
        .filter(|direction| {
            let beside = hex.neighbour(*direction);
            map.kind_at(beside) == kind && linked.contains(&pair(hex, beside))
        })
        .collect();
    matches!(own.as_slice(), [first, second] if *second == opposite(*first))
}

/// Step 2: a line tile that touches a run of a wider line it joins is linked to
/// one tile of it only, the one most nearly straight ahead (see the module doc).
fn one_way_in(map: &TileMap, linked: &mut BTreeSet<Pair>) {
    for (hex, _) in map.hexes() {
        let Some(narrow) = line_of(map, hex) else {
            continue;
        };
        for wide_kind in TileKind::ALL {
            let Some(wide_rules) = line_rules_of(wide_kind) else {
                continue;
            };
            if !feeds(narrow, (wide_kind, wide_rules)) {
                continue;
            }
            // The doors to tiles of the wider kind the tile is linked to.
            let doors: Vec<usize> = (0..6)
                .filter(|direction| {
                    let beside = hex.neighbour(*direction);
                    map.kind_at(beside) == Some(wide_kind) && linked.contains(&pair(hex, beside))
                })
                .collect();
            // Its other links: where its own run goes on.
            let others: Vec<usize> = (0..6)
                .filter(|direction| {
                    !doors.contains(direction)
                        && linked.contains(&pair(hex, hex.neighbour(*direction)))
                })
                .collect();
            for run in runs_of(&doors, hex, linked) {
                if run.len() < 2 {
                    continue;
                }
                let kept = *run
                    .iter()
                    .min_by_key(|door| {
                        let beside = hex.neighbour(**door);
                        let ahead = others
                            .iter()
                            .map(|other| turn(**door, opposite(*other)))
                            .min()
                            .unwrap_or(0);
                        (
                            ahead,
                            Reverse(runs_straight(map, linked, beside)),
                            pair(hex, beside),
                        )
                    })
                    .expect("a run has a tile");
                for door in run.into_iter().filter(|door| *door != kept) {
                    linked.remove(&pair(hex, hex.neighbour(door)));
                }
            }
        }
    }
}

/// The doors of `doors` grouped into runs of tiles that touch each other and
/// are linked to each other, going round the hex.
fn runs_of(doors: &[usize], hex: Hex, linked: &BTreeSet<Pair>) -> Vec<Vec<usize>> {
    let joined = |first: usize, second: usize| {
        doors.contains(&first)
            && doors.contains(&second)
            && linked.contains(&pair(hex.neighbour(first), hex.neighbour(second)))
    };
    let mut runs: Vec<Vec<usize>> = Vec::new();
    let mut taken = [false; 6];
    for &start in doors {
        if taken[start] {
            continue;
        }
        let mut run = vec![start];
        taken[start] = true;
        let mut frontier = vec![start];
        while let Some(door) = frontier.pop() {
            for next in [(door + 1) % 6, (door + 5) % 6] {
                if !taken[next] && joined(door, next) {
                    taken[next] = true;
                    run.push(next);
                    frontier.push(next);
                }
            }
        }
        run.sort_unstable();
        runs.push(run);
    }
    runs
}

/// How poor a link is to keep: 0 between two kinds of line, 1 between a line
/// and a pond, 2 between two lines of one kind. The poorest goes first.
fn keep_rank(map: &TileMap, (first, second): Pair) -> u8 {
    let kinds = (map.kind_at(first), map.kind_at(second));
    let is_pond =
        |kind: Option<TileKind>| kind.is_some_and(|kind| matches!(rules(kind).role, Role::Pool(_)));
    if is_pond(kinds.0) || is_pond(kinds.1) {
        1
    } else if kinds.0 == kinds.1 {
        2
    } else {
        0
    }
}

/// How many of the two hexes of `removed` would have exactly two links that
/// are opposite doors if `removed` were not linked. A pond has no doors and
/// does not count.
fn straight_without(map: &TileMap, linked: &BTreeSet<Pair>, removed: Pair) -> usize {
    [removed.0, removed.1]
        .into_iter()
        .filter(|hex| {
            let is_line = map
                .kind_at(*hex)
                .is_some_and(|kind| matches!(rules(kind).role, Role::Line(_)));
            let remaining: Vec<usize> = (0..6)
                .filter(|direction| {
                    let other = pair(*hex, hex.neighbour(*direction));
                    other != removed && linked.contains(&other)
                })
                .collect();
            is_line
                && matches!(remaining.as_slice(), [first, second] if *second == opposite(*first))
        })
        .count()
}

/// Drops one link of every triangle of linked hexes, in hex order and, for each
/// hex, in direction order: the hex and its neighbours in directions `d` and `d + 1`.
fn thin(map: &TileMap, linked: &mut BTreeSet<Pair>) {
    for (hex, _) in map.hexes() {
        for direction in 0..6 {
            let (second, third) = (hex.neighbour(direction), hex.neighbour(direction + 1));
            let sides = [pair(hex, second), pair(second, third), pair(hex, third)];
            if !sides.iter().all(|side| linked.contains(side)) {
                continue;
            }
            let dropped = sides
                .into_iter()
                .min_by_key(|side| {
                    (
                        keep_rank(map, *side),
                        Reverse(straight_without(map, linked, *side)),
                        Reverse(*side),
                    )
                })
                .expect("a triangle has three sides");
            linked.remove(&dropped);
        }
    }
}

/// Gives a water line with fewer than two links links to the open water beside
/// it until it has two, the direction most opposite to the link it has first
/// (the first in direction order when it has none).
fn take_open_water(map: &TileMap, hex: Hex, links: &mut Vec<usize>) {
    let mut open: Vec<usize> = (0..6)
        .filter(|direction| {
            map.kind_at(hex.neighbour(*direction))
                .is_some_and(|kind| matches!(rules(kind).role, Role::OpenWater(_)))
        })
        .collect();
    while links.len() < 2 {
        let chosen = match links.first() {
            Some(existing) => most_opposite(&open, *existing),
            None => open.first().copied(),
        };
        let Some(chosen) = chosen else { break };
        open.retain(|direction| *direction != chosen);
        links.push(chosen);
        links.sort_unstable();
    }
}
