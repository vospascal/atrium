//! Which bird comes, by what is under the window: gulls where there is sea or beach, buzzards over wood and
//! open fields, crows over fields and pasture, storks over wet meadow and polder, and a stork seldom. Pure: a
//! function of the shares of the tile kinds in view.

use std::collections::HashMap;

use atrium_tiles::{Place, TileKind, TileMap};

use super::Species;

/// How much of the sky's arrivals go to each species over ground of one kind, as gull, buzzard, crow and stork
/// in the order of `Species::ALL`; all by eye from where each is seen in the Netherlands and Britain.
fn taken_by(kind: TileKind) -> [f64; Species::ALL.len()] {
    use TileKind::*;
    match kind {
        Sea | Sand => [1.0, 0.0, 0.0, 0.0],
        // cliffs and their tops
        Chalk | Slate => [0.8, 0.1, 0.1, 0.0],
        // salt marsh: a coast, with geese and gulls
        Marsh => [0.6, 0.0, 0.1, 0.2],
        Lake => [0.5, 0.0, 0.0, 0.0],
        Wood => [0.0, 1.0, 0.1, 0.0],
        Carr => [0.0, 0.7, 0.2, 0.0],
        Heath => [0.0, 0.8, 0.2, 0.0],
        Bog => [0.0, 0.4, 0.1, 0.0],
        Orchard => [0.0, 0.3, 0.5, 0.0],
        Willows => [0.0, 0.2, 0.3, 0.4],
        Pasture => [0.0, 0.4, 0.8, 0.0],
        Meadow => [0.0, 0.4, 0.4, 0.4],
        Hay => [0.0, 0.4, 0.6, 0.0],
        Crop | Bulbs => [0.0, 0.1, 1.0, 0.0],
        Dike => [0.0, 0.0, 0.4, 0.0],
        Damp => [0.0, 0.1, 0.2, 1.0],
        Ditch => [0.0, 0.0, 0.0, 0.7],
        Pond => [0.1, 0.0, 0.0, 0.3],
        Stream | Canal => [0.1, 0.0, 0.0, 0.2],
    }
}

/// How much less often a stork comes than its ground alone would have it: one in a while, not one a minute (by
/// eye: over wet meadow about one arrival in eight, one every three minutes, and over pasture with ditches one
/// every ten).
const STORK_SELDOM: f64 = 0.1;

/// What a point of the ground under the window is, and the whole of the map's tiles for it.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Underfoot {
    kinds: HashMap<Place, TileKind>,
}

/// How many points across and down the window the ground under it is looked at.
const ACROSS: usize = 8;
const DOWN: usize = 6;

/// The share of what is under the window each kind of tile takes.
pub type Shares = Vec<(TileKind, f64)>;

impl Underfoot {
    pub fn of(map: &TileMap) -> Underfoot {
        Underfoot {
            kinds: map.places().collect(),
        }
    }

    /// The shares of the kinds under the window, whose ground corners go round from its top left: from points
    /// spread over it, those off the map counted as nothing.
    pub fn under(&self, corners: &[[f64; 2]; 4]) -> Shares {
        let mut counted: HashMap<TileKind, usize> = HashMap::new();
        for down in 0..DOWN {
            for across in 0..ACROSS {
                let [east, north] = super::sky::within(
                    corners,
                    [
                        (across as f64 + 0.5) / ACROSS as f64,
                        (down as f64 + 0.5) / DOWN as f64,
                    ],
                );
                if let Some(kind) = self.kinds.get(&Place::at(east, north)) {
                    *counted.entry(*kind).or_default() += 1;
                }
            }
        }
        TileKind::ALL
            .into_iter()
            .filter_map(|kind| {
                let count = *counted.get(&kind)?;
                Some((kind, count as f64 / (ACROSS * DOWN) as f64))
            })
            .collect()
    }
}

/// How much each species has of the arrivals over those shares, in the order of `Species::ALL`.
pub fn weights(shares: &[(TileKind, f64)]) -> [f64; Species::ALL.len()] {
    let mut weights = [0.0; Species::ALL.len()];
    for &(kind, share) in shares {
        for (weight, taken) in weights.iter_mut().zip(taken_by(kind)) {
            *weight += share * taken;
        }
    }
    weights[Species::WhiteStork as usize] *= STORK_SELDOM;
    weights
}

/// The species a number from 0 up to 1 picks from the weights: gulls where nothing under the window says
/// otherwise.
pub fn picked(weights: [f64; Species::ALL.len()], own: f64) -> Species {
    let all: f64 = weights.iter().sum();
    let mut left = own * all;
    for (species, weight) in Species::ALL.into_iter().zip(weights) {
        if weight > 0.0 && left < weight {
            return species;
        }
        left -= weight;
    }
    Species::HerringGull
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Which species come over ground of the shares, as the share of a thousand arrivals each takes.
    fn comes(shares: &[(TileKind, f64)]) -> [f64; 4] {
        let weights = weights(shares);
        let mut counted = [0.0; 4];
        for number in 0..1000 {
            let species = picked(weights, f64::from(number) / 1000.0);
            counted[species as usize] += 0.001;
        }
        counted
    }

    const GULL: usize = Species::HerringGull as usize;
    const BUZZARD: usize = Species::Buzzard as usize;
    const CROW: usize = Species::CarrionCrow as usize;
    const STORK: usize = Species::WhiteStork as usize;

    #[test]
    fn gulls_come_over_sea_and_beach_and_no_other_bird_does() {
        let shore = comes(&[(TileKind::Sea, 0.6), (TileKind::Sand, 0.4)]);
        assert!(shore[GULL] > 0.999, "{shore:?}");
    }

    #[test]
    fn buzzards_come_over_wood_and_open_fields_crows_over_fields_and_pasture() {
        let wood = comes(&[(TileKind::Wood, 1.0)]);
        assert!(wood[BUZZARD] > 0.85 && wood[GULL] == 0.0, "{wood:?}");
        let fields = comes(&[(TileKind::Crop, 0.5), (TileKind::Pasture, 0.5)]);
        assert!(fields[CROW] > 0.6 && fields[BUZZARD] > 0.1, "{fields:?}");
        assert_eq!(fields[STORK], 0.0);
        let farmed = comes(&[(TileKind::Pasture, 0.6), (TileKind::Wood, 0.4)]);
        assert!(farmed[BUZZARD] > 0.3 && farmed[CROW] > 0.3, "{farmed:?}");
    }

    #[test]
    fn a_stork_comes_over_wet_meadow_and_polder_and_seldom() {
        let wet = comes(&[(TileKind::Damp, 0.6), (TileKind::Meadow, 0.4)]);
        assert!(wet[STORK] > 0.05 && wet[STORK] < 0.35, "{wet:?}");
        let polder = comes(&[
            (TileKind::Meadow, 0.5),
            (TileKind::Pasture, 0.3),
            (TileKind::Ditch, 0.2),
        ]);
        assert!(polder[STORK] > 0.02 && polder[STORK] < 0.2, "{polder:?}");
        // none over dry ground
        assert_eq!(comes(&[(TileKind::Heath, 1.0)])[STORK], 0.0);
    }

    #[test]
    fn a_window_over_no_tiles_has_gulls_and_every_kind_has_some_bird() {
        assert!(comes(&[])[GULL] > 0.999);
        for kind in TileKind::ALL {
            assert!(taken_by(kind).iter().sum::<f64>() > 0.0, "{kind:?}");
        }
    }

    #[test]
    fn what_is_under_the_window_is_the_share_of_each_kind_of_tile_at_points_over_it() {
        // two tiles side by side, a pasture and a wood, and the window over both and past them
        let map = TileMap::parse("pa wo").unwrap();
        let underfoot = Underfoot::of(&map);
        let (west, north) = Place::new(0, 0).centre();
        let (east, _) = Place::new(0, 1).centre();
        let over = [
            [west - 2.0, north + 2.0],
            [east + 2.0, north + 2.0],
            [east + 2.0, north - 2.0],
            [west - 2.0, north - 2.0],
        ];
        let shares = underfoot.under(&over);
        assert_eq!(shares.len(), 2, "{shares:?}");
        assert!(shares.iter().map(|(_, share)| share).sum::<f64>() > 0.99);
        assert!(shares.iter().all(|(_, share)| (0.4..0.6).contains(share)));
        // far off the map there is nothing
        let off = over.map(|[east, north]| [east + 1000.0, north]);
        assert!(underfoot.under(&off).is_empty());
    }
}
