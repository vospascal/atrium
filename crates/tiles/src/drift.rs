//! A drift of plants: heather on a heath, marram on the dunes, grey dune grass behind them. The generator says
//! where they grow (`Pieces::drifts`), the drawing paints them, and a consumer grows the plants there, so the
//! drawing and what stands on it agree.

/// What grows in a drift.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Plant {
    /// Ling, on a heath.
    Heather,
    /// Marram (helmgras), on the dunes, thickest on the foredune.
    Marram,
    /// The short grey grass of the dunes behind the foredune, where the sand no longer blows.
    DuneGrass,
}

/// A drift of a plant: an ellipse, its middle metres east and north, its half length along its long way and
/// its half width across it, in metres, and how far its long way is turned from east, anticlockwise, in radians.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Drift {
    plant: Plant,
    east: f64,
    north: f64,
    half_length: f64,
    half_width: f64,
    turn: f64,
}

impl Drift {
    pub(crate) fn new(
        plant: Plant,
        east: f64,
        north: f64,
        half_length: f64,
        half_width: f64,
        turn: f64,
    ) -> Drift {
        Drift {
            plant,
            east,
            north,
            half_length,
            half_width,
            turn,
        }
    }

    /// What grows in the drift.
    pub fn plant(&self) -> Plant {
        self.plant
    }

    pub fn east(&self) -> f64 {
        self.east
    }

    pub fn north(&self) -> f64 {
        self.north
    }

    pub fn half_length(&self) -> f64 {
        self.half_length
    }

    pub fn half_width(&self) -> f64 {
        self.half_width
    }

    pub fn turn(&self) -> f64 {
        self.turn
    }

    /// How far out the point `east`, `north` is: 0 at the drift's middle, 1 on its edge, more outside it.
    pub fn reach(&self, east: f64, north: f64) -> f64 {
        let (sine, cosine) = self.turn.sin_cos();
        let (along_east, along_north) = (east - self.east, north - self.north);
        let along = along_east * cosine + along_north * sine;
        let across = -along_east * sine + along_north * cosine;
        ((along / self.half_length).powi(2) + (across / self.half_width).powi(2)).sqrt()
    }

    /// The point `share` of the way out from the middle along the edge at `angle` radians round from its long
    /// way, metres east and north.
    pub(crate) fn edge_point(&self, angle: f64, share: f64) -> (f64, f64) {
        let (sine, cosine) = self.turn.sin_cos();
        let along = self.half_length * angle.cos() * share;
        let across = self.half_width * angle.sin() * share;
        (
            self.east + along * cosine - across * sine,
            self.north + along * sine + across * cosine,
        )
    }

    /// The drift scaled by `share` about its middle.
    pub(crate) fn scaled(&self, share: f64) -> Drift {
        Drift {
            half_length: self.half_length * share,
            half_width: self.half_width * share,
            ..*self
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_reach_is_nothing_at_the_middle_one_on_the_edge_and_turns_with_the_drift() {
        let drift = Drift::new(
            Plant::Heather,
            10.0,
            20.0,
            6.0,
            2.0,
            std::f64::consts::FRAC_PI_2,
        );
        assert!(drift.reach(10.0, 20.0) < 1e-9);
        // turned a quarter: its long way is north
        assert!((drift.reach(10.0, 26.0) - 1.0).abs() < 1e-9);
        assert!((drift.reach(12.0, 20.0) - 1.0).abs() < 1e-9);
        assert!(drift.reach(16.0, 20.0) > 2.9);
        for step in 0..12 {
            let (east, north) = drift.edge_point(step as f64 * 0.5, 1.0);
            assert!((drift.reach(east, north) - 1.0).abs() < 1e-9);
        }
        assert!((drift.scaled(0.5).reach(10.0, 23.0) - 1.0).abs() < 1e-9);
    }
}
