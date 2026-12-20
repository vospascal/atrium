//! The places inside a landscape, each laid where the seed puts it: the peat
//! lake with its ring of hay land (the large polder), the orchard and the lane
//! of willows (either polder), the wiel (a pond right behind a river dike), and in
//! the sand country the duck decoy, a bog and a sand drift. The order they are
//! tried in is the seed's, and one that finds no room in a hundred tries is left
//! out, so on a small map it is a different few that are missing. The orchard shrinks
//! before it gives up: seven tiles, and where they do not fit three that touch.
//!
//! A place is found by trying sites at random inside its landscape and keeping
//! the first where it is clear of everything laid before it (the dikes, the canal,
//! the stream and the other places) and of the river's bank. The lane and the wiel
//! also lie in grass, as the polder's parcels have it (`polder::field_at`): a
//! person would not plant willows through a bulb field or dig a pond in one, and a
//! wiel never touches a line of water, which would run into it.

use std::collections::BTreeSet;

use crate::hex::Hex;
use crate::kinds::{rules, Class, Role, TileKind};

use super::super::axis::Axis;
use super::super::canvas::Canvas;
use super::super::frame::{Frame, Side, Site};
use super::super::noise::{field, Dice};
use super::belts::Belts;
use super::dikes::{Dikes, SETBACK};
use super::polder::{self, Polder};
use super::river::River;
use super::sand_country::MEADOW_STRIP;

const SALT_PLACES: u64 = 0x504C4143;
const SALT_HEIGHT: u64 = 0x50484754;

/// How many sites a place tries before it is left out.
const TRIES: usize = 100;
/// The bare tile spacing kept between a place and what is laid before it, in tile units.
const GAP: f64 = 0.8;
/// How wide a stream keeps the places off it, in tile units: less than nothing, because
/// the carr and meadow beside it are only painted where no place is.
pub(super) const STREAM_KEEP: f64 = -0.5;
/// How far from the bank the land behind a dike begins, in tile units.
const BEHIND_DIKE: f64 = SETBACK + 1.0;

/// The peat lake and its ring: the two sizes it is tried at, `(lake, ring)` radii in tile units.
/// Tiles lie at 1, 1.73, 2, 2.65 and 3 from a centre tile, and a tile is in when it is nearer
/// than the radius: both lakes are the seven tiles within 1, the larger ring the 24 tiles out to
/// 2.65 and the smaller the twelve out to 2. The smaller ring was 2.0, which left out the six
/// tiles at exactly 2: its hay was six tiles that did not touch, each drawn as its own field.
const LAKE_SIZES: [(f64, f64); 2] = [(1.7, 2.7), (1.2, 2.1)];
/// The orchard: a flower of seven tiles, and where that fits in neither polder three tiles that
/// touch each other. The radius of the disc each keeps clear, in tile units.
const ORCHARD_FLOWER_RADIUS: f64 = 1.5;
const ORCHARD_TRIANGLE_RADIUS: f64 = 0.6;
const BOG_RADIUS: f64 = 2.0;
const DRIFT_RADIUS: f64 = 1.6;
const DECOY_WOOD_RADIUS: f64 = 2.6;
const LANE_LENGTHS: (usize, usize) = (5, 8);

#[derive(Clone, Debug)]
pub(super) enum Place {
    /// A lake of hexes within `lake` of `centre`, and hay land within `ring`.
    PeatLake {
        centre: Hex,
        lake: f64,
        ring: f64,
    },
    Orchard {
        tiles: Vec<Hex>,
    },
    /// A straight line of willows along an axis.
    Lane {
        tiles: Vec<Hex>,
    },
    /// A pond right behind a river dike, on the land side.
    Wiel {
        hex: Hex,
    },
    /// A pond in a wood, with a stream tile on each side of it along one axis.
    Decoy {
        pond: Hex,
        pipes: [Hex; 2],
    },
    Bog {
        centre: Hex,
    },
    Drift {
        centre: Hex,
    },
}

/// How big a peat lake may be: the biggest only, or any of the sizes.
#[derive(Clone, Copy, Debug)]
pub(super) enum LakeSize {
    Biggest,
    Any,
}

#[derive(Clone, Copy, Debug)]
enum Wanted {
    Orchard,
    Lane,
    Wiel,
    Decoy,
    Bog,
    Drift,
}

/// What has been laid before, as discs in the plane: a site is clear of it when
/// a disc of a given radius there does not come within `GAP` of any.
#[derive(Clone)]
struct Taken {
    discs: Vec<(Site, f64)>,
    /// The tiles of the lines (the canal, the stream) laid before: no pond may touch one.
    lines: BTreeSet<Hex>,
}

impl Taken {
    fn clear(&self, site: Site, radius: f64) -> bool {
        self.discs
            .iter()
            .all(|(other, other_radius)| site.distance(*other) >= radius + other_radius + GAP)
    }

    fn add(&mut self, site: Site, radius: f64) {
        self.discs.push((site, radius));
    }
}

/// Lays the places one after another, each clear of what came before it. The
/// peat lake is laid first, then the canal and the stream (which keep clear of
/// it), then the others: the big and the bendy go first, the small ones fill in.
#[derive(Clone)]
pub(super) struct Placer<'a> {
    land: Land<'a>,
    taken: Taken,
    dice: Dice,
}

#[derive(Clone, Copy)]
struct Land<'a> {
    frame: &'a Frame,
    belts: &'a Belts,
    river: &'a River,
    dikes: &'a Dikes,
}

impl<'a> Placer<'a> {
    pub(super) fn new(
        frame: &'a Frame,
        belts: &'a Belts,
        river: &'a River,
        dikes: &'a Dikes,
        seed: u64,
    ) -> Placer<'a> {
        Placer {
            land: Land {
                frame,
                belts,
                river,
                dikes,
            },
            taken: Taken {
                discs: Vec::new(),
                lines: BTreeSet::new(),
            },
            dice: Dice::new(seed, SALT_PLACES),
        }
    }

    /// The peat lake, in the large polder, at the biggest of the sizes it is tried at, or at any.
    pub(super) fn peat_lake(&mut self, size: LakeSize) -> Option<Place> {
        let sizes = match size {
            LakeSize::Biggest => &LAKE_SIZES[..1],
            LakeSize::Any => &LAKE_SIZES[..],
        };
        sizes.iter().find_map(|(lake, ring)| {
            let centre = self.land.disc(
                Some(Side::North),
                *ring,
                *lake,
                &mut self.taken,
                &mut self.dice,
            )?;
            Some(Place::PeatLake {
                centre,
                lake: *lake,
                ring: *ring,
            })
        })
    }

    /// Keeps the places that come after off the tiles of a line, as wide as `radius`.
    pub(super) fn keep_clear(&mut self, tiles: &[Hex], radius: f64) {
        for hex in tiles {
            self.taken.add(self.land.frame.site(*hex), radius);
        }
        self.taken.lines.extend(tiles);
    }

    /// The other places, in the seed's order.
    pub(super) fn rest(mut self, polders: &[Polder; 2]) -> Vec<Place> {
        let mut order = [
            Wanted::Orchard,
            Wanted::Lane,
            Wanted::Wiel,
            Wanted::Decoy,
            Wanted::Bog,
            Wanted::Drift,
        ];
        self.dice.shuffle(&mut order);
        order
            .into_iter()
            .filter_map(|wanted| {
                self.land
                    .lay(wanted, polders, &mut self.taken, &mut self.dice)
            })
            .collect()
    }
}

impl Land<'_> {
    fn lay(
        &self,
        wanted: Wanted,
        polders: &[Polder; 2],
        taken: &mut Taken,
        dice: &mut Dice,
    ) -> Option<Place> {
        match wanted {
            Wanted::Orchard => self.orchard(polders, taken, dice),
            Wanted::Lane => self.lane(polders, taken, dice),
            Wanted::Wiel => self.wiel(polders, taken, dice),
            Wanted::Decoy => {
                let pond = self.disc(None, DECOY_WOOD_RADIUS, 1.0, taken, dice)?;
                let direction = dice.below(3);
                Some(Place::Decoy {
                    pond,
                    pipes: [pond.neighbour(direction), pond.neighbour(direction + 3)],
                })
            }
            Wanted::Bog => {
                let centre = self.disc(None, BOG_RADIUS, BOG_RADIUS, taken, dice)?;
                Some(Place::Bog { centre })
            }
            Wanted::Drift => {
                let centre = self.disc(None, DRIFT_RADIUS, DRIFT_RADIUS, taken, dice)?;
                Some(Place::Drift { centre })
            }
        }
    }

    /// Whether the polders grow grass at `hex`: pasture, meadow, hay or damp, and not bulbs, crop or an orchard.
    fn is_grass(&self, polders: &[Polder; 2], hex: Hex) -> bool {
        polder::field_at(polders, hex, self.frame, self.belts, self.river).is_some_and(
            |kind| matches!(rules(kind).role, Role::Ground(land) if land.class == Class::Grass),
        )
    }

    /// A random hex of the polders (when a side is asked for) or of the sand country, and its site.
    fn anywhere(&self, polder: bool, dice: &mut Dice) -> Option<(Hex, Site)> {
        let (west, east) = if polder {
            (self.belts.wood_end, self.belts.sand_start)
        } else {
            (self.belts.sand_start, self.frame.extent_x())
        };
        let site = Site::new(
            dice.between(west, east),
            dice.between(0.0, self.frame.extent_y()),
        );
        let hex = self.frame.hex_at(site);
        self.frame
            .contains(hex)
            .then(|| (hex, self.frame.site(hex)))
    }

    /// Whether a disc of `ring` (and `core`, which stays inside the map) fits at `site` in the
    /// polder of `side`, or, with no side, in the sand country on either bank.
    fn fits(&self, side: Option<Side>, site: Site, ring: f64, core: f64, taken: &Taken) -> bool {
        let bank = self.river.bank_distance(site);
        let in_map = site.y >= core + 0.4 && site.y <= self.frame.extent_y() - core - 0.4;
        let in_landscape = match side {
            Some(side) => {
                site.x - ring >= self.belts.wood_end + 0.3
                    && site.x + ring <= self.belts.sand_start - 0.3
                    && self.river.side_of(site) == side
                    && bank >= BEHIND_DIKE + ring
            }
            None => {
                // The rim may cut the place off, as it cuts everything.
                site.x - ring >= self.belts.sand_start
                    && site.x + ring <= self.frame.extent_x() + 1.0
                    && bank >= MEADOW_STRIP + 0.6 * ring
            }
        };
        in_map && in_landscape && taken.clear(site, ring)
    }

    fn disc(
        &self,
        side: Option<Side>,
        ring: f64,
        core: f64,
        taken: &mut Taken,
        dice: &mut Dice,
    ) -> Option<Hex> {
        for _ in 0..TRIES {
            let Some((hex, site)) = self.anywhere(side.is_some(), dice) else {
                continue;
            };
            if self.fits(side, site, ring, core, taken) {
                taken.add(site, ring);
                return Some(hex);
            }
        }
        None
    }

    /// Tries `place` in a polder the seed picks, and in the other if it finds no room.
    fn in_either_polder<T>(
        &self,
        dice: &mut Dice,
        mut place: impl FnMut(Side, &mut Dice) -> Option<T>,
    ) -> Option<T> {
        let first = if dice.flip() {
            Side::North
        } else {
            Side::South
        };
        let second = if first == Side::North {
            Side::South
        } else {
            Side::North
        };
        place(first, dice).or_else(|| place(second, dice))
    }

    /// The orchard: the flower of seven tiles in either polder, and where that fits in neither, three tiles.
    fn orchard(&self, polders: &[Polder; 2], taken: &mut Taken, dice: &mut Dice) -> Option<Place> {
        let flower = self.in_either_polder(dice, |side, dice| {
            let centre = self.disc(
                Some(side),
                ORCHARD_FLOWER_RADIUS,
                ORCHARD_FLOWER_RADIUS,
                taken,
                dice,
            )?;
            let mut tiles = vec![centre];
            tiles.extend(centre.neighbours());
            tiles.retain(|hex| self.frame.contains(*hex));
            Some(tiles)
        });
        let tiles = flower.or_else(|| {
            self.in_either_polder(dice, |side, dice| {
                let polder = polders.iter().find(|polder| polder.side == side)?;
                self.triangle(polder, side, taken, dice)
            })
        })?;
        Some(Place::Orchard { tiles })
    }

    /// Three tiles that touch each other, in `polder` on `side`, clear of what is laid and off its
    /// ditch lines: a small polder has few ditches and the orchard must not take them.
    fn triangle(
        &self,
        polder: &Polder,
        side: Side,
        taken: &mut Taken,
        dice: &mut Dice,
    ) -> Option<Vec<Hex>> {
        for _ in 0..TRIES {
            let Some((first, _)) = self.anywhere(true, dice) else {
                continue;
            };
            let direction = dice.below(6);
            let tiles = vec![
                first,
                first.neighbour(direction),
                first.neighbour(direction + 1),
            ];
            if !tiles
                .iter()
                .all(|hex| self.frame.contains(*hex) && !polder.is_ditch_line(*hex))
            {
                continue;
            }
            let sites: Vec<Site> = tiles.iter().map(|hex| self.frame.site(*hex)).collect();
            let middle = Site::new(
                sites.iter().map(|site| site.x).sum::<f64>() / 3.0,
                sites.iter().map(|site| site.y).sum::<f64>() / 3.0,
            );
            if self.fits(
                Some(side),
                middle,
                ORCHARD_TRIANGLE_RADIUS,
                ORCHARD_TRIANGLE_RADIUS,
                taken,
            ) {
                taken.add(middle, ORCHARD_TRIANGLE_RADIUS);
                return Some(tiles);
            }
        }
        None
    }

    fn lane(&self, polders: &[Polder; 2], taken: &mut Taken, dice: &mut Dice) -> Option<Place> {
        self.in_either_polder(dice, |side, dice| self.lane_in(side, polders, taken, dice))
    }

    fn lane_in(
        &self,
        side: Side,
        polders: &[Polder; 2],
        taken: &mut Taken,
        dice: &mut Dice,
    ) -> Option<Place> {
        for _ in 0..TRIES {
            let Some((start, _)) = self.anywhere(true, dice) else {
                continue;
            };
            let direction = Axis::ALL[dice.below(3)].direction();
            let length = LANE_LENGTHS.0 + dice.below(LANE_LENGTHS.1 - LANE_LENGTHS.0 + 1);
            let tiles: Vec<Hex> = (0..length as i32)
                .map(|step| (0..step).fold(start, |hex, _| hex.neighbour(direction)))
                .collect();
            let fits = tiles.iter().all(|hex| {
                self.frame.contains(*hex)
                    && self.is_grass(polders, *hex)
                    && self.fits(Some(side), self.frame.site(*hex), 0.5, 0.0, taken)
            });
            if fits {
                for hex in &tiles {
                    taken.add(self.frame.site(*hex), 0.5);
                }
                return Some(Place::Lane { tiles });
            }
        }
        None
    }

    /// A tile of grass beside a dike tile, on the land side, clear of everything else and touching
    /// no line of water.
    fn wiel(&self, polders: &[Polder; 2], taken: &mut Taken, dice: &mut Dice) -> Option<Place> {
        let mut options: Vec<(usize, usize, usize)> = Vec::new();
        for (index, dike) in self.dikes.dikes.iter().enumerate() {
            for tile in 2..dike.tiles.len().saturating_sub(2) {
                for direction in 0..6 {
                    options.push((index, tile, direction));
                }
            }
        }
        dice.shuffle(&mut options);
        for (index, tile, direction) in options {
            let dike = &self.dikes.dikes[index];
            let hex = dike.tiles[tile].neighbour(direction);
            if !self.frame.contains(hex) {
                continue;
            }
            let (site, dike_site) = (self.frame.site(hex), self.frame.site(dike.tiles[tile]));
            let behind = self.river.bank_distance(site) > self.river.bank_distance(dike_site) + 0.3;
            let in_polder = site.x >= self.belts.wood_end + 0.5
                && site.x <= self.belts.sand_start - 0.5
                && self.river.side_of(site) == dike.side;
            let on_a_dike = self
                .dikes
                .dikes
                .iter()
                .any(|other| other.tiles.contains(&hex));
            let by_a_line = hex
                .neighbours()
                .iter()
                .any(|neighbour| taken.lines.contains(neighbour));
            if behind
                && in_polder
                && !on_a_dike
                && !by_a_line
                && self.is_grass(polders, hex)
                && taken.clear(site, 0.5)
            {
                taken.add(site, 0.5);
                return Some(Place::Wiel { hex });
            }
        }
        None
    }
}

pub(super) fn paint(canvas: &mut Canvas, places: &[Place], seed: u64) {
    let frame = *canvas.frame();
    let within = |centre: Hex, radius: f64| -> Vec<(Hex, Site)> {
        let middle = frame.site(centre);
        frame
            .hexes()
            .into_iter()
            .map(|hex| (hex, frame.site(hex)))
            .filter(|(_, site)| site.distance(middle) < radius)
            .collect()
    };
    for place in places {
        match place {
            Place::PeatLake { centre, lake, ring } => {
                for (hex, site) in within(*centre, *ring) {
                    let inside = site.distance(frame.site(*centre)) < *lake;
                    canvas.claim_free(
                        hex,
                        if inside {
                            TileKind::Lake
                        } else {
                            TileKind::Hay
                        },
                        false,
                    );
                }
            }
            Place::Orchard { tiles } => {
                for hex in tiles {
                    canvas.claim_free(*hex, TileKind::Orchard, false);
                }
            }
            Place::Lane { tiles } => {
                for hex in tiles {
                    canvas.claim_free(*hex, TileKind::Willows, false);
                }
            }
            Place::Wiel { hex } => canvas.claim_free(*hex, TileKind::Pond, false),
            Place::Decoy { pond, pipes } => {
                // The pond and its pipes first: the wood is painted round whatever is claimed.
                canvas.claim_free(*pond, TileKind::Pond, false);
                for pipe in pipes {
                    canvas.claim_free(*pipe, TileKind::Stream, false);
                }
                for (hex, site) in within(*pond, DECOY_WOOD_RADIUS) {
                    let high = field(seed, SALT_HEIGHT, 3.0, site) > 0.55;
                    canvas.claim_free(hex, TileKind::Wood, high);
                }
            }
            Place::Bog { centre } => {
                for (hex, _) in within(*centre, BOG_RADIUS) {
                    canvas.claim_free(hex, TileKind::Bog, false);
                }
            }
            Place::Drift { centre } => {
                for (hex, site) in within(*centre, DRIFT_RADIUS) {
                    let high = field(seed, SALT_HEIGHT, 3.0, site) > 0.45;
                    canvas.claim_free(hex, TileKind::Sand, high);
                }
            }
        }
    }
}

/// The tiles of the wiels among `places`: the ditches keep one tile away from each.
pub(super) fn wiels(places: &[Place]) -> Vec<Hex> {
    places
        .iter()
        .filter_map(|place| match place {
            Place::Wiel { hex } => Some(*hex),
            _ => None,
        })
        .collect()
}
