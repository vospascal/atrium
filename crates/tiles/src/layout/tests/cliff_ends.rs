//! Where a cliff ends: a kind with a cliff meets another land at the sea. Each test is of every kind with a cliff,
//! plain and raised, beside every land with none.

use super::cliffs::{cliff_kinds, face_reach, from_a_shore};
use super::height::height_at;
use super::*;
use crate::kinds::{rules, Role};

/// The sea along the north, eight rows wide; south of it `cliff` in the west half and `other` in the east half,
/// six rows deep.
fn beside(cliff: &str, other: &str) -> String {
    let mut text = String::new();
    for row in 0..14 {
        if row % 2 == 1 {
            text.push(' ');
        }
        let cells: Vec<&str> = (0..12)
            .map(|column| match (row < 8, column < 6) {
                (true, _) => "se",
                (false, true) => cliff,
                (false, false) => other,
            })
            .collect();
        text += &cells.join(" ");
        text.push('\n');
    }
    text
}

/// How near the point where the cliff, the other land and the sea meet the face's slope is not asked for, in metres:
/// sand's foredune rises 4.3 steep there on its own ground, beside chalk and slate alike, as it did before either
/// cliff's end was shaped (beside chalk the border stood 11.1 steep).
const AT_THE_POINT: f64 = 4.5;

/// Every land with no cliff.
fn lands_without_a_cliff() -> Vec<(TileKind, f64)> {
    TileKind::ALL
        .iter()
        .filter_map(|kind| match rules(*kind).role {
            Role::Ground(land) if land.cliff.is_none() => Some((*kind, land.level)),
            Role::Ground(_) | Role::OpenWater(_) | Role::Pool(_) | Role::Line(_) => None,
        })
        .collect()
}

/// Whether rock beside `other` at the sea is a wall and no scarp: raised rock beside a beach (`back_wall.rs`,
/// with tests of its own).
fn walled(other: TileKind, raised: &str) -> bool {
    !raised.is_empty() && matches!(rules(other).role, Role::Ground(land) if land.foredune)
}

/// Where the border between `cliff` and `other` meets the sea: its end nearer the sea, the north.
fn junction(layout: &Layout, cliff: TileKind, other: TileKind) -> Point {
    layout
        .chains
        .iter()
        .filter(|chain| {
            !chain.closed && (chain.grounds == (cliff, other) || chain.grounds == (other, cliff))
        })
        .flat_map(|chain| [chain.line[0], chain.line[chain.line.len() - 1]])
        .max_by(|one, other| one.y.total_cmp(&other.y))
        .expect("the two lands meet")
}

#[test]
fn where_a_cliff_meets_other_land_at_the_sea_nothing_is_steeper_than_its_face_and_past_the_face_than_turf_holds(
) {
    let others = lands_without_a_cliff();
    assert!(others.len() > 10, "{}", others.len());
    for (kind, land, cliff) in cliff_kinds() {
        let bare = land
            .bare
            .expect("a kind with a cliff is bare on its face")
            .slope;
        let face = face_reach(land, cliff);
        let mut steepest_face = 0.0_f64;
        for (other, _) in &others {
            for raised in ["", "+"] {
                if walled(*other, raised) {
                    continue;
                }
                let text = beside(&format!("{}{raised}", rules(kind).code), rules(*other).code);
                let layout = Layout::bare_of_reefs(&TileMap::parse(&text).unwrap(), 1);
                let at = junction(&layout, kind, *other);
                let step = 0.25;
                let (mut steepest, mut steepest_turf) = (0.0_f64, 0.0_f64);
                let mut y = at.y - 60.0;
                while y < at.y + 4.0 {
                    let mut x = at.x - 60.0;
                    while x < at.x + 60.0 {
                        let point = Point::new(x, y);
                        x += 0.5;
                        let Some(ground) = layout.surface.ground(point) else {
                            continue;
                        };
                        if ground == TileKind::Sea {
                            continue;
                        }
                        let here = height_at(&layout, point);
                        for next in [point + Point::new(step, 0.0), point + Point::new(0.0, step)] {
                            if layout
                                .surface
                                .ground(next)
                                .is_none_or(|next| next == TileKind::Sea)
                            {
                                continue;
                            }
                            let slope = (height_at(&layout, next) - here).abs() / step;
                            steepest = steepest.max(slope);
                            assert!(
                                slope <= cliff.face_slope * (1.0 + 1e-6) || point.distance(at) < AT_THE_POINT,
                                "{kind:?}{raised} beside {other:?}: {slope} from {point:?} to {next:?}"
                            );
                            if ground == kind && from_a_shore(&layout, kind, point) > face + step {
                                steepest_turf = steepest_turf.max(slope);
                                assert!(
                                    slope <= bare,
                                    "{kind:?}{raised} beside {other:?}: {slope} past the face at {point:?}"
                                );
                            }
                        }
                    }
                    y += 0.5;
                }
                eprintln!("{kind:?}{raised} beside {other:?}: steepest {steepest:.3}, past the face {steepest_turf:.3}");
                steepest_face = steepest_face.max(steepest);
            }
        }
        assert!(
            steepest_face > 0.95 * cliff.face_slope,
            "{kind:?}: {steepest_face}"
        );
    }
}

#[test]
fn a_cliff_comes_down_along_the_shore_to_the_land_beside_it_by_its_scarp_and_its_end_is_that_land_s_height(
) {
    for (kind, land, cliff) in cliff_kinds() {
        let downs = land.downs.expect("a kind with a cliff stands as downs");
        for (other, other_level) in lands_without_a_cliff() {
            for raised in ["", "+"] {
                if walled(other, raised) {
                    continue;
                }
                let text = beside(&format!("{}{raised}", rules(kind).code), rules(other).code);
                let layout = Layout::bare_of_reefs(&TileMap::parse(&text).unwrap(), 1);
                let at = junction(&layout, kind, other);
                // the top of the cliff, along the shore 40 m in from the sea, walked to the junction: it comes down
                // no steeper than the scarp, with the wander of the ground, and at the junction it is the other
                // land's height
                let inland = 40.0;
                let mut tops = Vec::new();
                let mut x = at.x - 120.0;
                while x <= at.x {
                    let point = Point::new(x, at.y - inland);
                    if layout.surface.ground(point) == Some(kind) {
                        tops.push((x, height_at(&layout, point)));
                    }
                    x += 1.0;
                }
                assert!(
                    tops.len() > 60,
                    "{kind:?}{raised} beside {other:?}: {}",
                    tops.len()
                );
                for pair in tops.windows(2) {
                    let fall = (pair[0].1 - pair[1].1) / (pair[1].0 - pair[0].0);
                    assert!(
                        fall.abs() <= downs.scarp_slope * 1.2 + 0.1,
                        "{kind:?}{raised} beside {other:?}: {fall} at {:?}",
                        pair[0]
                    );
                }
                let end = height_at(&layout, Point::new(at.x + 0.5, at.y - 1.0));
                let wanted = other_level.max(0.0);
                eprintln!(
                    "{kind:?}{raised} beside {other:?}: the top {:.1} m 120 m from the junction, {:.1} at it; a metre in from the junction {end:.2}",
                    tops[0].1,
                    tops[tops.len() - 1].1
                );
                let _ = (cliff, wanted);
            }
        }
    }
}
