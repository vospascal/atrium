//! How long the trees' crowns have kept the morning sun off each place, which is how much of the dew is still there.
//! A shadow sweeps over the ground as the sun climbs, so what the sun dries is not what it lights now: a place is
//! judged over all the sun it could have had since it rose, each moment by the sun's strength then. Kept for every
//! few metres of the map, so a band some tens of metres soft where the shadow of this moment has a line, and the
//! thin stripes between trees gone. The ground is taken level under each tree, and the ground's own shadow is not
//! counted.

use atrium_tiles::StandingTree;

use crate::sun::Sun;
use crate::trees::Standing;

/// How far apart the moments of the sun that are looked at are, in hours, and how long before the hour they begin at
/// most: by then the dew is gone.
const STEP_HOURS: f64 = 0.25;
const LOOKED_BACK_HOURS: f64 = 4.0;
/// Under this height of the sun, as a sine, it dries nothing.
const LOWEST_SUN: f64 = 0.02;
/// The longest a shadow is followed from its tree, in metres.
const LONGEST: f64 = 120.0;
/// The side of a place, in metres, at the finest, and the most places along a side of the map.
const PLACE: f64 = 4.0;
const MOST_ACROSS: f64 = 1024.0;

/// A tree's crown as it casts: where the tree stands, how high the crown's middle is over its foot, how far it
/// reaches to the side and up and down, all in metres.
#[derive(Debug, Clone, Copy)]
pub struct Crown {
    pub east: f64,
    pub north: f64,
    pub middle: f64,
    pub radius: f64,
    pub half_height: f64,
}

impl Crown {
    /// A tree's.
    pub fn of(tree: &StandingTree) -> Crown {
        let standing = Standing::of(tree, 0.0);
        Crown {
            east: tree.east(),
            north: tree.north(),
            middle: standing.crown_middle,
            radius: standing.crown_radius,
            half_height: standing.crown_half_height,
        }
    }
}

/// The share of the sun each place has lost to the crowns, 0 none to 255 all: rows from the north, `across` places
/// of `cell` metres each from `west`.
#[derive(Debug, PartialEq)]
pub struct ShadeMap {
    pub west: f64,
    pub north: f64,
    pub cell: f64,
    pub across: u32,
    pub down: u32,
    pub share: Vec<u8>,
}

impl ShadeMap {
    /// The share at a place of the map, 0 to 1; none off it.
    #[cfg(test)]
    fn at(&self, east: f64, north: f64) -> f64 {
        let column = ((east - self.west) / self.cell).floor();
        let row = ((self.north - north) / self.cell).floor();
        if column < 0.0
            || row < 0.0
            || column >= f64::from(self.across)
            || row >= f64::from(self.down)
        {
            return 0.0;
        }
        f64::from(self.share[row as usize * self.across as usize + column as usize]) / 255.0
    }
}

/// The shade since sunrise at `hour`, or `None` when the sun has not risen on it or there are no crowns.
pub fn shade_map(crowns: &[Crown], hour: f64) -> Option<ShadeMap> {
    let suns: Vec<([f64; 3], f64)> = (0..=(LOOKED_BACK_HOURS / STEP_HOURS) as u32)
        .map(|step| Sun::at(hour - f64::from(step) * STEP_HOURS).direction())
        .filter(|towards| towards[2] > LOWEST_SUN)
        .map(|towards| (towards, towards[2]))
        .collect();
    if suns.is_empty() || crowns.is_empty() {
        return None;
    }
    let mut bounds = [f64::MAX, f64::MAX, f64::MIN, f64::MIN];
    for crown in crowns {
        bounds = [
            bounds[0].min(crown.east),
            bounds[1].min(crown.north),
            bounds[2].max(crown.east),
            bounds[3].max(crown.north),
        ];
    }
    let [west, south, east, north] = [
        bounds[0] - LONGEST,
        bounds[1] - LONGEST,
        bounds[2] + LONGEST,
        bounds[3] + LONGEST,
    ];
    let cell = PLACE.max((east - west).max(north - south) / MOST_ACROSS);
    let across = ((east - west) / cell).ceil() as usize;
    let down = ((north - south) / cell).ceil() as usize;
    // one bit for each moment of the sun
    let mut shaded = vec![0u32; across * down];
    for (moment, (towards, _)) in suns.iter().enumerate() {
        let level = towards[0].hypot(towards[1]).max(1.0e-6);
        let away = [-towards[0] / level, -towards[1] / level];
        let slope = towards[2] / level;
        for crown in crowns {
            // the crown's shadow on level ground: an ellipse as wide as the crown, drawn out away from the sun
            let from = (crown.middle.max(0.0) / slope).min(LONGEST - crown.radius);
            let centre = [crown.east + away[0] * from, crown.north + away[1] * from];
            let long = crown
                .radius
                .hypot(crown.half_height / slope)
                .min(LONGEST - from);
            let reach = long.max(crown.radius);
            let columns = (((centre[0] - reach - west) / cell).floor().max(0.0) as usize)
                ..(((centre[0] + reach - west) / cell).ceil().max(0.0) as usize).min(across);
            let rows = (((north - centre[1] - reach) / cell).floor().max(0.0) as usize)
                ..(((north - centre[1] + reach) / cell).ceil().max(0.0) as usize).min(down);
            for row in rows {
                let off_north = north - (row as f64 + 0.5) * cell - centre[1];
                for column in columns.clone() {
                    let off_east = west + (column as f64 + 0.5) * cell - centre[0];
                    let along = off_east * away[0] + off_north * away[1];
                    let sideways = off_east * away[1] - off_north * away[0];
                    if (along / long).powi(2) + (sideways / crown.radius).powi(2) <= 1.0 {
                        shaded[row * across + column] |= 1 << moment;
                    }
                }
            }
        }
    }
    let whole: f64 = suns.iter().map(|(_, strength)| strength).sum();
    let lost: Vec<f64> = shaded
        .iter()
        .map(|&moments| {
            suns.iter()
                .enumerate()
                .filter(|(moment, _)| moments & (1 << moment) != 0)
                .map(|(_, (_, strength))| strength)
                .sum::<f64>()
                / whole
        })
        .collect();
    // each place with the eight round it: the gaps a place wide between crowns go
    let share = (0..across * down)
        .map(|index| {
            let (column, row) = (index % across, index / across);
            let mut sum = 0.0;
            for near_row in row.saturating_sub(1)..(row + 2).min(down) {
                for near_column in column.saturating_sub(1)..(column + 2).min(across) {
                    sum += lost[near_row * across + near_column];
                }
            }
            (sum / 9.0 * 255.0).round() as u8
        })
        .collect();
    Some(ShadeMap {
        west,
        north,
        cell,
        across: across as u32,
        down: down as u32,
        share,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tree(east: f64, north: f64) -> Crown {
        Crown {
            east,
            north,
            middle: 11.0,
            radius: 5.0,
            half_height: 5.0,
        }
    }

    /// The shares along the way the shadow goes at `hour`, a metre apart from a tree's foot.
    fn along_the_shadow(map: &ShadeMap, hour: f64) -> Vec<f64> {
        let towards = Sun::at(hour).direction();
        let level = towards[0].hypot(towards[1]);
        (0..110)
            .map(|metres| {
                let metres = f64::from(metres);
                map.at(-towards[0] / level * metres, -towards[1] / level * metres)
            })
            .collect()
    }

    #[test]
    fn a_crowns_shade_is_a_wide_soft_band_as_its_shadow_has_swept_the_ground() {
        for hour in [5.4, 6.5] {
            let map = shade_map(&[tree(0.0, 0.0)], hour).unwrap();
            let shares = along_the_shadow(&map, hour);
            let soft = shares
                .iter()
                .filter(|&&share| (0.05..0.8).contains(&share))
                .count();
            assert!(soft >= 20, "{hour}: {soft} m of half shade");
            let step = shares
                .windows(8)
                .map(|pair| (pair[7] - pair[0]).abs())
                .fold(0.0, f64::max);
            assert!(step < 0.75, "{hour}: a step of {step} in 7 m");
        }
    }

    #[test]
    fn the_stripes_between_the_trees_of_a_row_are_gone() {
        let row: Vec<Crown> = (-10..=10)
            .map(|step| tree(0.0, f64::from(step) * 12.0))
            .collect();
        let map = shade_map(&row, 6.0).unwrap();
        // a line across the shadows, west of the row where the morning's shadows lie
        let shares: Vec<f64> = (-40..=40)
            .map(|north| map.at(-30.0, f64::from(north)))
            .collect();
        let step = shares
            .windows(2)
            .map(|pair| (pair[1] - pair[0]).abs())
            .fold(0.0, f64::max);
        assert!(step < 0.12, "a stripe's edge of {step}: {shares:?}");
    }

    #[test]
    fn no_shade_is_kept_before_the_sun_is_up_or_without_trees() {
        assert!(shade_map(&[tree(0.0, 0.0)], 2.0).is_none());
        assert!(shade_map(&[], 6.0).is_none());
    }
}
