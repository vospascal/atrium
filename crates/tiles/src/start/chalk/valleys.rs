//! The dry valleys: strips of plain chalk one tile wide through the raised band, which the
//! height cuts into the down and the cliff cuts off hanging (`layout/valleys.rs`). One runs down
//! to the head of the bay; the others lie 300 to 440 m apart along the cliff, as the Seven
//! Sisters' bottoms do (seven crests over the 3 km from Cuckmere Haven to Birling Gap), each
//! with a bend of its own, and about half of them head in the down and do not run through it.

use crate::hex::Hex;
use crate::kinds::TileKind;

use super::super::canvas::Canvas;
use super::super::frame::Frame;
use super::super::line::{along, ease};
use super::super::noise::Dice;
use super::downs::Downs;
use super::shore::Shore;
use super::stretches::Stretches;

const SALT_VALLEYS: u64 = 0x4348_564C;

/// How far apart two valleys lie along the coast, in tiles.
const APART: (f64, f64) = (10.0, 15.0);
/// How far a valley stays from the haven's floor and from the slipped stretch, in tiles.
const CLEAR: f64 = 3.0;
/// How far a valley's head lies to one side of its mouth, in tiles at most.
const BEND: f64 = 1.6;
/// The share of the raised band a valley that heads in the down reaches into.
const HEADS_AT: (f64, f64) = (0.5, 0.8);

#[derive(Clone, Debug)]
pub(super) struct Valley {
    pub(super) tiles: Vec<Hex>,
}

/// The valleys, the bay's first.
pub(super) fn plan(
    frame: &Frame,
    stretches: &Stretches,
    shore: &Shore,
    downs: &Downs,
    seed: u64,
) -> Vec<Valley> {
    let mut dice = Dice::new(seed, SALT_VALLEYS);
    let mut mouths = vec![(stretches.bay, true)];
    // along the long cliff both ways from the bay, and on the head beyond the haven
    let cliff = (
        stretches.haven + stretches.haven_half + CLEAR,
        stretches.slip_start - CLEAR,
    );
    for way in [-1.0, 1.0] {
        let mut y = stretches.bay + way * dice.between(APART.0, APART.1);
        while y > cliff.0 && y < cliff.1 {
            mouths.push((y, dice.flip()));
            y += way * dice.between(APART.0, APART.1);
        }
    }
    let mut y = stretches.haven - stretches.haven_half - CLEAR - dice.between(0.0, APART.0);
    while y > 1.5 {
        mouths.push((y, dice.flip()));
        y -= dice.between(APART.0, APART.1);
    }
    mouths
        .into_iter()
        .map(|(mouth, through)| {
            let rings = downs.rings(mouth);
            let reach = if through {
                rings + 1.5
            } else {
                (rings * dice.between(HEADS_AT.0, HEADS_AT.1)).max(2.0)
            };
            let bend = dice.between(-BEND, BEND);
            let from = shore.at(mouth) - 1.0;
            Valley {
                tiles: along(frame, from, from + 1.0 + reach, |x| {
                    mouth + bend * ease((x - from - 1.0) / reach)
                }),
            }
        })
        .collect()
}

/// Plain chalk along each valley, where chalk stands.
pub(super) fn paint(canvas: &mut Canvas, valleys: &[Valley]) {
    for hex in valleys.iter().flat_map(|valley| &valley.tiles) {
        if canvas.kind(*hex) == Some(TileKind::Chalk) {
            canvas.paint(*hex, TileKind::Chalk);
        }
    }
}
