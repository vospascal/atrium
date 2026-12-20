//! The ditches of a polder: every third line of tiles along its axis, wherever
//! the land is free. A ditch stops where another rule has laid something (the
//! foreland, the canal, the lake and its ring, the orchard, a lane), and a
//! stretch of fewer than three tiles is not a ditch and is left as the field it
//! was. A ditch also keeps one tile from a wiel: a water line links to an adjacent
//! pond, so a ditch beside the wiel would grow a stub into it. Lines three apart
//! never touch each other, so no ditch tile has more than two ditch neighbours of its own line.

use std::collections::BTreeMap;

use crate::hex::Hex;
use crate::kinds::{rules, Role, TileKind};

use super::super::canvas::Canvas;
use super::belts::Belts;
use super::polder::Polder;
use super::river::River;

/// The fewest tiles of a ditch.
const MIN_TILES: usize = 3;

pub(super) fn paint(
    canvas: &mut Canvas,
    polders: &[Polder; 2],
    belts: &Belts,
    river: &River,
    wiels: &[Hex],
) {
    let frame = *canvas.frame();
    for polder in polders {
        // The free tiles of each line of the polder, by how far along they are.
        let mut lines: BTreeMap<i32, BTreeMap<i32, Hex>> = BTreeMap::new();
        for hex in frame.hexes() {
            let on_line = polder.is_ditch_line(hex);
            let field = canvas
                .kind(hex)
                .is_some_and(|kind| matches!(rules(kind).role, Role::Ground(_)));
            let by_a_wiel = wiels.iter().any(|wiel| wiel.distance(hex) <= 1);
            if on_line
                && field
                && !by_a_wiel
                && !canvas.is_claimed(hex)
                && polder.contains(frame.site(hex), belts, river)
            {
                lines
                    .entry(polder.axis.index(hex))
                    .or_default()
                    .insert(polder.axis.along(hex), hex);
            }
        }
        for run in lines.values().flat_map(runs) {
            if run.len() >= MIN_TILES {
                for hex in run {
                    canvas.paint(hex, TileKind::Ditch);
                }
            }
        }
    }
}

/// The unbroken runs of a line's free tiles, by how far along they are.
fn runs(line: &BTreeMap<i32, Hex>) -> Vec<Vec<Hex>> {
    let mut runs: Vec<Vec<Hex>> = Vec::new();
    let mut previous: Option<i32> = None;
    for (along, hex) in line {
        match (previous, runs.last_mut()) {
            (Some(before), Some(run)) if before + 1 == *along => run.push(*hex),
            _ => runs.push(vec![*hex]),
        }
        previous = Some(*along);
    }
    runs
}
