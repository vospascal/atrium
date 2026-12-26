//! What sort of country the land past the map is, told by the kinds along its rim: the low country of the Dutch
//! coast, chalk downs or the slate of Cornwall. A polder gets no hills. The figures are real ones where a source is
//! named, and by eye inside what such country has where none is.

use atrium_tiles::TileKind;

use super::noise::{eased, waves};
use crate::rim::Side;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Country {
    Low,
    Chalk,
    Slate,
}

/// How a coast swings to and fro about its line, in metres either way and from one swing to the next.
#[derive(Debug, Clone, Copy)]
pub struct Bends {
    pub reach: f64,
    pub length: f64,
}

impl Country {
    /// The country of a map with these sides: chalk or slate where the rim has any.
    pub fn of(sides: &[Side]) -> Country {
        let has = |kind: TileKind| sides.iter().any(|side| side.kind == kind);
        if has(TileKind::Slate) {
            Country::Slate
        } else if has(TileKind::Chalk) {
            Country::Chalk
        } else {
            Country::Low
        }
    }

    /// A dune coast runs all but straight; a chalk one in long bays; the slate one in coves and headlands of some
    /// hundreds of metres (Pentire Point stands 700 m out). By eye from the maps of such coasts.
    pub fn bends(self) -> Bends {
        match self {
            Country::Low => Bends {
                reach: 50.0,
                length: 2600.0,
            },
            Country::Chalk => Bends {
                reach: 130.0,
                length: 1900.0,
            },
            Country::Slate => Bends {
                reach: 330.0,
                length: 1500.0,
            },
        }
    }

    /// Whether a kind stands high in this country.
    pub fn is_high(self, kind: TileKind) -> bool {
        match self {
            Country::Low => matches!(kind, TileKind::Heath | TileKind::Wood | TileKind::Sand),
            Country::Chalk => kind == TileKind::Chalk,
            Country::Slate => matches!(kind, TileKind::Slate | TileKind::Heath),
        }
    }

    /// How high the land stands at a point `inland` metres from the shore and `out` metres past the map, where the
    /// rim's land that way is high for the share `high`: before the shore's own shape.
    pub fn height(self, seed: u64, point: (f64, f64), inland: f64, out: f64, high: f64) -> f64 {
        let hills = |wavelength: f64, salt: u64| waves(seed, point, wavelength, salt);
        let mixed = |low: f64, up: f64, share: f64| low + (up - low) * share;
        match self {
            // the polder at the map's own level; the sand country swells by a few metres
            Country::Low => 0.6 + high * (2.4 + 2.2 * hills(700.0, 1)),
            // The Seven Sisters stand between 40 and 77 m and Beachy Head at 162; the downs behind them reach 200 m
            // some kilometres inland (Firle Beacon 217 m) (Ordnance Survey heights). The weald beside them is low.
            Country::Chalk => {
                let downs = 52.0
                    + 24.0 * hills(1500.0, 1)
                    + 12.0 * hills(620.0, 2)
                    + 95.0 * eased(700.0, 4200.0, inland) * (0.55 + 0.45 * hills(3000.0, 3));
                let weald = 9.0 + 7.0 * hills(1100.0, 4);
                let ridge = 150.0 * eased(4500.0, 8500.0, out) * (0.62 + 0.38 * hills(3600.0, 5));
                mixed(weald, downs, high) + ridge * (1.0 - high)
            }
            // The coast's plateau at 50 to 90 m (Penwith), cut by valleys; hills inland as St Agnes Beacon (192 m) and
            // Carn Brea (252 m).
            Country::Slate => {
                let plateau = 56.0 + 20.0 * hills(1250.0, 1) + 10.0 * hills(480.0, 2);
                let fields = 24.0 + 17.0 * hills(850.0, 3);
                let inland_hills =
                    125.0 * eased(1200.0, 5200.0, inland) * (0.55 + 0.45 * hills(2700.0, 4));
                mixed(fields, plateau, high.max(eased(700.0, 2600.0, out))) + inland_hills
            }
        }
    }

    /// The most the ground stands `inland` metres from the shore: a cliff's face, or a beach with its dunes behind,
    /// which rise over the land's own height. `along` is how far along the coast.
    pub fn at_the_shore(self, seed: u64, inland: f64, along: (f64, f64), land: f64) -> f64 {
        match self {
            // The map's own coast going on (tiles README, the foredune): a beach of about 1 in 15, a foredune 7 to 10 m
            // high with its crest some 40 m from the shore, and lower dunes behind it to `DUNES_END`.
            Country::Low => {
                let crest =
                    8.5 + 1.5 * waves(seed, along, 420.0, 11) + 1.9 * waves(seed, along, 95.0, 12);
                let within = (along.0, along.1 + inland);
                let behind = 5.0
                    + 2.6 * waves(seed, within, 190.0, 13)
                    + 1.4 * waves(seed, within, 80.0, 14);
                let beach = 1.8 * (inland / 25.0).clamp(0.0, 1.0);
                let front = eased(25.0, 42.0, inland);
                let back = eased(46.0, 90.0, inland);
                let gone = eased(DUNES_END - 120.0, DUNES_END, inland);
                let dunes = beach + (crest - 1.8) * front + (behind - crest) * back;
                dunes + (land - dunes) * gone
            }
            // the face, as steep as the map's own
            Country::Chalk => land.min(3.7 * inland.max(0.0)),
            // a wall of 12 m, and the grown over slope of 45 degrees over it (tiles' slate rules)
            Country::Slate => {
                let wall = 3.7 * inland.max(0.0);
                land.min(wall.min(12.0 + (inland - 12.0 / 3.7).max(0.0)))
            }
        }
    }
}

/// How far inland the low country's dunes go, in metres.
pub const DUNES_END: f64 = 300.0;
