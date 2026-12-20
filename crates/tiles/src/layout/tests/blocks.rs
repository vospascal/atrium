//! The blocks that lie at the foot of a chalk cliff, a heap about every 50 m under a face of 70 m
//! (`layout/height/blocks.rs`, `kinds::Blocks`): every one is at a chalk shore of the sea under a face that stands,
//! they lie unevenly, and a map without chalk at the sea has none.

use super::cliffs::{from_a_shore, shores, BAY, HEADLAND, PLATEAU, RIDGE};
use super::*;
use crate::landmark::{Landmark, LandmarkKind};

/// The longest a heap's place is from the shore of the chalk it lies at, in metres: the widest foot, a bay's, less
/// the least a heap lies seaward of where the face begins; or the most it lies seaward of it.
const WITHIN: f64 = 12.0;

/// How low the ground inland of a heap's face may be at the most, in metres: the figure `kinds::Blocks` says, read
/// here from the ground itself, which has the face's top somewhere within the walk.
const LEAST_TOP: f64 = 10.0;

/// A straight coast of `rows` rows of the plateau, raised chalk behind plain chalk, the sea to the east.
fn long_coast(rows: usize) -> String {
    let row = PLATEAU.lines().next().expect("a row");
    (0..rows)
        .map(|index| format!("{}{row}\n", if index % 2 == 1 { " " } else { "" }))
        .collect()
}

fn chalk_blocks(layout: &Layout) -> Vec<Landmark> {
    layout
        .surface
        .landmarks(&layout.relief().samples)
        .into_iter()
        .filter(|landmark| landmark.kind() == LandmarkKind::ChalkBlocks)
        .collect()
}

fn laid(text: &str, kind: TileKind, seed: u64) -> Layout {
    Layout::new(
        &TileMap::parse(&super::cliffs::of(text, kind)).unwrap(),
        seed,
    )
}

/// The way out to sea a heap's model points.
fn out(heap: &Landmark) -> Point {
    Point::new(heap.turn().cos(), heap.turn().sin())
}

fn place(heap: &Landmark) -> Point {
    Point::new(heap.east(), heap.north())
}

/// The gaps between the heaps of a coast that runs north and south, in metres.
fn gaps(heaps: &[Landmark]) -> Vec<f64> {
    let mut norths: Vec<f64> = heaps.iter().map(Landmark::north).collect();
    norths.sort_by(f64::total_cmp);
    norths.windows(2).map(|pair| pair[1] - pair[0]).collect()
}

#[test]
fn every_heap_lies_within_reach_of_a_chalk_shore_of_the_sea_on_the_ground_or_the_bed_under_it() {
    let mut counted = 0;
    for (text, kind) in [
        (long_coast(30), TileKind::Chalk),
        (HEADLAND.to_string(), TileKind::Chalk),
        (BAY.to_string(), TileKind::Chalk),
    ] {
        for seed in 1..=3 {
            let layout = laid(&text, kind, seed);
            let heaps = chalk_blocks(&layout);
            for heap in &heaps {
                let from = from_a_shore(&layout, kind, place(heap));
                assert!(
                    from <= WITHIN + 1e-6,
                    "seed {seed}: {from} m from the shore"
                );
                let bed = heap.bed().expect("a heap stands on the bed under it");
                let height = layout.surface.height(place(heap)).expect("on the map");
                // the relief's grid is sampled every metre, the surface is not
                assert!(
                    (bed.level - height).abs() < 0.1,
                    "{} against {height}",
                    bed.level
                );
            }
            counted += heaps.len();
        }
    }
    assert!(counted > 20, "{counted}");
}

#[test]
fn none_lies_where_the_ground_inland_of_it_never_stands_as_high_as_the_figures_say() {
    for (text, seed) in [
        (long_coast(30), 1),
        (HEADLAND.to_string(), 2),
        (BAY.to_string(), 3),
    ] {
        let layout = laid(&text, TileKind::Chalk, seed);
        for heap in chalk_blocks(&layout) {
            // walking inland from it, the ground comes up to the face's top and over it
            let highest = (0..120)
                .filter_map(|step| {
                    layout
                        .surface
                        .height(place(&heap) - out(&heap) * f64::from(step))
                })
                .fold(f64::MIN, f64::max);
            assert!(
                highest >= LEAST_TOP,
                "{highest} m behind a heap at {:?}",
                place(&heap)
            );
        }
    }
}

#[test]
fn heaps_lie_with_their_cliff_side_to_the_face_and_out_to_sea_on_a_straight_coast() {
    let layout = laid(&long_coast(30), TileKind::Chalk, 1);
    let heaps = chalk_blocks(&layout);
    assert!(heaps.len() > 10, "{}", heaps.len());
    for heap in &heaps {
        let (inland, seaward) = (
            layout.surface.height(place(heap) - out(heap) * 30.0),
            layout.surface.height(place(heap) + out(heap) * 30.0),
        );
        let (Some(inland), Some(seaward)) = (inland, seaward) else {
            continue;
        };
        assert!(
            inland > seaward + 5.0,
            "{inland} m inland, {seaward} m seaward"
        );
    }
}

#[test]
fn they_lie_unevenly_along_a_coast_and_as_many_as_a_face_of_that_height_sheds() {
    let layout = laid(&long_coast(34), TileKind::Chalk, 1);
    let heaps = chalk_blocks(&layout);
    let shore: f64 = shores(&layout, TileKind::Chalk)
        .iter()
        .map(|chain| {
            chain
                .line
                .windows(2)
                .map(|pair| pair[0].distance(pair[1]))
                .sum::<f64>()
        })
        .sum();
    let gaps = gaps(&heaps);
    assert!(gaps.len() > 8, "{} heaps", heaps.len());
    let (least, most) = gaps.iter().fold((f64::MAX, 0.0_f64), |(least, most), gap| {
        (least.min(*gap), most.max(*gap))
    });
    assert!(most > 2.0 * least, "gaps from {least} to {most}");
    // the ground rises to its highest, a hundred metres, along the east: one about every 35 to 50 m of shore there,
    // and fewer where it is lower; so between one in 20 m and one in 100 m over the whole
    let per_metre = heaps.len() as f64 / shore;
    assert!(
        (1.0 / 100.0..1.0 / 20.0).contains(&per_metre),
        "{} in {shore} m",
        heaps.len()
    );
}

#[test]
fn a_map_with_no_chalk_at_the_sea_has_none() {
    for seed in 1..=2 {
        for text in [HEADLAND, BAY, RIDGE] {
            // slate has cliffs but no blocks; and the same coast of pasture and sand has no cliff
            for kind in [TileKind::Slate, TileKind::Pasture, TileKind::Sand] {
                let layout = laid(text, kind, seed);
                assert!(chalk_blocks(&layout).is_empty(), "{kind:?} seed {seed}");
            }
        }
    }
    // the start maps, which have no chalk
    for started in crate::fixtures::started_layouts() {
        assert!(
            chalk_blocks(&started.layout).is_empty(),
            "{}x{}",
            started.columns,
            started.rows
        );
    }
    // chalk with no sea at it
    let inland = "ch+ ch+ ch+\n ch+ ch+ ch+\nch+ ch+ ch+\n";
    assert!(chalk_blocks(&Layout::new(&TileMap::parse(inland).unwrap(), 1)).is_empty());
}
