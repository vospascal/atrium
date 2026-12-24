//! The rock at the foot of a hard-rock cliff (`kinds::Reefs`): ribs of the beds that run out from the
//! wall into the sea with gullies between them, low islets off it, and boulders where the rock meets sand.
//!
//! All of it is a function of the place in the world and the seed, and of how far the place is from the
//! shore: nothing is counted along a shore, so an edit far away moves no rock, and the prints need nothing
//! more than the shore's segments they already note. Smaller than a hex, so no tile says where a rock is.
//!
//! - **Ribs** lie on lines that all run one way (the beds' strike), one line about every `spacing` metres,
//!   each with its own width, height, reach and breaks. A rib's crest stands `height` over high water at
//!   the shore and goes down to under the bed as far out as its `reach`, so its outer end is awash, and
//!   breaks into rocks where the crest dips. One side of it is long and the other steep, as tilted beds.
//! - **Gullies** are cut into the cliff between ribs: the face begins that far inland, on a floor at high
//!   water, so the wall is a row of ribs and clefts and no straight line.
//! - **Islets** are low humps off the shore, long the way the beds run.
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

/// The line of the beds `point` is on, where it lies across it (0 to 1) and how far along it: the lines
/// bend a little, so none is a ruler's.
fn line_of(reefs: &Reefs, seed: u64, point: Point) -> (i64, f64, f64) {
    let (u, v) = on_the_beds(reefs, point);
    let bent = v + reefs.bend * (2.0 * along(seed, 0, SALT_BEND, u, reefs.spacing * 2.0) - 1.0);
    let place = bent / reefs.spacing;
    (place.floor() as i64, place - place.floor(), u)
}

/// The share of a rib's height that stands `across` metres from its middle line, for a rib `width` metres
/// wide: a long side rising over seven tenths of it and a steep one falling over the rest.
fn section(across: f64, width: f64) -> f64 {
    let place = across / width + 0.5;
    if !(0.0..=1.0).contains(&place) {
        0.0
    } else if place < 0.7 {
        smoothstep(0.0, 0.7, place)
    } else {
        smoothstep(1.0, 0.7, place)
    }
}

/// How high the rib at `point` stands, `out` metres from the shore, in metres over high water; `UNDER`
/// where there is none.
fn rib(reefs: &Reefs, seed: u64, point: Point, out: f64) -> f64 {
    let (line, across, u) = line_of(reefs, seed, point);
    let pick = |which: u64, (least, most): (f64, f64)| {
        least + (most - least) * cell_unit(seed, which as i64, line, SALT_RIB)
    };
    let (width, height, reach) = (
        pick(0, reefs.width),
        pick(1, reefs.height),
        pick(2, reefs.reach),
    );
    let crest = height - (height - UNDER) * (out.max(0.0) / reach);
    if crest <= UNDER {
        return UNDER;
    }
    // the crest is broken: it dips and stands up again along it, so a rib ends as a row of rocks
    let broken = crest + reefs.broken * (2.0 * along(seed, line, SALT_CREST, u, width) - 1.0);
    let share = section((across - 0.5) * reefs.spacing, width);
    if share <= 0.0 {
        return UNDER;
    }
    let shape = UNDER + (broken.max(UNDER) - UNDER) * share;
    shape + block(seed, on_the_beds(reefs, point)) * share.min(0.5) * 2.0
}

/// How high the islet nearest `point` stands there, `out` metres from the shore; `UNDER` where there is
/// none.
fn islet(reefs: &Reefs, seed: u64, point: Point, out: f64) -> f64 {
    let (least, most) = reefs.islet_out;
    if !(least..=most).contains(&out) {
        return UNDER;
    }
    let (u, v) = on_the_beds(reefs, point);
    let height = hump(
        seed,
        SALT_ISLET,
        (u, v),
        reefs.islet_apart,
        reefs.islet_share,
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

/// How high the rock off the shore stands at `point`, `out` metres out to sea, in metres over high water:
/// a rib or an islet. Under the sea's bed where there is none.
pub(super) fn rock_off_the_shore(reefs: &Reefs, seed: u64, point: Point, out: f64) -> f64 {
    rib(reefs, seed, point, out).max(islet(reefs, seed, point, out))
}

/// How far inland the cliff's face begins at `point` for a gully between two ribs, in metres; 0 on a rib.
pub(super) fn gully(reefs: &Reefs, seed: u64, point: Point) -> f64 {
    let (line, across, _) = line_of(reefs, seed, point);
    // between a line's middle and the next one's: deepest at the line between them
    let between = smoothstep(0.55, 1.0, (2.0 * across - 1.0).abs());
    let beside = if across < 0.5 { line - 1 } else { line + 1 };
    // one depth for each pair of lines, the same seen from both
    reefs.gully * cell_unit(seed, 3, line.min(beside), SALT_RIB) * between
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

    /// The highest rock and the share of places that stand over high water, `out` metres off a shore.
    fn off(out: f64, seed: u64) -> (f64, f64) {
        let mut highest = f64::MIN;
        let mut dry = 0;
        let count = 200 * 200;
        for row in 0..200 {
            for column in 0..200 {
                let point = Point::new(f64::from(column), f64::from(row));
                let height = rock_off_the_shore(slate(), seed, point, out);
                highest = highest.max(height);
                dry += usize::from(height > 0.0);
            }
        }
        (highest, dry as f64 / f64::from(count))
    }

    #[test]
    fn the_rock_stands_high_and_broken_at_the_foot_and_is_gone_far_out() {
        let reefs = slate();
        for seed in 0..10 {
            let (at_the_foot, near) = (off(1.0, seed), off(20.0, seed));
            assert!(
                at_the_foot.0 > 1.5 && at_the_foot.0 <= reefs.height.1 + reefs.broken + BLOCK_STEP
            );
            // ribs with water between them: neither a shelf nor nothing
            assert!(
                (0.1..0.6).contains(&at_the_foot.1),
                "{seed}: {at_the_foot:?}"
            );
            assert!(near.1 > 0.01 && near.1 < at_the_foot.1, "{seed}: {near:?}");
            let past = reefs.reach.1.max(reefs.islet_out.1) + 1.0;
            assert_eq!(off(past, seed).0, UNDER);
        }
    }

    #[test]
    fn a_gully_is_cut_between_ribs_and_no_deeper_than_the_figures_say() {
        let reefs = slate();
        let deepest = (0..40_000)
            .map(|step| Point::new(f64::from(step % 200), f64::from(step / 200)))
            .map(|point| gully(reefs, 4, point))
            .fold((0.0_f64, 0.0_f64), |(most, sum), depth| {
                (most.max(depth), sum + depth)
            });
        assert!(deepest.0 > 0.5 * reefs.gully && deepest.0 <= reefs.gully);
        assert!(deepest.1 / 40_000.0 < 0.3 * reefs.gully);
    }
}
