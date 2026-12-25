//! The channel of a flash that reaches the ground, as a jagged line in the world with a few branches: midpoint
//! displacement (each half of a line is broken again at its middle, by less), from the cloud's base to the ground.
//! The same flash has the same channel, however often it is asked for.

use super::chance::Chance;

/// How often the main channel is halved, and a branch: 64 pieces and 16.
const HALVED: u32 = 6;
const BRANCH_HALVED: u32 = 4;
const BRANCHES: usize = 3;
const MAIN: usize = (1 << HALVED) + 1;
const BRANCH: usize = (1 << BRANCH_HALVED) + 1;
/// The points of a channel with its branches.
pub const BOLT_POINTS: usize = MAIN + BRANCHES * BRANCH;

/// How far the middle of a piece is moved to a side at most, as a share of its length; the top of the channel is this
/// far from over its foot at most, of its height; and a branch is this long, of what is left below it. All by eye.
const JAGGED: f64 = 0.17;
const LEANS: f64 = 0.35;
const BRANCH_LONG: [f64; 2] = [0.35, 0.7];

/// A channel's points, east, north and up in metres, and how bright the piece is that ends there against the main
/// channel: 0 where a new line begins.
pub type Bolt = [[f32; 4]; BOLT_POINTS];

/// Fills `line`, whose ends are set, by halving.
fn break_up(line: &mut [[f64; 3]], chance: Chance) {
    let mut step = line.len() - 1;
    let mut salt = 0;
    while step > 1 {
        for first in (0..line.len() - 1).step_by(step) {
            let [from, to] = [line[first], line[first + step]];
            let long = (0..3)
                .map(|at| (to[at] - from[at]).powi(2))
                .sum::<f64>()
                .sqrt();
            salt += 1;
            let moved = |axis: i64| JAGGED * long * chance.of(salt).between(-1.0, 1.0, axis);
            line[first + step / 2] = [
                0.5 * (from[0] + to[0]) + moved(0),
                0.5 * (from[1] + to[1]) + moved(1),
                0.5 * (from[2] + to[2]) + 0.3 * moved(2),
            ];
        }
        step /= 2;
    }
}

/// The channel of the flash of `number` to the `foot` it strikes (east, north, up) from the cloud's `base`.
pub(super) fn channel(number: u64, foot: [f64; 3], base: f64) -> Bolt {
    let chance = Chance::new(number);
    let high = (base - foot[2]).max(50.0);
    let lean = |axis: i64| LEANS * high * chance.between(-1.0, 1.0, axis);
    let mut main = [[0.0; 3]; MAIN];
    main[0] = [foot[0] + lean(0), foot[1] + lean(1), foot[2] + high];
    main[MAIN - 1] = foot;
    break_up(&mut main, chance.of(1));

    let mut bolt = [[0.0_f32; 4]; BOLT_POINTS];
    let mut put = |at: usize, point: [f64; 3], bright: f64| {
        bolt[at] = [point[0], point[1], point[2], bright].map(|part| part as f32);
    };
    for (at, point) in main.into_iter().enumerate() {
        put(at, point, if at == 0 { 0.0 } else { 1.0 });
    }
    for index in 0..BRANCHES {
        let own = chance.of(10 + index as i64);
        let from = main[own.between(0.1 * MAIN as f64, 0.65 * MAIN as f64, 0) as usize];
        let left = from[2] - foot[2];
        let long = left * own.between(BRANCH_LONG[0], BRANCH_LONG[1], 1);
        let (sine, cosine) = own.between(0.0, std::f64::consts::TAU, 2).sin_cos();
        let mut branch = [[0.0; 3]; BRANCH];
        branch[0] = from;
        branch[BRANCH - 1] = [
            from[0] + 0.7 * long * sine,
            from[1] + 0.7 * long * cosine,
            from[2] - 0.7 * long,
        ];
        break_up(&mut branch, own.of(3));
        for (at, point) in branch.into_iter().enumerate() {
            // it dies out along its way
            let bright = 0.6 * (1.0 - at as f64 / BRANCH as f64);
            put(
                MAIN + index * BRANCH + at,
                point,
                if at == 0 { 0.0 } else { bright },
            );
        }
    }
    bolt
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_channel_goes_from_the_cloud_to_the_ground_unbroken_and_is_the_same_again() {
        for number in 0..200 {
            let foot = [120.0, -340.0, 6.0];
            let bolt = channel(number, foot, 800.0);
            assert_eq!(bolt, channel(number, foot, 800.0));
            assert_eq!(bolt[0][2], 800.0);
            assert_eq!(bolt[MAIN - 1][..3], foot.map(|part| part as f32));
            for pair in bolt.windows(2).filter(|pair| pair[1][3] > 0.0) {
                let long = (0..3)
                    .map(|at| (pair[1][at] - pair[0][at]).powi(2))
                    .sum::<f32>()
                    .sqrt();
                // (12 m if it were straight)
                assert!((2.0..90.0).contains(&long), "{number}: {long}");
            }
            assert!(bolt
                .iter()
                .all(|point| point[2] > -40.0 && point[2] < 860.0));
        }
        assert_ne!(channel(1, [0.0; 3], 800.0), channel(2, [0.0; 3], 800.0));
    }
}
