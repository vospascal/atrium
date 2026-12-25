//! The gates, stiles and junction posts a path calls for that no fence's own opening gives: a gate on the
//! dam where a path comes off its bridge into a polder's field, one in a hedge or a polder's fence, and a
//! post where two paths meet.

use super::runs::{bay_stands, Built, Opening};
use super::site::{grazed, Site};
use crate::layout::index::{Segment, SegmentIndex};
use crate::layout::CrossingKind;
use crate::meet::Border;
use crate::point::Point;
use crate::prop::{Prop, PropKind, RAIL_BAY_METRES};
use crate::way::WayKind;

/// How far past a bridge's end the field it leads into is looked for, in metres.
const INTO_FIELD: f64 = 2.0;

/// How far past a bridge's end its gate hangs, in metres.
const PAST_BRIDGE: f64 = 0.6;

/// How far from a fork of paths its post stands, past the wider path's edge, in metres.
const BESIDE_FORK: f64 = 0.5;

/// The nearest path to `point` within 3 m: its sort.
fn path_at(site: &Site, point: Point) -> Option<WayKind> {
    let mut nearest: Option<(f64, usize)> = None;
    site.paths.within(point, 3.0, |segment| {
        let distance = segment.distance(point);
        if nearest.is_none_or(|(least, _)| distance < least) {
            nearest = Some((distance, segment.owner));
        }
    });
    nearest.map(|(_, owner)| site.layout.paths[owner].kind)
}

/// A gate or a stile across the path at `at`, which runs `way`, with its posts.
fn across(site: &Site, opening: Opening, at: Point, way: Point, built: &mut Built) -> bool {
    let out = Point::new(-way.y, way.x) * (opening.length() / 2.0);
    let (from, to) = (at + out, at - out);
    if site.wet(from) || site.wet(to) || site.wet(at) || built.opening_near(at, 3.0) {
        return false;
    }
    opening.stand(built, from, to);
    true
}

/// A rail bay from a gate's post out to the water beside the dam, so that stock does not walk round it.
fn wing(site: &Site, post: Point, out: Point, built: &mut Built) {
    let mut reach: f64 = 0.0;
    while reach + 0.25 <= RAIL_BAY_METRES {
        let next = post + out * (reach + 0.25);
        if site.wet(next) || site.path_edge(next, 1.0) < 0.0 {
            break;
        }
        reach += 0.25;
    }
    let end = post + out * reach;
    if reach >= 0.6 && bay_stands(site, post + out * 0.05, built.place(end)) {
        built.bay(PropKind::RailBay, post, end);
    }
}

/// One gate on each bridge that comes off into a polder's grazed field, at that end.
pub(super) fn dam_gates(site: &Site, bridges: &[Prop], built: &mut Built) {
    for bridge in bridges {
        let ends = [bridge.from(), bridge.to()].map(|(east, north)| Point::new(east, north));
        for (end, other) in [(ends[0], ends[1]), (ends[1], ends[0])] {
            let along = end - other;
            let way = along * (1.0 / along.length().max(1e-9));
            let field = end + way * INTO_FIELD;
            if !(site.ditched(field) && grazed(site.ground(field)) && !site.wet(field)) {
                continue;
            }
            let at = end + way * PAST_BRIDGE;
            let kind = path_at(site, at).unwrap_or(WayKind::Footpath);
            let opening = Opening::for_path(site, kind, at);
            if across(site, opening, at, way, built) {
                let out = Point::new(-way.y, way.x);
                let half = opening.length() / 2.0;
                wing(site, at + out * half, out, built);
                wing(site, at - out * half, out * -1.0, built);
                break;
            }
        }
    }
}

/// Where a path goes through a hedge, or through a fence that stands in a polder's field and no run of
/// fence opened for it.
pub(super) fn hedge_gates(site: &Site, built: &mut Built) {
    let hedges: Vec<Segment> = site
        .layout
        .chains
        .iter()
        .enumerate()
        .filter(|(_, chain)| chain.border == Some(Border::Hedge))
        .flat_map(|(owner, chain)| {
            chain.line.windows(2).map(move |pair| Segment {
                start: pair[0],
                end: pair[1],
                owner,
            })
        })
        .collect();
    let hedges = SegmentIndex::new(site.layout.bounds, hedges);
    for path in &site.layout.paths {
        for crossing in &path.crossings {
            let at = crossing.point;
            if crossing.kind != CrossingKind::Gate || built.opening_near(at, 4.0) {
                continue;
            }
            let hedged = hedges.nearest(at, 2.0, |_| true) < 1.0;
            let into_field = site.ditched(at)
                && [1.5, -1.5]
                    .iter()
                    .any(|far| grazed(site.ground(at + crossing.direction * *far)));
            if hedged || into_field {
                let opening = Opening::for_path(site, path.kind, at);
                across(site, opening, at, crossing.direction, built);
            }
        }
    }
}

/// A post beside every place two paths meet or cross.
pub(super) fn junction_posts(site: &Site, built: &mut Built) {
    let paths = &site.layout.paths;
    let mut forks: Vec<(Point, Point, f64)> = Vec::new();
    for (place, path) in paths.iter().enumerate() {
        for other in &paths[place + 1..] {
            let widest = path.width().max(other.width());
            let mut meet = |at: Point, way: Point| {
                if forks.iter().all(|(fork, ..)| fork.distance(at) > 4.0) {
                    forks.push((at, way, widest));
                }
            };
            for pair in path.line.windows(2) {
                let along = pair[1] - pair[0];
                let way = along * (1.0 / along.length().max(1e-9));
                for stretch in other.line.windows(2) {
                    let second = stretch[1] - stretch[0];
                    let denominator = along.x * second.y - along.y * second.x;
                    if denominator == 0.0 {
                        continue;
                    }
                    let between = stretch[0] - pair[0];
                    let on_first = (between.x * second.y - between.y * second.x) / denominator;
                    let on_second = (between.x * along.y - between.y * along.x) / denominator;
                    if (0.0..=1.0).contains(&on_first) && (0.0..=1.0).contains(&on_second) {
                        meet(pair[0] + along * on_first, way);
                    }
                }
                // a path that ends on another one forks off it
                for end in [other.line.first(), other.line.last()]
                    .into_iter()
                    .flatten()
                {
                    if end.distance_to_segment(pair[0], pair[1]) < 1.5 {
                        meet(*end, way);
                    }
                }
            }
        }
    }
    for (at, way, widest) in forks {
        let out = Point::new(-way.y, way.x) * (widest / 2.0 + BESIDE_FORK);
        let spot = [at + out, at - out]
            .into_iter()
            .find(|spot| !site.wet(*spot) && site.path_edge(*spot, 1.0) > 0.2);
        if let Some(spot) = spot {
            built.post(spot);
        }
    }
}
