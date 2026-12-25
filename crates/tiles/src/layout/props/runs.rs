//! A fenced line made into posts and bays. The line is walked in half-metre steps and kept where the rule
//! says and the ground takes it, made straight stretches, and set with posts no further apart than a bay.
//! Where a path crosses it, it opens: a gate or a stile stands in the opening.

use std::collections::HashMap;

use super::built::{cell, cells_round, Built, ALONGSIDE};
use super::ends::{comes_round, meet, turns_back};
use super::line::{crossing, unfolded, Measured, STEP};
use super::site::{Site, TRUNK_CLEARANCE};
use crate::point::Point;
use crate::prop::{
    PropKind, NARROW_GATE_METRES, RAIL_BAY_METRES, STILE_METRES, WIDE_GATE_METRES, WIRE_BAY_METRES,
};
use crate::way::WayKind;

/// How far a straight stretch of fence may lie from the line it stands for, in metres.
const STRAIGHT_WITHIN: f64 = 0.35;

/// A fence set back from a cliff's edge is evened over so many steps on either side of a place.
const EVENED_OVER: usize = 8;

/// Ground that rises or falls more than this over one step is too steep to fence: a bank or a cliff.
const STEEP_METRES: f64 = 0.8;

/// The most one end of a bay may stand over the other, in metres.
const STEEPEST_BAY_METRES: f64 = 1.6;

/// A fence keeps this far off a path's edge, in metres, but where it opens for that path.
const PATH_CLEAR: f64 = 0.15;

/// A stretch shorter than this, in metres, with no gate or stile at an end of it, is not built.
const SHORTEST: f64 = 1.5;

/// A path that crosses a fence at an angle with a sine less than this, some 37 degrees, slants through it.
const SLANTING: f64 = 0.6;

/// Such a fence turns to its gate this far off the path's edge, in metres.
const CLEAR_OF_SLANT: f64 = 0.8;

/// Two corners of a fence nearer to each other than this, in metres, are one corner.
const SHORTEST_STRETCH: f64 = 1.2;

/// A stile is narrower than its path, so its posts and the bays that come to them stand in from the path's
/// edge: within this of an opening's middle, in metres, a bay may, though its own middle by no more than
/// `IN_PATH`.
const AT_OPENING: f64 = 1.6;
const IN_PATH: f64 = 0.2;

/// A line that comes back within `ALONGSIDE` of itself after so many steps meets itself as it would another.
pub(super) const COMES_BACK_AFTER: usize = 20;

/// Within this of its own opening, in metres along it, a fence comes up to the path, and there another fence
/// is as near as `BESIDE_OPENING`.
const NEAR_OPENING: f64 = 2.0;
const BESIDE_OPENING: f64 = 0.9;

/// The cosine of the turns, 40 degrees each, that make a short bay between them a weave.
const WEAVES_COSINE: f64 = 0.766;

/// A fence within this of a path's edge is the timber fence a walker sees close by, and further off the
/// wire a farmer strings.
const RAILS_BESIDE_PATH: f64 = 6.0;

/// What opens a fence for a path.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Opening {
    Stile,
    NarrowGate,
    WideGate,
}

impl Opening {
    /// What a path of `kind` crossing a fence at `at` takes: a track a field gate, a footpath a stile on the
    /// downs and a narrow gate in a polder.
    pub(super) fn for_path(site: &Site, kind: WayKind, at: Point) -> Opening {
        match kind {
            WayKind::Track => Opening::WideGate,
            WayKind::Footpath if site.ditched(at) => Opening::NarrowGate,
            WayKind::Footpath => Opening::Stile,
        }
    }

    pub(super) fn length(self) -> f64 {
        match self {
            Opening::Stile => STILE_METRES,
            Opening::NarrowGate => NARROW_GATE_METRES,
            Opening::WideGate => WIDE_GATE_METRES,
        }
    }

    pub(super) fn stand(self, built: &mut Built, from: Point, to: Point) {
        match self {
            Opening::Stile => built.stile(from, to),
            Opening::NarrowGate | Opening::WideGate => built.gate(from, to),
        }
    }
}

/// What a fenced line is made of.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Make {
    /// Rails beside a path, wire away from one.
    ByPath,
    Rail,
}

pub(super) struct Rule<'a> {
    pub(super) make: Make,
    /// Whether the fence stands back from a cliff's edge.
    pub(super) set_back: bool,
    /// Whether the line is fenced at a point.
    pub(super) keep: &'a dyn Fn(Point) -> bool,
}

/// Where a path crosses a line.
struct Crossed {
    /// How far along the line.
    far: f64,
    /// The path's sort and width.
    kind: WayKind,
    width: f64,
    /// Square to the path, on the side the line goes on to, one metre long.
    out: Point,
    /// The sine of the angle between the two.
    sine: f64,
}

/// Where the segments of the paths cross `line`.
fn crossed(site: &Site, line: &Measured) -> Vec<Crossed> {
    let mut found: Vec<Crossed> = Vec::new();
    for (index, pair) in line.line.windows(2).enumerate() {
        let (from, to) = (pair[0], pair[1]);
        let middle = (from + to) * 0.5;
        let reach = from.distance(to) / 2.0 + 0.5;
        site.paths.within(middle, reach, |segment| {
            if let Some((on_line, _)) = crossing((from, to), (segment.start, segment.end)) {
                let (way, path) = (to - from, segment.end - segment.start);
                let over = path.x * way.y - path.y * way.x;
                let left = Point::new(-path.y, path.x) * over.signum();
                found.push(Crossed {
                    far: line.along[index] + on_line * way.length(),
                    kind: site.layout.paths[segment.owner].kind,
                    width: site.layout.paths[segment.owner].width(),
                    out: left * (1.0 / path.length()),
                    sine: over.abs() / (way.length() * path.length()),
                });
            }
        });
    }
    found.sort_by(|first, second| first.far.total_cmp(&second.far));
    found.dedup_by(|later, earlier| later.far - earlier.far < 2.0);
    found
}

/// `line` moved back from any cliff's edge, in as many parts as it can be: the fence then has its crossings
/// where it stands, not where the line it stands for ran. Each point finds its own way back, a metre at a time
/// in one of eight directions, so what they make together is ragged and folds: a fence is strung along the
/// middle of it.
fn set_back(site: &Site, line: &[Point]) -> Vec<Vec<Point>> {
    // each with whether it was moved
    let mut parts: Vec<Vec<(Point, bool)>> = vec![Vec::new()];
    for start in Measured::new(line).steps() {
        let mut here = start;
        for _ in 0..12 {
            let Some(way) = site.drop_near(here) else {
                break;
            };
            here = here - way;
        }
        if site.drop_near(here).is_none() {
            if let Some(part) = parts.last_mut() {
                part.push((here, here != start));
            }
        } else if parts.last().is_some_and(|part| !part.is_empty()) {
            parts.push(Vec::new());
        }
    }
    parts
        .iter()
        .map(|part| {
            unfolded(
                &evened(&evened(part))
                    .into_iter()
                    .map(|(point, _)| point)
                    .collect::<Vec<_>>(),
            )
        })
        .collect()
}

/// The points of a line, those with a moved one near by each put in the middle of its neighbours, and then
/// moved themselves.
fn evened(line: &[(Point, bool)]) -> Vec<(Point, bool)> {
    (0..line.len())
        .map(|index| {
            // as many on both sides, so that an end stays where it is
            let reach = EVENED_OVER.min(index).min(line.len() - 1 - index);
            let near = &line[index - reach..=index + reach];
            if !near.iter().any(|(_, moved)| *moved) {
                return line[index];
            }
            let sum = near
                .iter()
                .fold(Point::new(0.0, 0.0), |sum, (point, _)| sum + *point);
            (sum * (1.0 / near.len() as f64), true)
        })
        .collect()
}

/// Builds the fence along `line` as `rule` says.
pub(super) fn run(site: &Site, line: &[Point], rule: &Rule, built: &mut Built) {
    if rule.set_back && line.len() >= 2 {
        for part in set_back(site, line) {
            along(site, &part, rule, built);
        }
    } else {
        along(site, line, rule, built);
    }
}

/// The same along a line that already runs where the fence is to stand.
fn along(site: &Site, line: &[Point], rule: &Rule, built: &mut Built) {
    if line.len() < 2 {
        return;
    }
    let measured = Measured::new(line);
    let mut pieces: Vec<Piece> = Vec::new();
    let (mut start, mut opened) = (0.0, None);
    for Crossed {
        far,
        kind,
        width,
        out,
        sine,
    } in crossed(site, &measured)
    {
        let at = measured.at(far);
        let opening = Opening::for_path(site, kind, at);
        let half = opening.length() / 2.0;
        // a path that slants through a fence has its gate square to itself, and the fence turns to that
        let slants = sine < SLANTING;
        let gap = if slants {
            half.max(width / 2.0 + CLEAR_OF_SLANT) / sine.max(0.1)
        } else {
            half
        };
        let (first, last) = ((far - gap).max(0.0), (far + gap).min(measured.length()));
        let (before, after) = if slants {
            (at - out * half, at + out * half)
        } else {
            (measured.at(first), measured.at(last))
        };
        // an opening stands where the fence on both sides of it does
        let (Some(before), Some(after)) = (
            placed(site, before, rule, true),
            placed(site, after, rule, true),
        ) else {
            continue;
        };
        let stretched = before.distance(after) / opening.length();
        if !(0.6..1.5).contains(&stretched)
            || built.opening_near((before + after) * 0.5, 2.5)
            || [before, after]
                .iter()
                .any(|post| built.fenced(*post, ALONGSIDE))
        {
            continue;
        }
        opening.stand(built, before, after);
        built.opens_a_fence();
        pieces.push(Piece {
            from: start,
            to: first,
            opens_before: opened,
            opens_after: Some(before),
        });
        (start, opened) = (last, Some(after));
    }
    pieces.push(Piece {
        from: start,
        to: measured.length(),
        opens_before: opened,
        opens_after: None,
    });
    for piece in pieces.iter().filter(|piece| piece.to > piece.from) {
        stretches(site, &measured, piece, rule, built);
    }
}

/// A line between its openings, as far along it, and the posts of the gates or stiles at its ends.
struct Piece {
    from: f64,
    to: f64,
    opens_before: Option<Point>,
    opens_after: Option<Point>,
}

/// The stretches of one piece of a line.
fn stretches(site: &Site, line: &Measured, piece: &Piece, rule: &Rule, built: &mut Built) {
    let length = piece.to - piece.from;
    let steps = (length / STEP).ceil().max(1.0) as usize;
    let mut run: Vec<Point> = Vec::new();
    // the places of the run by cells of `ALONGSIDE`, each with how far into the run it is
    let mut passed: HashMap<(i64, i64), Vec<usize>> = HashMap::new();
    let mut run_opens = piece.opens_before.is_some();
    for step in 0..=steps {
        let far = length * step as f64 / steps as f64;
        let post = match step {
            0 => piece.opens_before,
            _ if step == steps => piece.opens_after,
            _ => None,
        };
        // beside its own opening the fence comes up to the path
        let near_opening = (piece.opens_before.is_some() && far < NEAR_OPENING)
            || (piece.opens_after.is_some() && length - far < NEAR_OPENING);
        // where another fence runs already this one ends; the one on its opening's other side is itself
        let reach = if near_opening {
            BESIDE_OPENING
        } else {
            ALONGSIDE
        };
        let taken = post.or_else(|| {
            placed(site, line.at(piece.from + far), rule, near_opening)
                .filter(|here| !built.bayed(*here, reach))
        });
        let steep = match (taken, run.last()) {
            (Some(here), Some(last)) => match (site.height(here), site.height(*last)) {
                (Some(here), Some(last)) => (here - last).abs() > STEEP_METRES,
                _ => true,
            },
            _ => false,
        };
        let comes_back = post.is_none()
            && taken.is_some_and(|here| {
                cells_round(here, ALONGSIDE)
                    .filter_map(|key| passed.get(&key))
                    .flatten()
                    .any(|place| {
                        place + COMES_BACK_AFTER < run.len()
                            && run[*place].distance(here) < ALONGSIDE
                    })
            });
        if taken.is_none() || steep || comes_back {
            posted(site, &run, (run_opens, false), rule, built);
            run.clear();
            passed.clear();
            run_opens = false;
        }
        if let Some(here) = taken.filter(|_| !comes_back) {
            passed
                .entry(cell(here, ALONGSIDE))
                .or_default()
                .push(run.len());
            run.push(here);
        }
    }
    posted(
        site,
        &run,
        (run_opens, piece.opens_after.is_some()),
        rule,
        built,
    );
}

/// Where the fence stands for the line's point `at`, moved off trunks and back from a cliff, or `None` where
/// there is none.
fn placed(site: &Site, at: Point, rule: &Rule, near_opening: bool) -> Option<Point> {
    if !(rule.keep)(at) {
        return None;
    }
    let mut here = at;
    if let Some(trunk) = site.trunk(here, TRUNK_CLEARANCE) {
        let away = here - trunk;
        let length = away.length();
        let way = if length > 0.05 {
            away * (1.0 / length)
        } else {
            Point::new(1.0, 0.0)
        };
        here = trunk + way * (TRUNK_CLEARANCE + 0.1);
        if site.trunk(here, TRUNK_CLEARANCE).is_some() {
            return None;
        }
    }
    let clear = near_opening || site.path_edge(here, 1.0) > PATH_CLEAR;
    (clear && !site.wet(here) && !site.built_on(here, 5.0)).then_some(here)
}

/// The corners of `run` with every stretch between two kept ones within `STRAIGHT_WITHIN` of it
/// (Douglas and Peucker).
fn corners(run: &[Point]) -> Vec<Point> {
    let mut kept = vec![false; run.len()];
    let last = run.len() - 1;
    (kept[0], kept[last]) = (true, true);
    let mut spans = vec![(0, last)];
    while let Some((first, end)) = spans.pop() {
        let farthest = (first + 1..end)
            .map(|index| (index, run[index].distance_to_segment(run[first], run[end])))
            .max_by(|one, other| one.1.total_cmp(&other.1));
        if let Some((index, distance)) = farthest {
            if distance > STRAIGHT_WITHIN {
                kept[index] = true;
                spans.push((first, index));
                spans.push((index, end));
            }
        }
    }
    run.iter()
        .zip(kept)
        .filter_map(|(point, kept)| kept.then_some(*point))
        .collect()
}

/// Whether a bay may run from `from` to `to`: not up a bank, dry all along, clear of trunks, buildings
/// and paths.
pub(super) fn bay_stands(site: &Site, from: Point, to: Point) -> bool {
    let length = from.distance(to);
    let steps = (length / 0.2).ceil().max(1.0) as usize;
    let mut crosses_path = false;
    site.paths
        .within((from + to) * 0.5, length / 2.0 + 0.5, |segment| {
            // a bay that ends on a path's line at its post would stand a post in the path
            crosses_path |= crossing((from, to), (segment.start, segment.end)).is_some();
        });
    let level = matches!(
        (site.height(from), site.height(to)),
        (Some(one), Some(other)) if (one - other).abs() < STEEPEST_BAY_METRES
    );
    !crosses_path
        && level
        && (0..=steps).all(|step| {
            let at = from + (to - from) * (step as f64 / steps as f64);
            !site.wet(at) && site.trunk(at, 0.4).is_none() && !site.built_on(at, 4.0)
        })
}

/// Whether a bay from `from` to `to` keeps out of the paths but where it comes to a gate or a stile: one
/// that crosses no path's line may still run along inside its edge.
pub(super) fn beside_paths(site: &Site, from: Point, to: Point, built: &Built) -> bool {
    let steps = (from.distance(to) / 0.2).ceil().max(1.0) as usize;
    let out = site.path_edge((from + to) * 0.5, 0.0) >= -IN_PATH;
    out && (0..=steps).all(|step| {
        let at = from + (to - from) * (step as f64 / steps as f64);
        site.path_edge(at, 0.1) >= 0.0 || built.opening_near(at, AT_OPENING)
    })
}

/// Whether the ground from `from` to `to` nowhere rises or falls too steeply to fence.
pub(super) fn gentle(site: &Site, from: Point, to: Point) -> bool {
    let steps = (from.distance(to) / STEP).ceil().max(1.0) as usize;
    let heights: Vec<Option<f64>> = (0..=steps)
        .map(|step| site.height(from + (to - from) * (step as f64 / steps as f64)))
        .collect();
    heights.windows(2).all(|pair| match (pair[0], pair[1]) {
        (Some(one), Some(other)) => (one - other).abs() <= STEEP_METRES,
        _ => false,
    })
}

/// Whether every bay of a straight stretch may stand.
pub(super) fn stretch_stands(site: &Site, from: Point, to: Point) -> bool {
    let bays = (from.distance(to) / RAIL_BAY_METRES).ceil().max(1.0);
    let post = |number: usize| from + (to - from) * (number as f64 / bays);
    (0..bays as usize).all(|bay| bay_stands(site, post(bay), post(bay + 1)))
}

/// Whether the fence from `before` by `from` and `to` on to `after` turns aside and back within a step, as
/// between two trunks close together: it is not strung there, but ends at the one and goes on at the other.
fn weaves(before: Point, from: Point, to: Point, after: Point) -> bool {
    let turn = |one: Point, corner: Point, other: Point| {
        let (way, on) = (corner - one, other - corner);
        let lengths = (way.length() * on.length()).max(1e-9);
        (
            (way.x * on.x + way.y * on.y) / lengths,
            way.x * on.y - way.y * on.x,
        )
    };
    let (first, second) = (turn(before, from, to), turn(from, to, after));
    from.distance(to) < SHORTEST_STRETCH
        && first.1 * second.1 < 0.0
        && first.0.max(second.0) < WEAVES_COSINE
}

/// `run` with every bend made of two corners close together, as round a trunk, made in one.
fn plain(site: &Site, mut run: Vec<Point>) -> Vec<Point> {
    let mut index = 1;
    while index + 2 < run.len() {
        let (one, other) = (run[index], run[index + 1]);
        if one.distance(other) < SHORTEST_STRETCH {
            let corner = [(one + other) * 0.5, one, other]
                .into_iter()
                .find(|corner| {
                    !turns_back(run[index - 1], *corner, run[index + 2])
                        && stretch_stands(site, run[index - 1], *corner)
                        && stretch_stands(site, *corner, run[index + 2])
                });
            if let Some(corner) = corner {
                run[index] = corner;
                run.remove(index + 1);
                continue;
            }
        }
        index += 1;
    }
    run
}

/// Posts and bays along a stretch of the fence. An end of it that is no opening's meets the fence beside it.
fn posted(
    site: &Site,
    run: &[Point],
    (opens_before, opens_after): (bool, bool),
    rule: &Rule,
    built: &mut Built,
) {
    if run.len() < 2 {
        return;
    }
    let length: f64 = run.windows(2).map(|pair| pair[0].distance(pair[1])).sum();
    if length < SHORTEST && !opens_before && !opens_after {
        return;
    }
    let mut run = run.to_vec();
    let mut loose = [false; 2];
    for (end, opens) in [opens_after, opens_before].into_iter().enumerate() {
        if !opens {
            loose[end] = !meet(site, &mut run, built);
        }
        run.reverse();
    }
    if loose == [true; 2] && comes_round(site, &mut run) {
        loose = [false; 2];
    }
    let mut run = plain(site, corners(&run));
    for loose in loose {
        // a fence that just ends does not turn aside to do so
        while loose && run.len() > 1 && run[run.len() - 1].distance(run[run.len() - 2]) < SHORTEST {
            run.pop();
        }
        run.reverse();
    }
    for (index, pair) in run.windows(2).enumerate() {
        let (from, to) = (pair[0], pair[1]);
        if index > 0 && index + 2 < run.len() && weaves(run[index - 1], from, to, run[index + 2]) {
            continue;
        }
        let rails = match rule.make {
            Make::Rail => true,
            Make::ByPath => {
                site.path_edge((from + to) * 0.5, RAILS_BESIDE_PATH + 1.0) <= RAILS_BESIDE_PATH
            }
        };
        let kind = if rails {
            PropKind::RailBay
        } else {
            PropKind::WireBay
        };
        string(site, kind, from, to, built);
    }
}

/// A straight stretch of fence of `kind`: its bays, but those that cannot stand.
pub(super) fn string(site: &Site, kind: PropKind, from: Point, to: Point, built: &mut Built) {
    let longest = if kind == PropKind::RailBay {
        RAIL_BAY_METRES
    } else {
        WIRE_BAY_METRES
    };
    let bays = (from.distance(to) / longest).ceil().max(1.0);
    for bay in 0..bays as usize {
        let start = from + (to - from) * (bay as f64 / bays);
        let end = from + (to - from) * ((bay + 1) as f64 / bays);
        // checked where it will stand: a post close by takes its end
        let (start, end) = (built.place(start), built.place(end));
        if bay_stands(site, start, end)
            && beside_paths(site, start, end, built)
            && !built.crossed(start, end)
        {
            built.bay(kind, start, end);
        }
    }
}
