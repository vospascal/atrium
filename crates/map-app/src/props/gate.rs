//! A gate: a heavier post to hang it on, one to shut it against, and its leaf between them, shut or swung
//! open. The leaf hangs level on a slope, as a gate does.

use atrium_tiles::Prop;

use super::{post, Part, Scene};

/// The hanging and the shutting post, as times the plain post across, and their height.
const HANGING: f64 = 1.33;
const SHUTTING: f64 = 1.17;
const TALL: f64 = 1.04;
/// From the middle of the hanging post to the leaf's hinge, and from the shutting post to its other end.
const HINGE: f64 = 0.10;
const LATCH: f64 = 0.09;
/// How wide the two leaves are as modelled.
const NARROW: f64 = 1.2;
const WIDE: f64 = 3.2;

pub(super) fn place(prop: &Prop, scene: &mut Scene) {
    let (from, to) = (prop.from(), prop.to());
    let length = (to.0 - from.0).hypot(to.1 - from.1).max(HINGE + LATCH);
    let unit = ((to.0 - from.0) / length, (to.1 - from.1) / length);
    let turn = unit.1.atan2(unit.0);
    post::standing(from, turn, HANGING, TALL, scene);
    post::standing(to, turn, SHUTTING, TALL, scene);
    let leaf = length - HINGE - LATCH;
    let (part, modelled) = if leaf < 2.0 {
        (Part::GateNarrow, NARROW)
    } else {
        (Part::GateWide, WIDE)
    };
    let hinge = (from.0 + unit.0 * HINGE, from.1 + unit.1 * HINGE);
    // an open leaf is swung to one side or the other, not quite square
    let swing = if !prop.open() {
        0.0
    } else if scene.chance(prop.middle(), 7) < 0.5 {
        1.35
    } else {
        -1.35
    };
    let (sin, cos) = (turn + swing).sin_cos();
    let base = scene.ground(from).max(scene.ground(to));
    let tone = scene.tone(prop.middle());
    scene.add(
        part,
        [hinge.0, hinge.1, base],
        [cos * leaf / modelled, sin * leaf / modelled, 0.0],
        [0.0, 0.0, 1.0],
        1.0,
        tone,
    );
}
