//! The geometry of the lines fences run along: measured along, set off to one side, and freed of the folds
//! that moving a line sideways puts in it.

use crate::point::Point;

/// How far apart a line is looked at, in metres.
pub(super) const STEP: f64 = 0.5;

/// The two ends of a gap in a line nearer than this, in metres, are joined straight.
const JOINED_WITHIN: f64 = 1.5;

/// A line that comes back within this of itself, in metres, has folded.
const FOLD_WITHIN: f64 = 1.5;

/// The longest fold looked for, in metres along the line: less than the way round the smallest field.
const LONGEST_FOLD: f64 = 60.0;

/// Where two segments cross, as shares of the way along the first and the second.
pub(super) fn crossing(first: (Point, Point), second: (Point, Point)) -> Option<(f64, f64)> {
    let one = first.1 - first.0;
    let other = second.1 - second.0;
    let denominator = one.x * other.y - one.y * other.x;
    // two along one line do not cross: what is left of the denominator then is its rounding
    if denominator.abs() < 1e-9 {
        return None;
    }
    let between = second.0 - first.0;
    let on_first = (between.x * other.y - between.y * other.x) / denominator;
    let on_second = (between.x * one.y - between.y * one.x) / denominator;
    ((0.0..=1.0).contains(&on_first) && (0.0..=1.0).contains(&on_second))
        .then_some((on_first, on_second))
}

/// A line measured along: the place so far along it.
pub(super) struct Measured<'a> {
    pub(super) line: &'a [Point],
    pub(super) along: Vec<f64>,
}

impl<'a> Measured<'a> {
    pub(super) fn new(line: &'a [Point]) -> Self {
        let mut along = Vec::with_capacity(line.len());
        let mut total = 0.0;
        for (index, point) in line.iter().enumerate() {
            if index > 0 {
                total += point.distance(line[index - 1]);
            }
            along.push(total);
        }
        Measured { line, along }
    }

    pub(super) fn length(&self) -> f64 {
        self.along.last().copied().unwrap_or(0.0)
    }

    pub(super) fn at(&self, far: f64) -> Point {
        let next = self.along.partition_point(|along| *along < far);
        if next == 0 {
            return self.line[0];
        }
        if next >= self.line.len() {
            return self.line[self.line.len() - 1];
        }
        let span = self.along[next] - self.along[next - 1];
        let share = if span == 0.0 {
            0.0
        } else {
            (far - self.along[next - 1]) / span
        };
        self.line[next - 1] + (self.line[next] - self.line[next - 1]) * share
    }

    /// The line's points `STEP` apart, its ends among them.
    pub(super) fn steps(&self) -> impl Iterator<Item = Point> + '_ {
        let steps = (self.length() / STEP).ceil().max(1.0) as usize;
        (0..=steps).map(move |step| self.at(self.length() * step as f64 / steps as f64))
    }
}

/// The line `offset` metres to the left of `line` (to the right for a negative offset), less what `clear`
/// refuses: on the inside of a bend tighter than the offset such a line swings past the bend and back, and
/// all it has there lies nearer to the line than the offset. In as many parts as that leaves.
pub(super) fn beside(
    line: &[Point],
    offset: f64,
    clear: impl Fn(Point) -> bool,
) -> Vec<Vec<Point>> {
    if line.len() < 2 {
        return Vec::new();
    }
    let steps: Vec<Point> = Measured::new(line).steps().collect();
    let mut parts: Vec<Vec<Point>> = Vec::new();
    let mut unbroken = false;
    for index in 0..steps.len() {
        let along = steps[(index + 1).min(steps.len() - 1)] - steps[index.saturating_sub(1)];
        let length = along.length();
        let moved = steps[index] + Point::new(-along.y, along.x) * (offset / length.max(1e-9));
        if length == 0.0 || !clear(moved) {
            unbroken = false;
            continue;
        }
        match parts.last_mut() {
            // on the outside of a bend the next place may be some metres on
            Some(part) if unbroken || part[part.len() - 1].distance(moved) <= JOINED_WITHIN => {
                part.push(moved);
            }
            _ => parts.push(vec![moved]),
        }
        unbroken = true;
    }
    parts.iter().map(|part| unfolded(part)).collect()
}

/// `line` with every fold cut off: where it comes back to within `FOLD_WITHIN` of a place it passed, by more
/// than twice as long a way round, it goes straight across instead.
pub(super) fn unfolded(line: &[Point]) -> Vec<Point> {
    let mut line = line.to_vec();
    // the two sides of a long narrow fold lie as near as that once its tip is off: until none is found
    while let Some(shorter) = cut(&line) {
        line = shorter;
    }
    line
}

/// `line` with each fold it has cut once, or `None` where it has none.
fn cut(line: &[Point]) -> Option<Vec<Point>> {
    if line.len() < 3 {
        return None;
    }
    let measured = Measured::new(line);
    let steps: Vec<Point> = measured.steps().collect();
    let step = measured.length() / (steps.len() - 1) as f64;
    let longest = (LONGEST_FOLD / step.max(1e-9)) as usize;
    let mut kept = Vec::with_capacity(steps.len());
    let (mut here, mut folds) = (0, false);
    while here < steps.len() {
        kept.push(steps[here]);
        let last = (here + longest).min(steps.len() - 1);
        let back = (here + 2..=last).rev().find(|back| {
            let across = steps[here].distance(steps[*back]);
            across < FOLD_WITHIN && across * 2.0 < (back - here) as f64 * step
        });
        folds |= back.is_some();
        here = back.unwrap_or(here + 1);
    }
    folds.then_some(kept)
}
