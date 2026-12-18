//! The lighthouse: Pascal's model of the Eierland lighthouse on Texel (`docs/sketches/eierland-lighthouse.glb`),
//! made light for the map: its colours painted flat and baked in Blender onto Pascal's own light version of it
//! (`docs/sketches/eierland-lighthouse-fast-preview.glb`, 24 000 triangles; `scripts/optimize-model.py` with
//! `bake paint 34.7 onto ...`, a picture of 2048; `art/map/models/eierland-lighthouse.glb`).

use super::lamp::{Beacon, Character};
use super::{Casts, Form, Stands};

/// The tower is 34.7 m high (Wikipedia, "Eierland Lighthouse"), so as the model is proportioned about
/// 8 m across. It stands on its foundation 0.5 m into the dune, its foot at the lowest of the ground
/// round it (by eye: deep enough for a dune's slope under a tower 8 m across).
pub const FORM: Form = Form {
    model: include_bytes!("../../../../art/map/models/eierland-lighthouse.glb"),
    height: 34.7,
    width: None,
    sunk: 0.5,
    stands: Stands::OnTheGround,
    shaded: false,
    casts: Casts::Upright,
};

/// Its light: "Fl(2) W 10s", a group of two white flashes every ten seconds, seen 29 nautical miles (Wikipedia,
/// "Eierland Lighthouse"): two beams going round once in ten seconds. How far apart the two are (a second and a
/// half between the flashes of a group) is by eye, as the lists give only the group; the lantern's middle is
/// where the model's glass is, by eye from it.
pub const BEACON: Beacon = Beacon {
    lamp_at: 0.86,
    character: Character::Turning {
        beams: 2,
        apart: std::f64::consts::TAU * 1.5 / 10.0,
        period: 10.0,
    },
    range_miles: 29.0,
};

/// How far the concrete round the lighthouse's foot reaches past its wall, in metres. A lighthouse on land
/// stands on a footing of concrete with grass round it (Pascal); the width by eye.
pub const FOOTING: f64 = 1.5;

/// How far round the lighthouse's foot its dune is grown with grass, in metres: all of it within the first,
/// thinning out to none at the second. The lighthouse stands on a dune grown over with grass, not on bare
/// sand (Pascal: "normally it's standing not on direct sand but more of a dune with grass and things");
/// the distances by eye, halved from 30 and 45 (Pascal: "make it like 50% of what is there now").
pub const GRASS: (f64, f64) = (15.0, 22.5);

/// How much of the ground `distance` metres from the lighthouse's foot is grown with grass: all of it within
/// `GRASS.0`, none from `GRASS.1`, and less and less between.
pub fn grass_share(distance: f64) -> f64 {
    1.0 - ((distance - GRASS.0) / (GRASS.1 - GRASS.0)).clamp(0.0, 1.0)
}

/// Whether a sample `distance` metres from the lighthouse's foot grows tufts of grass, for a sample whose
/// own number of chance is `chance` (0 to 1): as many of the samples as `grass_share` says, so the edge of
/// the tufts is ragged and not a circle.
pub fn grassed(distance: f64, chance: f64) -> bool {
    chance < grass_share(distance)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_grass_is_whole_near_the_foot_and_thins_out_to_none() {
        assert!(grassed(0.0, 0.99) && grassed(GRASS.0, 0.99));
        assert_eq!((grass_share(0.0), grass_share(GRASS.1 + 1.0)), (1.0, 0.0));
        assert!(!grassed(GRASS.1, 0.99) && !grassed(GRASS.1 + 10.0, 0.99));
        let middle = (GRASS.0 + GRASS.1) / 2.0;
        let share = (0..1000)
            .filter(|step| grassed(middle, f64::from(*step) / 1000.0))
            .count();
        assert!((450..550).contains(&share), "{share}");
    }
}
