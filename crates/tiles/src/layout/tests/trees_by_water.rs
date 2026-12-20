//! Trees and water: no crown reaches over a pond, a pool, a water line or open
//! water, and no trunk stands on the path. A wood is the one exception: on a
//! creek's shore (a shore of the sea sheltered from the open sea) its trunks come to a
//! metre of the high-water line and its crowns hang over the water
//! (`tide_reaches.rs`).
//!
//! The check is brute force on the layout's own lines, outlines and shores, so
//! it does not share a line with the rule it holds the trees to. It runs over
//! the eighteen sketches, the three demo maps and the start maps of twelve
//! seeds (`borders::cases`).

use super::borders::{cases, Case};
use super::*;
use crate::fixtures::started_layouts;
use crate::kinds::{rules, Role};
use crate::parallel::in_parallel;

/// How far the trunk of a tree keeps from the edge of water beyond the radius of its crown, in metres.
const CROWN_MARGIN: f64 = 1.0;
/// How far a trunk keeps from the middle of the path, in metres. The path is
/// 1.4 m wide; the code keeps 2.5 m, which is more.
const TRUNK_FROM_PATH: f64 = 1.5;
/// What the distances are held to: rounding only.
const SLACK: f64 = 1e-6;

/// How far a wood's trunk keeps from a creek's shore, in metres.
const TRUNK_FROM_THE_TIDE: f64 = 1.0;

/// The shores of open water segment by segment, each with whether it is on a
/// creek's shore (a shore of the sea sheltered from the open sea): the surface
/// says which.
fn shores(layout: &Layout) -> Vec<(Point, Point, bool)> {
    let is_open_water = |ground| matches!(rules(ground).role, Role::OpenWater(_));
    layout
        .chains
        .iter()
        .filter(|chain| is_open_water(chain.grounds.0) || is_open_water(chain.grounds.1))
        .flat_map(|chain| crate::layout::index::segments_of(&chain.line, chain.closed, 0))
        .map(|segment| {
            let middle = (segment.start + segment.end) * 0.5;
            let creek = layout
                .surface
                .distance_to_a_wood_s_sheltered_shore(middle, SLACK)
                < SLACK;
            (segment.start, segment.end, creek)
        })
        .collect()
}

/// How far `point` is from the edge of the nearest water, negative inside
/// water: water lines by their width, ponds and pools by their outline, and
/// open water by its `shores`; with `past_the_tide`, not the creeks' shores.
fn from_water(
    layout: &Layout,
    shores: &[(Point, Point, bool)],
    point: Point,
    past_the_tide: bool,
) -> f64 {
    let mut nearest = f64::INFINITY;
    for line in layout.lines.iter().filter(|line| line.family.is_water()) {
        nearest = nearest.min(point.distance_to_line(&line.points, line.closed) - line.width / 2.0);
    }
    for pool in layout.ponds.iter().chain(&layout.pools) {
        let outline = point.distance_to_line(&pool.outline, true);
        nearest = nearest.min(if point.inside(std::slice::from_ref(&pool.outline)) {
            -outline
        } else {
            outline
        });
    }
    for (start, end, creek) in shores {
        if !(past_the_tide && *creek) {
            nearest = nearest.min(point.distance_to_segment(*start, *end));
        }
    }
    nearest
}

/// Every tree of `case` held to the rules: how many were checked, or the first that breaks one.
fn trees_of_a_case_keep_off_water(case: &Case) -> Result<usize, String> {
    let layout = case.layout;
    let shores = shores(layout);
    for tree in &layout.trees {
        let wood = tree.kind == TileKind::Wood && tree.class != TreeClass::Row;
        let away = from_water(layout, &shores, tree.point, wood);
        if wood {
            let from_the_tide = shores
                .iter()
                .filter(|(_, _, creek)| *creek)
                .map(|(start, end, _)| tree.point.distance_to_segment(*start, *end))
                .fold(f64::INFINITY, f64::min);
            if from_the_tide < TRUNK_FROM_THE_TIDE - SLACK {
                return Err(format!(
                    "{}: a wood's trunk {from_the_tide:.2} m from a creek's shore at {:?}",
                    case.name, tree.point
                ));
            }
        }
        if tree.class == TreeClass::Row {
            // A planted row is a rule of its own: it only may not stand in water.
            if away <= 0.0 {
                return Err(format!(
                    "{}: a row tree in water at {:?} ({away:.2} m)",
                    case.name, tree.point
                ));
            }
            continue;
        }
        if away < tree.radius + CROWN_MARGIN - SLACK {
            return Err(format!(
                "{}: a {:?} tree of crown {:.2} m at {:?} is {away:.2} m from water",
                case.name, tree.class, tree.radius, tree.point
            ));
        }
        if let Some(path) = layout.paths.first() {
            let from_path = tree.point.distance_to_line(&path.line, false);
            if from_path < TRUNK_FROM_PATH {
                return Err(format!(
                    "{}: a trunk {from_path:.2} m from the path at {:?}",
                    case.name, tree.point
                ));
            }
        }
    }
    Ok(layout.trees.len())
}

#[test]
fn no_crown_reaches_over_water_and_no_trunk_stands_on_the_path() {
    // The check is brute force and every map is its own job.
    let mut trees = 0;
    for checked in in_parallel(cases(), trees_of_a_case_keep_off_water) {
        trees += checked.unwrap_or_else(|failure| panic!("{failure}"));
    }
    assert!(trees > 20_000, "only {trees} trees were checked");
}

#[test]
fn the_decoy_pond_of_a_start_map_is_a_clearing() {
    // A pond whose banks are wood: the duck decoy, a pond in a wood.
    let mut decoys = 0;
    for started in started_layouts()
        .iter()
        .filter(|started| (started.columns, started.rows) == (30, 26))
    {
        let layout = &started.layout;
        for pond in &layout.ponds {
            if layout.surface.ground(pond.centre) != Some(TileKind::Wood) {
                continue;
            }
            decoys += 1;
            let mut near = 0;
            for tree in layout
                .trees
                .iter()
                .filter(|tree| tree.point.distance(pond.centre) < pond.radius + 30.0)
            {
                near += 1;
                let inside = tree.point.inside(std::slice::from_ref(&pond.outline));
                let from_outline = tree.point.distance_to_line(&pond.outline, true);
                assert!(
                    !inside && from_outline >= tree.radius + CROWN_MARGIN - SLACK,
                    "seed {}: a crown of {:.2} m reaches over the decoy pond ({from_outline:.2} m from its edge)",
                    started.seed,
                    tree.radius
                );
            }
            assert!(near > 0, "seed {}: no tree near the decoy", started.seed);
        }
    }
    assert!(
        decoys >= 2,
        "only {decoys} decoy ponds in twelve start maps"
    );
}

#[test]
fn a_wood_with_no_water_has_the_trees_it_always_had() {
    // The count is what the rule before this one gave (the clearance of
    // 2.5 m beyond the edge of the path, lines and pools, and nothing for crowns).
    let woods =
        TileMap::parse("wo wo wo wo wo\n wo wo wo wo wo\nwo wo wo wo wo\n wo wo wo wo wo\n")
            .unwrap();
    let layout = Layout::new(&woods, 5);
    assert_eq!(layout.trees.len(), WOOD_TREES, "a wood with no water in it");
}

#[test]
fn a_pond_in_a_wood_takes_trees_only_from_round_the_pond() {
    let woods =
        TileMap::parse("wo wo wo wo wo\n wo wo wo wo wo\nwo wo wo wo wo\n wo wo wo wo wo\n")
            .unwrap();
    let with_pond =
        TileMap::parse("wo wo wo wo wo\n wo wo wo wo wo\nwo wo po wo wo\n wo wo wo wo wo\n")
            .unwrap();
    let before = Layout::new(&woods, 5);
    let after = Layout::new(&with_pond, 5);
    let pond = &after.ponds[0];
    // Every tree that went was within a crown and a metre of the pond's edge
    // or on the pond's own hex, and none was added.
    let gone: Vec<&Tree> = before
        .trees
        .iter()
        .filter(|tree| !after.trees.iter().any(|other| other.point == tree.point))
        .collect();
    assert!(gone.len() > 10, "{} trees gone", gone.len());
    for tree in gone {
        assert!(
            tree.point.distance(pond.centre) < pond.radius + 12.0,
            "a tree {:.1} m from the pond went",
            tree.point.distance(pond.centre)
        );
    }
    assert!(after
        .trees
        .iter()
        .all(|tree| before.trees.iter().any(|other| other.point == tree.point)));
}

/// The trees of the wood above before crowns kept off water: counted with the
/// previous rule, seed 5. One fewer since the walking path through it was smoothed
/// (`smoothing.rs`): where it no longer kinks it passes over the place of one tree.
const WOOD_TREES: usize = 688;
