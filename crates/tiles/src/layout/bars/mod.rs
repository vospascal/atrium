//! Sandbanks in a wide mouth: where a lake (a river) meets the sea and is wide for its depth, the
//! river's water splits round long bars of sand.
//!
//! The layout decides them once, after the regions and chains are known and before the height and
//! the lakes are made, from the mouth's own shape and the seed: `rule` says how many, `shape` draws
//! one, and this file lays them across the mouth. A bar is made an island: a region of sand, a
//! hole of the same outline in the lake's region and a closed chain with a beach on it. The depth
//! (the distance to land), the flow (a wall), the drawing (sand with the beach's edge) and the
//! pieces' fingerprint then all follow from the machinery islands already have; only the height
//! of the sand is the bar's own (`Bar::height`), a few decimetres and no dune.

mod bar;
mod rule;
mod shape;

pub(crate) use bar::Bar;

use crate::kinds::{rules, Bed, Role, TileKind};
use crate::layout::chains::Chain;
use crate::layout::lines::Line;
use crate::layout::regions::Region;
use crate::meet::Border;
use crate::point::Point;
use crate::random::cell_unit;

/// How much water is left between a bar and the land, another bar or a line of water, in metres:
/// a channel of at least this wide on each side of every bar.
pub(crate) const MIN_CHANNEL: f64 = 8.0;
/// How far a bar's downstream tip is kept from the border with the sea, in metres: the bar does not
/// reach out to the beach line.
const FROM_SEA: f64 = 14.0;
/// How long a bar is for each metre it is wide, at its widest: the tidal bars of numerical models
/// are 4.6 to 9.9 times as long as wide (Zhang et al. 2022, Frontiers in Earth Science, table 1);
/// the field range of Leuven et al. (2016) was not read. A river bar is shorter.
const LENGTH_TO_WIDTH: f64 = 7.0;
/// The least a bar is as long as it is wide, when the water it lies in is too narrow for the whole.
const LEAST_RATIO: f64 = 3.5;
/// The shares of its width and of its length a bar is tried at, the whole first.
const SLIMMER: [f64; 3] = [1.0, 0.85, 0.7];
/// How far up the water, in lengths of the bar, it is tried when it does not fit at its place.
const SHIFTS: [f64; 3] = [0.0, 0.6, 1.2];
const SHORTER: [f64; 5] = [1.0, 0.85, 0.7, 0.55, 0.4];
/// How wide a channel is, for each metre a bar is wide: with `n` bars across the mouth the width is
/// `n` bars and `n + 1` channels.
const CHANNEL_TO_BAR: f64 = 1.0;
/// How far up the water a mouth looks for the way it flows, in metres.
const LOOK: f64 = 160.0;
/// The most a mouth's flow may lie slantwise to the way straight through it, in radians (55 degrees).
const MOST_SLANT: f64 = 0.96;
/// How far up the water from a mouth's middle the corridor for the bars is measured, in metres.
const REACHES: [f64; 4] = [20.0, 40.0, 60.0, 80.0];
const SALT: u64 = 0xB4B5_0001;

/// What a mouth is: the chain, which way the water goes through it and its width.
struct Mouth<'a> {
    chain: &'a Chain,
    /// The unit vector the water flows along above the mouth, from the river into the sea: the
    /// way the lake's water lies about the mouth, which is not always straight across it.
    flow: Point,
    from: Point,
    /// The unit vector along the mouth, from `from`.
    along: Point,
    width: f64,
}

fn is_open(ground: TileKind) -> bool {
    matches!(rules(ground).role, Role::OpenWater(_))
}

fn bed_of(ground: TileKind) -> Option<Bed> {
    match rules(ground).role {
        Role::OpenWater(bed) => Some(bed),
        _ => None,
    }
}

/// The mouths of the map: chains where a lake meets the sea.
fn mouths<'a>(chains: &'a [Chain], regions: &[Region]) -> Vec<Mouth<'a>> {
    chains
        .iter()
        .filter(|chain| !chain.closed && chain.line.len() >= 2)
        .filter_map(|chain| {
            let (left, right) = chain.grounds;
            let sea = |ground: TileKind| bed_of(ground).is_some_and(|bed| bed.sea);
            let lake = |ground: TileKind| bed_of(ground).is_some_and(|bed| !bed.sea);
            let lake_on_left = match (lake(left) && sea(right), sea(left) && lake(right)) {
                (true, _) => true,
                (_, true) => false,
                _ => return None,
            };
            let from = chain.line[0];
            let last = *chain.line.last()?;
            let chord = last.distance(from);
            if chord < 1.0 {
                return None;
            }
            let along = (last - from) * (1.0 / chord);
            let left_normal = Point::new(-along.y, along.x);
            let into_lake = if lake_on_left {
                left_normal
            } else {
                left_normal * -1.0
            };
            let middle = from + along * (chord / 2.0);
            Some(Mouth {
                chain,
                flow: flow_through(middle, into_lake * -1.0, regions),
                from,
                along,
                width: chord,
            })
        })
        .collect()
}

/// The way the lake's water flows into the mouth at `middle`: from the middle of the lake's water
/// within `LOOK` metres on the lake's side towards `middle`, kept within `MOST_SLANT` of
/// `straight`, the way straight through the border. A funnel that lies slantwise to its mouth is
/// followed that way.
fn flow_through(middle: Point, straight: Point, regions: &[Region]) -> Point {
    let step = 8.0;
    let reach = (LOOK / step) as i64;
    let mut sum = Point::default();
    let mut count = 0.0;
    for column in -reach..=reach {
        for row in -reach..=reach {
            let offset = Point::new(column as f64 * step, row as f64 * step);
            let distance = offset.length();
            // The lake's side only: past the mouth is the sea.
            if distance > LOOK
                || distance < step
                || offset.x * straight.x + offset.y * straight.y > 0.0
            {
                continue;
            }
            let point = middle + offset;
            if regions.iter().any(|region| {
                bed_of(region.ground).is_some_and(|bed| !bed.sea) && point.inside(&region.rings)
            }) {
                sum = sum + offset;
                count += 1.0;
            }
        }
    }
    if count < 1.0 {
        return straight;
    }
    let length = sum.length();
    if length < 1e-6 {
        return straight;
    }
    let wanted = sum * (-1.0 / length);
    let cosine = wanted.x * straight.x + wanted.y * straight.y;
    if cosine >= MOST_SLANT.cos() {
        return wanted;
    }
    // Turn `straight` as far towards `wanted` as is allowed.
    let side = straight.x * wanted.y - straight.y * wanted.x;
    let turn = if side >= 0.0 { MOST_SLANT } else { -MOST_SLANT };
    Point::new(
        straight.x * turn.cos() - straight.y * turn.sin(),
        straight.x * turn.sin() + straight.y * turn.cos(),
    )
}

/// The shores of land: chains with open water on one side only.
fn land_shores(chains: &[Chain]) -> Vec<&Chain> {
    chains
        .iter()
        .filter(|chain| is_open(chain.grounds.0) != is_open(chain.grounds.1))
        .collect()
}

/// How deep the river is across the mouth: the lake's bed at each metre of the mouth's own width,
/// by its distance from land, averaged.
fn mean_depth(mouth: &Mouth, shores: &[&Chain]) -> f64 {
    let Some(bed) = bed_of(TileKind::Lake) else {
        return 0.0;
    };
    let steps = mouth.width.ceil().max(1.0) as usize;
    let sum: f64 = (0..=steps)
        .map(|step| {
            let point = mouth.from + mouth.along * (mouth.width * step as f64 / steps as f64);
            let from_land = shores
                .iter()
                .map(|chain| point.distance_to_line(&chain.line, chain.closed))
                .fold(f64::INFINITY, f64::min);
            bed.depth_at(from_land)
        })
        .sum();
    sum / (steps + 1) as f64
}

/// How many bars lie across this mouth.
fn count(mouth: &Mouth, shores: &[&Chain]) -> usize {
    rule::bars_for(mouth.width, mean_depth(mouth, shores))
}

/// The bars of a map, none for a map with no mouth or a narrow one.
pub(crate) fn build(regions: &[Region], chains: &[Chain], lines: &[Line], seed: u64) -> Vec<Bar> {
    let mouths = mouths(chains, regions);
    if mouths.is_empty() {
        return Vec::new();
    }
    let shores = land_shores(chains);
    let mut bars: Vec<Bar> = Vec::new();
    for mouth in &mouths {
        let across = count(mouth, &shores);
        if across == 0 {
            continue;
        }
        lay_across(mouth, across, regions, &shores, lines, seed, &mut bars);
    }
    bars
}

/// Lays `across` bars side by side across `mouth`, upstream of it.
fn lay_across(
    mouth: &Mouth,
    across: usize,
    regions: &[Region],
    shores: &[&Chain],
    lines: &[Line],
    seed: u64,
    bars: &mut Vec<Bar>,
) {
    // The mouth as the water sees it, across the flow: the stretch across that is water at every
    // one of the distances above the mouth that the bars reach over. The water above a mouth is
    // often a funnel, narrower than the mouth itself.
    let across_axis = Point::new(-mouth.flow.y, mouth.flow.x);
    let middle = mouth.from + mouth.along * (mouth.width / 2.0);
    let Some((low, high)) = corridor(middle, mouth.flow, across_axis, regions) else {
        return;
    };
    let bar_width = (high - low) / (across as f64 + CHANNEL_TO_BAR * (across as f64 + 1.0));
    let channel = bar_width * CHANNEL_TO_BAR;
    let middle = middle + across_axis * ((low + high) / 2.0);
    // The same mouth gets the same bars: its place, to 100 m, is the key of the random values.
    let key = (
        (mouth.from.x / 100.0).floor() as i64,
        (mouth.from.y / 100.0).floor() as i64,
    );
    for index in 0..across {
        let unit = |salt: u64| cell_unit(seed, key.0, key.1, SALT + 16 * index as u64 + salt);
        let slot = (index as f64 - (across as f64 - 1.0) / 2.0) * (bar_width + channel);
        // The bar moves a little across its slot, so that two of them are not in a row.
        let across_at = slot + (unit(1) - 0.5) * 0.3 * channel;
        let tip_from_sea = FROM_SEA + unit(2) * 0.6 * bar_width;
        let full_length = LENGTH_TO_WIDTH * bar_width * (0.85 + 0.3 * unit(3));
        let bend = (unit(4) - 0.5) * 0.5 * channel;
        // The water just above a mouth is often a funnel, narrower than the mouth: a bar that
        // does not fit is made slimmer and shorter, but never less than `LEAST_RATIO` times as long
        // as it is wide; and when it still does not fit it is tried farther up the water, behind
        // where it would be, as alternate bars lie one behind another; and then it is left out.
        let sizes = SHIFTS.iter().flat_map(|shift| {
            SLIMMER
                .iter()
                .flat_map(move |slim| SHORTER.iter().map(move |short| (*shift, *slim, *short)))
        });
        for (shift, slim, short) in sizes {
            let width = bar_width * slim;
            let length = full_length * short;
            if length < LEAST_RATIO * width {
                continue;
            }
            let up = tip_from_sea + shift * full_length;
            let tip = middle + across_axis * across_at - mouth.flow * up;
            let nose = tip - mouth.flow * length;
            let ring = shape::outline(nose, mouth.flow, length, width, bend);
            if fits(&ring, mouth, regions, shores, lines, bars) {
                bars.push(Bar::new(ring));
                break;
            }
        }
    }
}

/// The stretch across the flow, as offsets from `middle` along `across`, that is lake water at
/// each of `REACHES` metres up the water from `middle`: where a row of bars has room.
fn corridor(middle: Point, flow: Point, across: Point, regions: &[Region]) -> Option<(f64, f64)> {
    let in_lake = |point: Point| {
        regions.iter().any(|region| {
            bed_of(region.ground).is_some_and(|bed| !bed.sea) && point.inside(&region.rings)
        })
    };
    let (mut low, mut high) = (f64::NEG_INFINITY, f64::INFINITY);
    for reach in REACHES {
        let centre = middle - flow * reach;
        // The water that is nearest the middle of the flow there, out to either side.
        if !in_lake(centre) {
            return None;
        }
        let side = |direction: f64| {
            let mut offset = 0.0;
            while offset < 300.0 && in_lake(centre + across * (direction * (offset + 2.0))) {
                offset += 2.0;
            }
            offset
        };
        low = f64::max(low, -side(-1.0));
        high = f64::min(high, side(1.0));
    }
    (high - low > 0.0).then_some((low, high))
}

/// Whether the ring of a bar lies in the lake, with `MIN_CHANNEL` of water to the land, the lines
/// of water, the mouth's border and the bars already laid.
fn fits(
    ring: &[Point],
    mouth: &Mouth,
    regions: &[Region],
    shores: &[&Chain],
    lines: &[Line],
    bars: &[Bar],
) -> bool {
    let centre = ring
        .iter()
        .fold(Point::default(), |sum, point| sum + *point)
        * (1.0 / ring.len() as f64);
    for point in ring {
        let in_lake = regions.iter().any(|region| {
            bed_of(region.ground).is_some_and(|bed| !bed.sea) && point.inside(&region.rings)
        });
        if !in_lake {
            return false;
        }
        if point.distance_to_line(&mouth.chain.line, false) < FROM_SEA - 1.0 {
            return false;
        }
        if shores
            .iter()
            .any(|chain| point.distance_to_line(&chain.line, chain.closed) < MIN_CHANNEL)
        {
            return false;
        }
        if lines
            .iter()
            .filter(|line| line.family.is_water())
            .any(|line| {
                point.distance_to_line(&line.points, line.closed) < line.width / 2.0 + MIN_CHANNEL
            })
        {
            return false;
        }
        if bars.iter().any(|other| {
            point.distance_to_line(other.ring(), true) < MIN_CHANNEL
                || other.height(*point).is_some()
        }) {
            return false;
        }
    }
    // The rest of the other bars must not poke into this one either.
    !bars.iter().any(|other| {
        other
            .ring()
            .iter()
            .any(|point| point.distance_to_line(ring, true) < MIN_CHANNEL)
    }) && centre.x.is_finite()
}

/// Puts the bars into the regions and the chains: a region of sand each, a hole in the lake's
/// region it lies in, and a closed chain with a beach.
pub(crate) fn attach(bars: &[Bar], regions: &mut Vec<Region>, chains: &mut Vec<Chain>) {
    for bar in bars {
        let ring = bar.ring().to_vec();
        let Some(lake) = regions.iter_mut().find(|region| {
            bed_of(region.ground).is_some_and(|bed| !bed.sea)
                && ring
                    .first()
                    .is_some_and(|point| point.inside(&region.rings))
        }) else {
            continue;
        };
        let mut hole = ring.clone();
        hole.reverse();
        lake.rings.push(hole);
        regions.push(Region {
            ground: TileKind::Sand,
            sixth_count: 0,
            rings: vec![ring.clone()],
        });
        chains.push(Chain {
            border: Some(Border::Beach),
            grounds: (TileKind::Sand, TileKind::Lake),
            closed: true,
            control: ring.clone(),
            line: ring,
            segments: Vec::new(),
            drawn: None,
        });
    }
}
