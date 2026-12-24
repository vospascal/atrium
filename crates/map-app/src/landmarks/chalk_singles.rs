//! A few lone blocks of chalk under a cliff behind a sand beach (`scripts/wall-rocks.py`,
//! `art/map/models/chalk-singles.glb`): four of 0.6 to 2 m lying far apart, sunk into the sand. The model's cliff
//! side is its `-x` (`atrium_tiles`, `layout/height/wall_rocks.rs`). A fall with its fan is `chalk_blocks.rs`.

use super::{Casts, Form, Stands};

pub const FORM: Form = Form {
    model: include_bytes!("../../../../art/map/models/chalk-singles.glb"),
    height: 0.74,
    width: None,
    sunk: 0.40,
    stands: Stands::AlongTheGround,
    shaded: false,
    casts: Casts::EachPiece,
};
