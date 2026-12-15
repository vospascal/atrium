//! The height of the ground of a chunk, a sample every metre, as the map's drawing code holds it.
//! The generator's `Heights` read into it (`Ground::of`), and a scene made without the generator
//! (`bench/faked.rs`) writes its own: both reach the mesh, the pointer and the trees the same way.
//! With the heights, which samples are bare dry sand, for the ripples the wind makes there (`sand.rs`):
//! the mesh carries it to the shader in its vertices' colour, which the ground has no other use for. And how
//! much of each sample is grown over with grass where the drawing has sand (round the lighthouse's foot,
//! `landmarks`), which the shader greens the drawn ground by. And how far a crop's tramline is, whose wheel
//! tracks the shader paints bare soil.

use atrium_tiles::{Grounds, Heights};

/// Metres above the water of each sample of a chunk's ground, row by row from the north side,
/// with the generator's grid (`Heights::ACROSS` a side): NaN where there is no height.
#[derive(Debug, Clone, PartialEq)]
pub struct Ground {
    samples: Vec<f32>,
    /// Whether each sample is bare dry sand, in the same order.
    bare_sand: Vec<bool>,
    /// Whether each sample is a raised bog's carpet of sphagnum.
    moss: Vec<bool>,
    /// How much of each sample is grown over with grass the drawing does not have, 0 to 1.
    grass: Vec<f32>,
    /// How much of each sample is a landmark's concrete footing, 0 to 1.
    footing: Vec<f32>,
    /// How far each sample is from a crop's nearest tramline, signed, as a share of `Grounds::TRAMLINE_TOLD`
    /// either way taken from -1 to 1 to 0 to 1: 1 for far, or no crop.
    tramline: Vec<f32>,
}

impl Ground {
    /// The generator's heights, as they are.
    pub fn of(heights: &Heights) -> Ground {
        Ground::from_fn(|column, row| heights.at(column, row).unwrap_or(f32::NAN))
    }

    /// A ground whose sample at (`column`, `row`) is `height(column, row)`: a height of NaN is no height.
    pub fn from_fn(height: impl Fn(usize, usize) -> f32) -> Ground {
        let mut samples = Vec::with_capacity(Heights::ACROSS * Heights::ACROSS);
        for row in 0..Heights::ACROSS {
            for column in 0..Heights::ACROSS {
                samples.push(height(column, row));
            }
        }
        let bare_sand = vec![false; samples.len()];
        let moss = vec![false; samples.len()];
        let grass = vec![0.0; samples.len()];
        let footing = vec![0.0; samples.len()];
        let tramline = vec![1.0; samples.len()];
        Ground {
            samples,
            bare_sand,
            moss,
            grass,
            footing,
            tramline,
        }
    }

    /// The ground with the samples where `bare(column, row)` is true as bare dry sand.
    pub fn with_bare_sand(mut self, bare: impl Fn(usize, usize) -> bool) -> Ground {
        for row in 0..Heights::ACROSS {
            for column in 0..Heights::ACROSS {
                self.bare_sand[row * Heights::ACROSS + column] = bare(column, row);
            }
        }
        self
    }

    /// The ground with the samples where `moss(column, row)` is true a raised bog's carpet of sphagnum, which the
    /// ground's shader paints (`moss_colour` in `water.wgsl`): it covers all of the bog that is not water.
    pub fn with_moss(mut self, moss: impl Fn(usize, usize) -> bool) -> Ground {
        for row in 0..Heights::ACROSS {
            for column in 0..Heights::ACROSS {
                self.moss[row * Heights::ACROSS + column] = moss(column, row);
            }
        }
        self
    }

    /// The ground with `grass(column, row)` of each sample grown over with grass the drawing does not have.
    pub fn with_grass(mut self, grass: impl Fn(usize, usize) -> f32) -> Ground {
        for row in 0..Heights::ACROSS {
            for column in 0..Heights::ACROSS {
                self.grass[row * Heights::ACROSS + column] = grass(column, row).clamp(0.0, 1.0);
            }
        }
        self
    }

    /// The ground with `footing(column, row)` of each sample a landmark's concrete footing.
    pub fn with_footing(mut self, footing: impl Fn(usize, usize) -> f32) -> Ground {
        for row in 0..Heights::ACROSS {
            for column in 0..Heights::ACROSS {
                self.footing[row * Heights::ACROSS + column] = footing(column, row).clamp(0.0, 1.0);
            }
        }
        self
    }

    /// The ground with the samples `metres(column, row)` from a crop's nearest tramline, signed
    /// (`Grounds::tramline`; `None`: far, or no crop).
    pub fn with_tramlines(mut self, metres: impl Fn(usize, usize) -> Option<f64>) -> Ground {
        for row in 0..Heights::ACROSS {
            for column in 0..Heights::ACROSS {
                self.tramline[row * Heights::ACROSS + column] = metres(column, row)
                    .map_or(1.0, |metres| {
                        (0.5 + 0.5 * metres / Grounds::TRAMLINE_TOLD).clamp(0.0, 1.0) as f32
                    });
            }
        }
        self
    }

    /// How far the sample at (`column`, `row`) is from a crop's nearest tramline, signed, taken to 0 to 1
    /// (`with_tramlines`): 1 for far.
    pub fn tramline(&self, column: usize, row: usize) -> f32 {
        if column < Heights::ACROSS && row < Heights::ACROSS {
            self.tramline[row * Heights::ACROSS + column]
        } else {
            1.0
        }
    }

    /// How much of the sample at (`column`, `row`) is a landmark's concrete footing.
    pub fn footing(&self, column: usize, row: usize) -> f32 {
        if column < Heights::ACROSS && row < Heights::ACROSS {
            self.footing[row * Heights::ACROSS + column]
        } else {
            0.0
        }
    }

    /// How much of the sample at (`column`, `row`) is grown over with grass the drawing does not have.
    pub fn grass(&self, column: usize, row: usize) -> f32 {
        if column < Heights::ACROSS && row < Heights::ACROSS {
            self.grass[row * Heights::ACROSS + column]
        } else {
            0.0
        }
    }

    /// Whether the sample at (`column`, `row`) is a bog's sphagnum.
    pub fn moss(&self, column: usize, row: usize) -> bool {
        column < Heights::ACROSS
            && row < Heights::ACROSS
            && self.moss[row * Heights::ACROSS + column]
    }

    /// Whether the sample at (`column`, `row`) is bare dry sand.
    pub fn bare_sand(&self, column: usize, row: usize) -> bool {
        column < Heights::ACROSS
            && row < Heights::ACROSS
            && self.bare_sand[row * Heights::ACROSS + column]
    }

    /// The height at the sample `column` from the west side and `row` from the north side, in
    /// metres, or `None` where there is none.
    pub fn at(&self, column: usize, row: usize) -> Option<f32> {
        if column >= Heights::ACROSS || row >= Heights::ACROSS {
            return None;
        }
        let height = self.samples[row * Heights::ACROSS + column];
        (!height.is_nan()).then_some(height)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[ignore = "lays a map out with the generator, seconds each: cargo test -p atrium-map -- --ignored"]
    fn the_generators_heights_read_into_a_ground_sample_for_sample() {
        let pieces = crate::fixtures::started_pieces();
        let (piece, _) = pieces.fingerprints().next().expect("a piece");
        let heights = pieces.heights(piece).expect("it has heights");
        let ground = Ground::of(heights);
        for row in 0..Heights::ACROSS {
            for column in 0..Heights::ACROSS {
                assert_eq!(ground.at(column, row), heights.at(column, row));
            }
        }
        assert_eq!(ground.at(Heights::ACROSS, 0), None);
    }

    #[test]
    fn a_ground_made_from_a_function_has_it_and_nan_is_no_height() {
        let ground = Ground::from_fn(|column, row| {
            if column == 3 {
                f32::NAN
            } else {
                (column + 10 * row) as f32
            }
        });
        assert_eq!(ground.at(2, 5), Some(52.0));
        assert_eq!(ground.at(3, 5), None);
    }
}
