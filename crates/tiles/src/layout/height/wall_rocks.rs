//! What has come off a wall behind a beach (`back_wall.rs`) and lies on the sand under it, as landmarks: under
//! chalk a fall with its fan of small pieces in one place, lone blocks in another and a bay with nothing; under
//! slate heaps of boulders with bare sand between. Pure: a function of the seed and of the walls.

use crate::landmark::LandmarkKind;
use crate::point::Point;
use crate::random::cell_unit;

/// How long a stretch of wall one choice is made for, in metres. By eye.
const STRETCH: f64 = 27.0;
/// Of the stretches under chalk, how many have a fall, and how many lone blocks; the rest are bare.
const FALLS: f64 = 0.3;
const SINGLES: f64 = 0.4;
/// Of the stretches under slate, how many have a heap.
const HEAPS: f64 = 0.55;
/// How far either way a rock is turned from square to the wall, in radians.
const TURNED: f64 = 0.4;
/// How far out from the wall the middle of each lies, in metres: about half its model's depth, so the whole of it
/// is before the face.
const FALL_OUT: f64 = 4.0;
const SINGLES_OUT: f64 = 3.0;
const HEAP_OUT: f64 = 4.0;

const SALT_PICK: u64 = 0x776f_636b_0001;
const SALT_PLACE: u64 = 0x776f_636b_0002;
const SALT_TURN: u64 = 0x776f_636b_0003;

/// One stretch of wall from end to end.
#[derive(Debug, Clone)]
pub(super) struct Run {
    pub(super) points: Vec<Point>,
    /// Whether walking along the points the rock is on the left.
    pub(super) rock_on_the_left: bool,
    /// Whether the rock is one that sheds blocks (chalk) and not one that breaks into boulders (slate).
    pub(super) sheds_blocks: bool,
}

/// Something lying under a wall: what, where its middle is (a model is drawn round its middle), and the way out
/// from the wall over the sand.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Fallen {
    pub(super) kind: LandmarkKind,
    pub(super) at: Point,
    pub(super) out: Point,
}

/// What lies under `run` for `seed`.
pub(super) fn under(seed: u64, run: &Run) -> Vec<Fallen> {
    // a run is told apart from the others by where it starts
    let start = run.points[0];
    let key = (start.x.round() as i64)
        .wrapping_mul(1_000_003)
        .wrapping_add(start.y.round() as i64);
    let length: f64 = run.points.windows(2).map(|p| p[0].distance(p[1])).sum();
    let mut fallen = Vec::new();
    for stretch in 0..=(length / STRETCH) as i64 {
        let unit = |salt| cell_unit(seed, stretch, key, salt);
        let kind = match (run.sheds_blocks, unit(SALT_PICK)) {
            (true, pick) if pick < FALLS => LandmarkKind::ChalkBlocks,
            (true, pick) if pick < FALLS + SINGLES => LandmarkKind::ChalkSingles,
            (false, pick) if pick < HEAPS => LandmarkKind::SlateBoulders,
            _ => continue,
        };
        let mut left = (stretch as f64 + 0.2 + 0.6 * unit(SALT_PLACE)) * STRETCH;
        for pair in run.points.windows(2) {
            let step = pair[0].distance(pair[1]);
            if left > step || step <= 0.0 {
                left -= step;
                continue;
            }
            let way = (pair[1] - pair[0]) * (1.0 / step);
            let to_the_sand = if run.rock_on_the_left {
                Point::new(way.y, -way.x)
            } else {
                Point::new(-way.y, way.x)
            };
            let turn = to_the_sand.y.atan2(to_the_sand.x) + (unit(SALT_TURN) - 0.5) * 2.0 * TURNED;
            let reach = match kind {
                LandmarkKind::ChalkBlocks => FALL_OUT,
                LandmarkKind::ChalkSingles => SINGLES_OUT,
                _ => HEAP_OUT,
            };
            fallen.push(Fallen {
                kind,
                at: pair[0] + way * left + to_the_sand * reach,
                out: Point::new(turn.cos(), turn.sin()),
            });
            break;
        }
    }
    fallen
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(sheds_blocks: bool) -> Run {
        Run {
            points: (0..=1000)
                .map(|step| Point::new(f64::from(step) * 3.0, 0.0))
                .collect(),
            rock_on_the_left: true,
            sheds_blocks,
        }
    }

    #[test]
    fn under_chalk_are_falls_lone_blocks_and_bare_bays_and_under_slate_heaps() {
        let chalk = under(5, &run(true));
        let of = |kind| chalk.iter().filter(|fallen| fallen.kind == kind).count();
        let stretches = 112;
        assert!(of(LandmarkKind::ChalkBlocks) > 20);
        assert!(of(LandmarkKind::ChalkSingles) > 25);
        assert!(chalk.len() < stretches * 85 / 100, "{}", chalk.len());
        let slate = under(5, &run(false));
        assert!(slate
            .iter()
            .all(|fallen| fallen.kind == LandmarkKind::SlateBoulders));
        assert!(slate.len() > 40 && slate.len() < stretches * 70 / 100);
        // walking east with the rock on the left, the sand is to the south
        assert!(slate.iter().all(|fallen| fallen.out.y < -0.9));
    }
}
