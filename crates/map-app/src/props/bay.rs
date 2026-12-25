//! A bay of rails or of wire from one post to the next, following the ground's slope between them while
//! what stands on it stays upright.

use atrium_tiles::Prop;

use super::{Part, Scene};

pub(super) fn place(part: Part, prop: &Prop, scene: &mut Scene) {
    let (from, to) = (prop.from(), prop.to());
    let low = scene.ground(from);
    let tone = scene.tone(prop.middle());
    scene.add(
        part,
        [from.0, from.1, low],
        [to.0 - from.0, to.1 - from.1, scene.ground(to) - low],
        [0.0, 0.0, 1.0],
        1.0,
        tone,
    );
}
