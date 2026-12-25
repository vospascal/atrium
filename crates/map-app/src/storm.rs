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
pub fn streaks(speed: f64) -> f64 {
    ((speed - STREAKS_FROM_METRES_PER_SECOND)
        / (STREAKS_FULL_METRES_PER_SECOND - STREAKS_FROM_METRES_PER_SECOND))
        .clamp(0.0, 1.0)
}

/// The windrows the streaks of foam lie in. Langmuir windrows are a few to some tens of metres apart in a
/// strong wind and wander (Marmorino et al. 2005: about ten times the depth on a shallow shelf, and this sea's
/// floor is 2.5 m). A row is a cell of the white horses' lattice wide (`CAP_CELL_METRES`), a streak lies up to
/// `STREAK_ASIDE` of that off its row's middle, and not every stretch of a row has one, so no spacing repeats.
pub const STREAK_ASIDE: f64 = 0.2;
/// A row is cut into stretches this many horses' cells long, each with at most one streak that starts in one
/// of those cells, where its white horse is thrown.
pub const STREAK_CELLS_ALONG: f64 = 3.0;
/// The chance that a stretch starts a streak when the streaks are dense (`streaks` of 1). By eye.
pub const STREAK_HEADS: f64 = 0.75;
/// A streak's length, in metres: from the shortest to, when they are dense, the longest. By eye within the
/// observed tens to a few hundred metres. Its half width where it starts, in metres, which it doubles going
/// downwind while it fades.
pub const STREAK_SHORTEST_METRES: f64 = 30.0;
pub const STREAK_LONGEST_METRES: f64 = 150.0;
pub const STREAK_HALF_LEAST_METRES: f64 = 1.2;
pub const STREAK_HALF_MOST_METRES: f64 = 2.8;
/// A streak wanders this far to either side over a wave this long (by eye), and with the rest is bent by the
/// wind's gust field (`gust_in`, read at `STREAK_GUST_SCALE` of the metres and frozen in the foam that
/// drifts) by up to half of `STREAK_BEND_METRES` to either side.
pub const STREAK_WANDER_METRES: f64 = 3.0;
pub const STREAK_WANDER_LONG_METRES: f64 = 40.0;
pub const STREAK_BEND_METRES: f64 = 14.0;
pub const STREAK_GUST_SCALE: f64 = 0.4;
/// What of a streak's own strip is white on the average, for the tone it has from afar. By eye.
pub const STREAK_FILL: f64 = 0.35;
const STREAK_SALT: u32 = 1870;

/// The wave picture is this many of the sea's wavelengths across. It holds some 5.5 of its waves
/// (`storm_texture::waves`), so the short waves drawn are about two fifths as long as the sea's peak waves
/// (which the surf and the floor's plane wave draw): by eye, the wind sea's shorter waves beside its peak.
pub const WAVELENGTHS_PER_TILE: f64 = 2.2;

/// How high a storm's sea is drawn, from 0 to 1, for a significant height of `height` metres in deep water:
/// from the sea of Beaufort force 4 on this coast (2 m) to that of force 10 (7.5 m). By it the troughs and
/// crests are toned deeper, the bores broader and the air over the breakers paler. The shader does the same.
pub const HIGH_FROM_METRES: f64 = 2.0;
pub const HIGH_WHOLE_METRES: f64 = 7.5;
/// The speed the foam between the bores is carried at is that of a wave over this depth of water, in metres: the
/// middle of the generator's shelf.
pub const BORE_DEPTH_METRES: f64 = 1.5;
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

/// The foam's picture (`storm_texture::foam`) is this many metres on the sea across the wind, and drawn out this
/// much down it. By eye: holes from half a metre to four.
pub const FOAM_TILE_METRES: f64 = 20.0;
pub const FOAM_STRETCH: f64 = 1.8;
/// The constants `storm.wgsl` reads.
pub fn constants() -> String {
    let mut text = String::new();
    let numbers = [
        ("WHITECAPS_SEEN_FROM", WHITECAPS_SEEN_FROM),
        ("BORE_DEPTH", BORE_DEPTH_METRES),
        ("STREAK_ASIDE", STREAK_ASIDE),
        ("STREAK_CELLS_ALONG", STREAK_CELLS_ALONG),
        ("STREAK_HEADS", STREAK_HEADS),
        ("STREAK_SHORTEST", STREAK_SHORTEST_METRES),
        ("STREAK_LONGEST", STREAK_LONGEST_METRES),
        ("STREAK_HALF_LEAST", STREAK_HALF_LEAST_METRES),
        ("STREAK_HALF_MOST", STREAK_HALF_MOST_METRES),
        ("STREAK_WANDER", STREAK_WANDER_METRES),
        ("STREAK_WANDER_LONG", STREAK_WANDER_LONG_METRES),
        ("STREAK_BEND", STREAK_BEND_METRES),
        ("STREAK_GUST_SCALE", STREAK_GUST_SCALE),
        ("STREAK_FILL", STREAK_FILL),
        ("WAVELENGTHS_PER_TILE", WAVELENGTHS_PER_TILE),
        ("HIGH_FROM", HIGH_FROM_METRES),
        ("HIGH_WHOLE", HIGH_WHOLE_METRES),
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
        ("WAVES_TEXELS", crate::storm_texture::WAVES_ACROSS as f64),
        ("FOAM_METRES", FOAM_TILE_METRES),
        ("FOAM_STRETCH", FOAM_STRETCH),
        ("FOAM_TEXELS", crate::storm_texture::FOAM_ACROSS as f64),
    ];
    for (name, value) in numbers {
        let _ = writeln!(text, "const {name}: f32 = {};", float(value));
    }
    let _ = writeln!(text, "const STREAK_SALT: u32 = {STREAK_SALT}u;");
    text
}

#[cfg(test)]
mod tests {
    use super::*;

    /// How high the sea is drawn for a significant height, as `storm_highness` in `storm.wgsl`.
    fn highness(height: f64) -> f64 {
        ((height - HIGH_FROM_METRES) / (HIGH_WHOLE_METRES - HIGH_FROM_METRES)).clamp(0.0, 1.0)
    }

    /// The PCG hash of the shaders (`water.wgsl`'s `hash4`).
    fn hash4(cell: [i32; 2], salt: u32) -> [f64; 4] {
        let pcg = |value: u32| {
            let state = value.wrapping_mul(747_796_405).wrapping_add(2_891_336_453);
            let word = ((state >> ((state >> 28) + 4)) ^ state).wrapping_mul(277_803_737);
            (word >> 22) ^ word
        };
        let first =
            pcg((cell[0] as u32).wrapping_add(pcg((cell[1] as u32).wrapping_add(pcg(salt)))));
        let second = pcg(first);
        let third = pcg(second);
        let fourth = pcg(third);
        [first, second, third, fourth].map(|value| f64::from(value >> 8) / 16_777_216.0)
    }

    /// One streak of foam, in the frame that drifts with it (`Streak` in `storm.wgsl`).
    struct Streak {
        head: [f64; 2],
        length: f64,
        phase: f64,
    }

    /// `streak_of` in `storm.wgsl`, when the streaks are `amount` dense (`streaks`).
    fn streak(column: i32, row: i32, amount: f64) -> Option<Streak> {
        let [chance, along, aside, long] = hash4([column, row], STREAK_SALT);
        let heads = STREAK_HEADS * amount.powf(0.7);
        if chance >= heads {
            return None;
        }
        let cell = f64::from(column) * STREAK_CELLS_ALONG + (along * STREAK_CELLS_ALONG).floor();
        let middle = f64::from(row) + 0.5 + (aside - 0.5) * 2.0 * STREAK_ASIDE;
        Some(Streak {
            head: [(cell + 0.5) * CAP_CELL_METRES, middle * CAP_CELL_METRES],
            length: STREAK_SHORTEST_METRES
                + long * (STREAK_LONGEST_METRES - STREAK_SHORTEST_METRES) * amount,
            phase: chance / heads * 3.0 * std::f64::consts::TAU,
        })
    }

    /// The large patches of the gust field (`crop_noise` of `wind.wgsl`) as `foam_frame` takes them.
    fn gust(at: [f64; 2]) -> f64 {
        let crop_hash = |column: i32, row: i32| {
            let mut value = (column as u32).wrapping_mul(1_597_334_677)
                ^ (row as u32).wrapping_mul(3_812_015_801);
            value = value.wrapping_mul(2_654_435_769);
            value ^= value >> 15;
            f64::from(value >> 8) / 16_777_216.0
        };
        let noise = |x: f64, y: f64| {
            let (column, row) = (x.floor() as i32, y.floor() as i32);
            let eased = |part: f64| part * part * (3.0 - 2.0 * part);
            let (east, north) = (eased(x - x.floor()), eased(y - y.floor()));
            let mix = |a: f64, b: f64, share: f64| a + (b - a) * share;
            let south = mix(crop_hash(column, row), crop_hash(column + 1, row), east);
            let above = mix(
                crop_hash(column, row + 1),
                crop_hash(column + 1, row + 1),
                east,
            );
            2.0 * mix(south, above, north) - 1.0
        };
        (0.5 + 0.65 * noise(at[0] / 24.0, at[1] / 130.0)).clamp(0.0, 1.0)
    }

    /// Where a streak's middle is across the wind, in metres of the sea that drifts, `along` metres from its
    /// head: its row and wander, less the bend `foam_frame` adds.
    fn middle(streak: &Streak, along: f64) -> f64 {
        let x = streak.head[0] + along;
        let drawn = streak.head[1]
            + STREAK_WANDER_METRES
                * (along * std::f64::consts::TAU / STREAK_WANDER_LONG_METRES + streak.phase).sin();
        let mut across = drawn;
        for _ in 0..8 {
            let bend = STREAK_BEND_METRES
                * (gust([x * STREAK_GUST_SCALE, across * STREAK_GUST_SCALE]) - 0.5);
            across += 0.5 * (drawn - bend - across);
        }
        across
    }

    fn every_streak(amount: f64) -> impl Iterator<Item = Streak> {
        (-20..20)
            .flat_map(move |column| (-30..30).filter_map(move |row| streak(column, row, amount)))
    }

    #[test]
    fn the_mirrored_gust_field_is_the_shaders() {
        let wind = include_str!("wind.wgsl");
        for line in [
            "const GUST_SIZE: vec2<f32> = vec2<f32>(24.0, 130.0);",
            "fn crop_noise(",
        ] {
            assert!(wind.contains(line), "{line}");
        }
    }

    #[test]
    fn no_streak_runs_straight_for_long_and_none_is_longer_than_a_few_hundred_metres() {
        // the longest piece of a streak that stays within this of its own chord
        const OFF_THE_LINE: f64 = 1.0;
        const LONGEST_STRAIGHT: f64 = 70.0;
        let mut longest: f64 = 0.0;
        for streak in every_streak(1.0).take(600) {
            assert!(streak.length <= STREAK_LONGEST_METRES);
            let points: Vec<f64> = (0..=(streak.length / 2.0) as usize)
                .map(|step| middle(&streak, 2.0 * step as f64))
                .collect();
            longest = longest.max(longest_straight(&points, OFF_THE_LINE));
        }
        assert!(longest <= LONGEST_STRAIGHT, "{longest}");
    }

    #[test]
    fn the_streaks_have_no_single_spacing() {
        let streaks: Vec<Streak> = every_streak(1.0).collect();
        let mut gaps = Vec::new();
        for cut in 0..40 {
            let x = -600.0 + 31.0 * f64::from(cut);
            let mut across: Vec<f64> = streaks
                .iter()
                .filter(|streak| (0.0..streak.length).contains(&(x - streak.head[0])))
                .map(|streak| middle(streak, x - streak.head[0]))
                .collect();
            across.sort_by(f64::total_cmp);
            gaps.extend(across.windows(2).map(|pair| pair[1] - pair[0]));
        }
        let count = gaps.len() as f64;
        let mean = gaps.iter().sum::<f64>() / count;
        let spread = (gaps.iter().map(|gap| (gap - mean).powi(2)).sum::<f64>() / count).sqrt();
        // Langmuir windrows: some to tens of metres apart
        assert!(
            count > 500.0 && (8.0..50.0).contains(&mean),
            "{count} {mean}"
        );
        assert!(spread > 0.35 * mean, "{spread} of {mean}");
        // no two metres of spacing holds a fifth of the gaps
        let mut bins = std::collections::BTreeMap::new();
        for gap in &gaps {
            *bins.entry((gap / 2.0).floor() as i64).or_insert(0.0) += 1.0;
        }
        let most = bins.values().copied().fold(0.0, f64::max);
        assert!(most < 0.2 * count, "{most} of {count}: {bins:?}");
    }

    /// The longest piece of a line of points two metres apart that stays within `off` metres of its chord.
    fn longest_straight(points: &[f64], off: f64) -> f64 {
        let mut longest: f64 = 0.0;
        for start in 0..points.len() {
            for end in start + 2..points.len() {
                let straight = (start..=end).all(|at| {
                    let share = (at - start) as f64 / (end - start) as f64;
                    let chord = points[start] + (points[end] - points[start]) * share;
                    (points[at] - chord).abs() <= off
                });
                if !straight {
                    break;
                }
                longest = longest.max(2.0 * (end - start) as f64);
            }
        }
        longest
    }

    #[test]
    fn nothing_of_the_surf_is_carried_by_a_way_taken_from_the_bed() {
        // the way down the slope turns over at a bar's crest: patches carried from its two sides met in a line
        let shader = include_str!("storm.wgsl");
        let from = shader.find("fn storm_surf(").expect("the surf");
        let surf = &shader[from..from + shader[from..].find("fn storm_run_up").expect("the next")];
        assert!(surf.contains("point - world.wind.yz * 0.3 * speed * age"));
        assert!(!surf.contains("slope:") && !surf.contains("depth_slope"));
    }

    #[test]
    fn each_step_of_wind_is_a_rougher_sea_in_what_is_drawn() {
        use crate::waves::{self, GENERATORS_BEACH};
        let floor = waves::SEA_FLOOR_METRES;
        let fetch = waves::sea_fetch(250.0);
        let at = |speed: f64| {
            let sea = waves::sea_state(speed, fetch);
            let deeper = waves::Beach {
                floor: 12.0,
                ..GENERATORS_BEACH
            };
            [
                // how far apart the crests are over the floor
                waves::wavelength(floor, sea.period),
                // how much of the sea is white
                whitecap_share(speed),
                // how far out it breaks, on a bed that goes on down
                waves::breaking_distance(sea.height, sea.period, 1.0, deeper),
                // what of the waves breaks over the floor
                (-(waves::BREAKER_INDEX * floor / (sea.height / 2.0_f64.sqrt())).powi(2)).exp(),
                // how deep it is toned
                highness(sea.height),
            ]
        };
        let seas = [8.0, 14.0, 20.0, 24.0].map(at);
        for pair in seas.windows(2) {
            for (less, more) in pair[0].iter().zip(pair[1]) {
                assert!(more > *less, "{pair:?}");
            }
        }
        // the published figures: T sqrt(g d) in shallow water (36 m for the 7.2 s of a fresh breeze), the measured
        // share of white, and a wave that breaks where it is 0.78 of the depth
        let sea = waves::sea_state(8.0, fetch);
        let shallow = sea.period * (crate::waves::GRAVITY * floor).sqrt();
        assert!(
            (seas[0][0] / shallow - 1.0).abs() < 0.06,
            "{} {shallow}",
            seas[0][0]
        );
        assert!((seas[2][1] - 0.0512).abs() < 0.001);
        // the generator's own bed is 2.5 m at the deepest: all of it is surf from a fresh breeze on
        for speed in [8.0, 14.0, 24.0] {
            let sea = waves::sea_state(speed, fetch);
            let out = waves::breaking_distance(sea.height, sea.period, 1.0, GENERATORS_BEACH);
            assert!(
                out >= 0.99 * GENERATORS_BEACH.distance(floor),
                "{speed}: {out}"
            );
        }
    }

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
