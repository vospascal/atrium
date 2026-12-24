//! The wall behind a sand beach (`height/back_wall.rs`): raised rock stands behind sand at the sea as a cliff
//! and behind grass inland as a scarp, for any painted map.

use super::*;
use crate::fixtures::laid_out_by;

/// Columns of a map, west to east: sea, a beach two tiles deep, raised rock, plain rock.
fn coast(rock: &str) -> String {
    let row = format!("se  se  se  sa  sa  {rock}+ {rock}+ {rock}+ {rock}  {rock}  ");
    painted(&row)
}

/// The same rock beside pasture where the beach was, and the sea beyond the pasture.
fn inland(rock: &str) -> String {
    let row = format!("se  se  se  pa  pa  {rock}+ {rock}+ {rock}+ {rock}  {rock}  ");
    painted(&row)
}

/// Ten rows of `row`, every second one shifted by half a tile as the text form has it.
fn painted(row: &str) -> String {
    (0..10)
        .map(|index| {
            let shift = if index % 2 == 1 { " " } else { "" };
            format!("{shift}{}\n", row.trim_end())
        })
        .collect()
}

fn laid(key: &'static str, text: String) -> &'static Layout {
    laid_out_by(key, 1, || {
        Layout::new(&TileMap::parse(&text).expect("a map"), 1)
    })
}

/// Across the middle of `layout` from west to east: where the ground of `kind` begins, its height a metre
/// before and the height `inwards` metres in.
fn face(layout: &Layout, kind: TileKind, inwards: f64) -> (f64, f64) {
    let (low, high) = layout.bounds;
    let north = (low.y + high.y) / 2.0;
    let mut east = low.x;
    while layout.surface.ground(Point::new(east, north)) != Some(kind) {
        east += 0.25;
        assert!(east < high.x, "no {kind:?}");
    }
    let height = |east: f64| {
        layout
            .surface
            .height(Point::new(east, north))
            .expect("inside the map")
    };
    (height(east), height(east + inwards))
}

#[test]
fn raised_rock_behind_a_sand_beach_stands_up_as_a_wall_from_the_sand() {
    for (key, code, kind) in [
        ("back-wall-chalk", "ch", TileKind::Chalk),
        ("back-wall-slate", "sl", TileKind::Slate),
    ] {
        let layout = laid(key, coast(code));
        let (foot, up) = face(layout, kind, 3.0);
        assert!((2.5..4.5).contains(&foot), "{kind:?} foot {foot}");
        assert!(up - foot > 8.0, "{kind:?}: {foot} to {up}");
    }
}

#[test]
fn rock_beside_pasture_and_plain_rock_behind_sand_keep_their_scarp() {
    for (key, code, kind) in [
        ("back-wall-inland-chalk", "ch", TileKind::Chalk),
        ("back-wall-inland-slate", "sl", TileKind::Slate),
    ] {
        let layout = laid(key, inland(code));
        assert!(!layout.surface.has_back_walls(), "{kind:?}");
        let (foot, up) = face(layout, kind, 3.0);
        assert!(up - foot < 2.0, "{kind:?}: {foot} to {up}");
    }
    let plain = "se  se  se  sa  sa  ch  ch  ch  ch  ch";
    let layout = laid("back-wall-plain", painted(plain));
    assert!(!layout.surface.has_back_walls());
}

#[test]
fn raised_rock_behind_sand_far_from_the_sea_keeps_its_scarp() {
    let far = "se  se  sa  sa  sa  sa  sa  sa  sa  sa  ch+ ch+ ch+";
    let layout = laid("back-wall-far", painted(far));
    assert!(!layout.surface.has_back_walls());
}

#[test]
fn the_beach_under_a_wall_has_no_foredune() {
    let layout = laid("back-wall-beach", coast("ch"));
    let (low, high) = layout.bounds;
    let north = (low.y + high.y) / 2.0;
    let mut east = low.x;
    let mut highest = 0.0_f64;
    while east <= high.x {
        let point = Point::new(east, north);
        if layout.surface.ground(point) == Some(TileKind::Sand) {
            highest = highest.max(layout.surface.height(point).expect("inside"));
        }
        east += 0.5;
    }
    assert!(highest < 3.5, "{highest}");
}

/// A beach with raised and plain rock, a valley, pasture and heath behind it, so walls begin and end beside
/// every kind of neighbour.
const RAGGED: &str = "
se  se  se  sa  sa  pa  pa  ch+ ch+ ch
 se  se  se  sa  ch+ ch+ ch+ ch+ ch  ch
se  se  se  sa  sa  ch+ ch+ ch+ ch  ch
 se  se  sa  sa  ch+ ch+ ch+ ch+ ch  ch
se  se  se  sa  sa  ch- ch- ch+ ch  ch
 se  se  se  sa  ch+ ch+ ch+ ch+ ch  ch
se  se  se  sa  sa  ch  ch+ sl+ sl+ sl
 se  se  sa  sa  sl+ sl+ sl+ sl+ sl  sl
se  se  se  ch+ ch+ sl+ sl+ sl+ sl  sl
 se  se  se  sa  sa  he  he  ch+ ch  ch
";

#[test]
fn a_wall_begins_and_ends_with_no_step_beside_any_neighbour() {
    let layout = laid("back-wall-ragged", RAGGED.to_string());
    assert!(layout.surface.has_back_walls());
    // clear of the rim, whose last row has steps of its own, with walls or without
    let (low, high) = layout.bounds;
    let inside = Point::new(40.0, 40.0);
    let (low, high) = (low + inside, high - inside);
    // the steepest the ground may stand is a face, 3.73
    let (step, most) = (0.25, 0.25 * 3.9 + 0.15);
    let height = |point: Point| layout.surface.height(point);
    // where a sea cliff ends beside sand, the point itself is steeper than a face, with a wall or without
    // (`cliff_ends.rs`, `AT_THE_POINT`)
    let ends: Vec<Point> = layout
        .chains
        .iter()
        .filter(|chain| {
            let (first, second) = chain.grounds;
            [first, second].contains(&TileKind::Sea) && !chain.closed
        })
        .flat_map(|chain| [chain.line[0], chain.line[chain.line.len() - 1]])
        .collect();
    let mut steps = Vec::new();
    let mut north = low.y;
    while north <= high.y {
        let mut east = low.x;
        while east <= high.x {
            let point = Point::new(east, north);
            east += step;
            if ends.iter().any(|end| end.distance(point) < 4.5) {
                continue;
            }
            for next in [
                Point::new(point.x + step, point.y),
                Point::new(point.x, point.y + step),
            ] {
                if layout.surface.on_a_wall_s_boulder(point)
                    || layout.surface.on_a_wall_s_boulder(next)
                {
                    continue;
                }
                if let (Some(here), Some(there)) = (height(point), height(next)) {
                    if (here - there).abs() > most {
                        steps.push((point, here, there, layout.surface.ground(point)));
                    }
                }
            }
        }
        north += step;
    }
    assert!(
        steps.is_empty(),
        "{} steps, {:?}",
        steps.len(),
        &steps[..steps.len().min(8)]
    );
}

/// A headland of rock at the north end of a beach: the sea cliff and the wall are one.
const CORNER: &str = "
se  se  se  se  ch+ ch+ ch+ ch+ pa  pa
 se  se  se  ch+ ch+ ch+ ch+ ch  pa  pa
se  se  se  sa  sa  ch+ ch+ ch+ pa  pa
 se  se  se  sa  sa  ch+ ch+ ch+ pa  pa
se  se  se  sa  sa  ch+ ch+ ch  pa  pa
 se  se  se  sa  sa  ch+ ch+ ch+ pa  pa
se  se  se  sa  sa  ch+ ch+ ch+ pa  pa
 se  se  se  sa  sa  sa  ch+ ch  pa  pa
";

#[test]
fn a_sea_cliff_turns_the_corner_and_runs_on_behind_the_beach_as_a_ragged_wall() {
    let layout = laid("back-wall-corner", CORNER.to_string());
    let height = |point: Point| layout.surface.height(point).expect("inside the map");
    // where rock borders sand, anywhere, a few metres into the rock it stands well over the sand
    let mut low = Vec::new();
    let mut places = 0;
    for chain in &layout.chains {
        let (first, second) = chain.grounds;
        if ![first, second].contains(&TileKind::Sand) || ![first, second].contains(&TileKind::Chalk)
        {
            continue;
        }
        for pair in chain.line.windows(2) {
            let along = pair[1] - pair[0];
            let length = pair[0].distance(pair[1]);
            if length < 0.1 {
                continue;
            }
            let normal = Point::new(-along.y, along.x) * (5.0 / length);
            for side in [normal, normal * -1.0] {
                let inside = pair[0] + side;
                // 25 m from the chain's ends, where it meets the sea and the pasture
                let ends = [chain.line[0], chain.line[chain.line.len() - 1]];
                if layout.surface.ground(inside) == Some(TileKind::Chalk)
                    && ends.iter().all(|end| end.distance(pair[0]) > 25.0)
                {
                    places += 1;
                    if height(inside) < 9.0 {
                        low.push((inside, height(inside)));
                    }
                }
            }
        }
    }
    assert!(places > 50, "{places}");
    assert!(
        low.is_empty(),
        "{} of {places}: {:?}",
        low.len(),
        &low[..low.len().min(5)]
    );
    // and the wall behind the beach is no straight strip: its foot steps in and out, its top up and down
    let (low_corner, high_corner) = layout.bounds;
    let (mut feet, mut tops) = (Vec::new(), Vec::new());
    let mut north = low_corner.y + 40.0;
    while north < high_corner.y - 60.0 {
        let mut east = low_corner.x + 90.0;
        while east < high_corner.x
            && layout.surface.ground(Point::new(east, north)) != Some(TileKind::Chalk)
        {
            east += 0.5;
        }
        feet.push(east);
        tops.push(height(Point::new(east + 9.0, north)));
        north += 4.0;
    }
    let spread = |values: &[f64]| {
        values.iter().copied().fold(f64::NEG_INFINITY, f64::max)
            - values.iter().copied().fold(f64::INFINITY, f64::min)
    };
    assert!(spread(&feet) > 4.0, "{feet:?}");
    assert!(spread(&tops) > 3.0, "{tops:?}");
}
