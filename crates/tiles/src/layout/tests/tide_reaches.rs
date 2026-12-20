//! Where the tide and the sea's salt water reach (`height/tidal.rs`): no reed and no alders where the water is the
//! sea's, a marsh on the sea's shore is salt meadow, a wood on a shore of the sea sheltered from the open sea comes
//! down to the high-water line over a strand and a bed of mud, and the tide runs up the lines that end in it; up a
//! river the tide reaches with fresh water, reed, alders and a reed marsh stay. Each is held on the bench's Cornish
//! creek and on the same valley as a tidal river, and the classes on every sketch, demo and start map
//! (`borders::cases`).

use super::borders::{cases, Case};
use super::*;
use crate::fixtures::laid_out;
use crate::kinds::{rules, Role};
use crate::meet::Border;
use crate::parallel::in_parallel;
use crate::{Grounds, WaterKind};

/// The Cornish creek of the map app's bench (`tidal-creek-at-low-tide-tiles`): a ria, the sea in a drowned valley,
/// winding in from a narrow mouth at the south-east between woods (as the Helford's opens to the east), with a side
/// creek to the south-west and a stream coming down to its head through a marsh.
const RIA: &str = "\
he+ he+ he+ wo+ wo+ wo  wo  wo  wo  st  wo  wo+
 he+ he+ wo+ wo+ wo  wo  wo  wo  st  wo  wo+ wo+
he+ he  wo+ wo  wo  wo  wo  wo  st  wo  wo  wo+
 he  wo  wo  wo  wo  wo  wo  st  wo  wo  wo  wo+
wo  wo  wo  wo  wo  ma  ma  st  wo  wo  wo  wo
 wo  wo  se  se  ma  ma  st  wo  wo  wo  wo  wo+
wo+ wo  se  se  se  se  se  se  wo  wo  wo  wo
 wo+ wo  se  se  wo  wo  se  se  se  wo  wo  wo
he+ wo+ wo  se  wo+ wo  wo  wo  se  se  se  wo
 he+ he+ wo+ wo  wo+ wo  wo+ wo+ wo  se  se  se
";

/// The same valley as a tidal river: a lake the tide comes up from the sea at the south-west, its water fresh.
const RIVER: &str = "\
he+ he+ he+ wo+ wo+ wo  wo  wo  wo  st  wo  wo+
 he+ he+ wo+ wo+ wo  wo  wo  wo  st  wo  wo+ wo+
he+ he  wo+ wo  wo  wo  wo  wo  st  wo  wo  wo+
 he  wo  wo  wo  wo  wo  wo  st  wo  wo  wo  wo+
wo  wo  wo  wo  wo  ma  ma  st  wo  wo  wo  wo
 la  la  la  wo  ma  ma  st  wo  wo  wo  wo  wo
la  la  la  la  la  la  la  wo  wo  wo  wo  wo
 la  la  la  la  la  la  la  la  wo  wo  wo  wo
se  se  la  la  la  la  la  la  la  la  wo  wo
 se  se  se  la  la  la  la  la  la  la  la  la
";

/// The same with no sea: a river no tide comes up.
const FRESH: &str = "\
he+ he+ he+ wo+ wo+ wo  wo  wo  wo  st  wo  wo+
 he+ he+ wo+ wo+ wo  wo  wo  wo  st  wo  wo+ wo+
he+ he  wo+ wo  wo  wo  wo  wo  st  wo  wo  wo+
 he  wo  wo  wo  wo  wo  wo  st  wo  wo  wo  wo+
wo  wo  wo  wo  wo  ma  ma  st  wo  wo  wo  wo
 la  la  la  wo  ma  ma  st  wo  wo  wo  wo  wo
la  la  la  la  la  la  la  wo  wo  wo  wo  wo
 la  la  la  la  la  la  la  la  wo  wo  wo  wo
la  la  la  la  la  la  la  la  la  la  wo  wo
 la  la  la  la  la  la  la  la  la  la  la  la
";

/// A wood on an open coast: the sea to the rim of the map along its whole south side.
const OPEN_COAST: &str = "\
wo  wo  wo  wo  wo  wo  wo  wo
 wo  wo  wo  wo  wo  wo  wo  wo
wo  wo  wo  wo  wo  wo  wo  wo
 se  se  se  se  se  se  se  se
se  se  se  se  se  se  se  se
 se  se  se  se  se  se  se  se
";

/// How far a trunk of a wood stands from a sheltered shore at the least, in metres (`scatter/trees.rs`).
const TRUNK_FROM_THE_TIDE: f64 = 1.0;
/// The cell of a wood's trees, in metres (`kinds/wood.rs`).
const WOOD_CELL: f64 = 4.5;
/// What the lip of the bank is held to, in metres: the trees are moved to it along the way the distance to the
/// shore falls, which bends round a corner of the shore.
const LIP_SLACK: f64 = 0.25;
/// What the distances are held to: rounding only.
const SLACK: f64 = 1e-6;

fn case(name: &str, map: &'static str) -> Case {
    Case {
        name: name.to_owned(),
        map: Box::leak(Box::new(TileMap::parse(map).unwrap())),
        seed: 1,
        layout: laid_out(map, 1),
    }
}

/// The stretches of the sea's shores, a segment of a chain each, and whether each is sheltered: the surface says.
fn salt_stretches(layout: &Layout) -> Vec<(Point, Point, &Chain, bool)> {
    layout
        .chains
        .iter()
        .enumerate()
        .filter(|(place, _)| layout.surface.is_a_salt_shore(*place))
        .flat_map(|(_, chain)| {
            crate::layout::index::segments_of(&chain.line, chain.closed, 0)
                .into_iter()
                .map(move |segment| (segment.start, segment.end, chain))
        })
        .map(|(start, end, chain)| {
            let middle = (start + end) * 0.5;
            let sheltered = layout.surface.distance_to_sheltered_shore(middle, SLACK) < SLACK;
            (start, end, chain, sheltered)
        })
        .collect()
}

/// The sheltered stretches of the sea's shores.
fn sheltered_stretches(layout: &Layout) -> Vec<(Point, Point, &Chain, bool)> {
    salt_stretches(layout)
        .into_iter()
        .filter(|stretch| stretch.3)
        .collect()
}

/// How far `point` is from the nearest of `stretches`, brute force.
fn from(stretches: &[(Point, Point, &Chain, bool)], point: Point) -> f64 {
    stretches
        .iter()
        .map(|(start, end, _, _)| point.distance_to_segment(*start, *end))
        .fold(f64::INFINITY, f64::min)
}

/// Every sample of every piece of `layout`, with its grounds and water, and its point.
fn samples(layout: &Layout, mut each: impl FnMut(&Grounds, Option<&crate::Water>, usize, usize)) {
    let pieces = layout.pieces();
    for (piece, _) in pieces.fingerprints() {
        let Some(grounds) = pieces.grounds(piece) else {
            continue;
        };
        let water = pieces.water(piece);
        for row in 0..Grounds::ACROSS {
            for column in 0..Grounds::ACROSS {
                each(grounds, water, column, row);
            }
        }
    }
}

/// No clump of reed stands on a salt marsh, by a shore of the sea or up a line as far as its water is mostly the
/// sea's, on `case`: how many clumps were checked, or the first that breaks the rule.
fn no_reed_in_the_sea_s_water(case: &Case) -> Result<usize, String> {
    let layout = case.layout;
    let stretches = salt_stretches(layout);
    for reed in &layout.reeds {
        if layout.surface.in_a_salt_marsh(*reed) {
            return Err(format!("{}: reed on a salt marsh at {reed:?}", case.name));
        }
        // a clump keeps a metre from a shore of the sea (`scatter/reeds.rs`)
        if from(&stretches, *reed) < 1.0 - SLACK {
            return Err(format!(
                "{}: reed on the sea's shore at {reed:?}",
                case.name
            ));
        }
        let beside = layout
            .lines
            .iter()
            .filter(|line| line.family.is_water())
            .min_by(|one, other| {
                reed.distance_to_line(&one.points, one.closed)
                    .total_cmp(&reed.distance_to_line(&other.points, other.closed))
            });
        if let Some(line) = beside.filter(|line| {
            reed.distance_to_line(&line.points, line.closed) <= line.width / 2.0 + 1.0
        }) {
            let share = layout.surface.line_salt_share(line, *reed);
            // the walk is in steps of 2.5 m and the share is asked on the line, a little up or down from the clump
            if share >= crate::layout::height::SALT_FROM + 0.02 {
                return Err(format!(
                    "{}: reed up a line of the sea's water ({share:.2}) at {reed:?}",
                    case.name
                ));
            }
        }
    }
    Ok(layout.reeds.len())
}

#[test]
fn no_reed_grows_where_the_water_is_the_sea_s() {
    let mut reeds = 0;
    for checked in in_parallel(cases(), no_reed_in_the_sea_s_water) {
        reeds += checked.unwrap_or_else(|failure| panic!("{failure}"));
    }
    assert!(reeds > 1_000, "only {reeds} clumps were checked");
    no_reed_in_the_sea_s_water(&case("the ria", RIA)).unwrap_or_else(|failure| panic!("{failure}"));
    // up the tidal river the stream's banks and the marsh keep their reed
    let river = laid_out(RIVER, 1);
    assert!(river.reeds.len() > 50, "{} reeds", river.reeds.len());
}

#[test]
fn a_wood_on_the_sea_s_shore_has_no_alders_and_one_up_a_tidal_river_keeps_them() {
    // the drawing's stroke of alders (`svg/border.rs`)
    const ALDERS: &str = "#55705a";
    let ria = laid_out(RIA, 1);
    let woods_on_the_sea = ria
        .chains
        .iter()
        .enumerate()
        .filter(|(place, chain)| {
            ria.surface.is_a_salt_shore(*place) && chain.border == Some(Border::Alders)
        })
        .count();
    assert!(woods_on_the_sea >= 2, "{woods_on_the_sea} woods on the sea");
    assert!(!ria.map_svg(View::Top).contains(ALDERS));
    // the tide comes up the river, and its banks keep their alders
    let river = laid_out(RIVER, 1);
    let mut tidal_lake = 0;
    samples(river, |_, water, column, row| {
        if let Some(water) = water {
            if water.kind(column, row) == Some(WaterKind::Lake) && water.tide(column, row) > 0.5 {
                tidal_lake += 1;
            }
        }
    });
    assert!(tidal_lake > 1_000, "{tidal_lake} samples of tidal river");
    assert!(river.map_svg(View::Top).contains(ALDERS));
    assert!(laid_out(FRESH, 1).map_svg(View::Top).contains(ALDERS));
}

/// Every wood on a sheltered shore of the sea of `case` comes down to the high-water line: its trunks stand on the
/// bank, a metre or more from it, the row along the shore at the lip with its crowns over the line, and along the
/// shore crowns hang over the line at two places in five at the least, but for where a line of water or a path comes
/// to it or the shore ends. On an exposed shore no crown reaches over the water. How many places along the sheltered
/// shores were asked and how many had a crown over them, or the first place that breaks it.
fn a_wood_comes_to_the_tide(case: &Case) -> Result<(usize, usize), String> {
    let layout = case.layout;
    let woods: Vec<&Tree> = layout
        .trees
        .iter()
        .filter(|tree| tree.kind == TileKind::Wood)
        .collect();
    let all = salt_stretches(layout);
    let (sheltered, exposed): (Vec<_>, Vec<_>) = all.iter().copied().partition(|stretch| stretch.3);
    // a wood comes down to a sheltered shore it is on, not to one behind a cliff, a beach or a marsh
    let stretches: Vec<_> = sheltered
        .into_iter()
        .filter(|(_, _, chain, _)| {
            chain.grounds.0 == TileKind::Wood || chain.grounds.1 == TileKind::Wood
        })
        .collect();
    for tree in &woods {
        let away = from(&stretches, tree.point);
        if away < TRUNK_FROM_THE_TIDE - SLACK {
            return Err(format!(
                "{}: a trunk {away:.2} m from a sheltered shore at {:?}",
                case.name, tree.point
            ));
        }
        // the row of cells along the shore stands at the lip of the bank, its crowns over the water
        if away < TRUNK_FROM_THE_TIDE + WOOD_CELL - LIP_SLACK
            && away > TRUNK_FROM_THE_TIDE + tree.radius / 2.0 + LIP_SLACK
        {
            return Err(format!(
                "{}: a trunk of crown {:.2} m {away:.2} m from a sheltered shore at {:?}, back from its lip",
                case.name, tree.radius, tree.point
            ));
        }
        let from_exposed = from(&exposed, tree.point);
        if from_exposed < tree.radius - SLACK {
            return Err(format!(
                "{}: a crown of {:.2} m {from_exposed:.2} m from an exposed shore at {:?}",
                case.name, tree.radius, tree.point
            ));
        }
    }
    let (mut asked, mut under) = (0, 0);
    for (start, end, chain, _) in stretches.iter().filter(|(_, _, chain, _)| {
        chain.grounds.0 == TileKind::Wood || chain.grounds.1 == TileKind::Wood
    }) {
        let steps = (start.distance(*end) / 4.5).ceil() as usize;
        for step in 0..steps {
            let point = *start + (*end - *start) * (step as f64 / steps as f64);
            // a line of water or a path comes to the shore here, or another ground meets it
            let by_a_line = layout.lines.iter().any(|line| {
                point.distance_to_line(&line.points, line.closed) < line.width / 2.0 + 8.0
            });
            let by_a_path = layout
                .paths
                .iter()
                .any(|path| point.distance_to_line(&path.line, false) < 8.0);
            // where the chain ends another ground meets the shore, and where the shelter ends the wood keeps back
            let by_an_end = !chain.closed
                && [chain.line[0], chain.line[chain.line.len() - 1]]
                    .iter()
                    .any(|end| end.distance(point) < 10.0);
            let by_the_open = from(&exposed, point) < 10.0;
            if by_a_line || by_a_path || by_an_end || by_the_open {
                continue;
            }
            asked += 1;
            under += usize::from(
                woods
                    .iter()
                    .any(|tree| tree.point.distance(point) <= tree.radius),
            );
        }
    }
    if asked > 0 && under * 10 < asked * 4 {
        return Err(format!(
            "{}: crowns over {under} of {asked} places along a wood's sheltered shore",
            case.name
        ));
    }
    Ok((asked, under))
}

#[test]
fn every_wood_on_a_sheltered_shore_of_the_sea_comes_down_to_the_high_water_line_and_hangs_over_it()
{
    let (asked, under) = a_wood_comes_to_the_tide(&case("the ria", RIA))
        .unwrap_or_else(|failure| panic!("{failure}"));
    assert!(asked > 50, "only {asked} places along the ria's woods");
    assert!(under * 10 >= asked * 6, "crowns over {under} of {asked}");
    for checked in in_parallel(cases(), a_wood_comes_to_the_tide) {
        checked.unwrap_or_else(|failure| panic!("{failure}"));
    }
    // and on an open coast a wood keeps back
    let open = case("the open coast", OPEN_COAST);
    assert!(sheltered_stretches(open.layout).is_empty());
    assert!(!salt_stretches(open.layout).is_empty());
    a_wood_comes_to_the_tide(&open).unwrap_or_else(|failure| panic!("{failure}"));
}

#[test]
fn a_ria_s_creeks_are_sheltered_and_have_a_strand_under_the_wood_and_a_bed_of_mud_and_an_open_coast_has_neither(
) {
    let ria = laid_out(RIA, 1);
    let sheltered = sheltered_stretches(ria);
    let all = salt_stretches(ria);
    // the shores by the narrow mouth face the open sea; most of the ria's do not
    assert!(
        sheltered.len() * 10 >= all.len() * 6 && sheltered.len() < all.len(),
        "{} of {} stretches sheltered",
        sheltered.len(),
        all.len()
    );
    let (mut strand, mut floor_behind, mut mud, mut sea) = (0, 0, 0, 0);
    samples(ria, |grounds, _, column, row| {
        let on_strand = grounds.strand(column, row);
        if on_strand > 0.5 {
            strand += 1;
        }
        if grounds.at(column, row) == Some(TileKind::Wood) && on_strand == 0.0 {
            floor_behind += 1;
        }
        if grounds.at(column, row) == Some(TileKind::Sea) {
            sea += 1;
            if grounds.sea_mud(column, row) > 0.5 {
                mud += 1;
            }
        }
    });
    assert!(strand > 1_000, "{strand} samples of strand");
    assert!(
        floor_behind > 10 * strand,
        "{floor_behind} of the wood's floor, {strand} of strand"
    );
    assert!(
        mud * 10 > sea * 6,
        "{mud} of {sea} samples of the sea's bed mud"
    );
    // the strand lies along the sheltered shores, its trees' first trunks at its top
    let pieces = ria.pieces();
    for (piece, _) in pieces.fingerprints() {
        let Some(grounds) = pieces.grounds(piece) else {
            continue;
        };
        let (east, north) = piece.corner();
        for row in 0..Grounds::ACROSS {
            for column in 0..Grounds::ACROSS {
                if grounds.strand(column, row) > 0.0 {
                    let point = Point::new(east + column as f64, north - row as f64);
                    let away = from(&sheltered, point);
                    assert!(away < 5.0, "strand {away:.1} m from the shore at {point:?}");
                }
            }
        }
    }
    let open = laid_out(OPEN_COAST, 1);
    samples(open, |grounds, _, column, row| {
        assert_eq!(grounds.strand(column, row), 0.0);
        assert_eq!(grounds.sea_mud(column, row), 0.0);
    });
}

#[test]
fn a_marsh_on_the_sea_s_shore_is_salt_meadow_and_one_up_a_tidal_river_is_reed() {
    let count = |layout: &Layout| {
        let (mut marsh, mut salt) = (0, 0);
        samples(layout, |grounds, _, column, row| {
            if grounds.at(column, row) == Some(TileKind::Marsh) {
                marsh += 1;
                salt += usize::from(grounds.in_a_salt_marsh(column, row));
            }
        });
        (marsh, salt)
    };
    let reeds_on = |layout: &Layout| {
        layout
            .reeds
            .iter()
            .filter(|reed| layout.surface.ground(**reed) == Some(TileKind::Marsh))
            .count()
    };
    let (marsh, salt) = count(laid_out(RIA, 1));
    assert!(marsh > 1_000 && salt == marsh, "{salt} of {marsh} salt");
    assert_eq!(reeds_on(laid_out(RIA, 1)), 0);
    for map in [RIVER, FRESH] {
        let (marsh, salt) = count(laid_out(map, 1));
        assert!(marsh > 1_000 && salt == 0, "{salt} of {marsh} salt");
        assert!(reeds_on(laid_out(map, 1)) > 10);
    }
}

#[test]
fn the_tide_runs_up_a_line_that_ends_in_it_and_its_water_falls_to_a_trickle() {
    for map in [RIA, RIVER] {
        let (mut near_the_mouth, mut up_the_stream) = (0, 0);
        samples(laid_out(map, 1), |_, water, column, row| {
            let Some(water) = water else {
                return;
            };
            if !matches!(
                water.kind(column, row),
                Some(WaterKind::Stream | WaterKind::Creek)
            ) {
                return;
            }
            let tide = water.tide(column, row);
            if tide > 0.3 {
                near_the_mouth += 1;
                // the channel is 0.4 m deep: down to 0.1 m of it
                assert!(
                    (water.fall_at_most(column, row) - 0.3).abs() < 1e-6,
                    "{}",
                    water.fall_at_most(column, row)
                );
            } else if tide < 0.15 {
                up_the_stream += 1;
            }
        });
        // the tide fades up the stream from its mouth, which up the river is farther from the sea
        assert!(
            near_the_mouth > 100 && (map == RIA || up_the_stream > 50),
            "{near_the_mouth} near the mouth, {up_the_stream} up the stream"
        );
    }
    // no tide up a stream into fresh water
    samples(laid_out(FRESH, 1), |_, water, column, row| {
        if let Some(water) = water {
            assert_eq!(water.tide(column, row), 0.0);
        }
    });
}

#[test]
fn the_shores_of_the_sea_are_salt_and_a_tidal_river_s_are_not() {
    let open = |ground: TileKind| matches!(rules(ground).role, Role::OpenWater(_));
    for map in [RIA, RIVER, FRESH] {
        let layout = laid_out(map, 1);
        for (place, chain) in layout.chains.iter().enumerate() {
            let sea = chain.grounds.0 == TileKind::Sea || chain.grounds.1 == TileKind::Sea;
            let land_shore = open(chain.grounds.0) != open(chain.grounds.1);
            assert_eq!(layout.surface.is_a_salt_shore(place), sea && land_shore);
        }
    }
    assert!(salt_stretches(laid_out(RIA, 1)).len() > 50);
}

/// The ria with a slate cliff on the north shore east of the stream and a chalk one on the point between the creeks,
/// woods behind both.
const CLIFFED_RIA: &str = "\
he+ he+ he+ wo+ wo+ wo  wo  wo  wo  st  wo  wo+
 he+ he+ wo+ wo+ wo  wo  wo  wo  st  wo  wo+ wo+
he+ he  wo+ wo  wo  wo  wo  wo  st  wo  wo  wo+
 he  wo  wo  wo  wo  wo  wo  st  wo  wo  wo  wo+
wo  wo  wo  wo  wo  ma  ma  st  wo  wo  wo  wo
 wo  wo  se  se  ma  ma  st  sl  sl  wo  wo  wo+
wo+ wo  se  se  se  se  se  se  wo  wo  wo  wo
 wo+ wo  se  se  ch  ch  se  se  se  wo  wo  wo
he+ wo+ wo  se  wo+ wo  wo  wo  se  se  se  wo
 he+ he+ wo+ wo  wo+ wo  wo+ wo+ wo  se  se  se
";

#[test]
fn a_wood_behind_a_cliff_on_a_sheltered_shore_keeps_back_and_the_cliff_has_no_strand() {
    let layout = laid_out(CLIFFED_RIA, 1);
    let rock = |ground: TileKind| matches!(ground, TileKind::Slate | TileKind::Chalk);
    let cliffs: Vec<(Point, Point, &Chain, bool)> = salt_stretches(layout)
        .into_iter()
        .filter(|(_, _, chain, _)| rock(chain.grounds.0) || rock(chain.grounds.1))
        .collect();
    assert!(
        cliffs.len() > 20,
        "{} stretches of cliff on the sea",
        cliffs.len()
    );
    // no crown of the wood behind reaches over the cliff's sea shore, and no tree stands on the rock
    for tree in &layout.trees {
        let away = from(&cliffs, tree.point);
        assert!(
            away >= tree.radius - SLACK,
            "a crown of {:.2} m {away:.2} m from a cliff's sea shore at {:?}",
            tree.radius,
            tree.point
        );
    }
    // and no strand lies on the cliff's face or at its foot: on the rock none, and by the cliff's sea shore none but
    // where a wood's shore runs up to the cliff, within the strand's reach of it (`STRAND_DOWN` and its edge)
    let woods_shores: Vec<(Point, Point, &Chain, bool)> = salt_stretches(layout)
        .into_iter()
        .filter(|(_, _, chain, sheltered)| {
            *sheltered && (chain.grounds.0 == TileKind::Wood || chain.grounds.1 == TileKind::Wood)
        })
        .collect();
    let (mut on_the_rock, mut at_the_foot) = (0, 0);
    let pieces = layout.pieces();
    for (piece, _) in pieces.fingerprints() {
        let Some(grounds) = pieces.grounds(piece) else {
            continue;
        };
        let (east, north) = piece.corner();
        for row in 0..Grounds::ACROSS {
            for column in 0..Grounds::ACROSS {
                let point = Point::new(east + column as f64, north - row as f64);
                if grounds.at(column, row).is_some_and(rock) {
                    on_the_rock += 1;
                    assert_eq!(
                        grounds.strand(column, row),
                        0.0,
                        "a strand on the rock at {point:?}"
                    );
                } else if from(&cliffs, point) < 3.0 && from(&woods_shores, point) > 4.0 + SLACK {
                    at_the_foot += 1;
                    assert_eq!(
                        grounds.strand(column, row),
                        0.0,
                        "a strand at a cliff's foot at {point:?}"
                    );
                }
            }
        }
    }
    assert!(
        on_the_rock > 1_000 && at_the_foot > 100,
        "{on_the_rock} on the rock, {at_the_foot} at the foot"
    );
    // the cliffs inside the ria are sheltered as its other shores are: the rock decides what stands on the shore,
    // the shelter what the bed below it is (mud)
    assert!(cliffs.iter().all(|stretch| stretch.3));
}
