//! The shore: where the sea ends, by how far along the coast. It wobbles gently, is set back
//! into a bay between two points, and a little at the haven's mouth.

use crate::kinds::TileKind;

use super::super::canvas::Canvas;
use super::super::frame::{Frame, Site};
use super::super::line::bump;
use super::super::noise::{field, Dice};
use super::stretches::Stretches;

const SALT_SHORE: u64 = 0x4348_5348;
const SALT_WAVE: u64 = 0x4348_5756;
const SALT_SWING: u64 = 0x4348_5347;

/// How far the shore wanders either way, in tiles, and over how many tiles along the coast.
const WOBBLE: f64 = 0.8;
const WAVELENGTH: f64 = 11.0;
/// The points and bights of the whole coast: how far the shore swings either way, as a share of
/// the coast's length, and over what share of it. On a coast of 1.8 km, 70 m over 700 m.
const SWING: f64 = 0.04;
const SWING_OVER: f64 = 0.4;
/// How far the shore is set back at the haven's mouth, in tiles, over 1.8 times its floor.
const HAVEN_BIGHT: f64 = 0.8;
const HAVEN_REACH: f64 = 1.8;

#[derive(Clone, Copy, Debug)]
pub(super) struct Shore {
    seed: u64,
    /// The x of the shore before it wobbles.
    pub(super) sea: f64,
    /// How far the bay is set back into the land at its head, in tiles.
    pub(super) bay_depth: f64,
    /// How long the coast is, in tiles.
    length: f64,
    stretches: Stretches,
}

impl Shore {
    pub(super) fn draw(frame: &Frame, stretches: &Stretches, seed: u64) -> Shore {
        let mut dice = Dice::new(seed, SALT_SHORE);
        Shore {
            seed,
            sea: (0.17 * f64::from(frame.columns())).max(3.5) + dice.between(-0.3, 0.7),
            bay_depth: dice.between(2.0, 3.0),
            length: frame.extent_y(),
            stretches: *stretches,
        }
    }

    /// The x of the shore at `y`.
    pub(super) fn at(&self, y: f64) -> f64 {
        let stretches = &self.stretches;
        let wave = field(self.seed, SALT_WAVE, WAVELENGTH, Site::new(0.0, y)) * 2.0 - 1.0;
        let swing = field(
            self.seed,
            SALT_SWING,
            SWING_OVER * self.length,
            Site::new(0.0, y),
        ) * 2.0
            - 1.0;
        self.sea
            + WOBBLE * wave
            + SWING * self.length * swing
            + self.bay_depth * bump((y - stretches.bay) / stretches.bay_half)
            + HAVEN_BIGHT * bump((y - stretches.haven) / (HAVEN_REACH * stretches.haven_half))
    }

    /// The sea, over whatever was laid where it is.
    pub(super) fn paint(&self, canvas: &mut Canvas) {
        let frame = *canvas.frame();
        for hex in frame.hexes() {
            let site = frame.site(hex);
            if site.x < self.at(site.y) {
                canvas.paint(hex, TileKind::Sea);
            }
        }
    }
}
