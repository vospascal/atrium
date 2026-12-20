//! Where along the coast each thing lies, in tile units from one end of the map: the creek near
//! the first end, and on the cliff beyond it the headland and the coves, each in a stretch of its
//! own, in an order the seed picks.

use super::super::frame::Frame;
use super::super::noise::Dice;

const SALT_STRETCHES: u64 = 0x434F_5354;

/// How far the creek's wooded valley keeps the cliff's things away from its middle, in tiles.
const CREEK_KEEPS: f64 = 4.5;
/// About how much coast a cove and the headland take each, in tiles: 260 m. West Penwith's coves
/// lie a few hundred metres to a kilometre apart (`docs/cornwall-coast-figures.md`, section 5).
const A_STRETCH: f64 = 9.0;
const MOST_COVES: usize = 4;

/// A cove: where its middle is, half its width along the coast and how far it is set back.
#[derive(Clone, Copy, Debug)]
pub(super) struct Cove {
    pub(super) at: f64,
    pub(super) half: f64,
    pub(super) depth: f64,
}

#[derive(Clone, Debug)]
pub(super) struct Stretches {
    /// The middle of the creek's mouth.
    pub(super) creek: f64,
    /// The middle of the headland's neck.
    pub(super) headland: f64,
    pub(super) coves: Vec<Cove>,
}

impl Stretches {
    pub(super) fn draw(frame: &Frame, seed: u64) -> Stretches {
        let mut dice = Dice::new(seed, SALT_STRETCHES);
        let length = frame.extent_y();
        let creek = (length * dice.between(0.14, 0.2)).max(2.0);
        let (from, to) = (creek + CREEK_KEEPS, length - 0.5);
        let coves = (((to - from) / A_STRETCH).round() as usize).clamp(1, MOST_COVES);
        let stretch = (to - from) / (coves + 1) as f64;
        // the headland takes one stretch, a cove each of the others
        let headland_in = dice.below(coves + 1);
        let middle = |index: usize, dice: &mut Dice| {
            from + stretch * (index as f64 + 0.5 + dice.between(-0.15, 0.15))
        };
        let mut headland = 0.0;
        let mut found = Vec::new();
        for index in 0..=coves {
            let at = middle(index, &mut dice);
            if index == headland_in {
                headland = at;
            } else {
                found.push(Cove {
                    at,
                    // 95 to 150 m wide between its two shoulders, set back 60 to 95 m
                    half: dice.between(1.6, 2.5).min(0.45 * stretch).max(1.5),
                    depth: dice.between(2.0, 3.2),
                });
            }
        }
        Stretches {
            creek,
            headland,
            coves: found,
        }
    }
}
