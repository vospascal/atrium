//! The haven: a river's valley through the downs to the sea, as the Cuckmere's between Seaford
//! Head and the Seven Sisters. Its floor is level and low; a tidal creek winds over it from the
//! mouth through a salt marsh, and above the tide's reach a stream through meadows, which goes
//! on over the farmland to the map's rim.
//!
//! The sea beside grass or a crop is a sea dike (`meet.rs`), and no dike stands in a haven:
//! whatever the sea touches there is marsh (`paint_salt`).

use crate::hex::Hex;
use crate::kinds::{rules, Class, Role, TileKind};

use super::super::canvas::Canvas;
use super::super::frame::{Frame, Site};
use super::super::line::{along, ease, Winding};
use super::super::noise::{field, Dice};
use super::downs::Downs;
use super::shore::Shore;
use super::stretches::Stretches;

const SALT_HAVEN: u64 = 0x4348_4856;
const SALT_FLOOR: u64 = 0x4348_464C;
const SALT_COURSE: u64 = 0x4348_4355;

/// How far a bend's knot lies from the one before it, in tiles: the Cuckmere's meanders are 150
/// to 250 m from one bend to the next (Ordnance Survey), a tile is 29 m.
const KNOT_APART: (f64, f64) = (3.0, 5.0);
/// How far the creek and the stream keep from the valley's side, in tiles; where a bend still
/// comes near it the floor is as wide as the bend needs (`BESIDE_THE_WATER`).
const FROM_THE_SIDE: f64 = 1.0;
/// How far the stream wanders over the farmland either way, in tiles.
const OVER_THE_FARMLAND: f64 = 1.2;
/// How far a bend of the creek lies to one side of the valley's middle, in tiles at most: 60 m,
/// with its bends 90 to 150 m apart.
const MOST_BEND: f64 = 2.0;
/// How far to each side of the creek and the stream the floor lies at the least, in tiles, so
/// that no down stands in the water.
const BESIDE_THE_WATER: f64 = 1.6;
/// The valley's own course: how far its middle swings to either side behind the mouth, as a
/// share of the coast's length (at most `COURSE_MOST` tiles), and over how many tiles. The
/// Cuckmere's valley turns through a quarter of a circle in its last 2 km.
const COURSE: f64 = 0.07;
const COURSE_MOST: f64 = 5.0;
const COURSE_OVER: f64 = 16.0;
/// Over how many tiles from the shore the valley takes its course: at the mouth it is where the
/// coast's stretches say.
const COURSE_FROM: f64 = 5.0;
/// The share of the downs' width the tide reaches up the valley.
const TIDE_REACHES: (f64, f64) = (0.4, 0.55);

#[derive(Clone, Debug)]
pub(super) struct Haven {
    seed: u64,
    centre: f64,
    half: f64,
    /// How far the valley's middle swings, in tiles, and the x of the shore at its mouth.
    course: f64,
    shore: f64,
    /// The bends of the creek and the stream about the valley's middle, from the sea to the rim.
    winding: Winding,
    /// The x where the tide's reach ends.
    tide_end: f64,
    /// The downs the valley runs through: where they end, the floor does.
    downs: Downs,
    pub(super) creek: Vec<Hex>,
    pub(super) stream: Vec<Hex>,
}

impl Haven {
    pub(super) fn draw(
        frame: &Frame,
        stretches: &Stretches,
        shore: &Shore,
        downs: &Downs,
        seed: u64,
    ) -> Haven {
        let mut dice = Dice::new(seed, SALT_HAVEN);
        let (centre, half) = (stretches.haven, stretches.haven_half);
        let mouth = shore.at(centre) - 1.5;
        let downs_end = downs.end(centre);
        let tide_end = shore.at(centre)
            + (downs_end - shore.at(centre)) * dice.between(TIDE_REACHES.0, TIDE_REACHES.1);
        let winding = Winding::draw(&mut dice, mouth, frame.extent_x(), KNOT_APART, |x| {
            if x < downs_end {
                (half - FROM_THE_SIDE).clamp(0.3, MOST_BEND)
            } else {
                OVER_THE_FARMLAND
            }
        });
        let mut haven = Haven {
            seed,
            centre,
            half,
            course: (COURSE * frame.extent_y()).min(COURSE_MOST),
            shore: shore.at(centre),
            winding,
            tide_end,
            downs: downs.clone(),
            creek: Vec::new(),
            stream: Vec::new(),
        };
        // one chain from the sea to the rim: the creek as far as the tide reaches, the stream
        // from there on
        let mut water = along(frame, mouth, frame.extent_x() + 1.0, |x| haven.line(x));
        let tide_ends = water
            .iter()
            .position(|hex| frame.site(*hex).x >= tide_end)
            .unwrap_or(water.len());
        haven.stream = water.split_off(tide_ends);
        haven.creek = water;
        haven
    }

    /// The y of the valley's middle at `x`.
    fn middle(&self, x: f64) -> f64 {
        let swing = field(self.seed, SALT_COURSE, COURSE_OVER, Site::new(x, 0.0)) * 2.0 - 1.0;
        self.centre + self.course * swing * ease((x - self.shore) / COURSE_FROM)
    }

    /// The y of the creek and the stream at `x`.
    fn line(&self, x: f64) -> f64 {
        self.middle(x) + self.winding.offset(x)
    }

    /// Whether a site is on the valley's floor between the downs.
    fn on_the_floor(&self, site: Site) -> bool {
        let wide = 0.8 + 0.5 * field(self.seed, SALT_FLOOR, 6.0, Site::new(site.x, 0.0));
        site.x < self.downs.end(site.y) + 1.5
            && ((site.y - self.middle(site.x)).abs() < self.half * wide
                || (site.y - self.line(site.x)).abs() < BESIDE_THE_WATER)
    }

    /// The floor: salt marsh as far as the tide reaches, meadow above it.
    pub(super) fn paint_floor(&self, canvas: &mut Canvas) {
        let frame = *canvas.frame();
        for hex in frame.hexes() {
            let site = frame.site(hex);
            if self.on_the_floor(site) {
                canvas.paint(
                    hex,
                    if site.x < self.tide_end + 1.0 {
                        TileKind::Marsh
                    } else {
                        TileKind::Meadow
                    },
                );
            }
        }
    }

    /// The creek and the stream, and meadow on the farmland beside the stream.
    pub(super) fn paint_water(&self, canvas: &mut Canvas) {
        for hex in &self.creek {
            canvas.claim(*hex, TileKind::Sea);
        }
        for hex in &self.stream {
            canvas.claim(*hex, TileKind::Stream);
        }
        for hex in &self.stream {
            for neighbour in hex.neighbours() {
                let farmed = canvas.kind(neighbour).is_some_and(is_farmed);
                if farmed && !canvas.is_claimed(neighbour) {
                    canvas.paint(neighbour, TileKind::Meadow);
                }
            }
        }
    }
}

/// Whatever grass or crop the sea touches is marsh: salt reaches it, and no sea dike stands on
/// this coast.
pub(super) fn paint_salt(canvas: &mut Canvas) {
    let frame = *canvas.frame();
    let salted: Vec<Hex> = frame
        .hexes()
        .into_iter()
        .filter(|hex| canvas.kind(*hex).is_some_and(is_farmed))
        .filter(|hex| {
            hex.neighbours()
                .into_iter()
                .any(|neighbour| canvas.kind(neighbour) == Some(TileKind::Sea))
        })
        .collect();
    for hex in salted {
        canvas.paint(hex, TileKind::Marsh);
    }
}

fn is_farmed(kind: TileKind) -> bool {
    matches!(rules(kind).role, Role::Ground(land) if matches!(land.class, Class::Grass | Class::Arable))
}
