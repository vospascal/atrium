//! Where the water that stands on the ground (`wet_ground`) lies in puddles, and how much of the ground they cover.
//! `puddles.wgsl` is the same rule with these numbers; which hollow holds the water is its own noise.

/// Water lies on ground no steeper than this, rise over run: from the first on less of it, over the second none.
const SLOPE: [f32; 2] = [0.03, 0.06];
/// The share of the ground under water when as much stands on it as can: in the open, and where it is trodden. By eye.
const OPEN: f32 = 0.10;
const TRODDEN: f32 = 0.42;

/// The numbers above for the shader.
pub fn constants() -> String {
    format!(
        "// how steep the ground is that puddles leave, and how much of it they cover at most (`puddles.rs`)\n\
         const PUDDLE_SLOPE: vec2<f32> = vec2<f32>({:?}, {:?});\n\
         const PUDDLES_OPEN: f32 = {OPEN:?};\n\
         const PUDDLES_TRODDEN: f32 = {TRODDEN:?};\n",
        SLOPE[0], SLOPE[1]
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::weather::GroundWater;

    /// The ground at a point, as the shader is given it.
    #[derive(Clone, Copy)]
    struct Ground {
        /// Rise over run.
        slope: f32,
        /// How much of it is dry sand, a deck, and trodden, 0 to 1.
        sand: f32,
        deck: f32,
        trodden: f32,
    }

    const LEVEL: Ground = Ground {
        slope: 0.0,
        sand: 0.0,
        deck: 0.0,
        trodden: 0.0,
    };

    /// The share of the ground under water: `rained_ground` in `puddles.wgsl`.
    fn covered(ground: Ground, water: &GroundWater) -> f32 {
        let along = ((ground.slope - SLOPE[0]) / (SLOPE[1] - SLOPE[0])).clamp(0.0, 1.0);
        let level =
            (1.0 - along * along * (3.0 - 2.0 * along)) * (1.0 - ground.sand) * (1.0 - ground.deck);
        let [_, standing, trodden, _] = water.bytes().map(|byte| f32::from(byte) / 255.0);
        let open = OPEN * standing * (1.0 - ground.trodden);
        level * open.max(ground.trodden * TRODDEN * trodden)
    }

    #[test]
    fn water_stands_on_level_ground_only_and_on_no_sand_or_deck() {
        let full = GroundWater::default().after(2.0, 60.0, 7.0, 0.0);
        let trodden = Ground {
            trodden: 1.0,
            ..LEVEL
        };
        assert!(covered(LEVEL, &full) > 0.09 && covered(trodden, &full) > 0.4);
        for ground in [LEVEL, trodden] {
            // a dike's side is one in three, a dune's face steeper
            for slope in [0.06, 0.1, 0.33, 1.0] {
                assert_eq!(covered(Ground { slope, ..ground }, &full), 0.0);
            }
            assert_eq!(
                covered(
                    Ground {
                        sand: 1.0,
                        ..ground
                    },
                    &full
                ),
                0.0
            );
            assert_eq!(
                covered(
                    Ground {
                        deck: 1.0,
                        ..ground
                    },
                    &full
                ),
                0.0
            );
            assert_eq!(covered(ground, &GroundWater::default()), 0.0);
        }
    }
}
