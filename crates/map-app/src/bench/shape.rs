//! The named shapes of a scene written by hand: the depth, the flow and the kind of water over
//! the ground, from a few numbers. A shape says what the water is at a point of the world
//! (`Shape::water`) and the height of the ground there (`Shape::ground`); nothing else of a
//! scene is a shape. Pure, so that a scenario's numbers are tested without a GPU.

use atrium_tiles::{SeaCurrent, WaterKind};

use crate::water_field::GridWater;
use crate::waves::{Beach, GENERATORS_BEACH};

/// How steep the banks of a channel, a pond or a canal go down: a metre of depth in this many
/// metres of ground. The generator's rivers go from the shore to their full depth in about five metres.
const BANK_RUN_PER_METRE_OF_DEPTH: f64 = 5.0;

/// What a shape is, with its numbers in metres, metres a second, or a plain slope (1 in `slope`).
#[derive(Debug, Clone, PartialEq)]
pub enum Shape {
    /// A beach facing west: sea to the west of `shore` (metres east), deepening from 0 at the
    /// shore along `bed` (by default the generator's: 1 in 50 to 1.5 m, 1 in 100 to 2.5 m); the land to
    /// the east rises 1 in `land`.
    Beach { bed: Beach, shore: f64, land: f64 },
    /// A straight channel along east-west with its middle line at `centre` metres north, `width` across,
    /// `depth` in the middle, and a current of `speed` m/s (east is positive).
    Channel {
        width: f64,
        depth: f64,
        speed: f64,
        centre: f64,
        kind: WaterKind,
    },
    /// A round pond at (`east`, `north`) with its `radius`, `depth` in the middle and no current.
    Pond {
        radius: f64,
        depth: f64,
        east: f64,
        north: f64,
        kind: WaterKind,
    },
    /// A river mouth: a channel (as `Channel`) running into a beach (as `Beach`) at its shore.
    /// The river is a lake to the east of the shore, and the channel goes on out to sea as a
    /// cut in the beach, as deep as the river is where the beach is shallower.
    Mouth {
        width: f64,
        depth: f64,
        speed: f64,
        centre: f64,
        bed: Beach,
        shore: f64,
        land: f64,
    },
    /// A rock in the water at (`east`, `north`): a flat top `radius` across from its middle, `top` metres over high
    /// water (under it if negative), its side going down `side` metres for each metre out (1 is 45 degrees, 5 nearly
    /// a wall). Its face takes the water of the other shapes down to it, and where it stands out of the water it is dry.
    Rock {
        east: f64,
        north: f64,
        radius: f64,
        top: f64,
        side: f64,
    },
}

/// The parts of a shape's line in a scenario file: its name and `key=value` words.
fn numbers(words: &[&str], allowed: &[&str]) -> Result<Vec<(String, String)>, String> {
    let mut pairs = Vec::new();
    for word in words {
        let (key, value) = word
            .split_once('=')
            .ok_or_else(|| format!("`{word}` is not `name=number`"))?;
        if !allowed.contains(&key) {
            return Err(format!(
                "`{key}` is not a number of this shape (it has {})",
                allowed.join(", ")
            ));
        }
        pairs.push((key.to_string(), value.to_string()));
    }
    Ok(pairs)
}

struct Numbers(Vec<(String, String)>);

impl Numbers {
    /// The bed these words say: `slope` and `outer` as 1 in that many, `knee` and `floor` in metres of
    /// depth, each the generator's where it is not said. A knee at or past the floor makes one slope.
    fn bed(&self) -> Result<Beach, String> {
        let floor = self.positive("floor", Some(GENERATORS_BEACH.floor))?;
        let knee = self.positive("knee", Some(GENERATORS_BEACH.knee.min(floor)))?;
        let slope = self.positive("slope", Some(1.0 / GENERATORS_BEACH.slope))?;
        let outer = self.positive("outer", Some(1.0 / GENERATORS_BEACH.outer_slope))?;
        Ok(Beach {
            slope: 1.0 / slope,
            knee: knee.min(floor),
            outer_slope: 1.0 / outer,
            floor,
        })
    }

    fn number(&self, key: &str, default: Option<f64>) -> Result<f64, String> {
        match self.0.iter().find(|(name, _)| name == key) {
            Some((_, value)) => value
                .parse::<f64>()
                .ok()
                .filter(|number| number.is_finite())
                .ok_or_else(|| format!("{key}={value} is not a number")),
            None => default.ok_or_else(|| format!("the shape needs {key}=<number>")),
        }
    }

    fn positive(&self, key: &str, default: Option<f64>) -> Result<f64, String> {
        let number = self.number(key, default)?;
        if number > 0.0 {
            Ok(number)
        } else {
            Err(format!("{key} must be more than 0, not {number}"))
        }
    }

    fn kind(&self, default: WaterKind) -> Result<WaterKind, String> {
        match self.0.iter().find(|(name, _)| name == "kind") {
            None => Ok(default),
            Some((_, value)) => match value.as_str() {
                "lake" => Ok(WaterKind::Lake),
                "pond" => Ok(WaterKind::Pond),
                "canal" => Ok(WaterKind::Canal),
                "ditch" => Ok(WaterKind::Ditch),
                "stream" => Ok(WaterKind::Stream),
                other => Err(format!(
                    "kind={other} is not lake, pond, canal, ditch or stream"
                )),
            },
        }
    }
}

impl Shape {
    /// A shape from the words of its line: `beach shore=0 land=20`, or `beach slope=50 knee=6 floor=6` for a
    /// bed of one slope.
    pub fn parse(line: &str) -> Result<Shape, String> {
        let words: Vec<&str> = line.split_whitespace().collect();
        let (name, rest) = words.split_first().ok_or("a shape has a name")?;
        match *name {
            "beach" => {
                let n = Numbers(numbers(
                    rest,
                    &["slope", "knee", "outer", "floor", "shore", "land"],
                )?);
                Ok(Shape::Beach {
                    bed: n.bed()?,
                    shore: n.number("shore", Some(0.0))?,
                    land: n.positive("land", Some(20.0))?,
                })
            }
            "channel" => {
                let n = Numbers(numbers(
                    rest,
                    &["width", "depth", "speed", "centre", "kind"],
                )?);
                Ok(Shape::Channel {
                    width: n.positive("width", None)?,
                    depth: n.positive("depth", None)?,
                    speed: n.number("speed", Some(0.0))?,
                    centre: n.number("centre", Some(0.0))?,
                    kind: n.kind(WaterKind::Lake)?,
                })
            }
            "pond" => {
                let n = Numbers(numbers(
                    rest,
                    &["radius", "depth", "east", "north", "kind"],
                )?);
                Ok(Shape::Pond {
                    radius: n.positive("radius", None)?,
                    depth: n.positive("depth", None)?,
                    east: n.number("east", Some(0.0))?,
                    north: n.number("north", Some(0.0))?,
                    kind: n.kind(WaterKind::Pond)?,
                })
            }
            "mouth" => {
                let n = Numbers(numbers(
                    rest,
                    &[
                        "width", "depth", "speed", "centre", "slope", "knee", "outer", "floor",
                        "shore", "land",
                    ],
                )?);
                Ok(Shape::Mouth {
                    width: n.positive("width", None)?,
                    depth: n.positive("depth", None)?,
                    speed: n.number("speed", None)?,
                    centre: n.number("centre", Some(0.0))?,
                    bed: n.bed()?,
                    shore: n.number("shore", Some(0.0))?,
                    land: n.positive("land", Some(20.0))?,
                })
            }
            "rock" => {
                let n = Numbers(numbers(rest, &["east", "north", "radius", "top", "side"])?);
                Ok(Shape::Rock {
                    east: n.number("east", Some(0.0))?,
                    north: n.number("north", Some(0.0))?,
                    radius: n.positive("radius", None)?,
                    top: n.number("top", Some(1.0))?,
                    side: n.positive("side", Some(1.0))?,
                })
            }
            other => Err(format!(
                "`{other}` is not a shape (beach, channel, pond, mouth, rock)"
            )),
        }
    }

    /// The water at a point of the world, `east` and `north` in metres, or `None` where there is none.
    pub fn water(&self, east: f64, north: f64) -> Option<GridWater> {
        match *self {
            Shape::Beach { bed, shore, .. } => {
                beach_depth(east, bed, shore).map(|depth| GridWater {
                    kind: WaterKind::Sea,
                    depth: depth as f32,
                    flow: [0.0; 2],
                    tide: 1.0,
                    fall_at_most: atrium_tiles::TIDE_RANGE_METRES as f32,
                    upstream: [crate::water_field::NOTHING_UPSTREAM; 2],
                    current: SeaCurrent::default(),
                })
            }
            Shape::Channel {
                width,
                depth,
                speed,
                centre,
                kind,
            } => channel_depth(north, width, depth, centre).map(|depth| GridWater {
                kind,
                depth: depth as f32,
                flow: [speed as f32, 0.0],
                // a faked river has no tide: the bench has no mouth of the generator's
                tide: 0.0,
                fall_at_most: atrium_tiles::TIDE_RANGE_METRES as f32,
                upstream: [crate::water_field::NOTHING_UPSTREAM; 2],
                current: SeaCurrent::default(),
            }),
            Shape::Pond {
                radius,
                depth,
                east: pond_east,
                north: pond_north,
                kind,
            } => {
                let away = (east - pond_east).hypot(north - pond_north);
                bank_depth(radius - away, depth).map(|depth| GridWater {
                    kind,
                    depth: depth as f32,
                    flow: [0.0; 2],
                    // a faked river has no tide: the bench has no mouth of the generator's
                    tide: 0.0,
                    fall_at_most: atrium_tiles::TIDE_RANGE_METRES as f32,
                    upstream: [crate::water_field::NOTHING_UPSTREAM; 2],
                    current: SeaCurrent::default(),
                })
            }
            Shape::Mouth {
                width,
                depth,
                speed,
                centre,
                bed,
                shore,
                ..
            } => {
                let river = channel_depth(north, width, depth, centre);
                if east >= shore {
                    river.map(|river| GridWater {
                        kind: WaterKind::Lake,
                        depth: river as f32,
                        flow: [speed as f32, 0.0],
                        // a faked river has no tide: the bench has no mouth of the generator's
                        tide: 0.0,
                        fall_at_most: atrium_tiles::TIDE_RANGE_METRES as f32,
                        upstream: [crate::water_field::NOTHING_UPSTREAM; 2],
                        current: SeaCurrent::default(),
                    })
                } else {
                    // the sea: the beach, with the river's cut in it as deep as the river
                    let beach = beach_depth(east, bed, shore);
                    let cut = river.map(|river| river.min(bed.floor));
                    match (beach, cut) {
                        (None, None) => None,
                        (beach, cut) => Some(GridWater {
                            kind: WaterKind::Sea,
                            depth: beach.unwrap_or(0.0).max(cut.unwrap_or(0.0)) as f32,
                            flow: [0.0; 2],
                            tide: 1.0,
                            fall_at_most: atrium_tiles::TIDE_RANGE_METRES as f32,
                            upstream: [crate::water_field::NOTHING_UPSTREAM; 2],
                            current: SeaCurrent::default(),
                        }),
                    }
                }
            }
            Shape::Rock { .. } => None,
        }
    }

    /// How high a rock's face stands at a point, in metres over high water (under it if negative), or `None` for a
    /// shape that is not a rock: the water of the other shapes is no deeper than this is under the water.
    pub fn rock_face(&self, east: f64, north: f64) -> Option<f64> {
        match *self {
            Shape::Rock {
                east: rock_east,
                north: rock_north,
                radius,
                top,
                side,
            } => {
                let away = (east - rock_east).hypot(north - rock_north);
                Some(top - (away - radius).max(0.0) * side)
            }
            _ => None,
        }
    }

    /// The height of the ground at a point, in metres above the water: 0 under water and on
    /// flat land, and rising behind a beach.
    pub fn ground(&self, east: f64, north: f64) -> f64 {
        match *self {
            Shape::Beach { shore, land, .. } | Shape::Mouth { shore, land, .. } => {
                ((east - shore) / land).max(0.0)
            }
            Shape::Rock { .. } => self.rock_face(east, north).unwrap_or(0.0).max(0.0),
            _ => 0.0,
        }
    }

    /// Whether the dry ground of the shape is sand (a beach has it) and not pasture.
    pub fn sandy(&self) -> bool {
        matches!(self, Shape::Beach { .. } | Shape::Mouth { .. })
    }
}

/// The depth of a beach at `east`, or `None` on the land: 0 at the shore.
fn beach_depth(east: f64, bed: Beach, shore: f64) -> Option<f64> {
    (east < shore).then(|| bed.depth(shore - east))
}

/// The depth over a bank that is `inside` metres from the edge of the water (negative: on the
/// land): the bank goes down at its slope to the full `depth`.
fn bank_depth(inside: f64, depth: f64) -> Option<f64> {
    (inside > 0.0).then(|| (inside / BANK_RUN_PER_METRE_OF_DEPTH).min(depth))
}

/// The depth of a channel `width` across with its middle at `centre`, at `north`.
fn channel_depth(north: f64, width: f64, depth: f64, centre: f64) -> Option<f64> {
    bank_depth(width / 2.0 - (north - centre).abs(), depth)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn one_slope_beach(slope: f64, floor: f64) -> Shape {
        Shape::parse(&format!("beach slope={slope} knee={floor} floor={floor}")).unwrap()
    }

    #[test]
    fn a_beach_deepens_one_metre_in_slope_metres_to_its_floor_and_rises_behind_the_shore() {
        let shape = one_slope_beach(50.0, 6.0);
        let depth = |east: f64| shape.water(east, 0.0).map(|water| water.depth);
        assert_eq!(depth(0.0), None, "the shore is where the water is not");
        assert!((depth(-0.5).unwrap() - 0.01).abs() < 1e-6);
        assert!((depth(-50.0).unwrap() - 1.0).abs() < 1e-6);
        assert!((depth(-299.0).unwrap() - 5.98).abs() < 1e-5);
        assert_eq!(depth(-1000.0), Some(6.0), "and no deeper than the floor");
        // the sea has no current; the land has no water and is higher and higher
        assert_eq!(shape.water(-10.0, 0.0).unwrap().flow, [0.0, 0.0]);
        assert_eq!(shape.water(10.0, 0.0), None);
        assert_eq!(shape.ground(-10.0, 0.0), 0.0);
        assert!((shape.ground(40.0, 0.0) - 2.0).abs() < 1e-9);
    }

    #[test]
    fn a_beach_with_no_numbers_is_the_generators_bed_with_its_two_slopes() {
        let shape = Shape::parse("beach").unwrap();
        let depth = |east: f64| shape.water(east, 0.0).map(|water| water.depth);
        assert!(
            (depth(-50.0).unwrap() - 1.0).abs() < 1e-6,
            "1 in 50 on the face"
        );
        assert!(
            (depth(-75.0).unwrap() - 1.5).abs() < 1e-6,
            "the knee, 75 m out"
        );
        assert!(
            (depth(-125.0).unwrap() - 2.0).abs() < 1e-6,
            "1 in 100 beyond it"
        );
        assert_eq!(depth(-175.0), Some(2.5));
        assert_eq!(depth(-1000.0), Some(2.5), "and the floor from there");
    }

    #[test]
    fn a_channel_is_as_wide_as_it_says_as_deep_in_the_middle_and_its_current_is_its_speed() {
        let shape = Shape::parse("channel width=60 depth=2 speed=-0.5 centre=10").unwrap();
        let at = |north: f64| shape.water(0.0, north);
        assert!(at(10.0).is_some());
        assert_eq!(at(10.0).unwrap().depth, 2.0);
        assert_eq!(at(10.0).unwrap().flow, [-0.5, 0.0]);
        assert_eq!(at(10.0).unwrap().kind, WaterKind::Lake);
        // 60 m across: 30 m each side of the middle line
        assert!(at(39.0).is_some());
        assert!(at(41.0).is_none());
        assert!(at(-19.0).is_some());
        assert!(at(-21.0).is_none());
        // the bank goes down at 1 in 5
        assert!((at(39.0).unwrap().depth - 0.2).abs() < 1e-6);
        // it is the same all along its length
        assert_eq!(shape.water(-500.0, 10.0), shape.water(500.0, 10.0));
    }

    #[test]
    fn a_pond_is_round_and_still() {
        let shape = Shape::parse("pond radius=12 depth=1 east=5 north=-3 kind=lake").unwrap();
        assert_eq!(shape.water(5.0, -3.0).unwrap().depth, 1.0);
        assert_eq!(shape.water(5.0, -3.0).unwrap().kind, WaterKind::Lake);
        assert!(shape.water(16.9, -3.0).is_some());
        assert!(shape.water(17.1, -3.0).is_none());
        assert!(shape.water(5.0, 8.9).is_some());
        assert!(shape.water(5.0, 9.1).is_none());
        assert_eq!(shape.water(5.0, 0.0).unwrap().flow, [0.0, 0.0]);
    }

    #[test]
    fn a_mouth_is_a_lake_with_a_current_in_the_east_and_the_sea_with_the_rivers_cut_in_the_west() {
        let shape =
            Shape::parse("mouth width=60 depth=1.5 speed=-0.5 slope=50 knee=6 floor=6 shore=0")
                .unwrap();
        let river = shape.water(40.0, 0.0).unwrap();
        assert_eq!(river.kind, WaterKind::Lake);
        assert_eq!(river.flow, [-0.5, 0.0]);
        assert_eq!(river.depth, 1.5);
        assert!(shape.water(40.0, 100.0).is_none(), "dry beside the river");
        // out to sea: the cut keeps the river's depth where the beach is shallower, no current
        let cut = shape.water(-20.0, 0.0).unwrap();
        assert_eq!(cut.kind, WaterKind::Sea);
        assert_eq!(cut.flow, [0.0, 0.0]);
        assert_eq!(cut.depth, 1.5);
        // beside the cut it is the beach, and further out the beach is the deeper
        let beside = shape.water(-20.0, 100.0).unwrap();
        assert!((beside.depth - 0.4).abs() < 1e-6);
        assert_eq!(shape.water(-250.0, 0.0).unwrap().depth, 5.0);
    }

    #[test]
    fn a_rock_is_dry_where_it_stands_out_and_its_face_goes_down_at_its_side() {
        let rock = Shape::parse("rock east=10 north=5 radius=4 top=2 side=2").unwrap();
        assert_eq!(rock.water(10.0, 5.0), None, "a rock is no water");
        assert_eq!(rock.rock_face(10.0, 5.0), Some(2.0));
        assert_eq!(
            rock.rock_face(14.0, 5.0),
            Some(2.0),
            "the top is flat to its radius"
        );
        assert_eq!(
            rock.rock_face(16.0, 5.0),
            Some(-2.0),
            "then 2 m down for each metre out"
        );
        assert_eq!(rock.ground(10.0, 5.0), 2.0);
        assert_eq!(rock.ground(16.0, 5.0), 0.0);
        assert_eq!(Shape::parse("beach").unwrap().rock_face(0.0, 0.0), None);
    }

    #[test]
    fn a_shape_says_what_is_wrong_with_its_line() {
        assert!(Shape::parse("beach slope=50 floor=6 depth=3")
            .unwrap_err()
            .contains("not a number of this shape"));
        assert!(Shape::parse("beach slope=0 floor=6")
            .unwrap_err()
            .contains("more than 0"));
        assert!(Shape::parse("beach slope=fifty floor=6")
            .unwrap_err()
            .contains("not a number"));
        assert!(Shape::parse("sandbank")
            .unwrap_err()
            .contains("not a shape"));
        assert!(Shape::parse("pond radius=3 depth=1 kind=sea")
            .unwrap_err()
            .contains("kind=sea"));
        assert!(Shape::parse("pond radius")
            .unwrap_err()
            .contains("name=number"));
    }

    #[test]
    fn only_a_beach_and_a_mouth_are_sandy() {
        assert!(one_slope_beach(50.0, 6.0).sandy());
        assert!(!Shape::parse("pond radius=3 depth=1").unwrap().sandy());
    }
}
