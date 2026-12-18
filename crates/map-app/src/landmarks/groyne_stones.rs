//! Ten metres of a groyne of stones (strekdam): the heap of boulders on its crest (Pascal, 2026-12-18, of the stones
//! painted flat on the bed: "Looks like paving", "Should be 3D"). Made in Blender by a script
//! (`scripts/groyne-stones.py`, `art/map/models/groyne-stones.glb`): 44 boulders of 1.0 to 2.0 m over a crest 4 m
//! across, thinning out to its sides so the heap's outline is ragged, rough spheres pushed out of shape, flat
//! shaded, 1760 triangles, in pale and dark grey, beige and brown, darker where the sea wets them and green with
//! weed up to a height each, some all over, as in Pascal's photographs of groynes of rubble; a picture of 128 by 64
//! whose columns are a tone with a reach of weed and whose rows are heights, so the weed's edge is a line along a
//! boulder and not its faces' sawtooth. The generator raises the crest to just under high water all along
//! (`atrium_tiles`, `GROYNE_TOP`) and places one every `GROYNE_SECTION_METRES` on it (`Landmark::bed`), so the
//! boulders' tops stand out of the sheet of the sea at every tide; what is under the sheet is hidden, and the dam's
//! sides lower down are painted on the bed (`water.wgsl`, `groyne_stones`).

use super::{Casts, Form, Stands};

/// The model is in metres, its crest at 0: the boulders reach 1.24 m over it and 0.78 m under it, down the top of
/// the sides. Each stands on the bed under it, as a groyne of poles does (`groyne_poles.rs`). Not shaded: the heap
/// shades itself.
pub const FORM: Form = Form {
    model: include_bytes!("../../../../art/map/models/groyne-stones.glb"),
    height: 1.24,
    width: None,
    sunk: 0.78,
    stands: Stands::AlongTheGround,
    shaded: false,
    // its stones are the bed's, which the ground's light shades
    casts: Casts::Nothing,
};

#[cfg(test)]
mod tests {
    use atrium_tiles::{LandmarkKind, GROYNE_SECTION_METRES};

    use super::super::model;
    use super::FORM;

    #[test]
    fn it_is_a_stretch_as_long_as_the_generator_places_them_apart_in_metres_its_crest_at_its_foot()
    {
        let (least, most) = model(LandmarkKind::GroyneStones).bounds();
        let long = f64::from(most[0] - least[0]);
        // the boulders at its ends lie over them by up to half their width, into the next stretch's
        assert!(
            long > GROYNE_SECTION_METRES && long < GROYNE_SECTION_METRES + 2.0,
            "{long}"
        );
        // as tall as its form says, so it is drawn at its own size with its crest on the generator's
        assert!((f64::from(most[1]) - FORM.height).abs() < 0.01);
        assert!((f64::from(least[1]) + FORM.sunk).abs() < 0.01);
    }
}
