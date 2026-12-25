//! Where a sound comes from: the intensity gathered by the degree it arrives from, and what that says as a bearing
//! and a width.

const BEARINGS: usize = 360;

/// The share of the intensity that the width of a bed holds.
pub(crate) const WIDTH_SHARE: f64 = 0.9;

const LEAST_WIDTH_DEGREES: f64 = 10.0;

/// The compass bearing, 0 up to but not 360, of the direction `east`, `north`.
pub(crate) fn bearing(east: f64, north: f64) -> f64 {
    let degrees = east.atan2(north).to_degrees().rem_euclid(360.0);
    // a hair west of north rounds up to the whole turn
    if degrees >= 360.0 {
        0.0
    } else {
        degrees
    }
}

/// The intensity that arrives from each degree of the compass.
pub(crate) struct Bearings([f64; BEARINGS]);

impl Bearings {
    pub(crate) fn new() -> Bearings {
        Bearings([0.0; BEARINGS])
    }

    /// Adds `intensity` to the bearings from `from` to `to`, the short way round, evenly: a line
    /// source gives the same intensity to every degree it takes up.
    pub(crate) fn spread(&mut self, from: f64, to: f64, intensity: f64) {
        let turn = (to - from + 540.0).rem_euclid(360.0) - 180.0;
        self.sweep(from, turn, intensity);
    }

    /// Adds `intensity` evenly to the `turn` degrees (signed, up to a whole turn) from `from` on.
    pub(crate) fn sweep(&mut self, from: f64, turn: f64, intensity: f64) {
        let steps = turn.abs().ceil().max(1.0) as usize;
        for step in 0..steps {
            let at = from + turn * (step as f64 + 0.5) / steps as f64;
            self.0[at.rem_euclid(360.0) as usize % BEARINGS] += intensity / steps as f64;
        }
    }

    /// The bearing of the middle of the intensity, and the width of the smallest stretch that holds
    /// `WIDTH_SHARE` of it.
    pub(crate) fn middle_and_width(&self) -> (f64, f64) {
        let total: f64 = self.0.iter().sum();
        let (mut east, mut north) = (0.0, 0.0);
        for (degree, intensity) in self.0.iter().enumerate() {
            let (sine, cosine) = (degree as f64 + 0.5).to_radians().sin_cos();
            east += sine * intensity;
            north += cosine * intensity;
        }
        let middle = if east.hypot(north) > 0.1 * total {
            bearing(east, north)
        } else {
            // All round, as on an islet: the loudest degree.
            let mut loudest = 0;
            for degree in 1..BEARINGS {
                if self.0[degree] > self.0[loudest] {
                    loudest = degree;
                }
            }
            loudest as f64 + 0.5
        };
        // The smallest run of degrees round the circle that holds the share.
        let mut narrowest = BEARINGS;
        let (mut end, mut held) = (0, 0.0);
        for start in 0..BEARINGS {
            while held < WIDTH_SHARE * total && end < start + BEARINGS {
                held += self.0[end % BEARINGS];
                end += 1;
            }
            if held >= WIDTH_SHARE * total {
                narrowest = narrowest.min(end - start);
            }
            held -= self.0[start];
        }
        (middle, (narrowest as f64).max(LEAST_WIDTH_DEGREES))
    }
}
