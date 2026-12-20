//! One fall's debris at the foot of a chalk cliff, some years old (`scripts/chalk-blocks.py`,
//! `art/map/models/chalk-blocks.glb`): 18 angular blocks of 0.5 to 3 m, broken slabs of chalk with their corners
//! out of square, two to four knocked off and a few lumps standing out of their faces, flat shaded, lying tilted and
//! some sunk into the ground, in a fan 12 m across and 8 m out from the cliff, the big ones at its outer edge and
//! the small ones near the cliff, 532 triangles. Their tops are white, their lowest part dark green weed with
//! yellow-green algae for half a metre over it, and the side over that the chalk (`docs/coast-look-references.md`,
//! "Fallen blocks and fans"); the picture's rows are heights, so the weed's edge is a level line along a block. The model's cliff side is its `-x`: the generator turns it so its `+x` points out
//! to sea, up to 25 degrees either way, and puts it on the foot or the sea's bed (`atrium_tiles`,
//! `layout/height/blocks.rs`; `Landmark::bed`), so the sea covers what is under water at each tide by itself, as it
//! does a groyne's stones.

use super::{Casts, Form, Stands};

/// The model is in metres, the ground at 0: the blocks reach 1.40 m over it and 0.40 m under it, the most a block
/// sinks. Each point stands on the bed under it as a groyne's stones do (`groyne_stones.rs`), so the heap follows the
/// foot's slope. Not shaded: the blocks shade themselves.
pub const FORM: Form = Form {
    model: include_bytes!("../../../../art/map/models/chalk-blocks.glb"),
    height: 1.40,
    width: None,
    sunk: 0.40,
    stands: Stands::AlongTheGround,
    shaded: false,
    // each block an upright cylinder as high as it stands and as wide as it is round its middle: the heap is a set of
    // separate blocks, and an ellipsoid of the whole fan would shade the ground between them
    casts: Casts::EachPiece,
};

#[cfg(test)]
mod tests {
    use atrium_tiles::LandmarkKind;

    use super::super::{model, pieces};
    use super::FORM;

    #[test]
    fn it_is_a_fan_8_m_out_and_12_m_across_as_high_as_its_form_says_and_a_block_apiece() {
        let (least, most) = model(LandmarkKind::ChalkBlocks).bounds();
        // the generator reads the bed out to 8 m from the heap's middle (`blocks::HEAP_LENGTH`)
        let out = f64::from(most[0] - least[0]);
        let across = f64::from(most[2] - least[2]);
        assert!((7.5..8.5).contains(&out), "{out}");
        assert!((11.0..13.0).contains(&across), "{across}");
        // as tall as its form says, so it is drawn at its own size, 1 m of model for a metre on the map
        assert!(
            (f64::from(most[1]) - FORM.height).abs() < 0.01,
            "{}",
            most[1]
        );
        assert!(
            (f64::from(least[1]) + FORM.sunk).abs() < 0.01,
            "{}",
            least[1]
        );
        let triangles = model(LandmarkKind::ChalkBlocks).triangles.len();
        assert!(triangles < 1500, "{triangles}");
        let blocks = pieces(LandmarkKind::ChalkBlocks).len();
        assert!((14..=20).contains(&blocks), "{blocks}");
    }
}
