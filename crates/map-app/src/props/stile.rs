//! A stile: two low rails and a step each side, between two posts that the generator places as posts.

use atrium_tiles::{Prop, STILE_METRES};

use super::{Part, Scene};

pub(super) fn place(prop: &Prop, scene: &mut Scene) {
    let (from, to) = (prop.from(), prop.to());
    let low = scene.ground(from);
    let tone = scene.tone(prop.middle());
    let along = |part: f64| part / STILE_METRES;
    scene.add(
        Part::Stile,
        [from.0, from.1, low],
        [
            along(to.0 - from.0),
            along(to.1 - from.1),
            along(scene.ground(to) - low),
        ],
        [0.0, 0.0, 1.0],
        1.0,
        tone,
    );
}
