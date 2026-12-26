//! What must hold of the timber on every map: the start maps of the three coasts at four sizes, forty seeds.

mod meetings;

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
    if denominator.abs() < 1e-9 {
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

/// How far along `line` the point of it nearest `to` is, and how far off `to` is.
fn along_line(line: &[Point], to: Point) -> (f64, f64) {
    let (mut far, mut nearest) = (0.0, (0.0, f64::INFINITY));
    for pair in line.windows(2) {
        let length = pair[0].distance(pair[1]);
        let off = to.distance_to_segment(pair[0], pair[1]);
        if off < nearest.1 {
            let into = (to.distance(pair[0]).powi(2) - off * off).max(0.0).sqrt();
            nearest = (far + into.min(length), off);
        }
        far += length;
    }
    nearest
}

/// What is wrong with a map's timber, and which piece of it where.
struct Fault {
    what: &'static str,
    place: String,
}

/// The faults of one map.
fn faults(layout: &Layout) -> Vec<Fault> {
    let site = Site::new(layout);
    let props = layout.props();
    let mut faults: Vec<Fault> = meetings::faults(&site, props)
        .into_iter()
        .map(|(what, at)| Fault {
            what,
            place: format!("({:.1}, {:.1})", at.x, at.y),
        })
        .collect();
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
    let bayed: std::collections::BTreeSet<(i64, i64)> = props
        .iter()
        .filter(|prop| matches!(prop.kind(), PropKind::RailBay | PropKind::WireBay))
        .flat_map(|prop| [key(ends(prop).0), key(ends(prop).1)])
        .collect();
    let path_segments: Vec<(Point, Point)> = layout
        .paths
        .iter()
        .flat_map(|path| path.line.windows(2).map(|pair| (pair[0], pair[1])))
        .collect();
    for prop in props {
        let (from, to) = ends(prop);
        let mut fault = |what: &'static str| {
            faults.push(Fault {
                what,
                place: format!("{} at ({:.1}, {:.1})", prop.kind().name(), from.x, from.y),
            });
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
                // a polder's stile may stand on a dam between ditches instead
                if prop.kind() == PropKind::Stile
                    && !site.ditched(from)
                    && !(bayed.contains(&key(from)) && bayed.contains(&key(to)))
                {
                    fault("has no fence on both sides of it");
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
                    if !path_segments
                        .iter()
                        .any(|(one, other)| end.distance_to_segment(*one, *other) < 0.3)
                    {
                        fault("is not on its path at an end");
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
            if !matches!(crossing.kind, CrossingKind::Bridge { .. }) {
                continue;
            }
            // a path that bends over wide water is bridged straight from bank to bank, so the crossing may
            // lie well off the deck: then the deck's ends are on the path, one either side of it
            let crossed = along_line(&path.line, crossing.point).0;
            if !props.iter().any(|prop| {
                let (from, to) = ends(prop);
                let [one, other] = [from, to].map(|end| along_line(&path.line, end));
                matches!(prop.kind(), PropKind::Bridge | PropKind::PlankBridge)
                    && (crossing.point.distance_to_segment(from, to) < 2.5
                        || (one.1 < 0.3
                            && other.1 < 0.3
                            && (one.0.min(other.0)..=one.0.max(other.0)).contains(&crossed)))
            }) {
                faults.push(Fault {
                    what: "a path crosses water without a bridge",
                    place: format!("({:.1}, {:.1})", crossing.point.x, crossing.point.y),
                });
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
                // where no fence can stand: water, a trunk, a path's edge, a cliff, a dike
                if site.ditched(at)
                    || site.wet(at)
                    || site.trunk(at, 1.0).is_some()
                    || site.path_edge(at, 2.0) < 1.5
                    || site.drop_near(at).is_some()
                    || !site.off_dikes(at, 0.0)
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
    // how many of each fault, on how many maps, and the first of them
    let mut kinds: BTreeMap<&str, (usize, usize, String)> = BTreeMap::new();
    for (name, faults, closed, counts) in found {
        (looked, kept) = (looked + closed.0, kept + closed.1);
        for (kind, count) in counts {
            *all.entry(kind).or_default() += count;
        }
        let mut here: BTreeMap<&str, usize> = BTreeMap::new();
        for fault in &faults {
            *here.entry(fault.what).or_default() += 1;
            kinds
                .entry(fault.what)
                .or_insert_with(|| (0, 0, format!("{name} {}", fault.place)));
        }
        for (what, count) in &here {
            let kind = kinds.get_mut(what).expect("counted above");
            (kind.0, kind.1) = (kind.0 + count, kind.1 + 1);
        }
        if let Some(first) = faults.first() {
            faulty.push(format!(
                "{name}: {here:?}, first: {} {}",
                first.what, first.place
            ));
        }
    }
    for (what, (count, maps, first)) in &kinds {
        eprintln!("{count} on {maps} maps: {what}, first: {first}");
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
