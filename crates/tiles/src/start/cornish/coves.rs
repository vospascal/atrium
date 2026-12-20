//! The coves: at each, a stream comes down a steep valley to the head of the cove and a pocket
//! beach lies there between the two shoulders. West Penwith's coves are where "small streams
//! enter the sea through steep sided valleys", their beaches "constrained by high cliffs and hard
//! geology" (`docs/cornwall-coast-figures.md`, sections 5 and 6); the sand is a pocket beach by
//! the height's rule (`layout/height/pocket.rs`), and the valley is the slate coming down to the
//! stream.

use crate::hex::Hex;
use crate::kinds::{rules, Class, Role, TileKind};

use super::super::canvas::Canvas;
use super::super::frame::Frame;
use super::super::line::{along, ease, Winding};
use super::super::noise::{field, Dice};
use super::creek::{SALT_BANKS, WOODED_FROM};
use super::shore::Shore;
use super::stretches::{Cove, Stretches};

const SALT_COVES: u64 = 0x434F_4356;

/// How far a bend of a stream lies from the one before it, and to one side, in tiles.
const BEND_APART: (f64, f64) = (3.0, 6.0);
const BEND_ROOM: f64 = 1.8;
/// Over how many tiles behind the cove's head the stream takes its bends: it comes straight down
/// to the beach.
const STRAIGHT_FOR: f64 = 3.0;
/// How far a stream's course leans along the coast for each tile inland, at most.
const LEAN: f64 = 0.3;
/// How far a cove's stream keeps from the middle of the creek's mouth, in tiles: clear of the
/// creek's bends and its banks.
const CLEAR_OF_CREEK: f64 = 4.0;
/// The share of the cove's width the beach lies along: the land at the sea there.
const BEACH_SHARE: f64 = 0.8;

#[derive(Clone, Debug)]
pub(super) struct Valley {
    cove: Cove,
    pub(super) stream: Vec<Hex>,
}

pub(super) fn plan(frame: &Frame, stretches: &Stretches, shore: &Shore, seed: u64) -> Vec<Valley> {
    let mut dice = Dice::new(seed, SALT_COVES);
    let count = stretches.coves.len();
    stretches
        .coves
        .iter()
        .enumerate()
        .map(|(index, cove)| {
            let from = shore.at(cove.at) - 0.5;
            // inland the streams fan out, away from the creek: each leans further the further
            // along the coast its cove lies, so no two cross and none runs into the creek
            let lean = LEAN * (index as f64 + 0.5) / count as f64;
            let (nearest, furthest) = (stretches.creek + CLEAR_OF_CREEK, frame.extent_y() - 0.5);
            let winding = Winding::draw(&mut dice, from, frame.extent_x(), BEND_APART, |x| {
                BEND_ROOM * ease((x - from - 1.0) / STRAIGHT_FOR)
            });
            Valley {
                cove: *cove,
                stream: along(frame, from, frame.extent_x() + 1.0, |x| {
                    let course = lean * (x - from - STRAIGHT_FOR).max(0.0);
                    (cove.at + course + winding.offset(x)).clamp(nearest, furthest)
                }),
            }
        })
        .collect()
}

/// The valleys' sides: plain slate beside a stream where the slate is raised, so the valley is
/// the slate coming down to the water and not a cleft in a down; a wood beside it here and there on the
/// heath and the farmland.
pub(super) fn paint_valleys(canvas: &mut Canvas, valleys: &[Valley], seed: u64) {
    let frame = *canvas.frame();
    for hex in valleys.iter().flat_map(|valley| &valley.stream) {
        for beside in hex.neighbours() {
            match canvas.kind(beside) {
                Some(TileKind::Slate) => canvas.paint(beside, TileKind::Slate),
                Some(kind)
                    if is_open_ground(kind)
                        && field(seed, SALT_BANKS, 5.0, frame.site(beside)) > WOODED_FROM =>
                {
                    canvas.paint(beside, TileKind::Wood);
                }
                _ => {}
            }
        }
    }
}

/// The streams, where land is, and the beach at each cove's head.
pub(super) fn paint_water(canvas: &mut Canvas, valleys: &[Valley], shore: &Shore) {
    let frame = *canvas.frame();
    for hex in valleys.iter().flat_map(|valley| &valley.stream) {
        if canvas.kind(*hex) != Some(TileKind::Sea) {
            canvas.claim(*hex, TileKind::Stream);
        }
    }
    for hex in frame.hexes() {
        let site = frame.site(hex);
        let at_a_head = valleys
            .iter()
            .any(|valley| (site.y - valley.cove.at).abs() < BEACH_SHARE * valley.cove.half + 0.45);
        let at_the_sea = hex
            .neighbours()
            .into_iter()
            .any(|beside| canvas.kind(beside) == Some(TileKind::Sea));
        // the mainland's shore, not the headland's where it lies beside a cove
        let is_land = canvas.kind(hex) != Some(TileKind::Sea)
            && site.x >= shore.at(site.y)
            && !shore.on_the_headland(site);
        if at_a_head && at_the_sea && is_land && !canvas.is_claimed(hex) {
            canvas.paint(hex, TileKind::Sand);
        }
    }
}

/// Grass, a crop or heath: ground a wood can stand on beside a stream.
fn is_open_ground(kind: TileKind) -> bool {
    matches!(rules(kind).role, Role::Ground(land) if matches!(land.class, Class::Grass | Class::Arable | Class::Rough))
        && kind != TileKind::Slate
        && kind != TileKind::Sand
}
