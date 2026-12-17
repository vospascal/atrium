//! The height of the ground of a chunk, a sample every metre, as the map's drawing code holds it.
//! The generator's `Heights` read into it (`Ground::of`), and a scene made without the generator
//! (`bench/faked.rs`) writes its own: both reach the mesh, the pointer and the trees the same way.
//! With the heights, which samples are bare dry sand, for the ripples the wind makes there (`sand.rs`):
//! the mesh carries it to the shader in its vertices' colour, which the ground has no other use for. And how
//! much of each sample is grown over with grass where the drawing has sand (round the lighthouse's foot,
//! `landmarks`), which the shader greens the drawn ground by. And how far a crop's tramline is, whose wheel
//! tracks the shader paints bare soil. And which samples are a bulb field, where the shader paints the leaves under
//! its tulips and the grass of the paths between its beds.

use atrium_tiles::{Grounds, Heights, Piece};

/// Metres above the water of each sample of a chunk's ground, row by row from the north side,
/// with the generator's grid (`Heights::ACROSS` a side): NaN where there is no height.
#[derive(Debug, Clone, PartialEq)]
pub struct Ground {
    samples: Vec<f32>,
    /// Whether each sample is bare dry sand, in the same order.
    bare_sand: Vec<bool>,
    /// Whether each sample is a raised bog's carpet of sphagnum.
    moss: Vec<bool>,
    /// Whether each sample is a wood's floor, which the shader paints with the bog's moss texture in the floor's
    /// own colours (Pascal 2026-12-16: "what you made is good for forest floor").
    floor: Vec<bool>,
    /// How much of the ground round each sample is a bulb field, 0 to 1: the share of the sample and its eight
    /// neighbours that are. The shader paints the field's beds and paths where this is over a half, which across a
    /// straight edge of the field is a straight line midway between the last sample in it and the first outside;
    /// a yes or no at each sample, mixed over the mesh's triangles, smeared the beds' colours a metre out past the
    /// tulips in a zigzag (Pascal 2026-12-17: "this looks bit off", "at the lines").
    bulbs: Vec<f32>,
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
        let floor = vec![false; samples.len()];
        let bulbs = vec![0.0; samples.len()];
        let grass = vec![0.0; samples.len()];
        let footing = vec![0.0; samples.len()];
        let tramline = vec![1.0; samples.len()];
        Ground {
            samples,
            bare_sand,
            moss,
            floor,
            bulbs,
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

    /// Marks sphagnum samples for the shader and raises the same ground mesh into shallow, irregular folds, by
    /// `inland(column, row)` of them (0 at the bog's edge to 1 inside it), so the mat meets the ground round it level.
    /// The folds' formula is `moss_folds` in `water.wgsl` too, which lights them from its own smooth slope.
    pub fn with_moss(
        mut self,
        piece: Piece,
        moss: impl Fn(usize, usize) -> bool,
        inland: impl Fn(usize, usize) -> f64,
    ) -> Ground {
        let (west, north) = piece.corner();
        for row in 0..Heights::ACROSS {
            for column in 0..Heights::ACROSS {
                if moss(column, row) {
                    let index = row * Heights::ACROSS + column;
                    self.moss[index] = true;
                    let east = west + column as f64 * Heights::STEP;
                    let north = north - row as f64 * Heights::STEP;
                    // Offset the crossings slowly so the peaks join irregularly and span several mesh cells.
                    let drift = (0.29 * east + 0.18 * north).sin();
                    let fold = (0.82 * east + 0.41 * north + 1.2 * drift).sin();
                    let cross = (0.53 * east - 1.08 * north - 0.8 * drift).sin();
                    let rise = 0.5 + 0.26 * fold + 0.15 * cross + 0.09 * drift;
                    self.samples[index] +=
                        ((0.02 + 0.53 * rise * rise) * inland(column, row)) as f32;
                }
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

    /// The ground with the samples where `floor(column, row)` is true a wood's floor (`Ground::floor`).
    pub fn with_forest_floor(mut self, floor: impl Fn(usize, usize) -> bool) -> Ground {
        for row in 0..Heights::ACROSS {
            for column in 0..Heights::ACROSS {
                self.floor[row * Heights::ACROSS + column] = floor(column, row);
            }
        }
        self
    }

    /// The ground with the samples where `bulbs(column, row)` is true a bulb field (`Ground::bulbs`). A sample at
    /// the chunk's side has fewer neighbours, and its share is of those it has.
    pub fn with_bulbs(mut self, bulbs: impl Fn(usize, usize) -> bool) -> Ground {
        let mut field = vec![false; Heights::ACROSS * Heights::ACROSS];
        for row in 0..Heights::ACROSS {
            for column in 0..Heights::ACROSS {
                field[row * Heights::ACROSS + column] = bulbs(column, row);
            }
        }
        for row in 0..Heights::ACROSS {
            for column in 0..Heights::ACROSS {
                let (mut around, mut of_them) = (0u32, 0u32);
                for near_row in row.saturating_sub(1)..=(row + 1).min(Heights::ACROSS - 1) {
                    for near_column in
                        column.saturating_sub(1)..=(column + 1).min(Heights::ACROSS - 1)
                    {
                        around += 1;
                        of_them += u32::from(field[near_row * Heights::ACROSS + near_column]);
                    }
                }
                self.bulbs[row * Heights::ACROSS + column] = of_them as f32 / around as f32;
            }
        }
        self
    }

    /// How much of the ground round the sample at (`column`, `row`) is a bulb field (`with_bulbs`).
    pub fn bulbs(&self, column: usize, row: usize) -> f32 {
        if column < Heights::ACROSS && row < Heights::ACROSS {
            self.bulbs[row * Heights::ACROSS + column]
        } else {
            0.0
        }
    }

    /// Whether the sample at (`column`, `row`) is a wood's floor.
    pub fn floor(&self, column: usize, row: usize) -> bool {
        column < Heights::ACROSS
            && row < Heights::ACROSS
            && self.floor[row * Heights::ACROSS + column]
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
    fn a_bulb_field_is_half_at_its_edge_midway_between_the_last_sample_in_it_and_the_first_outside()
    {
        // a field west of a straight edge, and one under a slanting edge
        let straight = Ground::from_fn(|_, _| 1.0).with_bulbs(|column, _| column < 40);
        let slanting = Ground::from_fn(|_, _| 1.0).with_bulbs(|column, row| column + row < 90);
        for row in 5..60 {
            assert_eq!(straight.bulbs(20, row), 1.0);
            assert_eq!(straight.bulbs(60, row), 0.0);
            // a third and two thirds either side of the edge, so a half midway
            let (inside, outside) = (straight.bulbs(39, row), straight.bulbs(40, row));
            assert!((inside + outside - 1.0).abs() < 1e-6 && inside > 0.5 && outside < 0.5);
            // and the same along a slanting edge: no step from row to row
            let (inside, outside) = (slanting.bulbs(89 - row, row), slanting.bulbs(90 - row, row));
            assert!((inside + outside - 1.0).abs() < 1e-6 && inside > 0.5 && outside < 0.5);
        }
        // at the chunk's side the share is of the neighbours there are
        assert_eq!(straight.bulbs(0, 0), 1.0);
        assert_eq!(
            straight.bulbs(Heights::ACROSS - 1, Heights::ACROSS - 1),
            0.0
        );
    }

    #[test]
    fn moss_relief_matches_across_a_chunk_edge_and_leaves_bare_ground_alone() {
        let west = Piece::at(1.0, -1.0);
        let east = Piece::at(1.0 + Piece::SIDE, -1.0);
        let left = Ground::from_fn(|_, _| 1.0).with_moss(west, |_, row| row % 2 == 0, |_, _| 1.0);
        let right = Ground::from_fn(|_, _| 1.0).with_moss(east, |_, row| row % 2 == 0, |_, _| 1.0);
        for row in 0..Heights::ACROSS {
            let height = left.at(Heights::ACROSS - 1, row).unwrap();
            assert_eq!(height, right.at(0, row).unwrap());
            if row % 2 == 0 {
                assert!((1.02..=1.55).contains(&height));
            } else {
                assert_eq!(height, 1.0);
            }
        }
    }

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
