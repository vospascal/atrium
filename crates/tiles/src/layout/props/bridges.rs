//! A bridge stands where a path crosses water the tiles laid, from the top of one bank to the top of the
//! other, both ends on the path's line, so that the path leads onto it however it curves. It has handrails
//! over water wider than a ditch's.

use super::site::Site;
use crate::layout::CrossingKind;
use crate::point::Point;
use crate::prop::{Prop, PropKind};
use crate::way::WayKind;

/// Water wider than this, in metres, is crossed with a handrail: a ditch is 2 m and takes a plank, a stream
/// 3 m and a canal 8 m take rails.
const HANDRAIL_OVER: f64 = 2.5;

/// How wide a footpath's bridge and a track's are, in metres: a footbridge is at least 1.2 m (Hampshire
/// County Council, footbridge guidance).
const FOOT_DECK: f64 = 1.2;
const TRACK_DECK: f64 = 3.0;

/// A bridge's end is found walking out from the water's middle in steps of this, in metres.
const STEP: f64 = 0.25;

/// How far past the water's edge a bank is looked for, at most, in metres.
const BANK_REACH: f64 = 7.0;

/// A bank's top: dry, and rising less than this over the next `LOOK_AHEAD` metres.
const BANK_TOP_METRES: f64 = 0.1;
const LOOK_AHEAD: f64 = 0.75;
const STILL_RISING: f64 = 0.12;

/// How far a bridge's end lies on past the top of its bank, in metres: its sill rests on firm ground.
const SILL: f64 = 0.25;

/// The deck of a bridge is at most this far over the water, in metres: between banks raised higher (a canal
/// between dikes) it rests on their slopes and is no longer than it needs to be.
const HIGHEST_DECK: f64 = 1.2;

/// A path's line, walked from a point on it.
struct Walk<'a> {
    line: &'a [Point],
    along: Vec<f64>,
    /// How far along the line the point walked from is.
    from: f64,
}

impl<'a> Walk<'a> {
    fn new(line: &'a [Point], from: Point) -> Self {
        let mut along = vec![0.0];
        let mut nearest = (f64::INFINITY, 0.0);
        for pair in line.windows(2) {
            let (start, way) = (pair[0], pair[1] - pair[0]);
            let length = way.length();
            let share = if length > 0.0 {
                (((from - start).x * way.x + (from - start).y * way.y) / (length * length))
                    .clamp(0.0, 1.0)
            } else {
                0.0
            };
            let off = from.distance(start + way * share);
            let far = along[along.len() - 1];
            if off < nearest.0 {
                nearest = (off, far + length * share);
            }
            along.push(far + length);
        }
        Walk {
            line,
            along,
            from: nearest.1,
        }
    }

    /// The point `reach` metres along the line, back for a negative one; straight on past its ends.
    fn at(&self, reach: f64) -> Point {
        let far = self.from + reach;
        let last = self.line.len() - 1;
        let next = self
            .along
            .partition_point(|along| *along < far)
            .clamp(1, last);
        let (start, end) = (self.line[next - 1], self.line[next]);
        let span = self.along[next] - self.along[next - 1];
        if span > 0.0 {
            start + (end - start) * ((far - self.along[next - 1]) / span)
        } else {
            start
        }
    }
}

/// How far along the path from the middle of water `width` wide, forwards (`way` 1) or back (-1), the first
/// dry ground is that is no lower than `level`, and that ground's height; past `level`, where the bank has
/// levelled off.
fn bank(site: &Site, path: &Walk, way: f64, width: f64, level: f64) -> (f64, f64) {
    let half = width / 2.0;
    let mut reach = half + 0.25;
    loop {
        let at = path.at(way * reach);
        let dry = site.water_within(at, 0.25).is_none() && !site.wet(at);
        let here = site.height(at).unwrap_or(0.0);
        if dry && here >= BANK_TOP_METRES {
            let beyond = site.height(path.at(way * (reach + LOOK_AHEAD)));
            let levelled = beyond.is_none_or(|beyond| beyond - here < STILL_RISING);
            if levelled || here >= level {
                return (reach, here);
            }
        }
        if reach >= half + BANK_REACH {
            return (reach, here);
        }
        reach += STEP;
    }
}

/// The two ends of the bridge over water `width` wide that the path crosses, on the path's line, a sill past
/// where each bank carries the deck.
fn ends(site: &Site, path: &Walk, width: f64) -> (Point, Point) {
    let level = bank(site, path, -1.0, width, HIGHEST_DECK)
        .1
        .min(bank(site, path, 1.0, width, HIGHEST_DECK).1)
        .min(HIGHEST_DECK);
    let [from, to] =
        [-1.0, 1.0].map(|way| path.at(way * (bank(site, path, way, width, level - 0.1).0 + SILL)));
    (from, to)
}

pub(super) fn build(site: &Site) -> Vec<Prop> {
    // each with where it lies along the way it crosses
    let mut bridges: Vec<(Point, Point, Point, f64, f64)> = Vec::new();
    for path in &site.layout.paths {
        let deck = match path.kind {
            WayKind::Footpath => FOOT_DECK,
            WayKind::Track => TRACK_DECK,
        };
        for crossing in &path.crossings {
            let CrossingKind::Bridge { width } = crossing.kind else {
                continue;
            };
            let middle = crossing.point;
            let (from, to) = ends(site, &Walk::new(&path.line, middle), width);
            let way = (to - from) * (1.0 / from.distance(to).max(1e-9));
            // two waters side by side, or two crossings of one, are one bridge
            let joined = bridges.iter_mut().find(|(start, end, heading, ..)| {
                let parallel = (heading.x * way.x + heading.y * way.y).abs() > 0.85;
                let apart = middle.distance_to_segment(*start, *end);
                parallel && (apart < deck || from.distance_to_segment(*start, *end) < 0.5)
            });
            match joined {
                Some((start, end, heading, wide, water)) => {
                    let along = |point: Point| {
                        (point.x - start.x) * heading.x + (point.y - start.y) * heading.y
                    };
                    let origin = *start;
                    let shares = [0.0, along(*end), along(from), along(to)];
                    let low = shares.iter().copied().fold(f64::INFINITY, f64::min);
                    let high = shares.iter().copied().fold(f64::NEG_INFINITY, f64::max);
                    (*start, *end) = (origin + *heading * low, origin + *heading * high);
                    *wide = wide.max(deck);
                    *water = water.max(width);
                }
                None => bridges.push((from, to, way, deck, width)),
            }
        }
    }
    bridges
        .into_iter()
        .map(|(from, to, _, deck, water)| {
            let kind = if water > HANDRAIL_OVER {
                PropKind::Bridge
            } else {
                PropKind::PlankBridge
            };
            Prop::between(kind, (from.x, from.y), (to.x, to.y)).wide(deck)
        })
        .collect()
}
