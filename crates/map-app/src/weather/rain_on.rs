//! The rain on a listener's place and what it falls on: what the sound of rain is made from. Pure.

use atrium_tiles::TileKind;
use serde::Serialize;

use super::{GroundWater, Showers};

/// What rain falls on, as far as it sounds different.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum FallsOn {
    Water,
    Timber,
    Stone,
    Sand,
    /// Bare earth, wet through.
    Earth,
    Grass,
    /// Standing leaves: a crop, heather, reeds.
    Leaves,
    /// A wood's crowns, high up: under them it drips.
    Crowns,
}

impl FallsOn {
    /// On a place of `kind` with water over it or timber (a bridge's deck) or neither; nothing off the map.
    pub fn of(kind: Option<TileKind>, water: bool, timber: bool) -> Option<FallsOn> {
        if timber {
            return Some(FallsOn::Timber);
        }
        if water {
            return Some(FallsOn::Water);
        }
        kind.map(|kind| match kind {
            TileKind::Pasture
            | TileKind::Meadow
            | TileKind::Hay
            | TileKind::Dike
            | TileKind::Damp
            | TileKind::Chalk => FallsOn::Grass,
            TileKind::Crop | TileKind::Heath | TileKind::Marsh => FallsOn::Leaves,
            TileKind::Wood | TileKind::Willows | TileKind::Carr | TileKind::Orchard => {
                FallsOn::Crowns
            }
            TileKind::Bulbs | TileKind::Bog => FallsOn::Earth,
            TileKind::Sand => FallsOn::Sand,
            TileKind::Slate => FallsOn::Stone,
            // the bank of a water's tile
            TileKind::Lake
            | TileKind::Sea
            | TileKind::Pond
            | TileKind::Stream
            | TileKind::Ditch
            | TileKind::Canal => FallsOn::Grass,
        })
    }
}

/// The rain on a place.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct RainOn {
    /// What falls on it from the sky, in mm an hour (`Showers::rain_at`).
    pub millimetres_an_hour: f64,
    /// The wind a shower on its way adds here, east and north in m/s (`Showers::outflow_at`).
    pub gust_ahead: [f64; 2],
    /// How much of that comes through leaves over the place, 0 while they hold it all to 1, where the ground's water
    /// is known.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub through_leaves: Option<f64>,
    /// The water standing on the soil and where it is trodden, in mm.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub standing_millimetres: Option<[f32; 2]>,
    pub falls_on: Option<FallsOn>,
}

impl RainOn {
    pub fn of(
        showers: &Showers,
        [east, north]: [f64; 2],
        water: Option<GroundWater>,
        falls_on: Option<FallsOn>,
    ) -> RainOn {
        RainOn {
            millimetres_an_hour: showers.rain_at([east, north, 0.0]),
            gust_ahead: showers.outflow_at([east, north]),
            through_leaves: water.map(|water| water.drips()),
            standing_millimetres: water.map(|water| [water.standing, water.trodden]),
            falls_on,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::weather::Pins;

    #[test]
    fn it_falls_on_what_lies_on_top() {
        let pasture = Some(TileKind::Pasture);
        assert_eq!(FallsOn::of(pasture, true, true), Some(FallsOn::Timber));
        assert_eq!(FallsOn::of(pasture, true, false), Some(FallsOn::Water));
        assert_eq!(FallsOn::of(pasture, false, false), Some(FallsOn::Grass));
        assert_eq!(FallsOn::of(None, false, false), None);
        let leaves = GroundWater::default().after(0.05, 8.0, 7.0, 0.0);
        let rain = Pins::parse("rain=8").unwrap().still();
        let first = RainOn::of(&Showers::of(&rain, [0.0; 4]), [0.0; 2], Some(leaves), None);
        assert_eq!(
            (first.millimetres_an_hour, first.through_leaves),
            (8.0, Some(0.0))
        );
    }
}
