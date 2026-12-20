//! Where the path walks along a raised line (a dike): on its crest, the line's own course through the
//! hex from door to door, and not through the hex's centre as it goes everywhere else.
//!
//! A line between doors 120 degrees apart goes from door to door and passes the centre 7.4 m off
//! (`lines::passes_through_centre`), and a dike's crest is 4 m wide with slopes of 7.5 m: a path laid
//! through the centre went down the dike's land side to its foot and back up at every such bend,
//! 1.5 to 2 m each time (measured on the 70x70 start map of seed 1, where it was up to 8 m off the
//! crest). Where the line does pass the centre the two curves still part by a metre or so.

use std::collections::BTreeMap;

use crate::hex::Hex;
use crate::kinds::{rules, Role};
use crate::layout::lines::{Line, Stretches};
use crate::point::Point;

/// The crests of the raised lines, one for each hex a raised line passes through from door to door.
#[derive(Clone, Default)]
pub(super) struct Crests {
    by_hex: BTreeMap<Hex, Crest>,
}

/// A raised line's pass through a hex: its two doors, and its points from the first to the second.
#[derive(Clone)]
struct Crest {
    doors: (usize, usize),
    points: Vec<Point>,
}

impl Crests {
    pub(super) fn new(lines: &[Line]) -> Crests {
        let stretches = Stretches::new(lines);
        let mut by_hex = BTreeMap::new();
        for line in lines {
            let raised =
                matches!(rules(line.kind).role, Role::Line(rules) if rules.family.is_raised());
            if !raised {
                continue;
            }
            for stretch in &line.stretches {
                let (Some(entry), Some(exit)) = (stretch.entry, stretch.exit) else {
                    continue;
                };
                if let Some(points) = stretches.points(lines, stretch.hex, entry, Some(entry)) {
                    by_hex.insert(
                        stretch.hex,
                        Crest {
                            doors: (entry, exit),
                            points,
                        },
                    );
                }
            }
        }
        Crests { by_hex }
    }

    /// The crest the path walks from door `entry` of `hex` to door `exit`, in that order; `None` unless
    /// a raised line passes through the hex by those two doors.
    pub(super) fn walk(&self, hex: Hex, entry: usize, exit: usize) -> Option<Vec<Point>> {
        let crest = self.by_hex.get(&hex)?;
        if crest.doors == (entry, exit) {
            Some(crest.points.clone())
        } else if crest.doors == (exit, entry) {
            Some(crest.points.iter().rev().copied().collect())
        } else {
            None
        }
    }

    /// The half of the crest through `hex` from its middle, by length, to the door `door`: what the
    /// path walks of the hex on its way along the line to or from that door. `None` unless a raised
    /// line passes through the hex by `door`.
    pub(super) fn half(&self, hex: Hex, door: usize) -> Option<Vec<Point>> {
        let crest = self.by_hex.get(&hex)?;
        let mut points = if crest.doors.0 == door {
            crest.points.iter().rev().copied().collect::<Vec<_>>()
        } else if crest.doors.1 == door {
            crest.points.clone()
        } else {
            return None;
        };
        // `points` run from the other door to `door`: drop what lies before the middle
        let lengths: Vec<f64> = points
            .windows(2)
            .map(|pair| pair[0].distance(pair[1]))
            .collect();
        let mut left = lengths.iter().sum::<f64>() / 2.0;
        for (index, length) in lengths.iter().enumerate() {
            if left <= *length {
                let middle = if *length == 0.0 {
                    points[index]
                } else {
                    points[index] + (points[index + 1] - points[index]) * (left / length)
                };
                points.drain(..=index);
                points.insert(0, middle);
                return Some(points);
            }
            left -= length;
        }
        Some(points)
    }
}
