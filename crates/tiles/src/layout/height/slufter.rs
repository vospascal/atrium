//! A slufter: the marsh behind a zwin (`beach::Zwin`), open to the sea through a gap in the dunes, as De
//! Slufter on Texel (Pascal 2026-12-18, with photographs and a map of it: "Slufter does fill with sea water").
//! By its mouth it is a plain of the sea's sand the storms wash in, the main channel winding through it; inland
//! it is salt meadow with its creeks, purple with sea lavender in drifts, and open water in its hollows. A marsh
//! with no way out to the sea over sand is a marsh of reed above high water; one that drains through a gap in
//! the dunes is a slufter.
//!
//! Its floor lies from `LOWEST` where the zwin comes out to `HIGHEST` `RISE` metres in and beyond, with a
//! wander of flats and higher ground about that (`WANDER`, `WAVELENGTH`). Where it lies under high water the
//! water is the sea's (`water.rs`, `WaterKind::Slufter`): it stands there at high tide and is gone at low tide.
//! The numbers are by eye: De Slufter's meadow lies about 0.9 to 1.8 m over NAP (its map, Sept. 2017), about
//! high water and up to a metre over it, and it fills completely only in a north-westerly storm at a spring
//! tide (texel.net); the app has no spring tides, so its ordinary tide comes in over the lowest of it.

use crate::kinds::TileKind;
use crate::layout::index::{segments_of, SegmentIndex};
use crate::layout::lines::{Flow, Line, Origin};
use crate::point::{smoothstep, Point};
use crate::random::value_noise;

use super::beach::Zwin;
use super::Surface;

/// How far under high water a slufter's floor lies where its zwin comes out, in metres.
const LOWEST: f64 = -0.3;
/// How far over high water it lies `RISE` metres in and beyond, in metres.
const HIGHEST: f64 = 0.4;
/// Over how many metres from where its zwin comes out it rises from `LOWEST` to `HIGHEST`.
const RISE: f64 = 200.0;
/// How far its floor wanders over and under that, in metres, and over how many metres: flats and hollows
/// the tide comes into and the higher ground between them.
const WANDER: f64 = 0.25;
const WAVELENGTH: f64 = 30.0;
/// How far from where its zwin comes out its floor is the sea's bare sand, in metres, and by how far it is
/// salt meadow: three hexes and five, by eye. De Slufter's sand plain by its mouth is some 600 m of a basin
/// some 3 km long (its map), a fifth of it; on a map of hexes a basin is a few hundred metres, and a fifth of
/// that was a strip.
const SAND_ALL: f64 = 110.0;
const SAND_NONE: f64 = 130.0;
/// The sand is washed in along its main channel too, further than that (Pascal's map of De Slufter has sand along
/// its main channel, his aerial photograph sand flats on both sides of it): within `BANK_ALL` metres of the main
/// channel all sand, none by `BANK_NONE`, out to `REACH_ALL` metres from where the zwin comes out and none by
/// `REACH_NONE`. By eye. Along every creek, a marsh's creeks some 40 m apart, the sand covered all of it; the
/// creeks' widths do not tell the main one, as all but the one that comes out are as wide.
const BANK_ALL: f64 = 22.0;
const BANK_NONE: f64 = 32.0;
const REACH_ALL: f64 = 250.0;
const REACH_NONE: f64 = 350.0;
/// The sand's edge is ragged, as the banks on the map of De Slufter are, not a smooth fade: each of those
/// distances is moved by up to this many metres either way, by a noise of `RAGGED_WAVELENGTH` metres and a
/// finer one at a third of it, half as strong; and so its fade is short, 20 m round the mouth and 10 m along the
/// channel. By eye: with a fade of 60 m and no noise the plain was a smooth ring.
const RAGGED: f64 = 30.0;
const RAGGED_WAVELENGTH: f64 = 40.0;
/// How near a creek's end is to another creek's line for it to run into it, in metres.
const JOINS: f64 = 3.0;
/// How wide a drift of sea lavender is, in metres, and how much of the meadow is in one: about a third, by eye
/// from Pascal's photograph of the meadow in flower (July and August, texel.net; drawn in flower by choice, as
/// the heather is).
const LAVENDER_WAVELENGTH: f64 = 45.0;
const LAVENDER_FROM: f64 = 0.2;
const LAVENDER_FULL: f64 = 0.5;
/// Tells the noises of the floor and of the sea lavender apart from every other use of the seed.
const SALT_FLOOR: u64 = 0x736c_7566_7465_7201;
const SALT_LAVENDER: u64 = 0x736c_7566_7465_7202;
const SALT_RAGGED: u64 = 0x736c_7566_7465_7203;

/// The zwin that drains the marsh of `ground` that `point` is in, if it is a slufter.
pub(super) fn draining(surface: &Surface, point: Point, ground: TileKind) -> Option<&Zwin> {
    let zwins = &surface.beach.as_ref()?.zwins;
    let mut zwins = zwins.iter().filter(|zwin| {
        zwin.marsh == ground
            && (zwin.basin.0.x..=zwin.basin.1.x).contains(&point.x)
            && (zwin.basin.0.y..=zwin.basin.1.y).contains(&point.y)
    });
    let first = zwins.next()?;
    let region = surface.locator.region(point)?;
    std::iter::once(first)
        .chain(zwins)
        .find(|zwin| zwin.region == region)
}

/// The main channel of the marsh of `marsh` that comes out at `at`, as far from `at` as the sand is washed in
/// along it, indexed for how near a point is to it: the creek that comes out there and on up from it the one of
/// the creeks that join it that drains the most, by the length of creek above it, and so on.
pub(super) fn channels(
    lines: &[Line],
    marsh: TileKind,
    at: Point,
    basin: (Point, Point),
) -> SegmentIndex {
    // each creek with its ends, the way it flows: where it comes from and where it goes to
    let creeks: Vec<(usize, Point, Point)> = lines
        .iter()
        .enumerate()
        .filter(|(_, line)| line.origin == Origin::Creek && line.kind == marsh && !line.closed)
        .filter_map(|(number, line)| {
            let (first, last) = (*line.points.first()?, *line.points.last()?);
            match line.flow? {
                Flow::Forward => Some((number, first, last)),
                Flow::Backward => Some((number, last, first)),
            }
        })
        .collect();
    let length = |number: usize| -> f64 {
        lines[number]
            .points
            .windows(2)
            .map(|pair| pair[0].distance(pair[1]))
            .sum()
    };
    // which creek each runs into: the other whose line passes nearest where it goes to, if within a few metres
    let joins: Vec<Option<usize>> = creeks
        .iter()
        .map(|(number, _, to)| {
            creeks
                .iter()
                .enumerate()
                .filter(|(_, (other, ..))| other != number)
                .map(|(place, (other, ..))| {
                    let near = segments_of(&lines[*other].points, false, 0)
                        .iter()
                        .map(|segment| segment.distance(*to))
                        .fold(f64::INFINITY, f64::min);
                    (near, place)
                })
                .filter(|(near, _)| *near < JOINS)
                .min_by(|one, other| one.0.total_cmp(&other.0))
                .map(|(_, place)| place)
        })
        .collect();
    // how much creek drains through each: its own length and all above it
    let mut above: Vec<f64> = creeks.iter().map(|(number, ..)| length(*number)).collect();
    for start in 0..creeks.len() {
        let (own, mut down, mut steps) = (length(creeks[start].0), joins[start], 0);
        while let Some(next) = down {
            above[next] += own;
            down = joins[next];
            steps += 1;
            if steps > creeks.len() {
                break;
            }
        }
    }
    // from the creek that comes out there, up the one that drains the most at each join
    let mut stem = Vec::new();
    let mut here = creeks
        .iter()
        .enumerate()
        .min_by(|(_, one), (_, other)| one.2.distance(at).total_cmp(&other.2.distance(at)))
        .map(|(place, _)| place);
    while let Some(place) = here {
        if stem.contains(&place) {
            break;
        }
        stem.push(place);
        here = (0..creeks.len())
            .filter(|other| joins[*other] == Some(place))
            .max_by(|one, other| above[*one].total_cmp(&above[*other]));
    }
    let reach = REACH_NONE + BANK_NONE;
    let segments = stem
        .into_iter()
        .flat_map(|place| segments_of(&lines[creeks[place].0].points, false, place))
        .filter(|segment| segment.distance(at) < reach)
        .collect();
    SegmentIndex::with_buckets(basin, segments, 32.0)
}

/// The level of a slufter's floor at `point`, which `zwin` drains, in metres over high water.
pub(super) fn level(point: Point, zwin: &Zwin) -> f64 {
    LOWEST + (HIGHEST - LOWEST) * smoothstep(0.0, RISE, point.distance(zwin.at))
}

/// How far a slufter's floor wanders over and under its level at `point`, in metres.
pub(super) fn wander(surface: &Surface, point: Point) -> f64 {
    WANDER
        * value_noise(
            surface.seed,
            point.x / WAVELENGTH,
            point.y / WAVELENGTH,
            SALT_FLOOR,
        )
}

/// How much of a slufter's floor at `point`, which `zwin` drains, is the sea's bare sand, from 0 to 1: all
/// of it by the mouth, none in the salt meadow.
pub(super) fn sand(surface: &Surface, point: Point, zwin: &Zwin) -> f64 {
    let from_the_mouth = point.distance(zwin.at);
    if from_the_mouth >= REACH_NONE + RAGGED * 1.5 {
        return 0.0;
    }
    let noise = |wavelength: f64| {
        value_noise(
            surface.seed,
            point.x / wavelength,
            point.y / wavelength,
            SALT_RAGGED,
        )
    };
    let ragged = RAGGED * (noise(RAGGED_WAVELENGTH) + 0.5 * noise(RAGGED_WAVELENGTH / 3.0));
    let plain = 1.0 - smoothstep(SAND_ALL, SAND_NONE, from_the_mouth + ragged);
    if plain >= 1.0 {
        return plain;
    }
    let from_a_creek = zwin
        .channels
        .nearest(point, BANK_NONE + RAGGED * 1.5, |_| true);
    let bank = (1.0 - smoothstep(BANK_ALL, BANK_NONE, from_a_creek + ragged))
        * (1.0 - smoothstep(REACH_ALL, REACH_NONE, from_the_mouth + ragged));
    plain.max(bank)
}

/// How far `point` is in a drift of sea lavender, from 0 to 1, where a slufter's floor is salt meadow.
pub(super) fn sea_lavender(surface: &Surface, point: Point) -> f64 {
    let noise = value_noise(
        surface.seed,
        point.x / LAVENDER_WAVELENGTH,
        point.y / LAVENDER_WAVELENGTH,
        SALT_LAVENDER,
    );
    smoothstep(LAVENDER_FROM, LAVENDER_FULL, noise)
}
