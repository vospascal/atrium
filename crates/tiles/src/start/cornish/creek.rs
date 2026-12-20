//! The creek: a ria, the sea in a drowned valley, as the Helford River (the sketch
//! `docs/sketches/cornwall-tidal-creek-wide.png`). It winds in from the coast between banks of
//! low oak wood, narrowing to its head, where a marsh lies and a stream comes in; sheltered from
//! the open sea, its bed is mud the tide uncovers.
//!
//! The sea beside grass or a crop is a sea dike (`meet.rs`), and no dike stands on a creek:
//! whatever of them the sea touches is wood (`wood_the_banks`).

use crate::hex::Hex;
use crate::kinds::{rules, Class, Role, TileKind};

use super::super::canvas::Canvas;
use super::super::frame::{Frame, Site};
use super::super::line::{along, ease, Winding};
use super::super::noise::{field, Dice};
use super::shore::Shore;
use super::stretches::Stretches;

const SALT_CREEK: u64 = 0x434F_4352;
pub(super) const SALT_BANKS: u64 = 0x434F_424B;

/// Half the creek's width at its mouth and at its head, in tiles: 80 m and 40 m. The Helford's
/// side creeks (Frenchman's, Port Navas) are 50 to 150 m wide.
const MOUTH_HALF: f64 = 1.4;
const HEAD_HALF: f64 = 0.7;
/// How far a bend lies from the one before it and to one side, in tiles.
const BEND_APART: (f64, f64) = (5.0, 8.0);
const BEND_ROOM: f64 = 2.5;
/// The share of the land's width the creek reaches inland.
const REACHES: (f64, f64) = (0.5, 0.62);
/// How wide the wood on each bank is, in tiles, and how far from the shore it begins: at the
/// mouth the slate's cliff stands.
const WOOD_WIDE: (f64, f64) = (1.2, 2.4);
const WOOD_FROM: f64 = 1.5;
/// A stream's bank is wood where the banks' noise is over this, meadow where it is not.
pub(super) const WOODED_FROM: f64 = 0.5;
/// The marsh at the head: how far before and past the head it lies, and half its width.
const MARSH: (f64, f64) = (1.0, 3.0);
const MARSH_HALF: f64 = 1.7;

#[derive(Clone, Debug)]
pub(super) struct Creek {
    seed: u64,
    centre: f64,
    /// The x of the shore at the mouth, and of the creek's head.
    mouth: f64,
    head: f64,
    winding: Winding,
    pub(super) stream: Vec<Hex>,
}

impl Creek {
    pub(super) fn draw(frame: &Frame, stretches: &Stretches, shore: &Shore, seed: u64) -> Creek {
        let mut dice = Dice::new(seed, SALT_CREEK);
        let centre = stretches.creek;
        let mouth = shore.at(centre);
        let head = mouth + (frame.extent_x() - mouth) * dice.between(REACHES.0, REACHES.1);
        // the bends keep the creek on the map: no further to one side than its middle is from
        // the map's end
        let room = BEND_ROOM.min(centre - MOUTH_HALF).max(0.3);
        let winding = Winding::draw(&mut dice, mouth - 1.0, frame.extent_x(), BEND_APART, |x| {
            room * ease((x - mouth) / 3.0)
        });
        let mut creek = Creek {
            seed,
            centre,
            mouth,
            head,
            winding,
            stream: Vec::new(),
        };
        creek.stream = along(frame, head - 0.3, frame.extent_x() + 1.0, |x| creek.line(x));
        creek
    }

    fn line(&self, x: f64) -> f64 {
        self.centre + self.winding.offset(x)
    }

    /// How far a site is from the creek's water across it, in tiles: negative in it.
    fn distance_to_the_water(&self, site: Site) -> f64 {
        let along = ((site.x - self.mouth) / (self.head - self.mouth)).clamp(0.0, 1.0);
        (site.y - self.line(site.x)).abs() - (MOUTH_HALF + (HEAD_HALF - MOUTH_HALF) * along)
    }

    /// The wood on the banks and the marsh at the head.
    pub(super) fn paint_valley(&self, canvas: &mut Canvas) {
        let frame = *canvas.frame();
        for hex in frame.hexes() {
            let site = frame.site(hex);
            if site.x < self.mouth + WOOD_FROM || site.x > self.head + MARSH.1 + 1.0 {
                continue;
            }
            let distance_to_the_water = self.distance_to_the_water(site);
            let banks = field(self.seed, SALT_BANKS, 5.0, site);
            let at_the_head =
                site.x > self.head - MARSH.0 && (site.y - self.line(site.x)).abs() < MARSH_HALF;
            if at_the_head {
                canvas.paint(hex, TileKind::Marsh);
            } else if distance_to_the_water < WOOD_WIDE.0 + (WOOD_WIDE.1 - WOOD_WIDE.0) * banks {
                // the wood climbs the valley's side: hills a tile and more from the water
                canvas.paint_raised_if(
                    hex,
                    TileKind::Wood,
                    distance_to_the_water > 1.2 && banks > 0.5,
                );
            }
        }
    }

    /// The creek's water, the stream at its head, and a wood beside the stream on open ground.
    pub(super) fn paint_water(&self, canvas: &mut Canvas) {
        let frame = *canvas.frame();
        for hex in frame.hexes() {
            let site = frame.site(hex);
            if site.x < self.head
                && site.x >= self.mouth - 1.0
                && self.distance_to_the_water(site) < 0.0
            {
                canvas.claim(hex, TileKind::Sea);
            }
        }
        for hex in &self.stream {
            if canvas.kind(*hex) != Some(TileKind::Sea) {
                canvas.claim(*hex, TileKind::Stream);
            }
        }
        for hex in &self.stream {
            for beside in hex.neighbours() {
                let wooded = field(self.seed, SALT_BANKS, 5.0, frame.site(beside)) > WOODED_FROM;
                if canvas.kind(beside).is_some_and(is_farmed) && !canvas.is_claimed(beside) {
                    canvas.paint(
                        beside,
                        if wooded {
                            TileKind::Wood
                        } else {
                            TileKind::Meadow
                        },
                    );
                }
            }
        }
    }
}

/// Whatever grass or crop the sea touches is wood: the creek's banks are wooded to the water,
/// and no sea dike stands on this coast.
pub(super) fn wood_the_banks(canvas: &mut Canvas) {
    let frame = *canvas.frame();
    let touched: Vec<Hex> = frame
        .hexes()
        .into_iter()
        .filter(|hex| canvas.kind(*hex).is_some_and(is_farmed))
        .filter(|hex| {
            hex.neighbours()
                .into_iter()
                .any(|beside| canvas.kind(beside) == Some(TileKind::Sea))
        })
        .collect();
    for hex in touched {
        canvas.paint(hex, TileKind::Wood);
    }
}

fn is_farmed(kind: TileKind) -> bool {
    matches!(rules(kind).role, Role::Ground(land) if matches!(land.class, Class::Grass | Class::Arable))
}
