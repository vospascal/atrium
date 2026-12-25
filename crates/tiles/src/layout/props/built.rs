//! What is built so far, looked up by place: a fence that comes to one that stands already ends at it, on a
//! post the two share.

use std::collections::{HashMap, HashSet};

use super::line::crossing;
use crate::point::Point;
use crate::prop::{Prop, PropKind};

/// A fence nearer than this to one that stands, in metres, is that fence.
pub(super) const ALONGSIDE: f64 = 1.5;

/// A fence that meets another one this near to one of its posts, in metres, ends at that post, and otherwise
/// at a post of its own set between the two of the bay.
const AT_POST: f64 = 0.8;

/// A bay shorter than this, in metres, that goes on past where its fence met another, and ends, is left out.
const STUB: f64 = 1.2;

/// A fence shorter than this, in metres, that comes to no other, no gate and no stile is left out.
const SHORTEST_ALONE: f64 = 6.0;

/// A post within this of the line of a bay, in metres, stands on it.
const ON_RAILS: f64 = 0.05;

/// The cells the bays, gates and stiles are looked up in, in metres: longer than any of them.
const BAR_CELL: f64 = 4.0;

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
    /// The bays, gates and stiles among `props`, by the cell of their middle.
    bars: HashMap<(i64, i64), Vec<usize>>,
}

pub(super) fn cell(point: Point, side: f64) -> (i64, i64) {
    (
        (point.x / side).floor() as i64,
        (point.y / side).floor() as i64,
    )
}

/// The cell a place is in and the eight round it.
pub(super) fn cells_round(point: Point, side: f64) -> impl Iterator<Item = (i64, i64)> {
    let (column, row) = cell(point, side);
    (-1..=1).flat_map(move |over| (-1..=1).map(move |up| (column + over, row + up)))
}

fn ends(prop: &Prop) -> (Point, Point) {
    let [from, to] = [prop.from(), prop.to()].map(|(east, north)| Point::new(east, north));
    (from, to)
}

/// A place, exactly: two props that share a post have the very same one.
fn key(at: Point) -> (u64, u64) {
    (at.x.to_bits(), at.y.to_bits())
}

/// The place on the line from `from` to `to` nearest to `at`.
fn nearest_on((from, to): (Point, Point), at: Point) -> Point {
    let way = to - from;
    let squared = way.x * way.x + way.y * way.y;
    if squared == 0.0 {
        return from;
    }
    let off = at - from;
    from + way * ((off.x * way.x + off.y * way.y) / squared).clamp(0.0, 1.0)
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
        cells_round(at, CELL)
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
        self.posts.entry(cell(at, CELL)).or_default().push(at);
        self.props.push(Prop::post((at.x, at.y)));
        at
    }

    /// Where a post meant for `at` will be: on the post that stands there already, if one does.
    pub(super) fn place(&self, at: Point) -> Point {
        self.standing(at).unwrap_or(at)
    }

    fn bar(&mut self, prop: Prop) {
        let (from, to) = ends(&prop);
        self.bars
            .entry(cell((from + to) * 0.5, BAR_CELL))
            .or_default()
            .push(self.props.len());
        self.props.push(prop);
    }

    fn bars_round(&self, at: Point) -> impl Iterator<Item = (usize, (Point, Point))> + '_ {
        cells_round(at, BAR_CELL)
            .filter_map(|key| self.bars.get(&key))
            .flatten()
            .map(|index| (*index, ends(&self.props[*index])))
    }

    fn is_bay(&self, index: usize) -> bool {
        matches!(
            self.props[index].kind(),
            PropKind::RailBay | PropKind::WireBay
        )
    }

    /// The bay, gate or stile nearest to `at` within `reach` of it, and the place on it.
    fn nearest_bar(&self, at: Point, reach: f64) -> Option<(usize, Point)> {
        self.bars_round(at)
            .map(|(index, bar)| (index, nearest_on(bar, at)))
            .filter(|(_, on)| on.distance(at) < reach)
            .min_by(|one, other| one.1.distance(at).total_cmp(&other.1.distance(at)))
    }

    /// Whether a bay, a gate or a stile stands within `reach` of `at`.
    pub(super) fn fenced(&self, at: Point, reach: f64) -> bool {
        self.nearest_bar(at, reach).is_some()
    }

    /// Whether a bay stands within `reach` of `at`.
    pub(super) fn bayed(&self, at: Point, reach: f64) -> bool {
        self.bars_round(at)
            .any(|(index, bar)| self.is_bay(index) && nearest_on(bar, at).distance(at) < reach)
    }

    /// Where on the bar `index` a fence that comes to `on` ends: at a post of it that is near, or at one of
    /// its own between them, but not in a gate.
    fn post_at(&self, index: usize, on: Point) -> Point {
        let (from, to) = ends(&self.props[index]);
        let post = if on.distance(from) < on.distance(to) {
            from
        } else {
            to
        };
        if self.is_bay(index) && post.distance(on) >= AT_POST {
            on
        } else {
            post
        }
    }

    /// Where a fence that comes to `at` may meet one that stands within `reach` of it, the best first: the
    /// post another fence ends at, as where the borders of three fields come together, and then the nearest
    /// place of any.
    pub(super) fn meetings(&self, at: Point, reach: f64) -> impl Iterator<Item = Point> {
        let near = |one: Point, other: Point| one.distance(other) < 0.01;
        let end = self
            .bars_round(at)
            .filter(|(index, _)| self.is_bay(*index))
            .flat_map(|(_, bar)| <[Point; 2]>::from(bar))
            .filter(|post| post.distance(at) < reach)
            .filter(|post| {
                let held = self
                    .bars_round(*post)
                    .filter(|(_, (from, to))| near(*from, *post) || near(*to, *post));
                held.count() == 1
            })
            .min_by(|one, other| one.distance(at).total_cmp(&other.distance(at)));
        let any = self
            .nearest_bar(at, reach)
            .map(|(index, on)| self.post_at(index, on));
        end.into_iter().chain(any)
    }

    /// The posts that one bay, gate or stile alone ends at, each with that one's place in `props`.
    fn loose_ends(&self) -> Vec<(Point, usize)> {
        let mut held: HashMap<_, Vec<(Point, usize)>> = HashMap::new();
        for index in self.bars.values().flatten().copied() {
            for end in <[Point; 2]>::from(ends(&self.props[index])) {
                held.entry(key(end)).or_default().push((end, index));
            }
        }
        let mut loose: Vec<(Point, usize)> = held
            .into_values()
            .filter(|bars| bars.len() == 1)
            .flatten()
            .collect();
        // by place in `props`, not as the map of them happens to lie
        loose.sort_by(|one, other| {
            (one.1, one.0.x, one.0.y)
                .partial_cmp(&(other.1, other.0.x, other.0.y))
                .unwrap_or(std::cmp::Ordering::Equal)
        });
        loose
    }

    /// The gaps no wider than `reach`: between the ends of two fences, and between a gate no fence came to
    /// and the fence beside it. Each with what the fence there is made of.
    pub(super) fn gaps(&self, reach: f64) -> Vec<(PropKind, Point, Point)> {
        let loose = self.loose_ends();
        let mut gaps = Vec::new();
        for (place, &(end, index)) in loose.iter().enumerate() {
            if self.is_bay(index) {
                let nearest = loose[place + 1..]
                    .iter()
                    .filter(|(_, other)| *other != index && self.is_bay(*other))
                    .map(|(other, _)| *other)
                    .min_by(|one, other| one.distance(end).total_cmp(&other.distance(end)));
                if let Some(other) = nearest.filter(|other| other.distance(end) < reach) {
                    gaps.push((self.props[index].kind(), end, other));
                }
                continue;
            }
            let nearest = self
                .bars_round(end)
                .filter(|(other, _)| self.is_bay(*other))
                .map(|(other, bar)| (other, nearest_on(bar, end)))
                .min_by(|one, other| one.1.distance(end).total_cmp(&other.1.distance(end)));
            if let Some((other, on)) = nearest.filter(|(_, on)| on.distance(end) < reach) {
                gaps.push((PropKind::RailBay, end, self.post_at(other, on)));
            }
        }
        gaps
    }

    /// The ways on from the post at `post` along what stands there already.
    pub(super) fn ways_from(&self, post: Point) -> impl Iterator<Item = Point> + '_ {
        self.bars_round(post).filter_map(move |(_, (from, to))| {
            if from.distance(post) <= SAME_POST {
                Some(to)
            } else if to.distance(post) <= SAME_POST {
                Some(from)
            } else {
                None
            }
        })
    }

    /// Whether a bay from `from` to `to` would run through one that stands, or in its place.
    pub(super) fn crossed(&self, from: Point, to: Point) -> bool {
        let same = |one: Point, other: Point| one.distance(other) <= SAME_POST;
        self.bars_round((from + to) * 0.5).any(|(_, (start, end))| {
            let shared = [start, end].map(|post| same(post, from) || same(post, to));
            match shared {
                [true, true] => true,
                // one that ends on the other's rails parts them there (`part_bay`)
                [false, false] => crossing((from, to), (start, end)).is_some_and(|(share, _)| {
                    let on = from + (to - from) * share;
                    on.distance(from) > ON_RAILS && on.distance(to) > ON_RAILS
                }),
                _ => false,
            }
        })
    }

    /// The bay whose rails run over `at`, parted there for a post to stand between its halves.
    fn part_bay(&mut self, at: Point) {
        let Some((index, on)) = self.nearest_bar(at, ON_RAILS) else {
            return;
        };
        let (kind, (from, to)) = (self.props[index].kind(), ends(&self.props[index]));
        if !self.is_bay(index) || on.distance(from) <= SAME_POST || on.distance(to) <= SAME_POST {
            return;
        }
        if let Some(held) = self.bars.get_mut(&cell((from + to) * 0.5, BAR_CELL)) {
            held.retain(|other| *other != index);
        }
        self.bars
            .entry(cell((from + at) * 0.5, BAR_CELL))
            .or_default()
            .push(index);
        self.props[index] = Prop::between(kind, (from.x, from.y), (at.x, at.y));
        self.bar(Prop::between(kind, (at.x, at.y), (to.x, to.y)));
    }

    pub(super) fn bay(&mut self, kind: PropKind, from: Point, to: Point) {
        for end in [from, to] {
            if self.standing(end).is_none() {
                self.part_bay(end);
            }
        }
        let (from, to) = (self.post(from), self.post(to));
        if from.distance(to) > SAME_POST {
            self.bar(Prop::between(kind, (from.x, from.y), (to.x, to.y)));
        }
    }

    /// A gate from `from` to `to`, whose posts are its own.
    pub(super) fn gate(&mut self, from: Point, to: Point) {
        for end in [from, to] {
            if self.standing(end).is_none() {
                self.posts.entry(cell(end, CELL)).or_default().push(end);
            }
        }
        let middle = (from + to) * 0.5;
        self.openings.push(middle);
        self.bar(
            Prop::between(PropKind::Gate, (from.x, from.y), (to.x, to.y))
                .standing_open(stands_open(middle)),
        );
    }

    pub(super) fn stile(&mut self, from: Point, to: Point) {
        let (from, to) = (self.post(from), self.post(to));
        self.openings.push((from + to) * 0.5);
        self.bar(Prop::between(
            PropKind::Stile,
            (from.x, from.y),
            (to.x, to.y),
        ));
    }

    /// The gate or stile put up last is kept only if a fence comes to stand on both sides of it.
    pub(super) fn opens_a_fence(&mut self) {
        // it is what was pushed last, after any posts of its own
        self.opened.push(self.props.len() - 1);
    }

    /// Whether a gate or a stile stands within `reach` of `at`.
    pub(super) fn opening_near(&self, at: Point, reach: f64) -> bool {
        self.openings.iter().any(|open| open.distance(at) < reach)
    }

    /// The short bays that go on past a meeting with another fence and end there, by their place in `props`,
    /// each with the end where nothing else is.
    fn stubs(&self) -> Vec<(usize, Point)> {
        let mut held: HashMap<_, usize> = HashMap::new();
        for index in self.bars.values().flatten() {
            let (from, to) = ends(&self.props[*index]);
            for end in [from, to] {
                *held.entry(key(end)).or_default() += 1;
            }
        }
        (0..self.props.len())
            .filter(|index| self.is_bay(*index))
            .filter_map(|index| {
                let (from, to) = ends(&self.props[index]);
                let (one, other) = (held[&key(from)], held[&key(to)]);
                let past = from.distance(to) < STUB && one.min(other) == 1 && one.max(other) > 2;
                past.then_some((index, if one == 1 { from } else { to }))
            })
            .collect()
    }

    /// The bays, but those in `dropped`, of the fences that are short and come to no gate and no stile, by
    /// their place in `props`, each with its posts: a few metres of fence by themselves keep nothing in.
    fn strays(&self, dropped: &HashSet<usize>) -> Vec<(usize, [(u64, u64); 2])> {
        let mut at_post: HashMap<_, Vec<usize>> = HashMap::new();
        let mut bars: Vec<usize> = self.bars.values().flatten().copied().collect();
        bars.retain(|index| !dropped.contains(index));
        bars.sort_unstable();
        for index in &bars {
            for end in <[Point; 2]>::from(ends(&self.props[*index])) {
                at_post.entry(key(end)).or_default().push(*index);
            }
        }
        let (mut seen, mut strays) = (HashSet::new(), Vec::new());
        for first in bars {
            if !seen.insert(first) {
                continue;
            }
            let (mut fence, mut next) = (vec![first], 0);
            while next < fence.len() {
                let (from, to) = ends(&self.props[fence[next]]);
                for other in [from, to].iter().flat_map(|end| &at_post[&key(*end)]) {
                    if seen.insert(*other) {
                        fence.push(*other);
                    }
                }
                next += 1;
            }
            let length: f64 = fence
                .iter()
                .map(|index| ends(&self.props[*index]))
                .map(|(from, to)| from.distance(to))
                .sum();
            if length < SHORTEST_ALONE && fence.iter().all(|index| self.is_bay(*index)) {
                strays.extend(fence.into_iter().map(|index| {
                    let (from, to) = ends(&self.props[index]);
                    (index, [key(from), key(to)])
                }));
            }
        }
        strays
    }

    /// The props, less the stubs, the strays, the gates and stiles that opened a line whose fence did not come to stand on
    /// both sides of them after all, and the posts that were only theirs.
    pub(super) fn finish(mut self) -> Vec<Prop> {
        let mut dropped = HashSet::new();
        let mut lone_ends = HashSet::new();
        for (index, end) in self.stubs() {
            dropped.insert(index);
            lone_ends.insert(key(end));
        }
        let bayed: HashSet<_> = (0..self.props.len())
            .filter(|index| self.is_bay(*index) && !dropped.contains(index))
            .flat_map(|index| {
                let (from, to) = ends(&self.props[index]);
                [key(from), key(to)]
            })
            .collect();
        // a gate's posts are its own: a fence that ends on one of a gate dropped needs a post there
        let mut orphaned = Vec::new();
        for &index in &self.opened {
            let prop = &self.props[index];
            let ends = <[Point; 2]>::from(ends(prop));
            if !ends.iter().all(|end| bayed.contains(&key(*end))) {
                dropped.insert(index);
                for end in ends {
                    if !bayed.contains(&key(end)) {
                        lone_ends.insert(key(end));
                    } else if prop.kind() == PropKind::Gate {
                        orphaned.push(Prop::post((end.x, end.y)));
                    }
                }
            }
        }
        for (index, posts) in self.strays(&dropped) {
            dropped.insert(index);
            lone_ends.extend(posts);
        }
        let mut index = 0;
        self.props.retain(|prop| {
            let lone = prop.kind() == PropKind::Post && lone_ends.contains(&key(ends(prop).0));
            let kept = !lone && !dropped.contains(&index);
            index += 1;
            kept
        });
        self.props.extend(orphaned);
        self.props
    }
}
