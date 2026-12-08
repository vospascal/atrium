//! A map arranged from how many hexes of each kind there are, and a seed.
//!
//! The hexes are the first of a spiral from the middle, so the map is
//! connected and compact. Three groups of kinds are placed on them in turn:
//!
//! 1. lines (`walk`), each kind as chains of tiles, so a ditch is a ditch and
//!    not a blob;
//! 2. ponds and open water (`grow`), which start where a water line ends;
//! 3. land, which grows round all of that: a kind at a time as one compact
//!    patch (`calm`), or split into patches of three to five tiles that grow
//!    all at once (`patches`, then `grow`).
//!
//! Then some of the land tiles are raised or lowered (`lift`).

mod calm;
mod grow;
mod lift;
mod patches;
#[cfg(test)]
mod tests;
mod walk;

use std::collections::{BTreeMap, BTreeSet};

use crate::api::{PatchSize, Picks, Tile, TileMap};
use crate::hex::{spiral, Hex};
use crate::kinds::{rules, Role, TileKind};
use crate::lift::Lift;
use crate::random::Random;
use crate::TilesError;

use grow::{Growth, Start};

/// The most hexes `arranged` will lay out. The arranging looks at every hex
/// each time it places one, so a typed zero too many would not finish.
pub(crate) const MOST_HEXES: usize = 5000;

/// The hexes of the spiral that are still free, what is on the others, and the
/// random source.
struct Board {
    free: BTreeSet<Hex>,
    owned: BTreeMap<Hex, TileKind>,
    random: Random,
}

impl Board {
    fn take(&mut self, hex: Hex, kind: TileKind) {
        self.free.remove(&hex);
        self.owned.insert(hex, kind);
    }

    /// A random free hex. There must be one.
    fn any_free(&mut self) -> Hex {
        let index = self.random.below(self.free.len());
        *self.free.iter().nth(index).expect("free is not empty")
    }
}

impl TileMap {
    /// The tiles `picks` asks for, arranged into one connected, compact map
    /// from a seed: the hexes are the first of a spiral from the middle. Lines
    /// (streams, ditches, canals, dikes) are laid first, as chains of tiles
    /// with no three touching; then ponds and open water, the first tile of
    /// each beside the end of a water line if there is one; then land, which
    /// grows round them: a land kind starts at a free hex and then takes a free
    /// hex next to its own, and one with a high `clump` mostly takes the one
    /// with most of its own kind around it and a low one the one with least.
    /// With calm patches (the default) each land kind is one patch where the
    /// board allows; with mixed ones, patches of three to five tiles. Last, the
    /// raised and lowered tiles picks asks for are put on land, in groups.
    /// The same picks and seed give the same map, whatever the order of the
    /// kinds.
    pub fn arranged(picks: &Picks, seed: u64) -> Result<TileMap, TilesError> {
        let mut remaining: Vec<(TileKind, usize)> = Vec::new();
        for kind in TileKind::ALL {
            let mut asked = picks.kinds.iter().filter(|(picked, _)| *picked == kind);
            let count = asked.next().map(|(_, count)| *count);
            if asked.next().is_some() {
                return Err(TilesError::new(format!(
                    "{} is picked twice; give each kind once",
                    kind.name()
                )));
            }
            if let Some(count) = count.filter(|count| *count > 0) {
                remaining.push((kind, count));
            }
        }
        let total = remaining
            .iter()
            .try_fold(0usize, |sum, (_, count)| sum.checked_add(*count))
            .filter(|total| *total <= MOST_HEXES)
            .ok_or_else(|| {
                TilesError::new(format!(
                    "too many hexes: at most {MOST_HEXES} can be arranged"
                ))
            })?;
        if total == 0 {
            return Err(TilesError::new(
                "no hexes picked: pick at least one hex of some kind",
            ));
        }
        let land_tiles: usize = remaining
            .iter()
            .filter(|(kind, _)| matches!(rules(*kind).role, Role::Ground(_)))
            .map(|(_, count)| *count)
            .sum();
        let asked = picks.raised.saturating_add(picks.lowered);
        if asked > land_tiles {
            return Err(TilesError::new(format!(
                "{} raised and {} lowered tiles asked for, but there are only {land_tiles} land tiles to mark: a tile has one mark at most, and lines and water have none",
                picks.raised, picks.lowered
            )));
        }

        let mut lines = Vec::new();
        let mut water = Vec::new();
        let mut land = Vec::new();
        for (kind, count) in remaining {
            match rules(kind).role {
                Role::Line(line) => lines.push(walk::Line {
                    kind,
                    count,
                    family: line.family,
                    straight: line.straight,
                }),
                Role::OpenWater(bed) => water.push(Growth::new(kind, count, bed.clump)),
                Role::Pool(basin) => water.push(Growth::new(kind, count, basin.clump)),
                Role::Ground(ground) => land.push(Growth::new(kind, count, ground.clump)),
            }
        }

        let mut board = Board {
            free: spiral(total).into_iter().collect(),
            owned: BTreeMap::new(),
            random: Random::new(seed),
        };
        for line in &lines {
            walk::lay(&mut board, line);
        }
        grow::grow(&mut board, water, Start::BesideWaterEnd);
        match picks.patches {
            PatchSize::Calm => calm::grow(&mut board, land),
            PatchSize::Mixed => {
                let patches = patches::split(land, &mut board.random);
                grow::grow(&mut board, patches, Start::ApartFromOwnKind);
            }
        }
        let marks: BTreeMap<Hex, Lift> = lift::put_on(&mut board, picks.raised, picks.lowered);
        Ok(TileMap::from_tiles(
            board
                .owned
                .into_iter()
                .map(|(hex, kind)| {
                    (
                        hex,
                        Tile {
                            kind,
                            lift: marks.get(&hex).copied(),
                        },
                    )
                })
                .collect(),
        ))
    }
}
