//! The rock at the foot of a hard-rock cliff (`kinds::Reefs`): ribs of the beds that run out from the
//! wall into the sea with gullies between them, low islets off it, and boulders where the rock meets sand.
//!
//! All of it is a function of the place in the world and the seed, and of how far the place is from the
//! shore: nothing is counted along a shore, so an edit far away moves no rock, and the prints need nothing
//! more than the shore's segments they already note. Smaller than a hex, so no tile says where a rock is.
//!
//! - **The shore is rocky in stretches**: a slow noise says where, and drives how high, wide and far the rock
//!   is. Elsewhere the wall stands in open water.
//! - **The apron** is the broad broken rock close to the wall.
//! - **Ribs** run out of it on lines that all run one way (the beds' strike): most narrow, a few broad, with
//!   lines that hold none between them. A rib is broadest at the wall, tapers outward and ends as separate
//!   rocks. Where the coast runs along the strike they are short, ledges along the wall.
//! - **Islets** are loose rocks off the shore, long the way the beds run.
//! - **Boulders** lie on the sand within a few metres of the rock: the shoulders of a cove.

use crate::kinds::Reefs;
use crate::point::{smoothstep, Point};
use crate::random::cell_unit;

/// What a rib's or an islet's sides fall to, metres under high water: under the sea's bed near the shore,
/// so where they end the bed is the sea's own.
const UNDER: f64 = -2.0;

const SALT_RIB: u64 = 0x5EEF_0001;
const SALT_ISLET: u64 = 0x5EEF_0002;
const SALT_BOULDER: u64 = 0x5EEF_0003;
const SALT_BEND: u64 = 0x5EEF_0004;
const SALT_CREST: u64 = 0x5EEF_0005;
const SALT_BLOCK: u64 = 0x5EEF_0006;
const SALT_ROCKY: u64 = 0x5EEF_0007;
const SALT_LUMP: u64 = 0x5EEF_0008;
const SALT_EDGE: u64 = 0x5EEF_0009;

/// The joints break the rock into blocks this long along the beds and this wide across them, in metres, each
/// standing up to `BLOCK_STEP` metres over or under its neighbour: by eye, a rock of the sketches is a heap of
/// angular blocks and no smooth ridge.
const BLOCK_LONG: f64 = 3.6;
const BLOCK_WIDE: f64 = 2.2;
const BLOCK_STEP: f64 = 0.8;
const JOINT: f64 = 0.8;

/// How much higher or lower than the rib's or islet's own shape the block at `(u, v)` stands, going over to
/// its neighbour across a joint `JOINT` metres wide, so the height has no step.
fn block(seed: u64, (u, v): (f64, f64)) -> f64 {
    // the cell `place` lies in, its neighbour across the nearer edge, and how much of the neighbour is taken
    let across_a_joint = |place: f64, long: f64| {
        let (cell, share) = (place.floor(), place - place.floor());
        let (from_edge, next) = if share < 0.5 {
            (share * long, cell - 1.0)
        } else {
            ((1.0 - share) * long, cell + 1.0)
        };
        let taken = 0.5 * smoothstep(0.5 * JOINT, 0.0, from_edge);
        (cell as i64, next as i64, taken)
    };
    let (row, next_row, up) = across_a_joint(v / BLOCK_WIDE, BLOCK_WIDE);
    let of_row = |row: i64| {
        // each row of blocks starts elsewhere, so no joint runs across them all
        let start = cell_unit(seed, 0, row, SALT_BLOCK);
        let (column, next, along) = across_a_joint(u / BLOCK_LONG + start, BLOCK_LONG);
        let of = |column: i64| 2.0 * cell_unit(seed, column, row, SALT_BLOCK) - 1.0;
        of(column) * (1.0 - along) + of(next) * along
    };
    BLOCK_STEP * (of_row(row) * (1.0 - up) + of_row(next_row) * up)
}

/// A number from 0 to 1 that goes smoothly along `at`, one new number every `every` metres, on the line
/// `line`.
fn along(seed: u64, line: i64, salt: u64, at: f64, every: f64) -> f64 {
    let place = at / every;
    let cell = place.floor() as i64;
    let (from, to) = (
        cell_unit(seed, cell, line, salt),
        cell_unit(seed, cell + 1, line, salt),
    );
    from + (to - from) * smoothstep(0.0, 1.0, place - place.floor())
}

/// `point` along the beds' strike and across it, in metres.
fn on_the_beds(reefs: &Reefs, point: Point) -> (f64, f64) {
    let (sine, cosine) = reefs.strike.sin_cos();
    (
        point.x * cosine + point.y * sine,
        point.y * cosine - point.x * sine,
    )
}

/// `point` along the beds' strike and across it, the lines bent a little so none is a ruler's.
fn bent(reefs: &Reefs, seed: u64, point: Point) -> (f64, f64) {
    let (u, v) = on_the_beds(reefs, point);
    let bend = 2.0 * along(seed, 0, SALT_BEND, u, reefs.spacing * 3.0) - 1.0;
    (u, v + reefs.bend * bend)
}

/// The share of a rib's height that stands `across` metres from its middle line, for a rib `width` metres
/// wide: a long side rising, a back, and a steep side falling.
fn section(across: f64, width: f64) -> f64 {
    let place = across / width + 0.5;
    if !(0.0..=1.0).contains(&place) {
        0.0
    } else {
        smoothstep(0.0, 0.4, place) * smoothstep(1.0, 0.82, place)
    }
}

/// A number from 0 to 1 that goes smoothly over the map, a new one every `every` metres.
fn patchy(seed: u64, salt: u64, every: f64, point: Point) -> f64 {
    let row = (point.y / every).floor();
    let share = smoothstep(0.0, 1.0, point.y / every - row);
    let of_row = |row: i64| along(seed, row, salt, point.x, every);
    of_row(row as i64) * (1.0 - share) + of_row(row as i64 + 1) * share
}

/// How rocky the shore is at `point`: 0 where the wall stands in open water, 1 where the rock is broadest,
/// highest and reaches furthest.
pub(super) fn rockiness(reefs: &Reefs, seed: u64, point: Point) -> f64 {
    smoothstep(0.22, 0.46, patchy(seed, SALT_ROCKY, reefs.stretch, point))
}

/// The broad broken rock close to the wall, `out` metres from the shore.
fn apron(reefs: &Reefs, seed: u64, point: Point, out: f64, rocky: f64) -> f64 {
    let (least, most) = reefs.apron;
    let ragged = patchy(seed, SALT_EDGE, 13.0, point);
    let width = rocky * (least + (most - least) * ragged);
    if out >= width {
        return UNDER;
    }
    // humps and holes, so it is a heap of rocks with water standing in it and no shelf
    let lump = patchy(seed, SALT_LUMP, 6.0, point);
    let top = reefs.apron_height * rocky * (1.0 - out / width) + 3.0 * (lump - 0.55);
    let edge = smoothstep(width, 0.7 * width, out);
    UNDER + (top.max(UNDER) - UNDER) * edge + block(seed, on_the_beds(reefs, point)) * edge
}

/// How high the rib of the line `line` stands at `(u, v)`, the place along the beds and across them, `out`
/// metres from the shore; `UNDER` where it is not.
fn rib_of_line(
    reefs: &Reefs,
    seed: u64,
    line: i64,
    (u, v): (f64, f64),
    out: f64,
    (rocky, reaching): (f64, f64),
) -> f64 {
    let number = |which: u64| cell_unit(seed, which as i64, line, SALT_RIB);
    if number(0) < reefs.gap_share {
        return UNDER;
    }
    let pick = |which: u64, (least, most): (f64, f64)| least + (most - least) * number(which);
    let broad = number(1) < reefs.broad_share;
    let width = pick(2, if broad { reefs.broad } else { reefs.narrow });
    // most are short and a few reach far; a broad one is a buttress and reaches at least halfway
    let far = if broad {
        0.5 + 0.5 * number(3)
    } else {
        number(3).powf(1.5)
    };
    let reach = (reefs.reach.0 + (reefs.reach.1 - reefs.reach.0) * far) * rocky * reaching;
    if out >= reach {
        return UNDER;
    }
    let middle = (line as f64 + 0.5 + 0.7 * (number(4) - 0.5)) * reefs.spacing;
    let outward = out.max(0.0) / reach;
    let share = section(v - middle, width * (1.0 - 0.65 * outward));
    if share <= 0.0 {
        return UNDER;
    }
    let height = pick(5, reefs.height) * (0.4 + 0.6 * rocky);
    let crest = height - (height - UNDER) * outward * outward;
    // the crest is broken along it, and its outer half is cut through into separate rocks
    let broken = crest + reefs.broken * (2.0 * along(seed, line, SALT_CREST, u, 9.0) - 1.0);
    let cut = smoothstep(0.55, 0.35, along(seed, line, SALT_EDGE, u, 7.0));
    let top = broken - 6.0 * cut * smoothstep(0.35, 0.65, outward);
    UNDER + (top.max(UNDER) - UNDER) * share + block(seed, (u, v)) * share.min(0.5) * 2.0
}

/// How high the ribs stand at `point`, `out` metres from the shore.
fn rib(reefs: &Reefs, seed: u64, point: Point, out: f64, stretch: (f64, f64)) -> f64 {
    let (u, v) = bent(reefs, seed, point);
    let line = (v / reefs.spacing).floor() as i64;
    // a broad rib lies over its neighbours' lines too
    (line - 2..=line + 2)
        .map(|line| rib_of_line(reefs, seed, line, (u, v), out, stretch))
        .fold(UNDER, f64::max)
}

/// How high the loose rock nearest `point` stands there, `out` metres from the shore; `UNDER` where there
/// is none.
fn islet(reefs: &Reefs, seed: u64, point: Point, out: f64, rocky: f64) -> f64 {
    let (least, most) = reefs.islet_out;
    if !(least..=most).contains(&out) || rocky <= 0.0 {
        return UNDER;
    }
    let (u, v) = on_the_beds(reefs, point);
    let height = hump(
        seed,
        SALT_ISLET,
        (u, v),
        reefs.islet_apart,
        reefs.islet_share * rocky,
        reefs.islet_radius,
        reefs.islet_top,
        UNDER,
    );
    if height <= UNDER {
        return UNDER;
    }
    height + block(seed, (u, v))
}

/// A hump of a lattice of cells `apart` metres across, `share` of which hold one: its top from `top`, its
/// half length from `radius` (half as wide across), standing on `base`; the highest at the place
/// `(u, v)`, or `base`.
#[allow(clippy::too_many_arguments)]
fn hump(
    seed: u64,
    salt: u64,
    (u, v): (f64, f64),
    apart: f64,
    share: f64,
    radius: (f64, f64),
    top: (f64, f64),
    base: f64,
) -> f64 {
    let (column, row) = ((u / apart).floor() as i64, (v / apart).floor() as i64);
    let mut highest = base;
    for across in -1..=1 {
        for up in -1..=1 {
            let (column, row) = (column + across, row + up);
            let number = |which: u64| cell_unit(seed, column, row, salt + which * 16);
            if number(0) >= share {
                continue;
            }
            let pick =
                |which: u64, (least, most): (f64, f64)| least + (most - least) * number(which);
            let (middle_u, middle_v) = (
                (column as f64 + number(1)) * apart,
                (row as f64 + number(2)) * apart,
            );
            let half = pick(3, radius);
            let away = ((u - middle_u) / half).hypot((v - middle_v) / (0.5 * half));
            if away >= 1.0 {
                continue;
            }
            // flat on top and steep at its sides, broken rock and not a dome
            let shape = smoothstep(1.0, 0.45, away);
            highest = highest.max(base + (pick(4, top) - base) * shape);
        }
    }
    highest
}

/// How high the rock off the shore stands at `point`, `out` metres out to sea, in metres over high water.
/// Under the sea's bed where there is none. `across` is how far the shore there is across the beds' strike,
/// 1 where the ribs run straight out of it and 0 where it runs along them.
pub(super) fn rock_off_the_shore(
    reefs: &Reefs,
    seed: u64,
    point: Point,
    out: f64,
    across: f64,
) -> f64 {
    let rocky = rockiness(reefs, seed, point);
    let reaching = 0.3 + 0.7 * smoothstep(0.1, 0.6, across);
    apron(reefs, seed, point, out, rocky)
        .max(rib(reefs, seed, point, out, (rocky, reaching)))
        .max(islet(reefs, seed, point, out, rocky))
}

/// How far a shoulder's bare rock reaches at `point`, as a share of the figures': patchy over some metres, from
/// half to the whole of it, so its edge is ragged.
pub(super) fn ragged(seed: u64, point: Point) -> f64 {
    0.5 + 0.5
        * along(
            seed,
            (point.y / 7.0).floor() as i64,
            SALT_BOULDER,
            point.x,
            7.0,
        )
}

/// How high a boulder stands on the ground at `point` over that ground, in metres, `from_rock` metres from
/// the rock it fell from.
pub(super) fn boulder(reefs: &Reefs, seed: u64, point: Point, from_rock: f64) -> f64 {
    if from_rock >= reefs.boulder_reach {
        return 0.0;
    }
    hump(
        seed,
        SALT_BOULDER,
        (point.x, point.y),
        reefs.boulder_apart,
        reefs.boulder_share * (1.0 - from_rock / reefs.boulder_reach),
        reefs.boulder_radius,
        reefs.boulder_top,
        0.0,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::kinds::{rules, Role, TileKind};

    fn slate() -> &'static Reefs {
        match rules(TileKind::Slate).role {
            Role::Ground(land) => land
                .cliff
                .and_then(|cliff| cliff.reefs)
                .expect("slate has reefs"),
            _ => unreachable!("slate is ground"),
        }
    }

    /// Whether rock stands over high water, place by place along a shore that runs across the strike, `out`
    /// metres off it: one place a metre, over 2 km.
    fn dry_along(out: f64, seed: u64) -> Vec<bool> {
        let (sine, cosine) = slate().strike.sin_cos();
        (0..2000)
            .map(|step| {
                let across = f64::from(step);
                let point = Point::new(-sine * across, cosine * across);
                rock_off_the_shore(slate(), seed, point, out, 1.0) > 0.0
            })
            .collect()
    }

    /// Whether a rib stands over high water, place by place as `dry_along`, on a fully rocky shore.
    fn ribs_along(out: f64, seed: u64) -> Vec<bool> {
        let (sine, cosine) = slate().strike.sin_cos();
        (0..2000)
            .map(|step| {
                let across = f64::from(step);
                let point = Point::new(-sine * across, cosine * across);
                rib(slate(), seed, point, out, (1.0, 1.0)) > 0.0
            })
            .collect()
    }

    /// The lengths of the runs of `wanted`, in metres.
    fn runs(places: &[bool], wanted: bool) -> Vec<usize> {
        places
            .split(|place| *place != wanted)
            .map(<[bool]>::len)
            .filter(|length| *length > 0)
            .collect()
    }

    #[test]
    fn the_ribs_and_the_water_between_them_are_of_very_different_widths() {
        for seed in 0..20 {
            // the ribs alone, near the wall
            let near = ribs_along(4.0, seed);
            let (rocks, gaps) = (runs(&near, true), runs(&near, false));
            let count = |lengths: &[usize], keep: fn(usize) -> bool| {
                lengths.iter().filter(|length| keep(**length)).count()
            };
            assert!(
                count(&rocks, |length| length >= 15) >= 2,
                "{seed}: {rocks:?}"
            );
            assert!(
                count(&rocks, |length| length <= 6) >= 10,
                "{seed}: {rocks:?}"
            );
            assert!(count(&gaps, |length| length >= 25) >= 3, "{seed}: {gaps:?}");
            assert!(count(&gaps, |length| length <= 6) >= 5, "{seed}: {gaps:?}");
        }
    }

    #[test]
    fn some_stretches_of_shore_have_no_rock_and_some_have_much() {
        for seed in 0..20 {
            let shares: Vec<f64> = dry_along(30.0, seed)
                .chunks(50)
                .map(|stretch| stretch.iter().filter(|dry| **dry).count() as f64 / 50.0)
                .collect();
            let bare = shares.iter().filter(|share| **share == 0.0).count();
            let rocky = shares.iter().filter(|share| **share > 0.2).count();
            assert!(
                bare >= 3 && rocky >= 4,
                "{seed}: {bare} bare, {rocky} rocky"
            );
        }
    }

    #[test]
    fn the_rock_is_gone_far_out_and_short_where_the_shore_runs_along_the_beds() {
        let reefs = slate();
        let past = reefs.reach.1.max(reefs.islet_out.1) + 1.0;
        for seed in 0..5 {
            assert!(dry_along(past, seed).iter().all(|dry| !dry));
            let ledge = reefs.reach.1 * 0.25;
            assert!((0..2000).all(|step| {
                let point = Point::new(f64::from(step), 3.0);
                rib(reefs, seed, point, ledge, (1.0, 0.2)) <= UNDER
            }));
        }
    }
}
