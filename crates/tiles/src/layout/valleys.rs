//! Dry valleys: a strip of plain tiles of a kind that stands as downs, lying between raised tiles of downs, is a
//! valley cut into the down, and where it reaches the sea the cliff cuts it off hanging over the beach.
//!
//! What the person paints is the valley: plain tiles between raised ones, at most `WIDEST` across (`is_valley`).
//! Nothing is drawn and no new tool is needed, so a valley is right whatever is added round it later: it is read
//! from the tiles every time, as the down itself is (`lifts::downs`). The down runs on over a valley as if it were
//! raised (its rings are counted through it), so the brow on either side stands at the down's own height and
//! does not fall a ring to each valley; the valley is then cut into it (`height/cuts.rs`): a rounded floor along
//! its tiles, and sides rising from it at a dry valley's slopes until they meet the down. How wide and deep a
//! valley is follows from what is painted: the strip it runs along and how high the down stands on each side.
//!
//! The figures (`docs/chalk-coast-figures.md` section 9): a dry valley at the chalk coast is a hanging valley, its
//! floor 12 m (Birling Gap) to 18 m (Crowlink) above the beach where the cliff cuts it (GCR28), "a function of the
//! height of the land traversed by the cliff"; its steep side is at most 19 to 23 degrees (French). The plain chalk's
//! level is 16 m, so a valley floored at it hangs inside that range at its mouth. Each valley takes the slope of
//! each of its sides from that range (`SIDE`) and how wide its floor is from the seed and its tiles: two valleys
//! painted alike are alike and not the same.
//!
//! Its floor falls towards the sea where the valley heads in the down: a valley whose tiles reach no ground but the
//! down, the sea and each other rises inland from its mouth at `FALL`, and never to within `SHALLOWEST` of its
//! sides. A valley that opens inland onto other ground (plain ground of its kind, another land) runs through at
//! that ground's level, as the plain does: rising inland it would stand a hump at its head.

use std::collections::{BTreeMap, BTreeSet, VecDeque};

use crate::api::TileMap;
use crate::hex::{Hex, SPACING};
use crate::kinds::{rules, Downs, Role, TileKind};
use crate::lift::Lift;
use crate::point::Point;
use crate::random::cell_unit;

/// How much a valley's floor rises inland, per metre: 1 in 25. By eye: no gradient of a dry valley's floor was
/// found; the Seven Sisters' valleys rise from their 12 to 18 m at the cliff to the downs behind over a few
/// hundred metres.
const FALL: f64 = 1.0 / 25.0;

/// How far under the mean of its sides a valley's floor stays at the least, in metres: half a ring of the downs
/// (`Downs::rise_per_ring`), so the valley never fills up level with its sides. By eye.
const SHALLOWEST: f64 = 0.5;

/// The widest strip of plain tiles between raised downs that is a valley, in tiles: by eye, some 90 m. A wider
/// one is plain ground, a lowland the down comes down to under its scarp.
const WIDEST: u32 = 3;

/// How steep each side of a valley stands, in degrees: 19 to 23, the most of a chalk dry valley's steep side
/// (French), each side its own. Both sides take it, and not French's gentle side of 7 to 11 on one: that is of the
/// valleys inland whose one side faces the sun, and the dips of the Seven Sisters are alike on both sides in the
/// photographs (by eye); a side of 7 degrees under a down three rings high runs 300 m, and took every stretch of
/// brow between two valleys painted 120 m apart down with it.
const SIDE: (f64, f64) = (19.0, 23.0);

/// How far from its middle line a valley's floor runs before its sides rise, as a share of half a tile: by eye,
/// a floor of 6 to 15 m across in a valley painted one tile wide. A valley painted wider has its floor along
/// every tile of it.
const FLOOR_SHARE: (f64, f64) = (0.2, 0.5);

/// Tells a valley's own figures apart from every other use of the seed.
const SALT_VALLEY: u64 = 0x7661_6c6c_0000_0001;

/// A dry valley: where its floor runs, how high, and how steep each of its sides rises from it.
#[derive(Clone, Debug)]
pub(crate) struct Valley {
    /// The kind of downs it is cut into.
    pub(crate) kind: TileKind,
    /// The middle lines of its floor: from tile to tile of it, from each tile at its mouth on to the sea, and from
    /// each tile where it opens inland on to that ground. A valley of one tile that does neither is its centre.
    pub(crate) floor: Vec<Stretch>,
    /// Which way it runs inland, a unit: what its left and right side are.
    pub(crate) inland: Point,
    /// How much each side rises from the floor, per metre, looking inland: left and right.
    pub(crate) sides: [f64; 2],
    /// How far from its middle lines its floor runs before the sides rise, in metres.
    pub(crate) half_floor: f64,
}

/// A stretch of a valley's floor's middle line, and how high the floor stands over the kind's level at each end.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Stretch {
    pub(crate) from: Point,
    pub(crate) to: Point,
    pub(crate) floors: [f64; 2],
}

/// Whether the tile at `hex` of `map` is a valley: a plain tile of a kind that stands as downs that lies between
/// raised tiles of downs, `members`, in a strip at most `WIDEST` tiles across. Going from it both ways along one of
/// the three lines of hexes over plain tiles of downs, a raised tile is reached each way, with no more than
/// `WIDEST` plain tiles between the two. (Two raised tiles two directions apart are no strip: a plain tile along the
/// straight edge of a down has them, and was taken for a valley that cut the whole down's edge away.)
pub(super) fn is_valley(map: &TileMap, hex: Hex, members: &BTreeMap<Hex, Downs>) -> bool {
    if !is_plain_downs(map, hex) {
        return false;
    }
    // how many steps from `hex` the first raised tile is in `direction`, over plain tiles of downs only
    let steps = |direction: usize| -> Option<u32> {
        let mut at = hex;
        for step in 1..=WIDEST {
            at = at.neighbour(direction);
            if members.contains_key(&at) {
                return Some(step);
            }
            if !is_plain_downs(map, at) {
                return None;
            }
        }
        None
    };
    (0..3).any(|direction| {
        matches!((steps(direction), steps(direction + 3)), (Some(one), Some(other)) if one + other - 1 <= WIDEST)
    })
}

/// Whether the tile at `hex` of `map` is a plain tile of a kind that stands as downs.
fn is_plain_downs(map: &TileMap, hex: Hex) -> bool {
    map.tile_at(hex).is_some_and(|tile| {
        tile.lift != Some(Lift::Raised)
            && matches!(rules(tile.kind).role, Role::Ground(land) if land.downs.is_some())
    })
}

/// The valleys of `map` between the downs `members`, of the valley tiles `tiles`, where the down stands at
/// `amplitudes` (the members' and the valley tiles' own, as if raised), with their floors: 0 at a valley's mouth on
/// the sea, and rising inland at `FALL` in a valley that heads in the down.
pub(super) fn find(
    map: &TileMap,
    members: &BTreeMap<Hex, Downs>,
    tiles: &BTreeSet<Hex>,
    amplitudes: &BTreeMap<Hex, f64>,
    is_sea: impl Fn(Hex) -> bool,
    seed: u64,
) -> Vec<Valley> {
    let mut valleys = Vec::new();
    let mut seen: BTreeSet<Hex> = BTreeSet::new();
    for start in tiles {
        if !seen.insert(*start) {
            continue;
        }
        // the valley the tile belongs to, where it reaches the sea, and where it opens inland onto other ground
        let mut valley = vec![*start];
        let mut seaward: Vec<(Hex, Hex)> = Vec::new();
        let mut opening: Vec<(Hex, Hex)> = Vec::new();
        let mut index = 0;
        while index < valley.len() {
            let hex = valley[index];
            index += 1;
            for neighbour in hex.neighbours() {
                if tiles.contains(&neighbour) {
                    if seen.insert(neighbour) {
                        valley.push(neighbour);
                    }
                } else if is_sea(neighbour) {
                    seaward.push((hex, neighbour));
                } else if map.tile_at(neighbour).is_some() && !members.contains_key(&neighbour) {
                    opening.push((hex, neighbour));
                }
            }
        }
        let floors = floors_of(&valley, &seaward, &opening, members, amplitudes);
        let kind = map.kind_at(*start).expect("a valley is a tile of the map");
        // the first of its tiles, whose figures the valley takes from the seed
        let first = valley.iter().min().copied().unwrap_or(*start);
        let unit = |which: u64| {
            cell_unit(
                seed,
                i64::from(first.q),
                i64::from(first.r),
                SALT_VALLEY + which,
            )
        };
        let between =
            |(low, high): (f64, f64), unit: f64| (low + (high - low) * unit).to_radians().tan();
        let sides = [between(SIDE, unit(0)), between(SIDE, unit(1))];
        let half_floor =
            SPACING / 2.0 * (FLOOR_SHARE.0 + (FLOOR_SHARE.1 - FLOOR_SHARE.0) * unit(2));
        valleys.push(Valley {
            kind,
            floor: stretches(&valley, &seaward, &opening, &floors),
            inland: inland(&valley, &seaward, &opening),
            sides,
            half_floor,
        });
    }
    valleys
}

/// How high the floor of each tile of `valley` stands over its kind's level: 0 where it opens inland onto other
/// ground, and otherwise rising at `FALL` a metre from its tiles beside the sea, never to within `SHALLOWEST` of the
/// mean of the down beside it.
fn floors_of(
    valley: &[Hex],
    seaward: &[(Hex, Hex)],
    opening: &[(Hex, Hex)],
    members: &BTreeMap<Hex, Downs>,
    amplitudes: &BTreeMap<Hex, f64>,
) -> BTreeMap<Hex, f64> {
    let mut floors: BTreeMap<Hex, f64> = valley.iter().map(|hex| (*hex, 0.0)).collect();
    if !opening.is_empty() {
        return floors;
    }
    let sides: Vec<(f64, f64)> = valley
        .iter()
        .flat_map(|hex| hex.neighbours())
        .filter_map(|neighbour| {
            members
                .get(&neighbour)
                .map(|downs| (amplitudes[&neighbour], downs.rise_per_ring))
        })
        .collect();
    if sides.is_empty() {
        return floors;
    }
    let mean = sides.iter().map(|(amplitude, _)| amplitude).sum::<f64>() / sides.len() as f64;
    let ring_rise = sides.iter().map(|(_, rise)| *rise).fold(0.0, f64::max);
    let deepest = (mean - SHALLOWEST * ring_rise).max(0.0);
    // rings from the mouth: 1 on the sea
    let mut rings: BTreeMap<Hex, u32> = BTreeMap::new();
    let mut queue: VecDeque<Hex> = VecDeque::new();
    for (hex, _) in seaward {
        if rings.insert(*hex, 1).is_none() {
            queue.push_back(*hex);
        }
    }
    while let Some(hex) = queue.pop_front() {
        let ring = rings[&hex];
        for neighbour in hex.neighbours() {
            if floors.contains_key(&neighbour) && !rings.contains_key(&neighbour) {
                rings.insert(neighbour, ring + 1);
                queue.push_back(neighbour);
            }
        }
    }
    for (hex, ring) in rings {
        floors.insert(hex, (FALL * SPACING * f64::from(ring - 1)).min(deepest));
    }
    floors
}

/// The middle lines of the floor of `valley`: between each two of its tiles side by side, on from each tile to the
/// sea beside it at its floor, and on from each tile to the ground it opens onto at 0.
fn stretches(
    valley: &[Hex],
    seaward: &[(Hex, Hex)],
    opening: &[(Hex, Hex)],
    floors: &BTreeMap<Hex, f64>,
) -> Vec<Stretch> {
    let mut stretches = Vec::new();
    for hex in valley {
        for neighbour in hex.neighbours() {
            if neighbour > *hex && floors.contains_key(&neighbour) {
                stretches.push(Stretch {
                    from: hex.centre(),
                    to: neighbour.centre(),
                    floors: [floors[hex], floors[&neighbour]],
                });
            }
        }
    }
    for (hex, sea) in seaward {
        stretches.push(Stretch {
            from: hex.centre(),
            to: sea.centre(),
            floors: [floors[hex]; 2],
        });
    }
    for (hex, ground) in opening {
        stretches.push(Stretch {
            from: hex.centre(),
            to: ground.centre(),
            floors: [floors[hex], 0.0],
        });
    }
    if stretches.is_empty() {
        let centre = valley[0].centre();
        stretches.push(Stretch {
            from: centre,
            to: centre,
            floors: [floors[&valley[0]]; 2],
        });
    }
    stretches
}

/// Which way `valley` runs inland, a unit: from the middle of where it reaches the sea, or else where it opens
/// onto other ground, to the middle of its tiles. A valley that does neither, or whose two are one place, runs
/// north, which only says which of its sides is which.
fn inland(valley: &[Hex], seaward: &[(Hex, Hex)], opening: &[(Hex, Hex)]) -> Point {
    let middle = |hexes: &mut dyn Iterator<Item = Hex>| {
        let (mut sum, mut count) = (Point::new(0.0, 0.0), 0.0);
        for hex in hexes {
            sum = sum + hex.centre();
            count += 1.0;
        }
        (count > 0.0).then(|| sum * (1.0 / count))
    };
    let tiles = middle(&mut valley.iter().copied()).expect("a valley has a tile");
    let outlet = middle(&mut seaward.iter().map(|(_, sea)| *sea))
        .or_else(|| middle(&mut opening.iter().map(|(_, ground)| *ground)));
    match outlet.map(|outlet| tiles - outlet) {
        Some(way) if way.length() > 1e-9 => way * (1.0 / way.length()),
        _ => Point::new(0.0, 1.0),
    }
}
