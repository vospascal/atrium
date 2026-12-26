//! How the timber of a map meets: no fence crosses, doubles or folds back on another, and none runs through a
//! gate, a stile or a bridge, and every gate and stile has what it closes on both sides.

use std::collections::{BTreeSet, HashMap};

use super::super::runs::{bay_stands, gentle};
use super::super::site::Site;
use super::{along, crosses, ends};
use crate::point::Point;
use crate::prop::{Prop, PropKind};

/// How thick a post is, in metres: two nearer than this stand in one another.
const POST_THICK: f64 = 0.15;

/// A bay shorter than this, in metres, is two posts with nothing between them.
const SHORTEST_BAY: f64 = 0.3;

/// Two fences that run along each other nearer than this, in metres, are one fence built twice.
const DOUBLED_WITHIN: f64 = 1.0;

/// A fence that ends nearer than this to another one, in metres, without reaching it, leaves a gap no one
/// would.
const SHORT_OF: f64 = 1.0;

/// Two ends of fence nearer to each other than this, in metres, with ground between that takes a bay, are a
/// gap for no reason.
const GAP: f64 = 4.0;

/// A stile is narrower than its path, and its posts stand this far in from the path's edge, in metres: the
/// bay beside it may too.
const IN_PATH: f64 = 0.2;

/// The sharpest corner of a fence, in degrees.
const SHARPEST: f64 = 30.0;

/// A fence that turns this many degrees one way and back again within so many metres zigzags. A border drawn
/// with a jog of its own, which its fence follows, takes more.
const ZIGZAG: f64 = 40.0;
const ZIGZAG_WITHIN: f64 = 1.5;

/// A dike's foot is fenced off from its slope: a bay may lie this far up it, in metres.
const UP_A_DIKE: f64 = 0.15;

/// How far a path is kept clear before a bridge's end, and beside its deck for the handrail, in metres.
const APPROACH: f64 = 2.0;
const HANDRAIL: f64 = 0.15;

/// The rails beside a gate at a bridge end this near to the water, in metres: stock would walk round them.
const AT_WATER: f64 = 0.6;

/// A gate this near to a bridge's end, in metres, is the bridge's.
const AT_BRIDGE: f64 = 3.0;

/// Less fence than this, in metres, is a piece that keeps nothing in: two bays and a half.
const LEAST_FENCE: f64 = 6.0;

/// The fence beside a gate or a stile goes on by at least this, in metres, a bay and a half, before it ends where the
/// field does.
const GOES_ON: f64 = 3.6;

/// The side of the cells the timber is looked up in, in metres: longer than any bay or gate.
const CELL: f64 = 4.0;

struct Bar {
    kind: PropKind,
    from: Point,
    to: Point,
}

impl Bar {
    fn is_bay(&self) -> bool {
        matches!(self.kind, PropKind::RailBay | PropKind::WireBay)
    }

    fn shares_post(&self, other: &Bar) -> bool {
        [self.from, self.to].iter().any(|end| {
            [other.from, other.to]
                .iter()
                .any(|far| end.distance(*far) < 0.01)
        })
    }

    /// How far off `at` is, where it is beside the bar and not past an end of it.
    fn beside(&self, at: Point) -> Option<f64> {
        let way = self.to - self.from;
        let length = way.length().max(1e-9);
        let off = at - self.from;
        let far = (off.x * way.x + off.y * way.y) / length;
        (far > 0.0 && far < length).then(|| at.distance_to_segment(self.from, self.to))
    }

    /// The angle between the two lines, in degrees, 0 to 90.
    fn angle(&self, other: &Bar) -> f64 {
        let angle = between(self.to - self.from, other.to - other.from);
        angle.min(180.0 - angle)
    }
}

/// The angle between two ways, in degrees, 0 to 180.
fn between(one: Point, other: Point) -> f64 {
    let lengths = (one.length() * other.length()).max(1e-9);
    ((one.x * other.x + one.y * other.y) / lengths)
        .clamp(-1.0, 1.0)
        .acos()
        .to_degrees()
}

fn cell(at: Point) -> (i64, i64) {
    ((at.x / CELL).floor() as i64, (at.y / CELL).floor() as i64)
}

/// What is wrong, and where.
pub(super) fn faults(site: &Site, props: &[Prop]) -> Vec<(&'static str, Point)> {
    let mut faults = Vec::new();
    let bars: Vec<Bar> = props
        .iter()
        .filter(|prop| {
            matches!(
                prop.kind(),
                PropKind::RailBay | PropKind::WireBay | PropKind::Gate | PropKind::Stile
            )
        })
        .map(|prop| {
            let (from, to) = ends(prop);
            Bar {
                kind: prop.kind(),
                from,
                to,
            }
        })
        .collect();
    let mut by_cell: HashMap<(i64, i64), Vec<usize>> = HashMap::new();
    for (index, bar) in bars.iter().enumerate() {
        by_cell
            .entry(cell((bar.from + bar.to) * 0.5))
            .or_default()
            .push(index);
    }
    let near = |at: Point| {
        let (column, row) = cell(at);
        (-1..=1)
            .flat_map(move |over| (-1..=1).map(move |up| (column + over, row + up)))
            .filter_map(|key| by_cell.get(&key))
            .flatten()
            .copied()
    };

    // the posts, a gate's own among them
    let mut posts: Vec<Point> = Vec::new();
    for prop in props {
        let (from, to) = ends(prop);
        match prop.kind() {
            PropKind::Post => posts.push(from),
            PropKind::Gate => posts.extend([from, to]),
            _ => {}
        }
    }
    let mut posts_by_cell: HashMap<(i64, i64), Vec<usize>> = HashMap::new();
    for (index, post) in posts.iter().enumerate() {
        posts_by_cell.entry(cell(*post)).or_default().push(index);
    }
    // the posts a fence ends at with no other by it
    let mut loose: Vec<Point> = Vec::new();
    for (index, post) in posts.iter().enumerate() {
        let (column, row) = cell(*post);
        let close = (-1..=1)
            .flat_map(|over| (-1..=1).map(move |up| (column + over, row + up)))
            .filter_map(|key| posts_by_cell.get(&key))
            .flatten()
            .any(|other| *other > index && posts[*other].distance(*post) < POST_THICK);
        if close {
            faults.push(("two posts stand in one another", *post));
        }
        let mut ways: Vec<Point> = Vec::new();
        let mut nearest_other = f64::INFINITY;
        for other in near(*post) {
            let bar = &bars[other];
            if bar.from.distance(*post) < 0.01 {
                ways.push(bar.to - bar.from);
            } else if bar.to.distance(*post) < 0.01 {
                ways.push(bar.from - bar.to);
            } else if let Some(off) = bar.beside(*post) {
                nearest_other = nearest_other.min(off);
            }
        }
        if nearest_other < POST_THICK {
            faults.push(("a post stands in the middle of another bay", *post));
        } else if ways.len() == 1 && nearest_other < SHORT_OF {
            faults.push(("a fence stops just short of another", *post));
        }
        if ways.len() == 1 && nearest_other >= SHORT_OF {
            loose.push(*post);
        }
        for (place, way) in ways.iter().enumerate() {
            if ways[place + 1..]
                .iter()
                .any(|other| between(*way, *other) < SHARPEST)
            {
                faults.push(("a fence turns back on itself", *post));
                break;
            }
        }
    }

    for (index, one) in loose.iter().enumerate() {
        if loose[index + 1..].iter().any(|other| {
            one.distance(*other) < GAP
                && gentle(site, *one, *other)
                && bay_stands(site, *one, *other)
                && along(*one, *other, 0.2).all(|at| site.path_edge(at, 0.1) >= 0.0)
                && !near(*one).any(|index| {
                    let bar = &bars[index];
                    let on = [(bar.from, bar.to), (bar.to, bar.from)]
                        .into_iter()
                        .find(|(end, _)| end.distance(*one) < 0.01);
                    // back along its own fence
                    on.is_some_and(|(end, next)| between(next - end, *other - end) < 60.0)
                })
        }) {
            faults.push(("a fence breaks off and goes on", *one));
        }
    }

    for (index, bar) in bars.iter().enumerate().filter(|(_, bar)| bar.is_bay()) {
        let middle = (bar.from + bar.to) * 0.5;
        let length = bar.from.distance(bar.to);
        if length < SHORTEST_BAY {
            faults.push(("a bay with no length", middle));
        }
        for other in near(middle) {
            let crossed = &bars[other];
            if other == index
                || (crossed.is_bay() && other < index)
                || bar.shares_post(crossed)
                || !crosses((bar.from, bar.to), (crossed.from, crossed.to))
            {
                continue;
            }
            faults.push((
                match crossed.kind {
                    PropKind::Gate => "a bay crosses a gate",
                    PropKind::Stile => "a bay crosses a stile",
                    _ => "two bays cross",
                },
                middle,
            ));
        }
        // the one bay that goes on from each end, where only one does, and how it turns there
        let turn = |end: Point, back: Point| {
            let mut on = near(middle)
                .filter(|other| *other != index)
                .filter_map(|other| {
                    let next = &bars[other];
                    if next.from.distance(end) < 0.01 {
                        Some(next.to - next.from)
                    } else if next.to.distance(end) < 0.01 {
                        Some(next.from - next.to)
                    } else {
                        None
                    }
                });
            let (way, none) = (on.next()?, on.next().is_none());
            let run = end - back;
            let side = run.x * way.y - run.y * way.x;
            none.then_some(between(run, way) * side.signum())
        };
        if let (Some(one), Some(other)) = (turn(bar.to, bar.from), turn(bar.from, bar.to)) {
            // seen from either end the two turns of a zigzag are to the same side
            if length < ZIGZAG_WITHIN && one * other > 0.0 && one.abs().min(other.abs()) > ZIGZAG {
                faults.push(("a fence zigzags", middle));
            }
        }
        let doubled = length > 1.5
            && along(bar.from, bar.to, 0.25).skip(1).all(|at| {
                near(at).any(|other| {
                    other != index
                        && bars[other].angle(bar) < SHARPEST
                        && bars[other]
                            .beside(at)
                            .is_some_and(|off| off < DOUBLED_WITHIN)
                }) || at.distance(bar.to) < 0.01
            });
        if doubled {
            faults.push(("a fence runs along another", middle));
        }
        if along(bar.from, bar.to, 0.2).any(|at| !site.off_dikes(at, -UP_A_DIKE)) {
            faults.push(("a bay climbs a dike", middle));
        }
        if site.path_edge(middle, 1.0) < -IN_PATH {
            faults.push(("a bay lies in a path", middle));
        }
    }

    let mut alone = vec![true; bars.len()];
    for (index, bar) in bars.iter().enumerate() {
        if !bar.is_bay() {
            for post in [bar.from, bar.to] {
                if !goes_on(site, &bars, near, index, post) {
                    faults.push(("a gate or a stile has nothing to close beside it", post));
                }
            }
        } else if alone[index] {
            let fence = joined(&bars, near, None, [bar.from, bar.to]);
            for part in &fence {
                alone[*part] = false;
            }
            if fence.iter().all(|part| bars[*part].is_bay()) && length(&bars, &fence) < LEAST_FENCE
            {
                faults.push(("a piece of fence stands alone", bar.from));
            }
        }
    }

    for prop in props {
        if !matches!(prop.kind(), PropKind::Bridge | PropKind::PlankBridge) {
            continue;
        }
        let (from, to) = ends(prop);
        let way = (to - from) * (1.0 / from.distance(to).max(1e-9));
        let deck = |past: f64, beside: f64| {
            let side = Point::new(-way.y, way.x) * (prop.width() / 2.0 + beside);
            let (from, to) = (from - way * past, to + way * past);
            [from + side, to + side, to - side, from - side]
        };
        let gate = near_bars(&bars, from, to).find(|bar| {
            let middle = (bar.from + bar.to) * 0.5;
            bar.kind == PropKind::Gate && middle.distance(from).min(middle.distance(to)) < AT_BRIDGE
        });
        for post in gate.iter().flat_map(|gate| [gate.from, gate.to]) {
            if !comes_to_water(site, &bars, post) {
                faults.push(("a gate at a bridge can be walked round", post));
            }
        }
        for bar in near_bars(&bars, from, to) {
            let middle = (bar.from + bar.to) * 0.5;
            if over(bar, deck(0.0, HANDRAIL)) {
                faults.push(("a fence crosses a bridge", middle));
            } else if bar.is_bay() && over(bar, deck(APPROACH, -HANDRAIL)) {
                faults.push(("a bay crosses the way onto a bridge", middle));
            }
        }
    }
    faults
}

/// The bars that hang together with `posts`, post by post, but for `without`.
fn joined<I: Iterator<Item = usize>>(
    bars: &[Bar],
    near: impl Fn(Point) -> I,
    without: Option<usize>,
    posts: impl IntoIterator<Item = Point>,
) -> BTreeSet<usize> {
    let mut found = BTreeSet::new();
    let mut open: Vec<Point> = posts.into_iter().collect();
    while let Some(post) = open.pop() {
        for index in near(post).filter(|index| Some(*index) != without) {
            let (from, to) = (bars[index].from, bars[index].to);
            let holds = from.distance(post).min(to.distance(post)) < 0.01;
            if holds && found.insert(index) {
                open.extend([from, to]);
            }
        }
    }
    found
}

/// How much fence `parts` are together, in metres, their gates and stiles aside.
fn length(bars: &[Bar], parts: &BTreeSet<usize>) -> f64 {
    let bays = parts.iter().map(|part| &bars[*part]);
    bays.filter(|bar| bar.is_bay())
        .map(|bar| bar.from.distance(bar.to))
        .sum()
}

/// Whether what the gate or stile `opening` closes goes on from its post at `post`: fence enough, or water at the
/// post or where a shorter piece of fence from it ends.
fn goes_on<I: Iterator<Item = usize>>(
    site: &Site,
    bars: &[Bar],
    near: impl Fn(Point) -> I,
    opening: usize,
    post: Point,
) -> bool {
    let fence = joined(bars, near, Some(opening), [post]);
    let mut posts = fence
        .iter()
        .flat_map(|part| [bars[*part].from, bars[*part].to]);
    length(bars, &fence) >= GOES_ON || posts.any(|post| site.water_round(post, AT_WATER))
}

/// Whether the fence from a gate's post at `post` goes on to the water, or to more than a rail or three.
fn comes_to_water(site: &Site, bars: &[Bar], post: Point) -> bool {
    let (mut here, mut gone) = (post, Vec::new());
    for _ in 0..4 {
        let Some((index, next)) = bars.iter().enumerate().find_map(|(index, bar)| {
            let next = if bar.from.distance(here) < 0.01 {
                bar.to
            } else if bar.to.distance(here) < 0.01 {
                bar.from
            } else {
                return None;
            };
            (bar.is_bay() && !gone.contains(&index)).then_some((index, next))
        }) else {
            return !gone.is_empty() && site.water_round(here, AT_WATER);
        };
        gone.push(index);
        here = next;
    }
    true
}

/// Whether a bar lies in the four-sided place `rim`, whole or in part.
fn over(bar: &Bar, rim: [Point; 4]) -> bool {
    let inside = |at: Point| {
        (0..4).all(|corner| {
            let (start, end) = (rim[corner], rim[(corner + 1) % 4]);
            // the rim goes round with the clock
            (end.x - start.x) * (at.y - start.y) - (end.y - start.y) * (at.x - start.x) < 0.0
        })
    };
    inside(bar.from)
        || inside(bar.to)
        || (0..4).any(|corner| crosses((bar.from, bar.to), (rim[corner], rim[(corner + 1) % 4])))
}

/// The bars that may reach the deck from `from` to `to`.
fn near_bars(bars: &[Bar], from: Point, to: Point) -> impl Iterator<Item = &Bar> {
    let (middle, reach) = ((from + to) * 0.5, from.distance(to) / 2.0 + CELL);
    bars.iter()
        .filter(move |bar| ((bar.from + bar.to) * 0.5).distance(middle) < reach)
}
