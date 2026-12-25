//! A fenced line made into posts and bays. The line is walked in half-metre steps and kept where the rule
//! says and the ground takes it, made straight stretches, and set with posts no further apart than a bay.
//! Where a path crosses it, it opens: a gate or a stile stands in the opening.

use std::collections::{HashMap, HashSet};

use super::site::{Site, TRUNK_CLEARANCE};
use crate::point::Point;
use crate::prop::{
    Prop, PropKind, NARROW_GATE_METRES, RAIL_BAY_METRES, STILE_METRES, WIDE_GATE_METRES,
    WIRE_BAY_METRES,
};
use crate::way::WayKind;

/// How far apart a line is looked at, in metres.
const STEP: f64 = 0.5;

/// How far a straight stretch of fence may lie from the line it stands for, in metres.
const STRAIGHT_WITHIN: f64 = 0.35;

/// Ground that rises or falls more than this over one step is too steep to fence: a bank or a cliff.
const STEEP_METRES: f64 = 0.8;

/// The most one end of a bay may stand over the other, in metres.
const STEEPEST_BAY_METRES: f64 = 1.6;

/// A fence keeps this far off a path's edge, in metres, but where it opens for that path.
const PATH_CLEAR: f64 = 0.15;

/// A stretch shorter than this, in metres, with no gate or stile at an end of it, is not built.
const SHORTEST: f64 = 1.5;

/// A fence within this of a path's edge is the timber fence a walker sees close by, and further off the
/// wire a farmer strings.
const RAILS_BESIDE_PATH: f64 = 6.0;

/// Two posts closer than this, in metres, are one.
const SAME_POST: f64 = 0.3;

/// The cells the posts are looked up in, in metres.
const CELL: f64 = 1.0;

/// How one in so many gates stands open.
const OPEN_ONE_IN: u64 = 4;

/// What is built so far, its posts looked up by place so that bays meet on one post.
#[derive(Default)]
pub(super) struct Built {
    props: Vec<Prop>,
    /// The places of the posts, and of the gates' own posts, by cell.
    posts: HashMap<(i64, i64), Vec<Point>>,
    openings: Vec<Point>,
    /// Which of `props` are the gates and stiles that opened a fenced line.
    opened: Vec<usize>,
}

fn cell(point: Point) -> (i64, i64) {
    (
        (point.x / CELL).floor() as i64,
        (point.y / CELL).floor() as i64,
    )
}

/// Whether a gate at `at` stands open: by its place, so the same map has the same gates open.
fn stands_open(at: Point) -> bool {
    let place = ((at.x * 10.0).round() as i64, (at.y * 10.0).round() as i64);
    let mixed = (place.0 as u64)
        .wrapping_mul(0x9E37_79B9_7F4A_7C15)
        .wrapping_add((place.1 as u64).wrapping_mul(0xC2B2_AE3D_27D4_EB4F));
    (mixed >> 33).is_multiple_of(OPEN_ONE_IN)
}

impl Built {
    /// The post already standing within `SAME_POST` of `at`.
    fn standing(&self, at: Point) -> Option<Point> {
        let (column, row) = cell(at);
        (-1..=1)
            .flat_map(|over| (-1..=1).map(move |up| (column + over, row + up)))
            .filter_map(|key| self.posts.get(&key))
            .flatten()
            .copied()
            .find(|post| post.distance(at) <= SAME_POST)
    }

    /// A post at `at`, or the one that stands there already: where it is.
    pub(super) fn post(&mut self, at: Point) -> Point {
        if let Some(post) = self.standing(at) {
            return post;
        }
        self.posts.entry(cell(at)).or_default().push(at);
        self.props.push(Prop::post((at.x, at.y)));
        at
    }

    /// Where a post meant for `at` will be: on the post that stands there already, if one does.
    pub(super) fn place(&self, at: Point) -> Point {
        self.standing(at).unwrap_or(at)
    }

    pub(super) fn bay(&mut self, kind: PropKind, from: Point, to: Point) {
        let (from, to) = (self.post(from), self.post(to));
        if from.distance(to) > SAME_POST {
            self.props
                .push(Prop::between(kind, (from.x, from.y), (to.x, to.y)));
        }
    }

    /// A gate from `from` to `to`, whose posts are its own.
    pub(super) fn gate(&mut self, from: Point, to: Point) {
        for end in [from, to] {
            if self.standing(end).is_none() {
                self.posts.entry(cell(end)).or_default().push(end);
            }
        }
        let middle = (from + to) * 0.5;
        self.openings.push(middle);
        self.props.push(
            Prop::between(PropKind::Gate, (from.x, from.y), (to.x, to.y))
                .standing_open(stands_open(middle)),
        );
    }

    pub(super) fn stile(&mut self, from: Point, to: Point) {
        let (from, to) = (self.post(from), self.post(to));
        self.openings.push((from + to) * 0.5);
        self.props.push(Prop::between(
            PropKind::Stile,
            (from.x, from.y),
            (to.x, to.y),
        ));
    }

    /// Whether a gate or a stile stands within `reach` of `at`.
    pub(super) fn opening_near(&self, at: Point, reach: f64) -> bool {
        self.openings.iter().any(|open| open.distance(at) < reach)
    }

    /// The props, less the gates and stiles that opened a line whose fence did not come to stand on both
    /// sides of them after all, and the posts that were only theirs.
    pub(super) fn finish(mut self) -> Vec<Prop> {
        let key = |(east, north): (f64, f64)| (east.to_bits(), north.to_bits());
        let bayed: HashSet<_> = self
            .props
            .iter()
            .filter(|prop| matches!(prop.kind(), PropKind::RailBay | PropKind::WireBay))
            .flat_map(|prop| [key(prop.from()), key(prop.to())])
            .collect();
        let mut dropped = HashSet::new();
        let mut lone_ends = HashSet::new();
        // a gate's posts are its own: a fence that ends on one of a gate dropped needs a post there
        let mut orphaned = Vec::new();
        for &index in &self.opened {
            let prop = &self.props[index];
            let ends = [prop.from(), prop.to()];
            if !ends.iter().all(|end| bayed.contains(&key(*end))) {
                dropped.insert(index);
                for end in ends {
                    if !bayed.contains(&key(end)) {
                        lone_ends.insert(key(end));
                    } else if prop.kind() == PropKind::Gate {
                        orphaned.push(end);
                    }
                }
            }
        }
        let mut index = 0;
        self.props.retain(|prop| {
            let lone = prop.kind() == PropKind::Post && lone_ends.contains(&key(prop.from()));
            let kept = !lone && !dropped.contains(&index);
            index += 1;
            kept
        });
        self.props.extend(orphaned.into_iter().map(Prop::post));
        self.props
    }
}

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

/// A line measured along: the place so far along it.
struct Measured<'a> {
    line: &'a [Point],
    along: Vec<f64>,
}

impl<'a> Measured<'a> {
    fn new(line: &'a [Point]) -> Self {
        let mut along = Vec::with_capacity(line.len());
        let mut total = 0.0;
        for (index, point) in line.iter().enumerate() {
            if index > 0 {
                total += point.distance(line[index - 1]);
            }
            along.push(total);
        }
        Measured { line, along }
    }

    fn length(&self) -> f64 {
        self.along.last().copied().unwrap_or(0.0)
    }

    fn at(&self, far: f64) -> Point {
        let next = self.along.partition_point(|along| *along < far);
        if next == 0 {
            return self.line[0];
        }
        if next >= self.line.len() {
            return self.line[self.line.len() - 1];
        }
        let span = self.along[next] - self.along[next - 1];
        let share = if span == 0.0 {
            0.0
        } else {
            (far - self.along[next - 1]) / span
        };
        self.line[next - 1] + (self.line[next] - self.line[next - 1]) * share
    }
}

/// Where the segments of the paths cross `line`, as far along it, each with its path's sort.
fn crossed(site: &Site, line: &Measured) -> Vec<(f64, WayKind)> {
    let mut found: Vec<(f64, WayKind)> = Vec::new();
    for (index, pair) in line.line.windows(2).enumerate() {
        let (from, to) = (pair[0], pair[1]);
        let middle = (from + to) * 0.5;
        let reach = from.distance(to) / 2.0 + 0.5;
        site.paths.within(middle, reach, |segment| {
            let first = to - from;
            let second = segment.end - segment.start;
            let denominator = first.x * second.y - first.y * second.x;
            if denominator == 0.0 {
                return;
            }
            let between = segment.start - from;
            let on_first = (between.x * second.y - between.y * second.x) / denominator;
            let on_second = (between.x * first.y - between.y * first.x) / denominator;
            if (0.0..=1.0).contains(&on_first) && (0.0..=1.0).contains(&on_second) {
                let far = line.along[index] + on_first * from.distance(to);
                found.push((far, site.layout.paths[segment.owner].kind));
            }
        });
    }
    found.sort_by(|first, second| first.0.total_cmp(&second.0));
    found.dedup_by(|later, earlier| later.0 - earlier.0 < 2.0);
    found
}

/// `line` moved back from any cliff's edge, in as many parts as it can be: the fence then has its crossings
/// where it stands, not where the line it stands for ran.
fn set_back(site: &Site, line: &[Point]) -> Vec<Vec<Point>> {
    let measured = Measured::new(line);
    let steps = (measured.length() / STEP).ceil().max(1.0) as usize;
    let mut parts = vec![Vec::new()];
    for step in 0..=steps {
        let mut here = measured.at(measured.length() * step as f64 / steps as f64);
        for _ in 0..12 {
            let Some(way) = site.drop_near(here) else {
                break;
            };
            here = here - way;
        }
        if site.drop_near(here).is_none() {
            if let Some(part) = parts.last_mut() {
                part.push(here);
            }
        } else if parts.last().is_some_and(|part| !part.is_empty()) {
            parts.push(Vec::new());
        }
    }
    parts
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
    let mut pieces: Vec<(f64, f64, bool, bool)> = Vec::new();
    let (mut start, mut opened) = (0.0, false);
    for (far, kind) in crossed(site, &measured) {
        let at = measured.at(far);
        let opening = Opening::for_path(site, kind, at);
        let half = opening.length() / 2.0;
        let (before, after) = (
            measured.at((far - half).max(0.0)),
            measured.at((far + half).min(measured.length())),
        );
        // an opening stands where the fence on both sides of it does
        let (Some(before), Some(after)) = (
            placed(site, before, rule, true),
            placed(site, after, rule, true),
        ) else {
            continue;
        };
        let width = before.distance(after) / opening.length();
        if !(0.6..1.5).contains(&width) || built.opening_near((before + after) * 0.5, 2.5) {
            continue;
        }
        opening.stand(built, before, after);
        // the gate or stile itself is what was pushed last, after any posts of its own
        built.opened.push(built.props.len() - 1);
        pieces.push((start, (far - half).max(0.0), opened, true));
        (start, opened) = (far + half, true);
    }
    pieces.push((start, measured.length(), opened, false));
    for (from, to, open_before, open_after) in pieces {
        if to > from {
            stretches(
                site,
                &measured,
                (from, to),
                (open_before, open_after),
                rule,
                built,
            );
        }
    }
}

/// The stretches of one piece of a line between its openings.
fn stretches(
    site: &Site,
    line: &Measured,
    (from, to): (f64, f64),
    (open_before, open_after): (bool, bool),
    rule: &Rule,
    built: &mut Built,
) {
    let steps = ((to - from) / STEP).ceil().max(1.0) as usize;
    let mut run: Vec<Point> = Vec::new();
    let mut run_opens = open_before;
    for step in 0..=steps {
        let far = from + (to - from) * step as f64 / steps as f64;
        let at_end = (open_before && step == 0) || (open_after && step == steps);
        // beside its own opening the fence comes up to the path
        let near_opening = (open_before && far - from < 2.0) || (open_after && to - far < 2.0);
        let taken = placed(site, line.at(far), rule, near_opening || at_end);
        let steep = match (taken, run.last()) {
            (Some(here), Some(last)) => match (site.height(here), site.height(*last)) {
                (Some(here), Some(last)) => (here - last).abs() > STEEP_METRES,
                _ => true,
            },
            _ => false,
        };
        match taken {
            Some(here) if !steep => run.push(here),
            _ => {
                posted(site, &run, run_opens, rule, built);
                run = taken.into_iter().collect();
                run_opens = false;
            }
        }
    }
    posted(site, &run, run_opens || open_after, rule, built);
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
    let crosses_path = {
        let mut crosses = false;
        site.paths
            .within((from + to) * 0.5, length / 2.0 + 0.5, |segment| {
                let first = to - from;
                let second = segment.end - segment.start;
                let denominator = first.x * second.y - first.y * second.x;
                if denominator != 0.0 {
                    let between = segment.start - from;
                    let on_first = (between.x * second.y - between.y * second.x) / denominator;
                    let on_second = (between.x * first.y - between.y * first.x) / denominator;
                    // a bay that ends on a path's line at its post would stand a post in the path
                    crosses |= (0.0..=1.0).contains(&on_first) && (0.0..=1.0).contains(&on_second);
                }
            });
        crosses
    };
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

/// Posts and bays along a stretch of the fence.
fn posted(site: &Site, run: &[Point], opens: bool, rule: &Rule, built: &mut Built) {
    if run.len() < 2 {
        return;
    }
    let length: f64 = run.windows(2).map(|pair| pair[0].distance(pair[1])).sum();
    if length < SHORTEST && !opens {
        return;
    }
    for pair in corners(run).windows(2) {
        let (from, to) = (pair[0], pair[1]);
        let rails = match rule.make {
            Make::Rail => true,
            Make::ByPath => {
                site.path_edge((from + to) * 0.5, RAILS_BESIDE_PATH + 1.0) <= RAILS_BESIDE_PATH
            }
        };
        let (kind, longest) = if rails {
            (PropKind::RailBay, RAIL_BAY_METRES)
        } else {
            (PropKind::WireBay, WIRE_BAY_METRES)
        };
        let bays = (from.distance(to) / longest).ceil().max(1.0);
        for bay in 0..bays as usize {
            let start = from + (to - from) * (bay as f64 / bays);
            let end = from + (to - from) * ((bay + 1) as f64 / bays);
            // checked where it will stand: a post close by takes its end
            if bay_stands(site, built.place(start), built.place(end)) {
                built.bay(kind, start, end);
            }
        }
    }
}
