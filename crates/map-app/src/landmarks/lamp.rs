//! The light of a lighthouse by night: what a lighthouse's light is (`Beacon`, each kind's in its own file),
//! where the lamps on the map are (`Lamp`, `lamps_on`), and what the pass over the frame is told of them at a
//! moment (`told`). Pure: the frame's shader draws the light in the haze from what it is told here
//! (`lamp_light` in `passes.wgsl`).
//!
//! A lighthouse's beam is seen as the haze it lights: the air scatters a little of the light towards the eye
//! all along the beam, so a beam that sweeps over the map shows as a pale shaft from the lantern, and the
//! lantern itself as a glow. The ground is not lit: the beam is aimed at the horizon from tens of metres up.

use atrium_tiles::LandmarkKind;

/// What a lighthouse's light is: how high its lamp is and how it shows.
pub struct Beacon {
    /// How high the middle of its lantern is over the tower's foot, as a share of its height (`Form::height`).
    pub lamp_at: f64,
    pub character: Character,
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
/// from the way the tower is turned (`Landmark::turn`, east when it is not), and its colour. A light of the
/// Weser's mouth (Alte Weser, "F WRG", Wikipedia): white along the way in, red and green to either side; the
/// bearings are by eye, as the map has no fairway, and it is dark towards the land behind. The generator turns the
/// tower to face out to sea from the beach it stands off.
pub const SECTORS: [(f64, f64, [f32; 3]); 3] = [
    (-15.0, 15.0, [1.0, 0.96, 0.86]),
    (15.0, 120.0, [1.0, 0.25, 0.18]),
    (-120.0, -15.0, [0.25, 1.0, 0.45]),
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

/// The frame pass's words for the lamps (`lamps` in `passes.wgsl`): for each, two. The first: the lamp's place
/// and how much it shows (0 none); the second: 0, the way its first beam points now (radians counter-clockwise
/// from east), the radians from one beam to the next and how many beams, for a turning light, or 1 and the
/// way its tower is turned for a light of sectors.
pub type Told = [[f32; 4]; 2 * MOST];

/// What the pass is told of `lamps` at `seconds` on the clock, when they show `shows` (`Light::lamps`): the
/// `MOST` nearest to `looked_at` (east, north), the rest none.
pub fn told(lamps: &[Lamp], seconds: f64, shows: f32, looked_at: [f64; 2]) -> Told {
    let mut told = [[0.0; 4]; 2 * MOST];
    if shows <= 0.0 {
        return told;
    }
    let mut nearest: Vec<&Lamp> = lamps.iter().collect();
    let away = |lamp: &Lamp| (lamp.at[0] - looked_at[0]).hypot(lamp.at[1] - looked_at[1]);
    nearest.sort_by(|one, other| away(one).total_cmp(&away(other)));
    for (index, lamp) in nearest.into_iter().take(MOST).enumerate() {
        let [east, north, up] = lamp.at.map(|part| part as f32);
        told[2 * index] = [east, north, up, shows];
        told[2 * index + 1] = match lamp.beacon.character {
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
        | LandmarkKind::GroyneStones => None,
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
    };
    static FIXED: Beacon = Beacon {
        lamp_at: 0.9,
        character: Character::Sectors,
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
        assert_eq!(told(&lamps, 1.0, 0.0, [0.0, 0.0]), [[0.0; 4]; 2 * MOST]);
        let night = told(&lamps, 2.5, 0.8, [0.0, 0.0]);
        let easts: Vec<f32> = (0..MOST).map(|index| night[2 * index][0]).collect();
        assert_eq!(
            easts,
            [10.0, 300.0, 500.0, 700.0],
            "the far one is left out"
        );
        assert!((0..MOST).all(|index| night[2 * index][3] == 0.8));
        assert_eq!(night[1], [1.0, 0.0, 0.0, 0.0], "a light of sectors");
        assert_eq!(night[3][0], 0.0);
        assert_eq!(night[3][3], 2.0, "two beams");
        assert!((night[3][2] - 0.9).abs() < 1e-6);
        assert!((f64::from(night[3][1]) - beam_way(0.0, 10.0, 2.5)).abs() < 1e-5);
    }

    #[test]
    fn the_lighthouses_have_a_light_and_nothing_else_does() {
        assert!(beacon(LandmarkKind::Lighthouse).is_some());
        assert!(beacon(LandmarkKind::OffshoreLighthouse).is_some());
        assert!(beacon(LandmarkKind::BeachPost).is_none());
        assert!(beacon(LandmarkKind::RoundBale).is_none());
    }
}
