//! The shore: where the sea ends, by how far along the coast. It is rugged, set back into each
//! cove, and a narrow headland runs out from it into the sea and forks at its tip (the sketch
//! `docs/sketches/cornwall-headland-wide.png`).

use std::collections::BTreeSet;

use crate::hex::Hex;
use crate::kinds::TileKind;

use super::super::canvas::Canvas;
use super::super::frame::{Frame, Site};
use super::super::line::bump;
use super::super::noise::{field, Dice};
use super::stretches::Stretches;

const SALT_SHORE: u64 = 0x434F_5348;
const SALT_WAVE: u64 = 0x434F_5756;
const SALT_SWING: u64 = 0x434F_5347;

/// How far the shore wanders either way, in tiles, and over how many tiles along the coast.
const WOBBLE: f64 = 1.0;
const WAVELENGTH: f64 = 7.0;
/// The points and bights of the whole coast: how far the shore swings either way, as a share of
/// the coast's length, and over what share of it.
const SWING: f64 = 0.04;
const SWING_OVER: f64 = 0.4;
/// Half the width of the headland at its neck and at its tip, in tiles: a ridge three tiles
/// wide, as the bench's (`slate-headland-tiles`).
const NECK_HALF: f64 = 1.6;
const TIP_HALF: f64 = 1.3;
/// How far from its tip the headland is forked, in tiles, and half the width of the sea between
/// its two points.
const FORK: f64 = 2.0;
const FORK_HALF: f64 = 0.45;
/// How far the headland's tip lies to one side of its neck, in tiles at most.
const HEADLAND_BEND: f64 = 2.5;
/// How much sea is left off the headland's tip, in tiles.
const SEA_OFF_THE_TIP: f64 = 1.5;

#[derive(Clone, Debug)]
pub(super) struct Shore {
    seed: u64,
    /// The x of the shore before it wobbles.
    pub(super) sea: f64,
    /// How long the coast is, in tiles.
    length: f64,
    /// How far the headland runs out from the shore, in tiles, and how far its tip lies to one
    /// side of its neck.
    headland_reach: f64,
    headland_bend: f64,
    stretches: Stretches,
}

impl Shore {
    pub(super) fn draw(frame: &Frame, stretches: &Stretches, seed: u64) -> Shore {
        let mut dice = Dice::new(seed, SALT_SHORE);
        let sea = (0.24 * f64::from(frame.columns())).max(6.0) + dice.between(-0.3, 0.7);
        Shore {
            seed,
            sea,
            length: frame.extent_y(),
            // 150 to 270 m: Pentire's Rumps run 400 m out, Gurnard's Head 300 m
            headland_reach: dice.between(5.0, 9.0).min(sea - SEA_OFF_THE_TIP - WOBBLE),
            headland_bend: dice.between(-HEADLAND_BEND, HEADLAND_BEND),
            stretches: stretches.clone(),
        }
    }

    /// The x of the shore at `y`, the headland left out.
    pub(super) fn at(&self, y: f64) -> f64 {
        let wave = field(self.seed, SALT_WAVE, WAVELENGTH, Site::new(0.0, y)) * 2.0 - 1.0;
        let swing = field(
            self.seed,
            SALT_SWING,
            SWING_OVER * self.length,
            Site::new(0.0, y),
        ) * 2.0
            - 1.0;
        let coves: f64 = self
            .stretches
            .coves
            .iter()
            .map(|cove| cove.depth * bump((y - cove.at) / cove.half))
            .sum();
        self.sea + WOBBLE * wave + SWING * self.length * swing + coves
    }

    /// Whether a site is on the headland.
    pub(super) fn on_the_headland(&self, site: Site) -> bool {
        let neck = self.at(self.stretches.headland);
        let tip = neck - self.headland_reach;
        let out = ((neck - site.x) / self.headland_reach).clamp(0.0, 1.0);
        // it bends to its tip, more the further out
        let across = (site.y - self.stretches.headland - self.headland_bend * out * out).abs();
        site.x >= tip
            && site.x < neck + 1.0
            && across < NECK_HALF + (TIP_HALF - NECK_HALF) * out
            && !(site.x < tip + FORK && across < FORK_HALF)
    }

    /// Whether a site is land: behind the shore or on the headland.
    pub(super) fn is_land(&self, site: Site) -> bool {
        site.x >= self.at(site.y) || self.on_the_headland(site)
    }

    /// The sea, over whatever was laid where it is.
    pub(super) fn paint(&self, canvas: &mut Canvas) {
        let frame = *canvas.frame();
        for hex in frame.hexes() {
            if !self.is_land(frame.site(hex)) {
                canvas.paint(hex, TileKind::Sea);
            }
        }
    }
}

/// Sea that the land closes off from the open sea is land: on a small map the water between the
/// two points of the headland's fork can be one tile that touches no other. It becomes raised
/// slate, as the headland round it.
pub(super) fn close_pools(canvas: &mut Canvas) {
    let frame = *canvas.frame();
    let mut left: BTreeSet<Hex> = frame
        .hexes()
        .into_iter()
        .filter(|hex| canvas.kind(*hex) == Some(TileKind::Sea))
        .collect();
    let mut waters: Vec<Vec<Hex>> = Vec::new();
    while let Some(first) = left.pop_first() {
        let mut water = vec![first];
        let mut next = 0;
        while next < water.len() {
            for beside in water[next].neighbours() {
                if left.remove(&beside) {
                    water.push(beside);
                }
            }
            next += 1;
        }
        waters.push(water);
    }
    waters.sort_by_key(|water| std::cmp::Reverse(water.len()));
    for hex in waters.into_iter().skip(1).flatten() {
        canvas.paint_raised_if(hex, TileKind::Slate, true);
    }
}
