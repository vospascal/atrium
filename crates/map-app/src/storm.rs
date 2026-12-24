//! How the sea looks in a strong wind, as numbers: how far it has gone from a breeze's sea to a storm's. The
//! shader is `storm.wgsl`, the pictures it reads are `storm_texture.rs`; the sea's height and period stay `waves.rs`.

use std::fmt::Write;

use crate::water_shader::float;

/// The storm's look begins above this wind, in m/s at 10 m, and is whole at `STORM_FULL`: by eye, from
/// the top of Beaufort force 4 (7.9 m/s, small waves becoming longer) to force 7 (13.9 m/s, "sea heaps up").
pub const STORM_FROM_METRES_PER_SECOND: f64 = 8.0;
pub const STORM_FULL_METRES_PER_SECOND: f64 = 14.0;

/// How much of a storm's sea a wind of `speed` m/s makes of the water, from 0 to 1.
pub fn strength(speed: f64) -> f64 {
    let along = ((speed - STORM_FROM_METRES_PER_SECOND)
        / (STORM_FULL_METRES_PER_SECOND - STORM_FROM_METRES_PER_SECOND))
        .clamp(0.0, 1.0);
    along * along * (3.0 - 2.0 * along)
}

/// Below this share of white the shader draws no white horses: a few in ten thousand, which the curve passes
/// at 5.6 m/s, the bottom of Beaufort force 4, so a light breeze's picture is as it was.
pub const WHITECAPS_SEEN_FROM: f64 = 0.0002;

/// The share of the sea's surface that is white with breaking waves under a wind of `speed` m/s at 10 m:
/// Callaghan et al. (2008, GRL, "Relationship between oceanic whitecap coverage and wind speed and wind
/// history"), measured in the north east Atlantic up to 23 m/s, as two cubes of the wind (in per cent there;
/// here a share). The two meet near 10.2 m/s, and above 23.09 m/s, where nothing was measured, the share
/// stays. None under 3.7 m/s. Monahan and O'Muircheartaigh's (1980) power law 3.84e-6 U^3.41 gives about as
/// much at 8 m/s (0.5 per cent) and far more in a gale (10 per cent at 20 m/s): it is from laboratory and
/// older field data carried beyond them.
pub fn whitecap_share(speed: f64) -> f64 {
    let speed = speed.min(23.09);
    if speed <= 3.70 {
        return 0.0;
    }
    let percent = if speed <= 10.2 {
        3.18e-3 * (speed - 3.70).powi(3)
    } else {
        4.82e-4 * (speed + 1.98).powi(3)
    };
    percent / 100.0
}

/// The lattice a white horse is born on, in metres across a cell, and how often its cell may throw another,
/// in seconds; there are `CAP_LAYERS` such lattices over each other. By eye: a cell holds the largest horse
/// and the way its front goes while it breaks.
pub const CAP_CELL_METRES: f64 = 17.0;
pub const CAP_EVERY_SECONDS: f64 = 9.0;
pub const CAP_LAYERS: f64 = 2.0;
/// A white horse's half length along its crest is this share of the wind's speed in seconds, within the
/// bounds: by eye, a crest that breaks is a few metres long in a breeze and ten in a gale.
pub const CAP_HALF_PER_SPEED: f64 = 0.24;
pub const CAP_HALF_LEAST_METRES: f64 = 1.4;
pub const CAP_HALF_MOST_METRES: f64 = 5.0;
/// A breaking crest's width down the wind as a share of its half length, how far it runs while it breaks in
/// metres and for how many seconds, and how long the foam it leaves behind it is, in half lengths. By eye.
pub const CAP_FLATNESS: f64 = 0.22;
pub const CAP_RUN_METRES: f64 = 4.0;
pub const CAP_BREAKING_SECONDS: f64 = 1.1;
pub const CAP_TAIL_PER_HALF: f64 = 2.2;
/// What of the box round that tail is white and not water, on the average: by eye.
pub const CAP_TAIL_FILL: f64 = 0.3;

/// Foam is first blown in streaks along the wind in Beaufort force 7 (13.9 m/s), the streaks are well marked
/// in force 8 and dense in 9 (the WMO's descriptions); by force 10 (24.5 m/s) they are as dense as here.
pub const STREAKS_FROM_METRES_PER_SECOND: f64 = 13.9;
pub const STREAKS_FULL_METRES_PER_SECOND: f64 = 24.5;
/// How far apart the streaks lie, in metres. Windrows are 1 to 300 m apart (Langmuir circulation); over a
/// shallow shelf they were about ten times the depth apart (Marmorino et al. 2005), and the sea's floor is 2.5 m.
pub const STREAKS_APART_METRES: f64 = 22.0;

pub fn streaks(speed: f64) -> f64 {
    ((speed - STREAKS_FROM_METRES_PER_SECOND)
        / (STREAKS_FULL_METRES_PER_SECOND - STREAKS_FROM_METRES_PER_SECOND))
        .clamp(0.0, 1.0)
}

/// The run-up of a flat (dissipative) beach, vertically, as a share of sqrt(H0 L0): Stockdon et al. (2006,
/// Coastal Engineering, "Empirical parameterization of setup, swash, and runup"), R2 = 0.043 sqrt(H0 L0).
pub const RUN_UP_STOCKDON: f64 = 0.043;

/// How high a wave slamming into a wall throws its spray, in wave heights at its foot: as much as three times
/// (Jervis and Peregrine 1996, "Overtopping of waves at a wall").
pub const SPRAY_HEIGHT_PER_WAVE: f64 = 3.0;

pub fn cap_half_length(speed: f64) -> f64 {
    (CAP_HALF_PER_SPEED * speed).clamp(CAP_HALF_LEAST_METRES, CAP_HALF_MOST_METRES)
}

/// The white of one horse over its whole life, in square metres times seconds: the breaking crest, then the
/// tail left, which fades as `waves::FOAM_LIFETIME_SECONDS`.
fn cap_area_seconds(speed: f64) -> f64 {
    let half = cap_half_length(speed);
    let crest = 2.0 * half * half * CAP_FLATNESS * CAP_BREAKING_SECONDS;
    let tail = 2.0 * half * half * CAP_TAIL_PER_HALF * CAP_TAIL_FILL;
    crest + tail * crate::waves::FOAM_LIFETIME_SECONDS
}

/// The chance that a cell of one lattice throws a horse in one of its periods, so that the horses together
/// cover `whitecap_share` of the sea on the average.
pub fn cap_chance(speed: f64) -> f64 {
    let wanted = whitecap_share(speed) * CAP_CELL_METRES * CAP_CELL_METRES * CAP_EVERY_SECONDS;
    (wanted / (CAP_LAYERS * cap_area_seconds(speed))).min(1.0)
}

/// Whether a wind of `speed` m/s makes a sea that needs the storm's shader: white horses, or a storm's look.
pub fn is_rough(speed: f64) -> bool {
    whitecap_share(speed) > WHITECAPS_SEEN_FROM || strength(speed) > 0.0
}

/// What the shader is told of the storm (`WaterWorld::storm`): x the strength, y the whitecap share, z how
/// much foam lies in streaks, w a cell's chance of a horse.
pub fn words(speed: f64) -> [f32; 4] {
    [
        strength(speed) as f32,
        whitecap_share(speed) as f32,
        streaks(speed) as f32,
        cap_chance(speed) as f32,
    ]
}

/// The waves' picture (`storm_texture::waves`) is this many metres on the sea at 10 m/s and longer by this much
/// for each m/s more, so its waves are about 7 to 30 m: by eye, the wind sea's shorter waves beside its peak.
pub const WAVES_TILE_METRES: f64 = 80.0;
pub const WAVES_TILE_METRES_PER_SPEED: f64 = 2.5;
/// The foam's picture (`storm_texture::foam`) is this many metres on the sea across the wind, and drawn out this
/// much down it. By eye: holes from half a metre to four.
pub const FOAM_TILE_METRES: f64 = 20.0;
pub const FOAM_STRETCH: f64 = 1.8;
/// How long a streak's wanderings are, in metres. By eye.
pub const STREAK_LONG_METRES: f64 = 75.0;

/// The constants `storm.wgsl` reads.
pub fn constants() -> String {
    let mut text = String::new();
    let numbers = [
        ("WHITECAPS_SEEN_FROM", WHITECAPS_SEEN_FROM),
        ("STREAKS_APART", STREAKS_APART_METRES),
        ("FOAM_STREAK_LONG", STREAK_LONG_METRES),
        ("STOCKDON", RUN_UP_STOCKDON),
        ("SPRAY_HEIGHT", SPRAY_HEIGHT_PER_WAVE),
        ("CAP_CELL", CAP_CELL_METRES),
        ("CAP_EVERY", CAP_EVERY_SECONDS),
        ("CAP_HALF_PER_SPEED", CAP_HALF_PER_SPEED),
        ("CAP_HALF_LEAST", CAP_HALF_LEAST_METRES),
        ("CAP_HALF_MOST", CAP_HALF_MOST_METRES),
        ("CAP_FLATNESS", CAP_FLATNESS),
        ("CAP_RUN", CAP_RUN_METRES),
        ("CAP_BREAKING", CAP_BREAKING_SECONDS),
        ("CAP_TAIL", CAP_TAIL_PER_HALF),
        ("WAVES_METRES", WAVES_TILE_METRES),
        ("WAVES_METRES_PER_SPEED", WAVES_TILE_METRES_PER_SPEED),
        ("WAVES_TEXELS", crate::storm_texture::WAVES_ACROSS as f64),
        ("FOAM_METRES", FOAM_TILE_METRES),
        ("FOAM_STRETCH", FOAM_STRETCH),
        ("FOAM_TEXELS", crate::storm_texture::FOAM_ACROSS as f64),
    ];
    for (name, value) in numbers {
        let _ = writeln!(text, "const {name}: f32 = {};", float(value));
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_breeze_is_no_storm_and_a_near_gale_is_a_whole_one() {
        for speed in [0.0, 4.0, 8.0] {
            assert_eq!(strength(speed), 0.0, "{speed}");
        }
        for speed in [14.0, 20.0, 30.0] {
            assert_eq!(strength(speed), 1.0, "{speed}");
        }
        assert!(strength(10.0) > 0.0 && strength(10.0) < strength(12.0));
    }

    #[test]
    fn white_horses_follow_the_measured_share_from_force_four_on() {
        // force 3 and below: nothing to see
        assert!(whitecap_share(4.0) < 0.000_01);
        // force 4: a quarter of a per cent at 8 m/s; a gale: five
        assert!((whitecap_share(8.0) - 0.0025).abs() < 0.0002);
        assert!((whitecap_share(20.0) - 0.0512).abs() < 0.001);
        // no step where the two curves meet, and never less in more wind
        assert!((whitecap_share(10.2) - whitecap_share(10.201)).abs() < 0.0002);
        let shares: Vec<f64> = (0..=60)
            .map(|i| whitecap_share(f64::from(i) * 0.5))
            .collect();
        assert!(shares.windows(2).all(|pair| pair[1] >= pair[0]));
    }

    #[test]
    fn streaks_of_foam_begin_in_force_seven_and_are_dense_in_ten() {
        assert_eq!(streaks(13.0), 0.0);
        assert!(streaks(15.0) > 0.0 && streaks(15.0) < 0.2);
        assert!(streaks(19.0) > 0.4);
        assert_eq!(streaks(26.0), 1.0);
    }

    #[test]
    fn a_cell_never_has_to_throw_more_than_a_horse_a_period() {
        for i in 0..=30 {
            assert!(cap_chance(f64::from(i)) < 1.0, "{i}");
        }
    }

    #[test]
    fn the_largest_horse_and_its_run_fit_in_a_cell() {
        const {
            assert!(
                (CAP_TAIL_PER_HALF * CAP_HALF_MOST_METRES + CAP_RUN_METRES) * 1.1 < CAP_CELL_METRES
            );
            assert!(CAP_RUN_METRES < 0.5 * CAP_CELL_METRES);
        }
    }

    #[test]
    fn a_breeze_needs_none_of_the_storms_shader() {
        assert!(!is_rough(4.0) && !is_rough(5.0));
        assert!(is_rough(6.0) && is_rough(20.0));
    }
}
