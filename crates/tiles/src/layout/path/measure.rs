//! What walking from the centre of each hex to each of its doors costs (`walking`), measured once a
//! layout on every core, and kept for the layout after an edit, which takes a hex's where nothing it
//! was measured from differs.
//!
//! A half step is the straight line from the centre to the door, cut into pieces of at most
//! `STRETCH`, each point warped as the path's line is, and the height under each point. Its key is
//! what it reads: the warped points, as one print, and the surface round them, which `Changed`
//! says is what it was. The warp is held still within 6 m of the rim, the straight lines and the
//! laid-out borders, so it moves with an edit only near what the edit changed; a height costs 30
//! times a warped point, so the points are warped again for every hex and the heights only where
//! the key differs.

use crate::hex::{door_point, Hex};
use crate::layout::height::Changed;
use crate::layout::warp::Warp;
use crate::parallel::{in_parallel, runs};
use crate::point::Point;

use super::crests::Crests;
use super::walking::{cut_evenly, walked, Walked, STRETCH};

/// How far from a point `Surface::height_near` looks for the map, in metres.
const NEAR: f64 = 5.0;

/// The ground the path walks on: the height at a point, the warp its line is laid with, and what
/// was measured for the layout before, if there was one.
pub(crate) struct Ground<'a> {
    pub(crate) height: &'a (dyn Fn(Point) -> f64 + Sync),
    pub(crate) warp: &'a Warp,
    pub(crate) earlier: Option<Earlier<'a>>,
}

/// What was measured for the layout before an edit, and where the surface may differ from that
/// layout's.
pub(crate) struct Earlier<'a> {
    pub(crate) measured: &'a Measured,
    pub(crate) changed: &'a Changed,
}

/// What walking from the centre of every hex the path may enter to each of its doors costs, by hex.
#[derive(Debug, Clone, Default)]
pub(crate) struct Measured {
    /// Sorted by hex.
    hexes: Vec<(Hex, Halves)>,
    /// How many hexes took their halves from the layout before.
    #[cfg(test)]
    taken: usize,
}

/// A hex's six half steps and the print of the warped points they were measured at.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Halves {
    print: u64,
    pub(super) walked: [Option<Walked>; 6],
}

impl Measured {
    /// The halves of `hex`, if it was measured.
    pub(super) fn of(&self, hex: Hex) -> Option<&Halves> {
        self.hexes
            .binary_search_by(|(measured, _)| measured.cmp(&hex))
            .ok()
            .map(|index| &self.hexes[index].1)
    }

    /// Whether `other` measured every hex the same, to the bit.
    #[cfg(test)]
    pub(crate) fn same_as(&self, other: &Measured) -> bool {
        self.hexes == other.hexes
    }

    /// How many hexes took their halves from the layout before, and how many there are.
    #[cfg(test)]
    pub(crate) fn taken(&self) -> (usize, usize) {
        (self.taken, self.hexes.len())
    }
}

/// The half steps of each of `hexes`, taken from the layout before where their key is the same; along
/// a raised line, the half of its crest (`crests`).
pub(super) fn measure(hexes: &[Hex], ground: &Ground, crests: &Crests) -> Measured {
    let mut sorted = hexes.to_vec();
    sorted.sort_unstable();
    let measured: Vec<(Halves, bool)> = in_parallel(&runs(sorted.len(), 64), |run| {
        sorted[run.clone()]
            .iter()
            .map(|hex| halves(*hex, ground, crests))
            .collect::<Vec<_>>()
    })
    .into_iter()
    .flatten()
    .collect();
    #[cfg(test)]
    let taken = measured.iter().filter(|(_, taken)| *taken).count();
    Measured {
        hexes: sorted
            .into_iter()
            .zip(measured.into_iter().map(|(halves, _)| halves))
            .collect(),
        #[cfg(test)]
        taken,
    }
}

/// The six half steps of `hex`, and whether they were taken from the layout before.
fn halves(hex: Hex, ground: &Ground, crests: &Crests) -> (Halves, bool) {
    let centre = hex.centre();
    let lines: [Vec<Point>; 6] = std::array::from_fn(|direction| {
        if let Some(crest) = crests.half(hex, direction) {
            return cut_evenly(&crest, STRETCH);
        }
        let door = door_point(hex.door_key(direction));
        let pieces = (centre.distance(door) / STRETCH).ceil() as usize;
        (0..=pieces)
            .map(|piece| {
                ground
                    .warp
                    .apply(centre + (door - centre) * (piece as f64 / pieces as f64))
            })
            .collect()
    });
    let print = lines
        .iter()
        .flatten()
        .fold(0xcbf2_9ce4_8422_2325, |print, point| {
            [point.x, point.y].iter().fold(print, |print, value| {
                (print ^ value.to_bits()).wrapping_mul(0x0000_0100_0000_01b3)
            })
        });
    if let Some(earlier) = &ground.earlier {
        if let Some(before) = earlier
            .measured
            .of(hex)
            .filter(|before| before.print == print)
        {
            let (mut low, mut high) = (centre, centre);
            for point in lines.iter().flatten() {
                low = Point::new(low.x.min(point.x), low.y.min(point.y));
                high = Point::new(high.x.max(point.x), high.y.max(point.y));
            }
            let near = Point::new(NEAR, NEAR);
            if !earlier.changed.in_box(low - near, high + near) {
                return (*before, true);
            }
        }
    }
    // the centre is the first point of every half but a crest's: its height is asked once
    let middle = ground.warp.apply(centre);
    let at_centre = (ground.height)(middle);
    let walked = std::array::from_fn(|direction| {
        let line = &lines[direction];
        let heights: Vec<f64> = line
            .iter()
            .enumerate()
            .map(|(index, point)| {
                if index == 0 && *point == middle {
                    at_centre
                } else {
                    (ground.height)(*point)
                }
            })
            .collect();
        walked(line, &heights)
    });
    (Halves { print, walked }, false)
}
