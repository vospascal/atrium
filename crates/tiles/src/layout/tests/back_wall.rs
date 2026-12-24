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
