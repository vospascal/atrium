//! A bridge stands where a path crosses water the tiles laid, from the top of one bank to the top of the
//! other, straight on the way the path crosses. It has handrails over water wider than a ditch's.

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

/// How far from `middle` (the middle of water `width` wide) the way `out` the first dry ground is that is no
/// lower than `level`, and that ground's height; past `level`, where the bank has levelled off.
fn bank(site: &Site, middle: Point, out: Point, width: f64, level: f64) -> (f64, f64) {
    let half = width / 2.0;
    let mut reach = half + 0.25;
    loop {
        let at = middle + out * reach;
        let dry = site.water_within(at, 0.25).is_none() && !site.wet(at);
        let here = site.height(at).unwrap_or(0.0);
        if dry && here >= BANK_TOP_METRES {
            let beyond = site.height(middle + out * (reach + LOOK_AHEAD));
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

/// Where the two ends of the bridge over water `width` wide at `middle` lie, that runs `way`: how far back
/// and how far ahead of the middle, a sill past where each bank carries the deck.
fn ends(site: &Site, middle: Point, way: Point, width: f64) -> (f64, f64) {
    let back = way * -1.0;
    let level = bank(site, middle, back, width, HIGHEST_DECK)
        .1
        .min(bank(site, middle, way, width, HIGHEST_DECK).1)
        .min(HIGHEST_DECK);
    (
        bank(site, middle, back, width, level - 0.1).0 + SILL,
        bank(site, middle, way, width, level - 0.1).0 + SILL,
    )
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
            let (middle, way) = (crossing.point, crossing.direction);
            let (back, ahead) = ends(site, middle, way, width);
            let (from, to) = (middle - way * back, middle + way * ahead);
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
