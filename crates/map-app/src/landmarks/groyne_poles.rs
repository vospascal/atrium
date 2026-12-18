//! Ten metres of a groyne of wooden poles (paalhoofd), as the Zeeland coast has them (Pascal, 2026-12-18, with
//! photographs): two rows of poles set touching, 1.6 m apart, each a little taller or shorter and leaning a little,
//! grey weathered wood, dark and wet at the foot. Made in Blender by a script (`scripts/groyne-poles.py`,
//! `art/map/models/groyne-poles.glb`) out of 90 copies of a light copy of Pascal's timber post, about 4500
//! triangles and a picture of 512 by 256: the post's own colour weathered half way to grey, and beside it the same
//! dark with the sea for each pole's foot.
//! The generator places one every `GROYNE_SECTION_METRES` along a groyne, its foot on the beach or the sea's bed
//! there (`Landmark::bed`), so a groyne's poles go down into the sea with the bed and the high water covers them
//! out where it is deep.

use super::{Casts, Form, Stands};

/// The model is in metres, along x as the stretch runs: 2.39 m long its longest pole, the poles 20 to 25 cm across.
/// Each pole stands on the bed under it, which the generator says falls along the stretch (`Bed::rise`): standing at
/// one level a stretch's poles went down in steps of ten metres. They stand 0.4 m into the sand, so no foot shows on
/// a pole's own width of a slope, and 1.4 to 2.0 m out of it. Not shaded: they are thin.
pub const FORM: Form = Form {
    model: include_bytes!("../../../../art/map/models/groyne-poles.glb"),
    height: 1.99,
    width: None,
    sunk: 0.4,
    stands: Stands::AlongTheGround,
    shaded: false,
    // a stretch of poles casts none of its own yet: its poles are not one shape (map-app README, "Landmarks")
    casts: Casts::Nothing,
};

#[cfg(test)]
mod tests {
    use atrium_tiles::{LandmarkKind, GROYNE_SECTION_METRES};

    use super::super::model;

    #[test]
    fn it_is_a_stretch_as_long_as_the_generator_places_them_apart_and_two_rows_wide() {
        let (least, most) = model(LandmarkKind::GroynePoles).bounds();
        let long = f64::from(most[0] - least[0]);
        let wide = f64::from(most[2] - least[2]);
        assert!((long - GROYNE_SECTION_METRES).abs() < 0.1, "{long}");
        assert!(wide > 1.6 && wide < 2.2, "{wide}");
    }
}
