//! The light of a lighthouse by night: what a lighthouse's light is (`Beacon`, each kind's in its own file),
//! where the lamps on the map are (`Lamp`, `lamps_on`), and what the pass over the frame is told of them at a
//! moment (`told`). Pure: the frame's shader draws the light in the haze from what it is told here
//! (`lamp_light` in `passes.wgsl`).
//!
//! A lighthouse's beam is seen as the haze it lights: the air scatters a little of the light towards the eye
//! all along the beam, so a beam that sweeps over the map shows as a pale shaft from the lantern, and the
//! lantern itself as a glow. It also lights what it falls on, by its real brightness (`intensity`): the beam is
//! aimed at the horizon from tens of metres up, so near the tower little of it reaches the ground, and further
//! out it falls on what faces it, a dune's side, a tree, the waves' faces.

use atrium_tiles::LandmarkKind;

/// What a lighthouse's light is: how high its lamp is, how it shows and how far it is seen.
pub struct Beacon {
    /// How high the middle of its lantern is over the tower's foot, as a share of its height (`Form::height`).
    pub lamp_at: f64,
    pub character: Character,
    /// How far its white light is seen on a clear night, in nautical miles, as the light lists give it (its
    /// nominal range): how bright it is (`intensity`).
    pub range_miles: f64,
}

/// How bright a light seen `range_miles` nautical miles off on a clear night is, in candela: its nominal range by
/// IALA's rule from Allard's law, I = 3.43e6 E D^2 T^-D, with the eye's threshold at night E = 2e-7 lux and the
/// air's transmissivity T = 0.74 a mile (a visibility of 10 miles; IALA Recommendation E-200-2). The Alte Weser,
/// 23 miles, comes to 370 000 cd, where its list gives 424 000.
pub fn intensity(range_miles: f64) -> f64 {
    3.43e6 * 2.0e-7 * range_miles * range_miles * 0.74_f64.powf(-range_miles)
}

/// How a light shows, as the light lists give it (a light's character).
pub enum Character {
    /// A light that turns: white beams, each `apart` radians behind the one before, going round once in
    /// `period` seconds, clockwise seen from above. Seen from afar it flashes once for each beam each period.
    Turning { beams: u32, apart: f64, period: f64 },
    /// A fixed light whose colour is that of the sector it is seen from (`SECTORS`); dark outside them.
    Sectors,
}

/// The sectors of a fixed light: from and to which bearing from the lamp each is, in degrees counter-clockwise
/// from the way the tower is turned (`Landmark::turn`, east when it is not), its colour, and how far it is seen in
/// nautical miles. A light of the Weser's mouth (Alte Weser, "F WRG", Wikipedia; white 22 or 23 miles, red 19,
/// green 17, the Lighthouse Digest's list): white along the way in, red and green to either side; the bearings
/// are by eye, as the map has no fairway, and it is dark towards the land behind. The generator turns the tower to
/// face out to sea from the beach it stands off.
pub const SECTORS: [(f64, f64, [f32; 3], f64); 3] = [
    (-15.0, 15.0, [1.0, 0.96, 0.86], 23.0),
    (15.0, 120.0, [1.0, 0.25, 0.18], 19.0),
    (-120.0, -15.0, [0.25, 1.0, 0.45], 17.0),
];

/// A lamp on the map: the middle of its lantern (east, north, up, metres), the way its tower is turned, and its
/// light.
#[derive(Clone, Copy)]
pub struct Lamp {
    pub at: [f64; 3],
    pub turn: f64,
    pub beacon: &'static Beacon,
}

impl std::fmt::Debug for Lamp {
    fn fmt(&self, formatter: &mut std::fmt::Formatter) -> std::fmt::Result {
        formatter
            .debug_struct("Lamp")
            .field("at", &self.at)
            .field("turn", &self.turn)
            .finish()
    }
}

impl PartialEq for Lamp {
    fn eq(&self, other: &Lamp) -> bool {
        self.at == other.at && self.turn == other.turn && std::ptr::eq(self.beacon, other.beacon)
    }
}

/// How many lamps the frame's pass is told of at most: the nearest to where the camera looks. A map has two.
pub const MOST: usize = 4;

/// How many words the pass is told of each lamp.
pub const WORDS: usize = 3;

/// The frame pass's words for the lamps (`lamps` in `passes.wgsl`): for each, three. The first: the lamp's place
/// and how much it shows (0 none); the second: 0, the way its first beam points now (radians counter-clockwise
/// from east), the radians from one beam to the next and how many beams, for a turning light, or 1 and the
/// way its tower is turned for a light of sectors; the third: how bright its white light is (`intensity`,
/// candela; a sector's own is in the pass's `SECTORS`), and the root mean square slope of the sea's waves (what
/// of the waves faces the lamp).
pub type Told = [[f32; 4]; WORDS * MOST];

/// What the pass is told of `lamps` at `seconds` on the clock, when they show `shows` (`Light::lamps`): the
/// `MOST` nearest to `looked_at` (east, north), the rest none; the sea's waves have slopes of `sea_slope` (root
/// mean square, `waves::sea_slope`).
pub fn told(lamps: &[Lamp], seconds: f64, shows: f32, looked_at: [f64; 2], sea_slope: f64) -> Told {
    let mut told = [[0.0; 4]; WORDS * MOST];
    if shows <= 0.0 {
        return told;
    }
    let mut nearest: Vec<&Lamp> = lamps.iter().collect();
    let away = |lamp: &Lamp| (lamp.at[0] - looked_at[0]).hypot(lamp.at[1] - looked_at[1]);
    nearest.sort_by(|one, other| away(one).total_cmp(&away(other)));
    for (index, lamp) in nearest.into_iter().take(MOST).enumerate() {
        let [east, north, up] = lamp.at.map(|part| part as f32);
        told[WORDS * index] = [east, north, up, shows];
        told[WORDS * index + 2] = [
            intensity(lamp.beacon.range_miles) as f32,
            sea_slope as f32,
            0.0,
            0.0,
        ];
        told[WORDS * index + 1] = match lamp.beacon.character {
            Character::Turning {
                beams,
                apart,
                period,
            } => [
                0.0,
                beam_way(lamp.turn, period, seconds) as f32,
                apart as f32,
                beams as f32,
            ],
            Character::Sectors => [1.0, lamp.turn as f32, 0.0, 0.0],
        };
    }
    told
}

/// The way the first beam of a light turning once in `period` seconds points `seconds` after the clock's
/// start, in radians counter-clockwise from east and from 0 to a whole turn: clockwise from the tower's own way.
pub fn beam_way(turn: f64, period: f64, seconds: f64) -> f64 {
    let whole = std::f64::consts::TAU;
    (turn - whole * (seconds / period).fract()).rem_euclid(whole)
}

/// The kinds of landmark with a light, and the light.
pub fn beacon(kind: LandmarkKind) -> Option<&'static Beacon> {
    match kind {
        LandmarkKind::Lighthouse => Some(&super::lighthouse::BEACON),
        LandmarkKind::OffshoreLighthouse => Some(&super::offshore_lighthouse::BEACON),
        LandmarkKind::BeachPost
        | LandmarkKind::RoundBale
        | LandmarkKind::GroynePoles
        | LandmarkKind::GroyneStones
        | LandmarkKind::ChalkBlocks
        | LandmarkKind::ChalkSingles
        | LandmarkKind::SlateBoulders => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    static TURNING: Beacon = Beacon {
        lamp_at: 0.9,
        character: Character::Turning {
            beams: 2,
            apart: 0.9,
            period: 10.0,
        },
        range_miles: 29.0,
    };
    static FIXED: Beacon = Beacon {
        lamp_at: 0.9,
        character: Character::Sectors,
        range_miles: 23.0,
    };

    fn lamp(east: f64, beacon: &'static Beacon) -> Lamp {
        Lamp {
            at: [east, 0.0, 30.0],
            turn: 0.0,
            beacon,
        }
    }

    #[test]
    fn a_turning_light_goes_round_once_a_period_clockwise_from_its_tower_s_way() {
        assert_eq!(beam_way(1.0, 10.0, 0.0), 1.0);
        let quarter = beam_way(0.0, 10.0, 2.5);
        assert!(
            (quarter - 1.5 * std::f64::consts::PI).abs() < 1e-9,
            "{quarter}"
        );
        for seconds in [0.0, 3.0, 9.9, 10.0, 1234.5] {
            let way = beam_way(0.5, 10.0, seconds);
            assert!((0.0..std::f64::consts::TAU).contains(&way));
            assert!((way - beam_way(0.5, 10.0, seconds + 10.0)).abs() < 1e-6);
        }
    }

    #[test]
    fn by_day_no_lamp_is_told_of_and_by_night_the_nearest_are_with_their_light() {
        let lamps = [
            lamp(900.0, &TURNING),
            lamp(10.0, &FIXED),
            lamp(500.0, &TURNING),
            lamp(700.0, &TURNING),
            lamp(300.0, &TURNING),
        ];
        assert_eq!(
            told(&lamps, 1.0, 0.0, [0.0, 0.0], 0.1),
            [[0.0; 4]; WORDS * MOST]
        );
        let night = told(&lamps, 2.5, 0.8, [0.0, 0.0], 0.1);
        let easts: Vec<f32> = (0..MOST).map(|index| night[WORDS * index][0]).collect();
        assert_eq!(
            easts,
            [10.0, 300.0, 500.0, 700.0],
            "the far one is left out"
        );
        assert!((0..MOST).all(|index| night[WORDS * index][3] == 0.8));
        assert_eq!(night[1], [1.0, 0.0, 0.0, 0.0], "a light of sectors");
        let turning = WORDS + 1;
        assert_eq!(night[turning][0], 0.0);
        assert_eq!(night[turning][3], 2.0, "two beams");
        assert!((night[turning][2] - 0.9).abs() < 1e-6);
        assert!((f64::from(night[turning][1]) - beam_way(0.0, 10.0, 2.5)).abs() < 1e-5);
        assert_eq!(night[WORDS + 2][0], intensity(29.0) as f32);
        assert_eq!(night[2][0], intensity(23.0) as f32);
        assert_eq!(night[2][1], 0.1, "the sea's slope");
    }

    #[test]
    fn a_light_s_brightness_is_its_nominal_range_by_allard_s_law() {
        // the Alte Weser: 23 miles, 424 000 cd in its list
        let alte_weser = intensity(23.0);
        assert!((alte_weser / 424_000.0 - 1.0).abs() < 0.15, "{alte_weser}");
        // a light seen twice as far is far more than four times as bright, as the air takes its light
        assert!(intensity(29.0) > 9.0 * intensity(23.0) / 1.0 && intensity(29.0) > 3.0e6);
        assert!(intensity(17.0) < intensity(19.0) && intensity(19.0) < intensity(23.0));
    }

    #[test]
    fn the_lighthouses_have_a_light_and_nothing_else_does() {
        assert!(beacon(LandmarkKind::Lighthouse).is_some());
        assert!(beacon(LandmarkKind::OffshoreLighthouse).is_some());
        assert!(beacon(LandmarkKind::BeachPost).is_none());
        assert!(beacon(LandmarkKind::RoundBale).is_none());
    }
}
