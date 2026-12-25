//! What must hold of the timber on every map: the start maps of the three coasts at four sizes, forty seeds.

use std::collections::BTreeMap;

use super::site::{grazed, Site, DRY_METRES};
use crate::layout::{CrossingKind, Layout};
use crate::meet::Border;
use crate::parallel::in_parallel;
use crate::point::Point;
use crate::prop::{Prop, PropKind, RAIL_BAY_METRES, WIRE_BAY_METRES};
use crate::{Coast, Start, TileMap};

const SIZES: [(usize, usize); 4] = [(20, 16), (30, 26), (44, 36), (70, 70)];

fn ends(prop: &Prop) -> (Point, Point) {
    let [from, to] = [prop.from(), prop.to()].map(|(east, north)| Point::new(east, north));
    (from, to)
}

fn along(from: Point, to: Point, step: f64) -> impl Iterator<Item = Point> {
    let steps = (from.distance(to) / step).ceil().max(1.0) as usize;
    (0..=steps).map(move |index| from + (to - from) * (index as f64 / steps as f64))
}

fn crosses(first: (Point, Point), second: (Point, Point)) -> bool {
    let one = first.1 - first.0;
    let other = second.1 - second.0;
    let denominator = one.x * other.y - one.y * other.x;
    if denominator == 0.0 {
        return false;
    }
    let between = second.0 - first.0;
    let on_first = (between.x * other.y - between.y * other.x) / denominator;
    let on_second = (between.x * one.y - between.y * one.x) / denominator;
    (0.0..=1.0).contains(&on_first) && (0.0..=1.0).contains(&on_second)
}

/// The key of a place, to a centimetre.
fn key(point: Point) -> (i64, i64) {
    (
        (point.x * 100.0).round() as i64,
        (point.y * 100.0).round() as i64,
    )
}

/// The faults of one map, each a line.
fn faults(layout: &Layout) -> Vec<String> {
    let site = Site::new(layout);
    let props = layout.props();
    let mut faults = Vec::new();
    let held: BTreeMap<(i64, i64), PropKind> = props
        .iter()
        .flat_map(|prop| match prop.kind() {
            PropKind::Post => vec![(key(ends(prop).0), prop.kind())],
            PropKind::Gate => vec![
                (key(ends(prop).0), prop.kind()),
                (key(ends(prop).1), prop.kind()),
            ],
            _ => Vec::new(),
        })
        .collect();
    let path_segments: Vec<(Point, Point)> = layout
        .paths
        .iter()
        .flat_map(|path| path.line.windows(2).map(|pair| (pair[0], pair[1])))
        .collect();
    for prop in props {
        let (from, to) = ends(prop);
        let mut fault = |what: &str| {
            faults.push(format!(
                "{} at ({:.1}, {:.1}): {what}",
                prop.kind().name(),
                from.x,
                from.y
            ));
        };
        match prop.kind() {
            PropKind::Post => {
                if site.wet(from) {
                    fault("its post stands in water");
                }
            }
            PropKind::RailBay | PropKind::WireBay | PropKind::Stile => {
                let longest = match prop.kind() {
                    PropKind::WireBay => WIRE_BAY_METRES,
                    _ => RAIL_BAY_METRES,
                };
                if from.distance(to) > longest + 0.35 {
                    fault("longer than its bay");
                }
                if !held.contains_key(&key(from)) || !held.contains_key(&key(to)) {
                    fault("does not meet a post");
                }
                for at in along(from, to, 0.2) {
                    if site.wet(at) {
                        fault("runs through water");
                        break;
                    }
                }
                if layout
                    .trees
                    .iter()
                    .any(|tree| tree.point.distance_to_segment(from, to) < 0.35)
                {
                    fault("runs through a trunk");
                }
                if prop.kind() != PropKind::Stile
                    && path_segments
                        .iter()
                        .any(|segment| crosses((from, to), *segment))
                {
                    fault("crosses a path without a gate or a stile");
                }
                match (site.height(from), site.height(to)) {
                    (Some(one), Some(other)) if (one - other).abs() < 1.8 => {}
                    _ => fault("its ends differ too much in height"),
                }
            }
            PropKind::Gate => {
                if site.wet(from) || site.wet(to) {
                    fault("its post stands in water");
                }
            }
            PropKind::Bridge | PropKind::PlankBridge => {
                for end in [from, to] {
                    if site.height(end).is_none_or(|height| height < DRY_METRES)
                        || site.water_within(end, 0.0).is_some()
                    {
                        fault("does not reach a bank");
                    }
                }
                if !along(from, to, 0.25).any(|at| site.water_within(at, 0.0).is_some()) {
                    fault("is over no water");
                }
                if from.distance(to) > 22.0 {
                    fault("is longer than any water it could cross");
                }
                match (site.height(from), site.height(to)) {
                    (Some(one), Some(other)) if (one - other).abs() < 2.0 => {}
                    _ => fault("its ends differ too much in height"),
                }
            }
        }
    }
    // every water a path crosses has its bridge
    for path in &layout.paths {
        for crossing in &path.crossings {
            if matches!(crossing.kind, CrossingKind::Bridge { .. })
                && !props.iter().any(|prop| {
                    let (from, to) = ends(prop);
                    matches!(prop.kind(), PropKind::Bridge | PropKind::PlankBridge)
                        && crossing.point.distance_to_segment(from, to) < 2.5
                })
            {
                faults.push(format!(
                    "no bridge at ({:.1}, {:.1})",
                    crossing.point.x, crossing.point.y
                ));
            }
        }
    }
    faults
}

/// Of the border of every grazed field on undrained ground, how many metres are looked at and how many of
/// them a fence, a gate or a stile stands along.
fn closed(layout: &Layout) -> (usize, usize) {
    let site = Site::new(layout);
    let bars: Vec<(Point, Point)> = layout
        .props()
        .iter()
        .filter(|prop| {
            matches!(
                prop.kind(),
                PropKind::RailBay | PropKind::WireBay | PropKind::Gate | PropKind::Stile
            )
        })
        .map(ends)
        .collect();
    let (mut looked, mut kept) = (0, 0);
    for chain in &layout.chains {
        let (left, right) = chain.grounds;
        if !matches!(chain.border, Some(Border::Fence | Border::Fade))
            || grazed(Some(left)) == grazed(Some(right))
        {
            continue;
        }
        for pair in chain.line.windows(2) {
            for at in along(pair[0], pair[1], 1.0) {
                // where no fence can stand: water, a trunk, a path's edge, a cliff
                if site.ditched(at)
                    || site.wet(at)
                    || site.trunk(at, 1.0).is_some()
                    || site.path_edge(at, 2.0) < 1.5
                    || site.drop_near(at).is_some()
                {
                    continue;
                }
                looked += 1;
                kept += usize::from(
                    bars.iter()
                        .any(|(from, to)| at.distance_to_segment(*from, *to) < 1.5),
                );
            }
        }
    }
    (looked, kept)
}

/// Checks every start map of the three coasts at `sizes` for the seeds up to `seeds`, and gives how many
/// of each prop they have.
fn stands_right(sizes: &[(usize, usize)], seeds: u64) -> BTreeMap<PropKind, usize> {
    let maps: Vec<(Coast, usize, usize, u64)> = Coast::ALL
        .into_iter()
        .flat_map(|coast| {
            sizes.iter().flat_map(move |&(columns, rows)| {
                (1..=seeds).map(move |seed| (coast, columns, rows, seed))
            })
        })
        .collect();
    let found = in_parallel(&maps, |&(coast, columns, rows, seed)| {
        let start = Start::new(columns, rows).unwrap().with_coast(coast);
        let layout = Layout::new(&TileMap::started(&start, seed), seed);
        let faults = faults(&layout);
        let (looked, kept) = closed(&layout);
        let mut counts: BTreeMap<PropKind, usize> = BTreeMap::new();
        for prop in layout.props() {
            *counts.entry(prop.kind()).or_default() += 1;
        }
        (
            format!("{} {columns}x{rows} seed {seed}", coast.name()),
            faults,
            (looked, kept),
            counts,
        )
    });
    let mut all: BTreeMap<PropKind, usize> = BTreeMap::new();
    let (mut looked, mut kept, mut faulty) = (0, 0, Vec::new());
    for (name, faults, closed, counts) in found {
        (looked, kept) = (looked + closed.0, kept + closed.1);
        for (kind, count) in counts {
            *all.entry(kind).or_default() += count;
        }
        if !faults.is_empty() {
            faulty.push(format!(
                "{name}: {} faults, first: {}",
                faults.len(),
                faults[0]
            ));
        }
    }
    eprintln!("props over all maps: {all:?}; borders closed {kept} of {looked} m");
    assert!(
        faulty.is_empty(),
        "{} maps with faults:\n{}",
        faulty.len(),
        faulty[..faulty.len().min(30)].join("\n")
    );
    assert!(
        kept * 100 >= looked * 97,
        "borders closed {kept} of {looked} m"
    );
    all
}

#[test]
fn the_timber_of_small_start_maps_stands_right() {
    stands_right(&SIZES[..2], 8);
}

#[test]
#[ignore = "480 maps, two minutes: run when the rules of the props change"]
fn the_timber_of_every_start_map_stands_right() {
    let all = stands_right(&SIZES, 40);
    for kind in PropKind::ALL {
        assert!(
            all.get(&kind).is_some_and(|count| *count > 0),
            "no {kind:?}"
        );
    }
}
