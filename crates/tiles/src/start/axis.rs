//! The three axes of the hex grid. A line of tiles along an axis is every tile
//! with one `index`, in the order of `along`; ditches lie on every third index,
//! and a canal on a different axis from the ditches of its polder.

use crate::hex::Hex;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Axis {
    /// East-west: a row.
    Row,
    /// South-west to north-east.
    Rising,
    /// North-west to south-east.
    Falling,
}

impl Axis {
    pub(super) const ALL: [Axis; 3] = [Axis::Row, Axis::Rising, Axis::Falling];

    /// The axis a hex direction (0 east, counter-clockwise) runs along.
    pub(super) fn of_direction(direction: usize) -> Axis {
        Axis::ALL[direction % 3]
    }

    /// Which line of the axis the hex is on: the same for every hex of one line.
    pub(super) fn index(self, hex: Hex) -> i32 {
        match self {
            Axis::Row => hex.r,
            Axis::Rising => hex.q + hex.r,
            Axis::Falling => hex.q,
        }
    }

    /// How far along its line the hex is: one more for each step.
    pub(super) fn along(self, hex: Hex) -> i32 {
        match self {
            Axis::Row | Axis::Rising => hex.q,
            Axis::Falling => hex.r,
        }
    }

    /// The hex on the line `index` that is `along` far along it: `index` and `along` the other way round.
    pub(super) fn hex(self, index: i32, along: i32) -> Hex {
        match self {
            Axis::Row => Hex::new(along, index),
            Axis::Rising => Hex::new(along, index - along),
            Axis::Falling => Hex::new(index, along),
        }
    }

    /// A direction that runs along the axis.
    pub(super) fn direction(self) -> usize {
        match self {
            Axis::Row => 0,
            Axis::Rising => 1,
            Axis::Falling => 2,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_step_along_an_axis_stays_on_its_line_and_moves_along_by_one() {
        let hex = Hex::new(4, -3);
        for axis in Axis::ALL {
            for direction in [axis.direction(), axis.direction() + 3] {
                let next = hex.neighbour(direction);
                assert_eq!(axis.index(next), axis.index(hex), "{axis:?} {direction}");
                assert_eq!((axis.along(next) - axis.along(hex)).abs(), 1);
            }
            assert_eq!(Axis::of_direction(axis.direction()), axis);
            assert_eq!(Axis::of_direction(axis.direction() + 3), axis);
            assert_eq!(axis.hex(axis.index(hex), axis.along(hex)), hex);
        }
    }

    #[test]
    fn a_neighbour_is_at_most_one_line_away_so_every_third_line_never_touches_itself() {
        let hex = Hex::new(-2, 5);
        for axis in Axis::ALL {
            for neighbour in hex.neighbours() {
                assert!((axis.index(neighbour) - axis.index(hex)).abs() <= 1);
            }
        }
    }
}
