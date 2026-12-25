//! A bridge: deck modules from bank to bank, as many as its length asks, a board on a sill at each end, and
//! under it its supports: piles under a plank over a ditch, and posts with two handrails on either side of
//! one over wider water. The deck's top is at the banks' ground, so the path runs onto it without a step.
//! What goes down into the water is hidden by the water's surface, which is drawn as ground.

use atrium_tiles::{Prop, PropKind};

use super::{Part, Scene};

/// How long a deck module is, and how wide as modelled.
const MODULE: f64 = 1.2;
const DECK_WIDE: f64 = 1.2;
/// How far the end board reaches out onto the bank from where the deck begins.
const END: f64 = 0.30;
/// The deck's top over the ground of the bank: enough to lie on it, too little to see as a step.
const OVER_BANK: f64 = 0.02;
/// The most from one support to the next.
const SPAN: f64 = 2.4;
/// A pile stands in from the bank this far.
const PILE_IN: f64 = 0.25;
/// A handrail's post and a pile stand this far out from the deck's edge.
const POST_OUT: f64 = 0.06;
const PILE_OUT: f64 = 0.10;

pub(super) fn place(prop: &Prop, scene: &mut Scene) {
    let (from, to) = (prop.from(), prop.to());
    let length = (to.0 - from.0).hypot(to.1 - from.1);
    if length <= 0.0 {
        return;
    }
    let unit = ((to.0 - from.0) / length, (to.1 - from.1) / length);
    let low = scene.ground(from) + OVER_BANK;
    let slope = (scene.ground(to) + OVER_BANK - low) / length;
    // a point `along` metres from the first bank and `aside` to the left of the way over, at the deck's top
    let deck = |along: f64, aside: f64| {
        [
            from.0 + unit.0 * along - unit.1 * aside,
            from.1 + unit.1 * along + unit.0 * aside,
            low + slope * along,
        ]
    };
    let level = [0.0, 0.0, 1.0];
    let wide = prop.width() / DECK_WIDE;

    let modules = (length / MODULE).round().max(1.0);
    let stretch = length / (modules * MODULE);
    for number in 0..modules as usize {
        let start = number as f64 * MODULE * stretch;
        let tone = scene.tone((from.0 + unit.0 * start, from.1 + unit.1 * start));
        let along = [unit.0 * stretch, unit.1 * stretch, slope * stretch];
        scene.add(Part::BridgeDeck, deck(start, 0.0), along, level, wide, tone);
    }
    for (at, way) in [(-END, 1.0), (length + END, -1.0)] {
        let along = [unit.0 * way, unit.1 * way, slope * way];
        let tone = scene.tone((from.0 + unit.0 * at, from.1 + unit.1 * at));
        scene.add(Part::BridgeEnd, deck(at, 0.0), along, level, wide, tone);
    }

    let handrails = prop.kind() == PropKind::Bridge;
    let (first, last, out, part) = if handrails {
        (0.0, length, POST_OUT, Part::BridgePost)
    } else {
        let inset = PILE_IN.min(length / 4.0);
        (inset, length - inset, PILE_OUT, Part::BridgePile)
    };
    let spans = ((last - first) / SPAN).ceil().max(1.0);
    let step = (last - first) / spans;
    for side in [-1.0, 1.0] {
        let aside = side * (prop.width() / 2.0 + out);
        for number in 0..=spans as usize {
            let along = first + number as f64 * step;
            let foot = deck(along, aside);
            let tone = scene.tone((foot[0], foot[1]));
            scene.add(part, foot, [unit.0, unit.1, 0.0], level, 1.0, tone);
            if handrails && number < spans as usize {
                let next = [unit.0 * step, unit.1 * step, slope * step];
                scene.add(Part::HandrailBay, foot, next, level, 1.0, tone);
            }
        }
    }
}
