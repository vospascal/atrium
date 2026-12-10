//! Numbers and path data as the document writes them.

use std::fmt::Write;

use crate::point::Point;

/// A number with two decimals, never `-0.00`.
pub(super) fn number(value: f64) -> String {
    let mut text = String::new();
    push_number(&mut text, value);
    text
}

/// `value` as `number` writes it, at the end of `text`.
fn push_number(text: &mut String, value: f64) {
    let start = text.len();
    write!(text, "{value:.2}").expect("writing to a string does not fail");
    if &text[start..] == "-0.00" {
        text.replace_range(start.., "0.00");
    }
}

/// Path data for a line of points, closed with `Z` when it is a ring.
pub(super) fn path_data(points: &[Point], closed: bool) -> String {
    let mut data = String::new();
    push_points(&mut data, points, true);
    end_path(&mut data, closed);
    data
}

/// A stretch of a line's points as path data at the end of `data`, a space after each: the
/// stretch that is `first` starts the line. A line's stretches one after the other, and then
/// `end_path`, are the line's `path_data`.
pub(super) fn push_points(data: &mut String, points: &[Point], first: bool) {
    for (index, point) in points.iter().enumerate() {
        data.push(if first && index == 0 { 'M' } else { 'L' });
        push_number(data, point.x);
        data.push(',');
        push_number(data, point.y);
        data.push(' ');
    }
}

/// Ends the path data of a line whose points `push_points` wrote: `Z` for a ring.
pub(super) fn end_path(data: &mut String, closed: bool) {
    if closed {
        data.push('Z');
    } else {
        data.pop();
    }
}

/// Path data for a closed polygon in relative moves, `h` and `v` along an axis,
/// each distance the difference of the two rounded corners so that nothing adds
/// up: much shorter than absolute data for the thousands of strips a hillside
/// is shaded with. A point on the straight line between its neighbours is
/// left out, and the first point is always kept.
pub(super) fn polygon_data(points: &[Point]) -> String {
    let rounded = |value: f64| (value * 100.0).round() / 100.0;
    let points = &without_collinear(points);
    let Some(first) = points.first() else {
        return String::new();
    };
    let mut data = format!("M{},{}", number(first.x), number(first.y));
    let mut at = Point::new(rounded(first.x), rounded(first.y));
    for point in &points[1..] {
        let to = Point::new(rounded(point.x), rounded(point.y));
        let (across, up) = (to.x - at.x, to.y - at.y);
        if up == 0.0 {
            data.push_str(&format!("h{}", number(across)));
        } else if across == 0.0 {
            data.push_str(&format!("v{}", number(up)));
        } else {
            data.push_str(&format!("l{},{}", number(across), number(up)));
        }
        at = to;
    }
    data.push('z');
    data
}

/// `ring` without the points that lie on the straight line from the last point
/// kept to the next, going on the same way. The first point stays.
fn without_collinear(ring: &[Point]) -> Vec<Point> {
    let mut kept: Vec<Point> = Vec::with_capacity(ring.len());
    for (index, point) in ring.iter().enumerate() {
        let next = ring[(index + 1) % ring.len()];
        let Some(last) = kept.last().copied() else {
            kept.push(*point);
            continue;
        };
        let (before, after) = (*point - last, next - *point);
        let straight = (before.x * after.y - before.y * after.x).abs() < 1e-9
            && before.x * after.x + before.y * after.y > 0.0;
        if !straight {
            kept.push(*point);
        }
    }
    kept
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_have_two_decimals_and_no_negative_zero() {
        assert_eq!(number(1.0), "1.00");
        assert_eq!(number(-0.001), "0.00");
        assert_eq!(number(-2.345), "-2.35");
    }

    #[test]
    fn a_polygon_in_relative_moves_ends_where_the_absolute_one_does() {
        let square = [
            Point::new(10.0, 5.0),
            Point::new(20.0, 5.0),
            Point::new(20.0, 6.0),
            Point::new(10.0, 6.0),
        ];
        assert_eq!(polygon_data(&square), "M10.00,5.00h10.00v1.00h-10.00z");
        // Distances are taken between rounded corners, so a long run of them
        // does not drift from the absolute data.
        let slanted = [
            Point::new(0.004, 0.0),
            Point::new(1.006, 0.333),
            Point::new(2.0, 0.0),
        ];
        assert_eq!(polygon_data(&slanted), "M0.00,0.00l1.01,0.33l0.99,-0.33z");
        assert_eq!(polygon_data(&[]), "");
        // Points on the line between their neighbours are left out, a spike is not.
        let strip = [
            Point::new(10.0, 5.0),
            Point::new(11.0, 5.0),
            Point::new(12.0, 5.0),
            Point::new(12.0, 6.0),
            Point::new(11.0, 6.0),
            Point::new(10.0, 6.0),
        ];
        assert_eq!(polygon_data(&strip), "M10.00,5.00h2.00v1.00h-2.00z");
        let spike = [
            Point::new(0.0, 0.0),
            Point::new(2.0, 0.0),
            Point::new(1.0, 0.0),
            Point::new(1.0, 1.0),
        ];
        assert_eq!(polygon_data(&spike), "M0.00,0.00h2.00h-1.00v1.00z");
    }

    #[test]
    fn a_ring_is_closed_and_a_line_is_not() {
        let points = [Point::new(0.0, 0.0), Point::new(1.0, 2.0)];
        assert_eq!(path_data(&points, false), "M0.00,0.00 L1.00,2.00");
        assert_eq!(path_data(&points, true), "M0.00,0.00 L1.00,2.00 Z");
    }
}
