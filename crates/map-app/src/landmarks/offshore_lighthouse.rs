//! The offshore lighthouse: Pascal's model after the Roter Sand off the Weser's mouth
//! (`docs/sketches/offshore-lighthouse.glb`), made light for the map in Blender (`scripts/optimize-model.py`
//! with `bake stones 31 onto ...`: the scan's photograph baked onto Pascal's own light version of it,
//! `offshore-lighthouse-fast-preview.glb`, 48 600 triangles, the stones round its foot 8000, on a picture of
//! 2048 pixels;
//! `art/map/models/offshore-lighthouse.glb`). It stands out at sea on its stones (Pascal: "this can only be
//! placed offshore so it is standing on top of stones"), which the generator has in the sea's bed too
//! (`atrium_tiles::Mound`), so the water breaks on them.

use super::lamp::{Beacon, Character};
use super::{Casts, Form, Stands};

/// Its top is about 31 m over low water (ingenieur.de, 2025, from the 2019 survey of the tower), and the
/// foot of its tower is at low water; as the model is proportioned 13.4 m across at the foot.
pub const FORM: Form = Form {
    model: include_bytes!("../../../../art/map/models/offshore-lighthouse.glb"),
    height: 31.0,
    width: None,
    sunk: 0.0,
    stands: Stands::OnItsMound,
    shaded: false,
    casts: Casts::Upright,
};

/// Its light. The Roter Sand itself has been dark since 1986 and is a day mark now (Wikipedia, "Roter Sand
/// Lighthouse"); the light that took its place at the Weser's mouth, Alte Weser, is a fixed light of sectors,
/// white, red and green by the bearing it is seen from ("F WRG"), so this one shows that (`lamp::SECTORS`). The
/// lantern's middle is where the model's glass is, by eye from it.
pub const BEACON: Beacon = Beacon {
    lamp_at: 0.84,
    character: Character::Sectors,
    range_miles: 23.0,
};
