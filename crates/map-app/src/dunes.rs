//! Where the grass stands on dry sand, after the sketches of a sea dune and a drift sand
//! (`docs/sketches/dutch-3d-layouts-poldermolen-and-dunes.png` and `-dijk-and-heath.png`): the marram
//! gathers on the crests and thins down the slopes, and short grass creeps in from the land's grass at
//! the foot. Pure; `land.rs` asks it of the pieces' heights and grounds. The distances and shares are
//! by eye.

use atrium_tiles::TileKind;

/// How far from a sample the ground round it is taken to say whether it is a crest, in metres.
pub const CREST_REACH: isize = 8;
/// A sample this far under the ground round it has no crest in it, and one this far over it is all
/// crest, in metres.
const CREST_FROM: f32 = -0.3;
const CREST_FULL: f32 = 0.5;
/// Marram stands on no sand lower than this over the zero of the heights, in metres: under it is the
/// beach.
const MARRAM_LOWEST: f32 = 2.0;
/// How much of a drift of marram is left in the hollows, and how much marram a sharp crest has
/// where no drift lies.
const HOLLOW_SHARE: f32 = 0.15;
const CREST_SHARE: f32 = 0.7;
/// The distances in metres at which grass round a sample is looked for, and how much of the sand is
/// grown over with it from each.
pub const CREEP: [(isize, f32); 3] = [(3, 1.0), (6, 0.6), (10, 0.3)];

fn smoothstep(from: f32, to: f32, value: f32) -> f32 {
    let along = ((value - from) / (to - from)).clamp(0.0, 1.0);
    along * along * (3.0 - 2.0 * along)
}

/// The eight ways round a sample, `reach` samples off.
pub fn ring(reach: isize) -> [(isize, isize); 8] {
    let slant = (reach * 7 + 5) / 10;
    [
        (reach, 0),
        (-reach, 0),
        (0, reach),
        (0, -reach),
        (slant, slant),
        (-slant, slant),
        (slant, -slant),
        (-slant, -slant),
    ]
}

/// How much of a crest a sample `height` high is, 0 in a hollow to 1 on a ridge, where the ground
/// `CREST_REACH` round it is `round` high on average.
pub fn crest(height: f32, round: f32) -> f32 {
    smoothstep(CREST_FROM, CREST_FULL, height - round)
}

/// How far in a drift of marram a sample is taken to be, from how far the generator's drift reaches
/// it (`drift`), what crest it is and how high it lies.
pub fn marram_share(drift: f32, crest: f32, height: f32) -> f32 {
    if height < MARRAM_LOWEST {
        return drift;
    }
    let in_a_drift = drift * (HOLLOW_SHARE + (1.0 - HOLLOW_SHARE) * crest);
    in_a_drift.max(smoothstep(0.75, 1.0, crest) * CREST_SHARE)
}

/// Whether grass of this ground creeps out over sand beside it.
pub fn creeps(kind: TileKind) -> bool {
    matches!(
        kind,
        TileKind::Pasture
            | TileKind::Meadow
            | TileKind::Hay
            | TileKind::Damp
            | TileKind::Dike
            | TileKind::Heath
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn marram_gathers_on_the_crests_and_thins_down_the_slope() {
        let shares: Vec<f32> = [-1.0, 0.0, 0.2, 1.0]
            .iter()
            .map(|over| marram_share(1.0, crest(5.0 + over, 5.0), 5.0 + over))
            .collect();
        assert!(
            shares.windows(2).all(|pair| pair[0] <= pair[1]),
            "{shares:?}"
        );
        assert!(shares[0] <= HOLLOW_SHARE && shares[3] == 1.0);
        // a sharp crest has marram with no drift on it, the beach none it did not have
        assert!(marram_share(0.0, 1.0, 5.0) > 0.5);
        assert_eq!(marram_share(0.0, 1.0, 1.0), 0.0);
    }

    #[test]
    fn the_ring_is_eight_ways_about_as_far_each() {
        for (east, south) in ring(10) {
            let away = ((east * east + south * south) as f32).sqrt();
            assert!((away - 10.0).abs() < 0.5, "{away}");
        }
    }

    #[test]
    fn grass_creeps_from_the_grass_kinds_only() {
        assert!(creeps(TileKind::Meadow) && creeps(TileKind::Heath));
        assert!(!creeps(TileKind::Sand) && !creeps(TileKind::Sea) && !creeps(TileKind::Wood));
    }
}
