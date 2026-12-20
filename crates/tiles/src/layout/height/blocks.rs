//! Fallen blocks: where the debris of the cliff's falls lies at its foot (`LandmarkKind::ChalkBlocks`).
//!
//! Chalk falls in blocks, and the sea takes shingle-sized debris within days and sand within months, but boulders
//! stay "commonly for many years": some 30 boulder arcs lie along 1,500 m south of St Margaret's under cliffs of 70
//! to 100 m, one about every 50 m, and a fall from such a cliff can run out more than four times the cliff's
//! height (GCR28, `docs/chalk-coast-figures.md` section 7). So along a sea shore of a kind with blocks
//! (`kinds::Blocks`) a heap lies about every `spacing` metres under a face `face` metres high, and the lower the
//! face the fewer, in proportion: a bluff of 16 m has one in 220 m.
//!
//! Where they lie is a hash of the world and not a pitch. The shore is cut into cells `CELL` metres long, each with
//! its own number from the seed (`cell_unit`): it holds a heap if that number is under the share of cells that
//! should, `CELL` over the spacing there, and the heap lies at another number's place in the cell. So heaps come
//! two together, then none for a long way, as a fall's debris does. A heap lies with its cliff side to the face,
//! turned up to `Blocks::turn` either way, its middle `Blocks::seaward` out from where the face begins (on the foot,
//! or on the sea's bed where the shore has none); the sea covers what is under water at each tide by itself.
//!
//! None lies where the shore is no cliff: the face's height is read from the ground itself, walking inland from the
//! shore to where the ground stops climbing steeply, and the heap is left out if the ground 10 m on from there
//! stands under `Blocks::inland` (the mouth of a valley, or the end of a cliff where it comes down to other land).
//!
//! This is pure: the ground is given as a function, so the rule needs no map to be tested.

use crate::kinds::Blocks;
use crate::point::Point;
use crate::random::cell_unit;

/// How long a cell along the shore is, in metres: a fifth of the spacing the figures give, so a heap's place is
/// free along the shore to within a few metres and neighbouring cells can both hold one.
const CELL: f64 = 10.0;

/// How long a model of a heap is along its way out from the cliff, in metres (`art/map/models/chalk-blocks.glb`,
/// 8 m): the bed under it is read as far out as that from its middle.
pub(super) const HEAP_LENGTH: f64 = 8.0;

/// How steep the ground is on a face at least, and no steeper than at its top, in metres up for each metre across:
/// the walk inland knows it is on the face when the ground climbs more than the first, and past its top when it
/// climbs no more than the second (the face is 75 degrees, a down's ring about 1 in 2.5, the brow between).
const ON_THE_FACE: f64 = 2.0;
const PAST_THE_TOP: f64 = 1.0;

/// How far inland from the shore the walk looks for the top of the face at the most, and in steps of how many
/// metres: the ground is a field sampled every metre.
const WALK_FAR: f64 = 150.0;
const WALK_STEP: f64 = 1.0;

/// How far on from the face's top the ground is read to know the shore is a cliff, in metres.
const INLAND_OF_THE_TOP: f64 = 10.0;

/// What tells the numbers of one cell apart.
const SALT_HEAP: u64 = 0xB10C_0001;
const SALT_PLACE: u64 = 0xB10C_0002;
const SALT_SEAWARD: u64 = 0xB10C_0003;
const SALT_TURN: u64 = 0xB10C_0004;

/// The sea's shore along a ground with blocks: a line of points, the width of the foot at each (`foot.rs`), and
/// which side of the line the land is on.
#[derive(Debug)]
pub(super) struct Shore {
    points: Vec<Point>,
    widths: Vec<f64>,
    land_on_the_left: bool,
    figures: Blocks,
}

/// A heap: where its middle lies and which way its model's `+x`, out from the cliff, points, counter-clockwise from
/// east, in radians.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Heap {
    pub(super) at: Point,
    pub(super) turn: f64,
}

/// The face's top, read from the ground walking inland.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Top {
    /// How high the top stands, in metres over high water.
    height: f64,
    /// How high the ground stands `INLAND_OF_THE_TOP` metres on.
    inland: f64,
}

impl Shore {
    /// The shore of `points` (at least two, in the order the sea is on the right or the left of) with the foot's
    /// width at each; `land_on_the_left` when walking along them the land is on the left.
    pub(super) fn new(
        points: Vec<Point>,
        widths: Vec<f64>,
        land_on_the_left: bool,
        figures: Blocks,
    ) -> Shore {
        debug_assert!(points.len() >= 2 && points.len() == widths.len());
        Shore {
            points,
            widths,
            land_on_the_left,
            figures,
        }
    }

    /// The heaps along the shore for `seed`, on the ground `ground` gives the height of.
    pub(super) fn heaps(&self, seed: u64, ground: &dyn Fn(Point) -> Option<f64>) -> Vec<Heap> {
        let mut lengths = vec![0.0];
        for pair in self.points.windows(2) {
            lengths.push(lengths[lengths.len() - 1] + pair[0].distance(pair[1]));
        }
        let total = lengths[lengths.len() - 1];
        // a shore is told apart from the others by where it starts
        let key = (self.points[0].x.round() as i64)
            .wrapping_mul(1_000_003)
            .wrapping_add(self.points[0].y.round() as i64);
        let mut heaps = Vec::new();
        for cell in 0..=((total / CELL) as i64) {
            let along = (cell as f64 + cell_unit(seed, cell, key, SALT_PLACE)) * CELL;
            if along >= total {
                continue;
            }
            let index = lengths
                .partition_point(|reached| *reached < along)
                .clamp(1, self.points.len() - 1);
            let (from, to) = (lengths[index - 1], lengths[index]);
            let share = if to > from {
                (along - from) / (to - from)
            } else {
                0.0
            };
            let (start, end) = (self.points[index - 1], self.points[index]);
            let shore = start + (end - start) * share;
            let foot =
                self.widths[index - 1] + (self.widths[index] - self.widths[index - 1]) * share;
            let direction = (end - start) * (1.0 / start.distance(end).max(1e-9));
            let landward = if self.land_on_the_left {
                Point::new(-direction.y, direction.x)
            } else {
                Point::new(direction.y, -direction.x)
            };
            let Some(top) = top_of_the_face(&|distance| ground(shore + landward * distance)) else {
                continue;
            };
            if top.inland < self.figures.inland
                || cell_unit(seed, cell, key, SALT_HEAP)
                    >= share_of_cells(&self.figures, top.height)
            {
                continue;
            }
            let (least, most) = self.figures.seaward;
            let seaward = least + (most - least) * cell_unit(seed, cell, key, SALT_SEAWARD);
            let jitter = (2.0 * cell_unit(seed, cell, key, SALT_TURN) - 1.0) * self.figures.turn;
            heaps.push(Heap {
                at: shore + landward * (foot - seaward),
                turn: (-landward.y).atan2(-landward.x) + jitter,
            });
        }
        heaps
    }
}

/// The share of cells along a shore that hold a heap under a face `height` metres high: the cell's length over the
/// mean spacing there, which is the figures' spacing for their face's height and grows as the face is lower.
fn share_of_cells(figures: &Blocks, height: f64) -> f64 {
    if height <= 0.0 {
        return 0.0;
    }
    (CELL * height / (figures.spacing * figures.face)).min(1.0)
}

/// The top of the face, walking inland from the shore over the ground `ground` gives the height of `distance`
/// metres from the shore: where, after the ground has climbed steeply, it climbs no more than a down does. `None`
/// where the ground is not known or has no face along the way.
fn top_of_the_face(ground: &dyn Fn(f64) -> Option<f64>) -> Option<Top> {
    let mut on_the_face = false;
    let mut distance = 0.0;
    while distance < WALK_FAR {
        let (here, next) = (ground(distance)?, ground(distance + WALK_STEP)?);
        let slope = (next - here) / WALK_STEP;
        if slope > ON_THE_FACE {
            on_the_face = true;
        } else if on_the_face && slope <= PAST_THE_TOP {
            return Some(Top {
                height: here,
                inland: ground(distance + INLAND_OF_THE_TOP)?,
            });
        }
        distance += WALK_STEP;
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    const FIGURES: Blocks = Blocks {
        spacing: 50.0,
        face: 70.0,
        inland: 10.0,
        seaward: (3.0, 7.0),
        turn: 25.0 * std::f64::consts::PI / 180.0,
    };

    /// A straight shore along the x axis from 0 to `length`, the sea to the south and the land to the north,
    /// with a foot of 4 m at 1 in 10 and a face at 75 degrees up to `top`, flat behind it.
    fn straight(length: f64) -> Shore {
        Shore::new(
            vec![Point::new(0.0, 0.0), Point::new(length, 0.0)],
            vec![4.0, 4.0],
            true,
            FIGURES,
        )
    }

    fn cliff(top: f64) -> impl Fn(Point) -> Option<f64> {
        move |point| {
            Some(if point.y < 0.0 {
                point.y / 60.0
            } else if point.y <= 4.0 {
                0.1 * point.y
            } else {
                (0.4 + 3.732 * (point.y - 4.0)).min(top)
            })
        }
    }

    #[test]
    fn a_face_s_top_is_where_the_ground_has_climbed_and_stops_climbing_steeply() {
        let top = top_of_the_face(&|distance| {
            Some(if distance <= 4.0 {
                0.1 * distance
            } else {
                (0.4 + 3.732 * (distance - 4.0)).min(70.0)
            })
        })
        .expect("a cliff has a top");
        assert!((top.height - 70.0).abs() < 4.0, "{top:?}");
        assert!((top.inland - 70.0).abs() < 1e-9, "{top:?}");
        // a shore the ground only slopes up from has no face
        assert_eq!(top_of_the_face(&|distance| Some(0.1 * distance)), None);
        // nor one the ground is not known behind
        assert_eq!(top_of_the_face(&|_| None), None);
    }

    #[test]
    fn the_mean_spacing_is_the_figures_under_their_face_and_grows_as_the_face_is_lower() {
        let spacing = |height: f64| CELL / share_of_cells(&FIGURES, height);
        assert!((spacing(70.0) - 50.0).abs() < 1e-9);
        assert!((spacing(35.0) - 100.0).abs() < 1e-9);
        assert!(spacing(100.0) < spacing(70.0));
        assert_eq!(share_of_cells(&FIGURES, 0.0), 0.0);
        // never more than one a cell, however high
        assert_eq!(share_of_cells(&FIGURES, 10_000.0), 1.0);
    }

    #[test]
    fn along_1500_m_of_a_70_m_cliff_there_are_20_to_40_heaps_and_no_two_gaps_alike() {
        let mut counts = Vec::new();
        for seed in 1..=8 {
            let heaps = straight(1500.0).heaps(seed, &cliff(70.0));
            counts.push(heaps.len());
            let mut places: Vec<f64> = heaps.iter().map(|heap| heap.at.x).collect();
            places.sort_by(f64::total_cmp);
            let gaps: Vec<f64> = places.windows(2).map(|pair| pair[1] - pair[0]).collect();
            let (least, most) = gaps.iter().fold((f64::MAX, 0.0_f64), |(least, most), gap| {
                (least.min(*gap), most.max(*gap))
            });
            assert!(
                most > 2.0 * least,
                "seed {seed}: gaps from {least} to {most}"
            );
        }
        assert!(
            counts.iter().all(|count| (20..=40).contains(count)),
            "{counts:?}"
        );
    }

    #[test]
    fn a_heap_lies_with_its_cliff_side_to_the_face_its_middle_3_to_7_m_out_from_where_it_begins() {
        let heaps = straight(1500.0).heaps(1, &cliff(70.0));
        assert!(!heaps.is_empty());
        for heap in heaps {
            // the face begins 4 m up the shore from the sea, to the north
            let out = 4.0 - heap.at.y;
            assert!((3.0..=7.0).contains(&out), "{out} m out");
            // its +x points out to sea, to the south (-pi/2), 25 degrees either way at the most
            let off = (heap.turn + std::f64::consts::FRAC_PI_2).abs();
            assert!(off <= FIGURES.turn + 1e-9, "{off}");
        }
    }

    #[test]
    fn none_lies_where_the_ground_inland_of_the_face_stands_under_the_figures_or_has_no_face() {
        // a low bluff's top is 8 m: the ground behind it is under 10 m
        assert!(straight(1500.0).heaps(1, &cliff(8.0)).is_empty());
        // a face that is cut across by a valley half way along
        let valley = |point: Point| {
            let height = cliff(70.0)(point)?;
            Some(if (500.0..1000.0).contains(&point.x) {
                height.min(6.0)
            } else {
                height
            })
        };
        let heaps = straight(1500.0).heaps(1, &valley);
        assert!(!heaps.is_empty());
        assert!(heaps
            .iter()
            .all(|heap| !(500.0..1000.0).contains(&heap.at.x)));
        // no ground known
        assert!(straight(1500.0).heaps(1, &|_| None).is_empty());
    }

    #[test]
    fn the_same_shore_and_seed_give_the_same_heaps_and_another_seed_others() {
        let shore = straight(600.0);
        let one = shore.heaps(3, &cliff(70.0));
        assert_eq!(one, shore.heaps(3, &cliff(70.0)));
        assert_ne!(one, shore.heaps(4, &cliff(70.0)));
    }

    #[test]
    fn land_on_the_right_is_the_same_shore_walked_the_other_way() {
        // the same line walked east to west with the land still to the north: it is on the right
        let back = Shore::new(
            vec![Point::new(1500.0, 0.0), Point::new(0.0, 0.0)],
            vec![4.0, 4.0],
            false,
            FIGURES,
        );
        let heaps = back.heaps(1, &cliff(70.0));
        assert!(heaps.len() > 20);
        assert!(heaps.iter().all(|heap| (-3.01..=1.01).contains(&heap.at.y)));
    }
}
