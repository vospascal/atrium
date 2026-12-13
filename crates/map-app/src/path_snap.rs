//! Where the end of a path being drawn lands when another path is near: on its end, or failing
//! that on its line, so that paths join as a city builder's roads do. Pure: the paths are the
//! stretches `Pieces::paths` gives (the generated one too), and the app finds those near a point.

use atrium_tiles::{Piece, Pieces, Stretch};

/// How near, in metres, an end of the path being drawn must be to another path for it to join it.
/// A hand on a pointer is not exact, and 3 m is about two path widths. By eye.
pub const SNAP_METRES: f64 = 3.0;

type Point = (f64, f64);

/// The stretches of every path within `reach` metres of `point`, each once: what the pieces round
/// it hold of paths. A path is in a piece when it comes within `Pieces::PATH_MARGIN` of the
/// piece's square, so the pieces under the square of side `2 * reach` round the point hold every
/// stretch within `reach` of it.
pub fn near(pieces: &Pieces, point: Point, reach: f64) -> Vec<Stretch> {
    let corners = [
        (point.0 - reach, point.1 - reach),
        (point.0 + reach, point.1 - reach),
        (point.0 - reach, point.1 + reach),
        (point.0 + reach, point.1 + reach),
    ];
    let mut held: Vec<Piece> = Vec::new();
    for (east, north) in corners {
        let piece = Piece::at(east, north);
        if !held.contains(&piece) {
            held.push(piece);
        }
    }
    let mut stretches: Vec<Stretch> = Vec::new();
    for piece in held {
        for stretch in pieces.paths(piece) {
            if !stretches.contains(stretch) && distance_to(point, stretch).0 <= reach {
                stretches.push(*stretch);
            }
        }
    }
    stretches
}

/// Where an end at `point` lands: the nearest end of a path within `SNAP_METRES` of it, or if
/// there is none the nearest point of a path's line within that, or `point` itself.
///
/// An end of a path is an end of a stretch that no other stretch starts or ends at: the places
/// where two stretches of one path meet are on its line already.
pub fn snapped(point: Point, stretches: &[Stretch]) -> Point {
    let nearest_end = ends(stretches)
        .into_iter()
        .map(|end| (separation(point, end), end))
        .filter(|(far, _)| *far <= SNAP_METRES)
        .min_by(|first, second| first.0.total_cmp(&second.0));
    if let Some((_, end)) = nearest_end {
        return end;
    }
    nearest_point(point, stretches)
        .filter(|(far, _)| *far <= SNAP_METRES)
        .map_or(point, |(_, on_the_line)| on_the_line)
}

/// How far `point` is from the nearest line of a path, and the nearest point of it, if there is a
/// stretch at all.
pub fn nearest_point(point: Point, stretches: &[Stretch]) -> Option<(f64, Point)> {
    stretches
        .iter()
        .map(|stretch| distance_to(point, stretch))
        .min_by(|first, second| first.0.total_cmp(&second.0))
}

/// How far `point` is from the line through `line`'s points, if it has two or more.
pub fn distance_to_line(point: Point, line: &[Point]) -> Option<f64> {
    line.windows(2)
        .map(|pair| {
            let stretch = Stretch {
                from: pair[0],
                to: pair[1],
                width: 0.0,
            };
            distance_to(point, &stretch).0
        })
        .min_by(f64::total_cmp)
}

/// The ends of the paths the stretches make up: the points where exactly one stretch starts or ends.
fn ends(stretches: &[Stretch]) -> Vec<Point> {
    let mut points: Vec<(Point, usize)> = Vec::new();
    for stretch in stretches {
        for end in [stretch.from, stretch.to] {
            match points.iter_mut().find(|(point, _)| *point == end) {
                Some((_, count)) => *count += 1,
                None => points.push((end, 1)),
            }
        }
    }
    points
        .into_iter()
        .filter(|(_, count)| *count == 1)
        .map(|(point, _)| point)
        .collect()
}

/// How far `point` is from the line of `stretch`, and the nearest point of it.
fn distance_to(point: Point, stretch: &Stretch) -> (f64, Point) {
    let (from, to) = (stretch.from, stretch.to);
    let (along_east, along_north) = (to.0 - from.0, to.1 - from.1);
    let squared = along_east * along_east + along_north * along_north;
    let along = if squared == 0.0 {
        0.0
    } else {
        (((point.0 - from.0) * along_east + (point.1 - from.1) * along_north) / squared)
            .clamp(0.0, 1.0)
    };
    let nearest = (from.0 + along_east * along, from.1 + along_north * along);
    (separation(point, nearest), nearest)
}

fn separation(from: Point, to: Point) -> f64 {
    (to.0 - from.0).hypot(to.1 - from.1)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn stretch(from: Point, to: Point) -> Stretch {
        Stretch {
            from,
            to,
            width: 1.4,
        }
    }

    /// A path of two stretches along the east axis, from (0, 0) through (10, 0) to (20, 0), and a
    /// path of one stretch north from (40, 0) to (40, 10).
    fn paths() -> Vec<Stretch> {
        vec![
            stretch((0.0, 0.0), (10.0, 0.0)),
            stretch((10.0, 0.0), (20.0, 0.0)),
            stretch((40.0, 0.0), (40.0, 10.0)),
        ]
    }

    #[test]
    fn an_end_within_three_metres_of_the_end_of_a_path_lands_on_it() {
        assert_eq!(snapped((1.0, 2.5), &paths()), (0.0, 0.0));
        assert_eq!(snapped((22.0, -1.0), &paths()), (20.0, 0.0));
        assert_eq!(snapped((40.0, 12.9), &paths()), (40.0, 10.0));
    }

    #[test]
    fn the_end_is_preferred_to_the_line_when_both_are_near() {
        // half a metre from the line and 1.1 m from the end at 0,0: the line is nearer, the end wins
        assert_eq!(snapped((1.0, 0.5), &paths()), (0.0, 0.0));
        // a little further along the end is out of reach (3.16 m): the line it is
        assert_eq!(snapped((3.0, 1.0), &paths()), (3.0, 0.0));
    }

    #[test]
    fn an_end_near_the_line_of_a_path_lands_on_the_nearest_point_of_it() {
        assert_eq!(snapped((6.0, 2.9), &paths()), (6.0, 0.0));
        assert_eq!(snapped((15.5, -2.0), &paths()), (15.5, 0.0));
        assert_eq!(snapped((38.2, 6.0), &paths()), (40.0, 6.0));
    }

    #[test]
    fn where_two_stretches_of_a_path_meet_is_no_end() {
        // 1 m from the join at 10,0, which is on the line and so snaps to the line's point there,
        // not to the join; and 2 m along from it nothing pulls toward the join
        assert_eq!(snapped((10.0, 1.0), &paths()), (10.0, 0.0));
        assert_eq!(snapped((12.0, 2.0), &paths()), (12.0, 0.0));
        assert_eq!(ends(&paths()).len(), 4);
    }

    #[test]
    fn nothing_past_three_metres_snaps() {
        for point in [
            (5.0, 3.1),
            (-3.1, 0.0),
            (30.0, 0.0),
            (43.5, 5.0),
            (0.0, -3.01),
        ] {
            assert_eq!(snapped(point, &paths()), point, "{point:?}");
        }
        assert_eq!(snapped((1.0, 1.0), &[]), (1.0, 1.0));
    }

    #[test]
    fn exactly_three_metres_snaps_and_the_nearest_of_two_ends_wins() {
        assert_eq!(snapped((3.0, 0.0), &paths()), (0.0, 0.0));
        assert_eq!(snapped((-3.0, 0.0), &paths()), (0.0, 0.0));
        assert_eq!(snapped((6.0, 3.0), &paths()), (6.0, 0.0));
        let two = [
            stretch((0.0, 0.0), (0.0, 10.0)),
            stretch((4.0, 0.0), (4.0, 10.0)),
        ];
        assert_eq!(snapped((1.5, -0.5), &two), (0.0, 0.0));
        assert_eq!(snapped((2.5, -0.5), &two), (4.0, 0.0));
    }

    #[test]
    fn the_distance_to_a_line_is_to_its_nearest_stretch() {
        let line = [(0.0, 0.0), (10.0, 0.0), (10.0, 10.0)];
        assert_eq!(distance_to_line((5.0, 3.0), &line), Some(3.0));
        assert_eq!(distance_to_line((12.0, 5.0), &line), Some(2.0));
        assert_eq!(distance_to_line((1.0, 1.0), &line[..1]), None);
    }

    #[test]
    fn the_nearest_point_says_how_far_it_is() {
        let (far, at) = nearest_point((15.0, 4.0), &paths()).unwrap();
        assert_eq!((far, at), (4.0, (15.0, 0.0)));
        assert_eq!(nearest_point((0.0, 0.0), &[]), None);
        // past the end of a stretch the nearest point is the end
        let (far, at) = nearest_point((23.0, 4.0), &paths()).unwrap();
        assert_eq!(at, (20.0, 0.0));
        assert!((far - 5.0).abs() < 1e-9);
    }
}
