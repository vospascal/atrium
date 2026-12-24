//! A heap of boulders of slate under a cliff behind a sand beach (`scripts/wall-rocks.py`,
//! `art/map/models/slate-boulders.glb`): six angular blocks of 1 to 3 m with their edges worn round, half sunk into
//! the sand. The model's cliff side is its `-x`, its `+x` pointing out over the sand (`atrium_tiles`,
//! `layout/height/wall_rocks.rs`).

use super::{Casts, Form, Stands};

pub const FORM: Form = Form {
    model: include_bytes!("../../../../art/map/models/slate-boulders.glb"),
    height: 1.56,
    width: None,
    sunk: 0.39,
    stands: Stands::AlongTheGround,
    shaded: false,
    casts: Casts::EachPiece,
};
