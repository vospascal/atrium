//! The gates, stiles and junction posts a path calls for that no fence's own opening gives: a gate on the
//! dam where a path comes off its bridge into a polder's field, one where a path comes into such a field
//! through its ditch line, and a post where two paths meet.

use super::built::Built;
use super::line::crossing;
use super::runs::{stretch_stands, string, Opening};
use super::site::{grazed, Site};
use crate::layout::CrossingKind;
use crate::point::Point;
use crate::prop::{Prop, PropKind, RAIL_BAY_METRES};
use crate::way::WayKind;

/// How far past a bridge's end the field it leads into is looked for, in metres.
const INTO_FIELD: f64 = 2.0;

/// How far past a bridge's end its gate hangs, in metres.
const PAST_BRIDGE: f64 = 0.6;

/// The path may be this far aside of the bridge's line where its gate hangs, in metres.
const OFF_THE_BRIDGE: f64 = 0.4;

/// The rails beside a gate at a bridge go to the water by at most three bays and not less than this, in
/// metres, and the water is looked for in steps.
const LONGEST_WING: f64 = 3.0 * RAIL_BAY_METRES;
const SHORTEST_WING: f64 = 0.6;
const WING_STEP: f64 = 0.1;

/// So far from the gate's post, in metres, its rails are off the path.
const OFF_THE_PATH: f64 = 0.8;

/// How far from a fork of paths its post stands, past the wider path's edge, in metres.
const BESIDE_FORK: f64 = 0.5;

/// The nearest path to `point` within `reach` metres: its sort.
fn path_at(site: &Site, point: Point, reach: f64) -> Option<WayKind> {
    let mut nearest: Option<(f64, usize)> = None;
    site.paths.within(point, reach, |segment| {
        let distance = segment.distance(point);
        if distance < reach && nearest.is_none_or(|(least, _)| distance < least) {
            nearest = Some((distance, segment.owner));
        }
    });
    nearest.map(|(_, owner)| site.layout.paths[owner].kind)
}

/// The posts of a gate or a stile across the path at `at`, which runs `way`, or `None` where one cannot stand.
fn across(
    site: &Site,
    opening: Opening,
    at: Point,
    way: Point,
    built: &Built,
) -> Option<(Point, Point)> {
    let out = Point::new(-way.y, way.x) * (opening.length() / 2.0);
    let (from, to) = (at + out, at - out);
    let stands = ![from, to, at].iter().any(|place| site.wet(*place))
        && !built.opening_near(at, 3.0)
        && !built.crossed(from, to);
    stands.then_some((from, to))
}

/// Where the rails from a gate's post at `post` come to the water beside the bridge, so that stock does not
/// walk round the gate: the nearest water between straight `out` from the path and as far `back`
/// along the bridge.
fn waterside(site: &Site, post: Point, out: Point, back: Point) -> Option<Point> {
    let mut nearest: Option<(f64, Point)> = None;
    for turn in 0..=3 {
        let (sine, cosine) = (f64::from(turn) * std::f64::consts::PI / 12.0).sin_cos();
        let way = out * cosine + back * sine;
        let most = nearest.map_or(LONGEST_WING, |(reach, _)| reach);
        let wet = (1..)
            .map(|step| f64::from(step) * WING_STEP)
            .take_while(|reach| *reach < most)
            // the post itself stands at its own path's edge
            .take_while(|reach| {
                *reach < OFF_THE_PATH || site.path_edge(post + way * *reach, 0.1) >= 0.0
            })
            .find(|reach| site.wet(post + way * *reach));
        let end = wet.map(|wet| (wet, post + way * (wet - WING_STEP)));
        if let Some((_, end)) = end.filter(|(wet, end)| {
            *wet > SHORTEST_WING && stretch_stands(site, post + way * 0.05, *end)
        }) {
            nearest = wet.map(|wet| (wet, end));
        }
    }
    nearest.map(|(_, end)| end)
}

/// One gate on each bridge that comes off into a polder's grazed field, at the end where rails shut both
/// sides of it.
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
            // where the path bends away at once a gate square to the bridge would stand half beside it
            let Some(kind) = path_at(site, at, OFF_THE_BRIDGE) else {
                continue;
            };
            let opening = Opening::for_path(site, kind, at);
            let Some((from, to)) = across(site, opening, at, way, built) else {
                continue;
            };
            let (out, back) = (Point::new(-way.y, way.x), way * -1.0);
            let (Some(beside), Some(beyond)) = (
                waterside(site, from, out, back),
                waterside(site, to, out * -1.0, back),
            ) else {
                continue;
            };
            opening.stand(built, from, to);
            string(site, PropKind::RailBay, from, beside, built);
            string(site, PropKind::RailBay, to, beyond, built);
            break;
        }
    }
}

/// Where a path comes through a polder's ditch line into a grazed field and no run of fence opened for it.
/// A path through a hedge gets nothing: the map draws no hedge to hang a gate in.
pub(super) fn field_gates(site: &Site, built: &mut Built) {
    for path in &site.layout.paths {
        for crossing in &path.crossings {
            let at = crossing.point;
            if crossing.kind != CrossingKind::Gate || built.opening_near(at, 4.0) {
                continue;
            }
            let into_field = site.ditched(at)
                && [1.5, -1.5]
                    .iter()
                    .any(|far| grazed(site.ground(at + crossing.direction * *far)));
            if into_field {
                let opening = Opening::for_path(site, path.kind, at);
                if let Some((from, to)) = across(site, opening, at, crossing.direction, built) {
                    opening.stand(built, from, to);
                }
            }
        }
    }
}

/// A post beside every place two paths meet or cross, but where a fence stands there already.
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
                    if let Some((on_first, _)) =
                        crossing((pair[0], pair[1]), (stretch[0], stretch[1]))
                    {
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
        let spot = [at + out, at - out].into_iter().find(|spot| {
            !site.wet(*spot)
                && site.path_edge(*spot, 1.0) > 0.2
                && !built.fenced(*spot, BESIDE_FORK)
        });
        if let Some(spot) = spot {
            built.post(spot);
        }
    }
}
