//! Where along the coast each stretch lies, in tile units from one end of the map: the haven
//! near the first end, the slipped stretch at the other, and the bay in the long cliff between
//! them. The seed moves each within bounds; a map of the fewest rows still holds all three.

use super::super::frame::Frame;
use super::super::noise::Dice;

const SALT_STRETCHES: u64 = 0x4348_5354;

#[derive(Clone, Copy, Debug)]
pub(super) struct Stretches {
    /// The middle of the haven's valley, and half the width of its floor.
    pub(super) haven: f64,
    pub(super) haven_half: f64,
    /// The middle of the bay, and half its width along the coast.
    pub(super) bay: f64,
    pub(super) bay_half: f64,
    /// Where the slipped stretch begins; it runs on to the map's end.
    pub(super) slip_start: f64,
}

impl Stretches {
    pub(super) fn draw(frame: &Frame, seed: u64) -> Stretches {
        let mut dice = Dice::new(seed, SALT_STRETCHES);
        let length = frame.extent_y();
        // The Cuckmere's floor is about 400 m wide between the downs (Ordnance Survey); a map of
        // 70 rows is 1.8 km of coast and has a floor of 250 m, a small map one of 90 m.
        let haven_half = (0.07 * length).clamp(1.5, 4.5);
        let haven = (length * dice.between(0.15, 0.21)).max(haven_half + 0.5);
        let slip_start = length - (length * dice.between(0.17, 0.23)).clamp(3.0, 14.0);
        // A bay 120 to 300 m wide: Birling Gap's is about 200 m between its two points.
        let bay_half = (0.06 * length).clamp(2.0, 5.0);
        let (from, to) = (
            haven + haven_half + bay_half + 0.5,
            slip_start - bay_half - 0.5,
        );
        let bay = if from < to {
            from + (to - from) * dice.between(0.3, 0.7)
        } else {
            0.5 * (haven + haven_half + slip_start)
        };
        Stretches {
            haven,
            haven_half,
            bay,
            bay_half,
            slip_start,
        }
    }
}
