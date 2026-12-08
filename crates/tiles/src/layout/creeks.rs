//! Tidal creeks: a region of a kind that has creeks (marsh) grows its own
//! branching water lines, so nobody places them.
//!
//! The roots of a region are its hexes that touch open water, or if there are
//! none its hexes on the rim of the map, or if there are none it has no creeks.
//! A breadth-first search from all roots at once gives every hex a parent, and
//! the creek tree's edges run from a hex through the door it shares with its
//! parent. The tree is turned into lines by repeatedly taking the deepest leaf
//! not yet on a line and walking towards the root until it meets a hex that is
//! already on a line, or leaves the region through its root's door. The first
//! line out of each root is wide, the later ones that branch off into it narrow.
//! Creeks wind: a spline through `centre, door, centre, ...`, warped, like a stream.

use std::collections::{BTreeMap, BTreeSet, VecDeque};

use crate::hex::{door_point, Hex};
use crate::kinds::{rules, CreekRules, LineFamily, Role, TileKind};
use crate::layout::curve;
use crate::layout::ground::Grounds;
use crate::layout::lines::{Line, Origin};
use crate::layout::warp::Warp;
use crate::point::Point;

pub(crate) fn build(grounds: &Grounds, warp: &Warp) -> Vec<Line> {
    let mut lines = Vec::new();
    for kind in TileKind::ALL {
        let Some(creek_rules) = rules(kind).creeks else {
            continue;
        };
        for region in regions_of(grounds, kind) {
            lines.extend(grow(grounds, warp, kind, creek_rules, &region));
        }
    }
    lines
}

/// The connected sets of hexes of `kind`, in a fixed order.
fn regions_of(grounds: &Grounds, kind: TileKind) -> Vec<BTreeSet<Hex>> {
    let mut seen: BTreeSet<Hex> = BTreeSet::new();
    let mut regions = Vec::new();
    for (start, found) in grounds.kinds() {
        if found != kind || !seen.insert(start) {
            continue;
        }
        let mut members = BTreeSet::from([start]);
        let mut frontier = vec![start];
        while let Some(hex) = frontier.pop() {
            for neighbour in hex.neighbours() {
                if grounds.kind(neighbour) == Some(kind) && members.insert(neighbour) {
                    seen.insert(neighbour);
                    frontier.push(neighbour);
                }
            }
        }
        regions.push(members);
    }
    regions
}

/// The roots of a region, each with the door its creek runs out through.
fn roots(grounds: &Grounds, region: &BTreeSet<Hex>) -> Vec<(Hex, usize)> {
    let open_water = |hex: Hex, direction: usize| {
        grounds
            .kind(hex.neighbour(direction))
            .is_some_and(|kind| matches!(rules(kind).role, Role::OpenWater(_)))
    };
    let by_water: Vec<(Hex, usize)> = region
        .iter()
        .filter_map(|hex| {
            (0..6)
                .find(|direction| open_water(*hex, *direction))
                .map(|direction| (*hex, direction))
        })
        .collect();
    if !by_water.is_empty() {
        return by_water;
    }
    region
        .iter()
        .filter_map(|hex| {
            (0..6)
                .find(|direction| grounds.on_rim(*hex, *direction))
                .map(|direction| (*hex, direction))
        })
        .collect()
}

/// The creeks of one region.
fn grow(
    grounds: &Grounds,
    warp: &Warp,
    kind: TileKind,
    creek_rules: CreekRules,
    region: &BTreeSet<Hex>,
) -> Vec<Line> {
    let roots = roots(grounds, region);
    if roots.is_empty() {
        return Vec::new();
    }
    let out_door: BTreeMap<Hex, usize> = roots.iter().copied().collect();

    // Breadth-first from every root at once: visit order is hex order, then direction order.
    let mut depth: BTreeMap<Hex, usize> = BTreeMap::new();
    let mut parent: BTreeMap<Hex, (Hex, usize)> = BTreeMap::new();
    let mut queue: VecDeque<Hex> = VecDeque::new();
    for (root, _) in &roots {
        depth.insert(*root, 0);
        queue.push_back(*root);
    }
    while let Some(hex) = queue.pop_front() {
        for direction in 0..6 {
            let next = hex.neighbour(direction);
            if region.contains(&next) && !depth.contains_key(&next) {
                depth.insert(next, depth[&hex] + 1);
                // The door a hex leaves through towards its parent faces back.
                parent.insert(next, (hex, crate::hex::opposite(direction)));
                queue.push_back(next);
            }
        }
    }

    let with_children: BTreeSet<Hex> = parent.values().map(|(hex, _)| *hex).collect();
    let mut leaves: Vec<Hex> = region
        .iter()
        .copied()
        .filter(|hex| depth.contains_key(hex) && !with_children.contains(hex))
        .collect();
    // Deepest first; equal depths in hex order.
    leaves.sort_by(|first, second| depth[second].cmp(&depth[first]).then(first.cmp(second)));

    let mut on_line: BTreeSet<Hex> = BTreeSet::new();
    let mut lines = Vec::new();
    for leaf in leaves {
        if on_line.contains(&leaf) {
            continue;
        }
        on_line.insert(leaf);
        let mut control: Vec<Point> = vec![leaf.centre()];
        let mut current = leaf;
        let reached_root = loop {
            match parent.get(&current) {
                Some((above, door)) => {
                    control.push(door_point(current.door_key(*door)));
                    control.push(above.centre());
                    if !on_line.insert(*above) {
                        break false;
                    }
                    current = *above;
                }
                None => {
                    control.push(door_point(current.door_key(out_door[&current])));
                    break true;
                }
            }
        };
        let points = curve::sample(&control, false)
            .points
            .into_iter()
            .map(|point| warp.apply(point))
            .collect();
        lines.push(Line {
            origin: Origin::Creek,
            kind,
            family: LineFamily::Water(creek_rules.channel),
            straight: false,
            width: if reached_root {
                creek_rules.main_width
            } else {
                creek_rules.branch_width
            },
            closed: false,
            control,
            points,
            stretches: Vec::new(),
            flow: None,
        });
    }
    lines
}
