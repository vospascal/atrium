//! The ground map: what every sixth of every hex is for the purposes of
//! regions, borders and the path. A tile only has a kind; a kind with a ground
//! role (land, open water) is its own ground in all six sixths. A hex of any
//! other role takes grounds from the land beside it: a pond has one side of all
//! six sixths, and a line hex has one side for each stretch of sixths between
//! two of its line directions, so a ditch between a pasture and a crop field
//! has pasture on one bank and crop on the other.
//!
//! The map still stores one kind per tile. Sides are computed from the lines,
//! never stored, and a side's ground is always land.
//!
//! A side is decided by votes: every half-edge on its rim that faces a sixth
//! of a neighbouring hex whose ground is known and is land gives one vote for
//! that ground. The decision goes in rounds, so that it does not depend on the
//! order the hexes are visited: round one hears only the land hexes, each later
//! round hears what the earlier rounds decided, and every side of a round is
//! decided from the state before the round. A side with no vote when a round
//! changes nothing takes the land nearest its hex.

use std::collections::BTreeMap;

use crate::api::TileMap;
use crate::hex::Hex;
use crate::kinds::{rules, Role, TileKind, FALLBACK_GROUND};
use crate::layout::links::Links;
use crate::layout::sixths::Sixth;

/// What a sixth is: a kind whose role is land or open water.
pub(crate) type Ground = TileKind;

#[derive(Debug)]
pub(crate) struct Grounds {
    kinds: BTreeMap<Hex, TileKind>,
    sixths: BTreeMap<Hex, [Ground; 6]>,
}

/// A stretch of sixths of one hex that share one ground: a side of a line, or all of a pond.
struct Side {
    hex: Hex,
    corners: Vec<usize>,
}

impl Grounds {
    pub(crate) fn new(map: &TileMap, links: &Links) -> Grounds {
        let kinds: BTreeMap<Hex, TileKind> = map.hexes().collect();
        let mut known: BTreeMap<Hex, [Option<Ground>; 6]> = kinds
            .iter()
            .map(|(hex, kind)| {
                let own = rules(*kind).role.is_ground().then_some(*kind);
                (*hex, [own; 6])
            })
            .collect();
        let sides = sides(&kinds, links);
        let mut undecided: Vec<usize> = (0..sides.len()).collect();
        loop {
            let decided: Vec<(usize, Ground)> = undecided
                .iter()
                .filter_map(|index| winner(&sides[*index], &known).map(|ground| (*index, ground)))
                .collect();
            if decided.is_empty() {
                break;
            }
            for (index, ground) in &decided {
                assign(&sides[*index], *ground, &mut known);
            }
            undecided.retain(|index| decided.iter().all(|(done, _)| done != index));
        }
        for index in undecided {
            assign(
                &sides[index],
                bank_ground(map, sides[index].hex),
                &mut known,
            );
        }
        let sixths = known
            .into_iter()
            .map(|(hex, grounds)| {
                (
                    hex,
                    grounds.map(|ground| ground.expect("every sixth has a ground")),
                )
            })
            .collect();
        Grounds { kinds, sixths }
    }

    /// The kind of tile at `hex`; `None` where there is no hex.
    pub(crate) fn kind(&self, hex: Hex) -> Option<TileKind> {
        self.kinds.get(&hex).copied()
    }

    /// The ground of the sixth of `corner` of `hex`; `None` where there is no hex.
    pub(crate) fn ground(&self, hex: Hex, corner: usize) -> Option<Ground> {
        self.sixths.get(&hex).map(|grounds| grounds[corner % 6])
    }

    /// The ground at the door of `hex` in `direction`, which must not be a line
    /// direction of the hex: the two sixths beside such a door have one ground.
    pub(crate) fn at_door(&self, hex: Hex, direction: usize) -> Option<Ground> {
        let beside = self.sixths.get(&hex)?;
        debug_assert_eq!(
            beside[direction % 6],
            beside[(direction + 1) % 6],
            "the sixths beside a door that is not a line direction have one ground"
        );
        Some(beside[direction % 6])
    }

    /// Every sixth and its ground, in a fixed order.
    pub(crate) fn sixths(&self) -> impl Iterator<Item = (Sixth, Ground)> + '_ {
        self.sixths.iter().flat_map(|(hex, grounds)| {
            grounds
                .iter()
                .enumerate()
                .map(move |(corner, ground)| (Sixth::new(*hex, corner), *ground))
        })
    }

    /// Every hex and its kind, in a fixed order.
    pub(crate) fn kinds(&self) -> impl Iterator<Item = (Hex, TileKind)> + '_ {
        self.kinds.iter().map(|(hex, kind)| (*hex, *kind))
    }

    /// Whether the edge of `hex` in `direction` is on the rim of the map: there is no hex beyond it.
    pub(crate) fn on_rim(&self, hex: Hex, direction: usize) -> bool {
        !self.kinds.contains_key(&hex.neighbour(direction))
    }
}

/// The sides to decide: one for each stretch of sixths between two line
/// directions of a line hex, and one for each pond, in hex order. The
/// directions include the doors of narrower lines that run into the hex (its
/// feeders), so a ditch running into a canal has its own banks, cut from the
/// canal's.
fn sides(kinds: &BTreeMap<Hex, TileKind>, links: &Links) -> Vec<Side> {
    let mut sides = Vec::new();
    for (hex, kind) in kinds {
        match rules(*kind).role {
            Role::Pool(_) => sides.push(Side {
                hex: *hex,
                corners: (0..6).collect(),
            }),
            Role::Line(_) => {
                let directions = links.get(*hex).map(|line_hex| line_hex.directions());
                let directions = directions.expect("a line hex has line directions");
                for (index, from) in directions.iter().enumerate() {
                    let to = directions[(index + 1) % directions.len()];
                    // After direction `from` come the sixths from + 1 up to and
                    // including `to`: spoke `d` lies between sixths `d` and `d + 1`.
                    let count = (to + 6 - from) % 6;
                    sides.push(Side {
                        hex: *hex,
                        corners: (1..=count).map(|step| (from + step) % 6).collect(),
                    });
                }
            }
            Role::Ground(_) | Role::OpenWater(_) => {}
        }
    }
    sides
}

/// The land that gets most votes from the half-edges on the side's rim; the
/// earlier kind in `TileKind::ALL` on a tie; `None` when there is no vote.
fn winner(side: &Side, known: &BTreeMap<Hex, [Option<Ground>; 6]>) -> Option<Ground> {
    let mut votes: BTreeMap<Ground, usize> = BTreeMap::new();
    for corner in &side.corners {
        // The sixth's half-edges are its sides 1 and 2.
        for half_edge in &Sixth::new(side.hex, *corner).sides()[1..=2] {
            let across = half_edge.across;
            let ground = known
                .get(&across.hex)
                .and_then(|grounds| grounds[across.corner]);
            if let Some(ground) = ground.filter(|ground| is_land(*ground)) {
                *votes.entry(ground).or_default() += 1;
            }
        }
    }
    let mut best: Option<(Ground, usize)> = None;
    for kind in TileKind::ALL {
        let count = votes.get(&kind).copied().unwrap_or(0);
        if count > best.map_or(0, |(_, most)| most) {
            best = Some((kind, count));
        }
    }
    best.map(|(ground, _)| ground)
}

fn is_land(ground: Ground) -> bool {
    matches!(rules(ground).role, Role::Ground(_))
}

fn assign(side: &Side, ground: Ground, known: &mut BTreeMap<Hex, [Option<Ground>; 6]>) {
    let sixths = known.get_mut(&side.hex).expect("a side is in the map");
    for corner in &side.corners {
        sixths[*corner] = Some(ground);
    }
}

/// The ground a side that no neighbour could vote for has: the land kind (not
/// open water) most common among the nearest ring of land round the hex, the
/// earlier kind in `TileKind::ALL` on a tie; the fallback ground when the map
/// has no land.
fn bank_ground(map: &TileMap, hex: Hex) -> TileKind {
    let land: Vec<(i32, TileKind)> = map
        .hexes()
        .filter(|(_, kind)| matches!(rules(*kind).role, Role::Ground(_)))
        .map(|(other, kind)| (hex.distance(other), kind))
        .collect();
    let Some(nearest) = land.iter().map(|(distance, _)| *distance).min() else {
        return FALLBACK_GROUND;
    };
    let mut best = (FALLBACK_GROUND, 0);
    for kind in TileKind::ALL {
        let count = land
            .iter()
            .filter(|(distance, found)| *distance == nearest && *found == kind)
            .count();
        if count > best.1 {
            best = (kind, count);
        }
    }
    best.0
}

#[cfg(test)]
mod tests {
    use super::*;

    fn first_of(map: &TileMap, wanted: TileKind) -> Hex {
        map.hexes().find(|(_, kind)| *kind == wanted).unwrap().0
    }

    fn grounds_of(map: &TileMap) -> Grounds {
        Grounds::new(map, &Links::new(map, 1))
    }

    /// The grounds of the six sixths of `hex`, by corner.
    fn sixths_of(grounds: &Grounds, hex: Hex) -> Vec<TileKind> {
        (0..6)
            .map(|corner| grounds.ground(hex, corner).unwrap())
            .collect()
    }

    #[test]
    fn a_pond_and_a_line_take_their_banks_and_a_lake_is_its_own_ground() {
        let map = TileMap::parse(".. pa pa pa\n pa po pa la\n.. pa st pa\n").unwrap();
        let grounds = grounds_of(&map);
        let pond = first_of(&map, TileKind::Pond);
        let stream = first_of(&map, TileKind::Stream);
        let lake = first_of(&map, TileKind::Lake);
        assert_eq!(sixths_of(&grounds, pond), [TileKind::Pasture; 6]);
        assert_eq!(sixths_of(&grounds, stream), [TileKind::Pasture; 6]);
        assert_eq!(sixths_of(&grounds, lake), [TileKind::Lake; 6]);
        assert_eq!(grounds.kind(pond), Some(TileKind::Pond));
        assert_eq!(grounds.ground(Hex::new(50, 50), 0), None);
        assert_eq!(grounds.at_door(Hex::new(50, 50), 0), None);
    }

    #[test]
    fn a_pond_takes_the_most_common_land_round_it_and_a_tie_goes_to_the_earlier_kind() {
        // Four wood and two heath round the pond: wood.
        let map = TileMap::parse(".. wo he\n wo po he\n.. wo wo\n").unwrap();
        let pond = first_of(&map, TileKind::Pond);
        assert_eq!(sixths_of(&grounds_of(&map), pond), [TileKind::Wood; 6]);
        // Three and three: crop comes before wood in `ALL`.
        let map = TileMap::parse(".. wo cr\n wo po cr\n.. wo cr\n").unwrap();
        let pond = first_of(&map, TileKind::Pond);
        assert_eq!(sixths_of(&grounds_of(&map), pond), [TileKind::Crop; 6]);
        // Open water round it does not count.
        let map = TileMap::parse("la la\n po pa\n").unwrap();
        let pond = first_of(&map, TileKind::Pond);
        assert_eq!(sixths_of(&grounds_of(&map), pond), [TileKind::Pasture; 6]);
    }

    #[test]
    fn a_pond_with_no_land_beside_it_hears_what_the_other_ponds_decided() {
        // The middle pond has only ponds beside it: round two, from the two
        // outer ones, which took the crop and the heath; a tie goes to crop.
        let map = TileMap::parse("cr po po po he\n").unwrap();
        let grounds = grounds_of(&map);
        let ponds: Vec<Hex> = map
            .hexes()
            .filter(|(_, kind)| *kind == TileKind::Pond)
            .map(|(hex, _)| hex)
            .collect();
        assert_eq!(sixths_of(&grounds, ponds[0]), [TileKind::Crop; 6]);
        assert_eq!(sixths_of(&grounds, ponds[2]), [TileKind::Heath; 6]);
        assert_eq!(sixths_of(&grounds, ponds[1]), [TileKind::Crop; 6]);
    }

    /// A ditch hex with pasture to the north and crop to the south, in a map of
    /// row-long fields, and its hex.
    fn ditch_between_fields() -> (TileMap, Hex) {
        let map = TileMap::parse("pa pa pa\n pa pa pa\ndi di di\n cr cr cr\ncr cr cr\n").unwrap();
        let middle = map
            .hexes()
            .filter(|(_, kind)| *kind == TileKind::Ditch)
            .nth(1)
            .unwrap()
            .0;
        (map, middle)
    }

    #[test]
    fn each_side_of_a_ditch_takes_the_land_on_its_own_side() {
        let (map, ditch) = ditch_between_fields();
        let grounds = grounds_of(&map);
        // Doors 0 and 3 are the line directions; sixths 1, 2 and 3 are the north side.
        assert_eq!(
            sixths_of(&grounds, ditch),
            [
                TileKind::Crop,
                TileKind::Pasture,
                TileKind::Pasture,
                TileKind::Pasture,
                TileKind::Crop,
                TileKind::Crop
            ]
        );
        // A door that is not a line direction has one ground on both its sixths.
        assert_eq!(grounds.at_door(ditch, 1), Some(TileKind::Pasture));
        assert_eq!(grounds.at_door(ditch, 2), Some(TileKind::Pasture));
        assert_eq!(grounds.at_door(ditch, 4), Some(TileKind::Crop));
        assert_eq!(grounds.at_door(ditch, 5), Some(TileKind::Crop));
    }

    #[test]
    fn the_inner_side_of_a_bend_of_two_sixths_takes_the_ground_of_the_one_neighbour_it_faces() {
        // A stream that runs from the east door to the north-west door, a bend of
        // 120 degrees: the inner side is sixths 1 and 2, which face the
        // north-east neighbour (crop) over two half-edges each, and the two
        // stream hexes over one each. The outer side faces pasture.
        let centre = Hex::new(2, 2);
        let special = [
            (centre, TileKind::Stream),
            (centre.neighbour(0), TileKind::Stream),
            (centre.neighbour(2), TileKind::Stream),
            (centre.neighbour(1), TileKind::Crop),
        ];
        let (map, at) = crate::layout::tests::surrounded(&special);
        let grounds = grounds_of(&map);
        let sixths = sixths_of(&grounds, at[0]);
        assert_eq!(sixths[1], TileKind::Crop);
        assert_eq!(sixths[2], TileKind::Crop);
        for outer in [3, 4, 5, 0] {
            assert_eq!(sixths[outer], TileKind::Pasture, "sixth {outer}");
        }
    }

    #[test]
    fn the_inner_side_of_a_bend_of_one_sixth_takes_its_ground_across_its_half_edges() {
        // A stream from the east door to the north-east door, a bend of 60
        // degrees: the inner side is the one sixth between them, and no whole
        // edge of it faces anything. Its two half-edges face the stream hex to
        // the east, whose own inner side is no help in round one, and a pond to
        // the north-east, which has heath round it and so takes heath in round
        // one. In round two the inner side hears the pond. The nearest land
        // round the stream, which is what it would take if nothing had voted,
        // is pasture.
        let centre = Hex::new(2, 2);
        let east = centre.neighbour(0);
        let pond = centre.neighbour(1);
        let mut special = vec![
            (centre, TileKind::Stream),
            (east, TileKind::Stream),
            (pond, TileKind::Pond),
        ];
        for direction in 0..6 {
            let beside = pond.neighbour(direction);
            if beside != centre && beside != east {
                special.push((beside, TileKind::Heath));
            }
        }
        let (map, at) = crate::layout::tests::surrounded(&special);
        let grounds = grounds_of(&map);
        assert_eq!(sixths_of(&grounds, at[2]), [TileKind::Heath; 6]);
        assert_eq!(grounds.ground(at[0], 1), Some(TileKind::Heath));
        // The east hex's inner side faces the stream and the pond too.
        assert_eq!(grounds.ground(at[1], 3), Some(TileKind::Heath));
        assert_eq!(bank_ground(&map, at[0]), TileKind::Pasture);
        // The outer side of the bend faces pasture.
        assert_eq!(grounds.ground(at[0], 4), Some(TileKind::Pasture));
    }

    #[test]
    fn a_triangle_of_stream_hexes_has_nothing_to_hear_on_its_inner_sides_and_takes_the_nearest_land(
    ) {
        // Three stream hexes beside each other: each one's inner sixth faces
        // only the other two, so no round decides it and it takes the land
        // nearest it, pasture.
        let centre = Hex::new(2, 2);
        let special = [
            (centre, TileKind::Stream),
            (centre.neighbour(0), TileKind::Stream),
            (centre.neighbour(1), TileKind::Stream),
        ];
        let (map, at) = crate::layout::tests::surrounded(&special);
        let grounds = grounds_of(&map);
        assert_eq!(grounds.ground(at[0], 1), Some(TileKind::Pasture));
        assert_eq!(grounds.ground(at[1], 3), Some(TileKind::Pasture));
        assert_eq!(grounds.ground(at[2], 5), Some(TileKind::Pasture));
    }

    #[test]
    fn a_line_with_no_land_to_hear_takes_the_nearest_land_or_the_fallback() {
        // A lone stream hex in a lake: no land at all, so pasture.
        let map = TileMap::parse("la la\n la st\n").unwrap();
        let stream = first_of(&map, TileKind::Stream);
        assert_eq!(sixths_of(&grounds_of(&map), stream), [TileKind::Pasture; 6]);
        // Beside lakes only, but heath two hexes away: heath.
        let map = TileMap::parse("he la st la\n").unwrap();
        let stream = first_of(&map, TileKind::Stream);
        assert_eq!(sixths_of(&grounds_of(&map), stream), [TileKind::Heath; 6]);
    }

    #[test]
    fn what_a_round_decides_does_not_depend_on_the_order_the_hexes_are_visited() {
        // The same map written the other way round decides every side the same.
        let map = TileMap::parse("pa st st cr\n pa st st cr\n").unwrap();
        let mirrored = TileMap::parse("cr st st pa\n cr st st pa\n").unwrap();
        let grounds = grounds_of(&map);
        let other = grounds_of(&mirrored);
        let streams: Vec<Hex> = map
            .hexes()
            .filter(|(_, kind)| *kind == TileKind::Stream)
            .map(|(hex, _)| hex)
            .collect();
        let other_streams: Vec<Hex> = mirrored
            .hexes()
            .filter(|(_, kind)| *kind == TileKind::Stream)
            .map(|(hex, _)| hex)
            .collect();
        let counts = |grounds: &Grounds, hexes: &[Hex], wanted: TileKind| -> usize {
            hexes
                .iter()
                .map(|hex| {
                    sixths_of(grounds, *hex)
                        .into_iter()
                        .filter(|ground| *ground == wanted)
                        .count()
                })
                .sum()
        };
        for wanted in [TileKind::Pasture, TileKind::Crop] {
            assert_eq!(
                counts(&grounds, &streams, wanted),
                counts(&other, &other_streams, wanted)
            );
        }
        // A ground of a side is always land.
        for hex in &streams {
            for ground in sixths_of(&grounds, *hex) {
                assert!(matches!(rules(ground).role, Role::Ground(_)));
            }
        }
    }

    #[test]
    fn open_water_next_to_a_hex_is_not_a_bank_for_the_fallback_either() {
        // The pond has three lake neighbours and one pasture: the bank is pasture.
        let map = TileMap::parse("la la\n po pa\n").unwrap();
        let pond = first_of(&map, TileKind::Pond);
        assert_eq!(bank_ground(&map, pond), TileKind::Pasture);
    }

    #[test]
    fn a_bank_is_the_most_common_land_around_and_ties_go_to_the_earlier_kind() {
        // Four wood and two heath around the pond: wood.
        let map = TileMap::parse(".. wo he\n wo po he\n.. wo wo\n").unwrap();
        let pond = first_of(&map, TileKind::Pond);
        assert_eq!(bank_ground(&map, pond), TileKind::Wood);
        // Three and three: crop comes before wood in `ALL`.
        let map = TileMap::parse(".. wo cr\n wo po cr\n.. wo cr\n").unwrap();
        let pond = first_of(&map, TileKind::Pond);
        assert_eq!(bank_ground(&map, pond), TileKind::Crop);
    }

    #[test]
    fn a_bank_with_no_land_next_to_it_looks_further_and_none_at_all_is_pasture() {
        // The two ends of a row of ponds: the nearest land is a hex away.
        let map = TileMap::parse("cr po po po he\n").unwrap();
        let ground_of = |index: usize| {
            let hex = map.hexes().nth(index).unwrap().0;
            bank_ground(&map, hex)
        };
        assert_eq!(ground_of(1), TileKind::Crop);
        assert_eq!(ground_of(3), TileKind::Heath);
        // The middle is two from each, a tie: crop comes before heath in `ALL`.
        assert_eq!(ground_of(2), TileKind::Crop);
        let map = TileMap::parse("po po\n").unwrap();
        assert_eq!(
            bank_ground(&map, map.hexes().next().unwrap().0),
            TileKind::Pasture
        );
    }
}
