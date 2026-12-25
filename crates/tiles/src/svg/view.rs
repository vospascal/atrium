//! How the drawing looks at the map, and the one function that says where a
//! point of the world is on the page.
//!
//! Every point the drawing draws goes through `View::project`: a ground point
//! and a height in metres give a place on the page, in the same flipped
//! coordinates as the map (x east, up the page north). The top view ignores
//! the height. The tilted view looks from the south, north, at 50 degrees
//! above the horizon, in parallel projection: east-west distances stay as
//! they are, a metre north is `sin 50` on the page, and a metre up is
//! `cos 50`. The heights are the real ones, never exaggerated.
//!
//! No layer has code of its own for either view. A layer asks the view where
//! a point goes, and the few questions that differ (does it show height at
//! all, how much is the ground flattened) are asked here, in one place.

use crate::point::Point;

use super::format::number;

/// How the drawing is looked at.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum View {
    /// Straight down, north up the page: a map. Heights show only as contour
    /// lines and shading.
    Top,
    /// From the south, looking north, 50 degrees above the horizon, in
    /// parallel projection: the ground foreshortened, heights lifted, trees
    /// standing, and the cut face of the map's block along its southern rim.
    Tilted,
}

/// How high above the horizon the tilted view looks, in radians.
const TILT: f64 = 50.0 * std::f64::consts::PI / 180.0;

impl View {
    /// Where a point of the ground at `height` metres above the water is on
    /// the page: east along the page, north up it.
    pub(crate) fn project(self, point: Point, height: f64) -> Point {
        Point::new(
            point.x,
            point.y * self.foreshortening() + height * self.lift(),
        )
    }

    /// How much of a metre north a metre of the page is: 1 from above, `sin 50` tilted.
    pub(crate) fn foreshortening(self) -> f64 {
        match self {
            View::Top => 1.0,
            View::Tilted => TILT.sin(),
        }
    }

    /// How far up the page a metre of height goes: 0 from above, `cos 50` tilted.
    fn lift(self) -> f64 {
        match self {
            View::Top => 0.0,
            View::Tilted => TILT.cos(),
        }
    }

    /// Whether the view shows height at all, so that what stands, what has a
    /// side, and how steep the ground is between two points matter.
    pub(crate) fn shows_height(self) -> bool {
        self.lift() != 0.0
    }

    /// The transform that flattens a mark lying on the ground (a pattern, a
    /// label) the way the view flattens the ground, or `None` when it does not.
    pub(crate) fn flattening(self) -> Option<String> {
        match self {
            View::Top => None,
            View::Tilted => Some(format!("scale(1 {})", number(self.foreshortening()))),
        }
    }

    /// What the scale bar measures: east-west distance in both views, and it
    /// says so where north-south distance is no longer the same.
    pub(crate) fn scale_label(self) -> &'static str {
        match self {
            View::Top => "30 m",
            View::Tilted => "30 m east\u{2013}west",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_top_view_puts_a_point_in_the_same_place_at_any_height() {
        let point = Point::new(12.5, -7.25);
        for height in [-3.0, 0.0, 1.0, 40.0] {
            assert_eq!(View::Top.project(point, height), point);
        }
        assert!(!View::Top.shows_height());
        assert!(View::Top.flattening().is_none());
    }

    #[test]
    fn the_tilted_view_foreshortens_north_by_sin_50_and_lifts_a_metre_by_cos_50() {
        let (sin, cos) = (50.0_f64.to_radians().sin(), 50.0_f64.to_radians().cos());
        let origin = View::Tilted.project(Point::new(3.0, 4.0), 2.0);
        let north = View::Tilted.project(Point::new(3.0, 14.0), 2.0);
        assert!((north.y - origin.y - 10.0 * sin).abs() < 1e-9);
        assert!((north.x - origin.x).abs() < 1e-12);
        let higher = View::Tilted.project(Point::new(3.0, 4.0), 3.0);
        assert!((higher.y - origin.y - cos).abs() < 1e-9);
        assert!((higher.x - origin.x).abs() < 1e-12);
        // East-west distances are what they are.
        let east = View::Tilted.project(Point::new(13.0, 4.0), 2.0);
        assert!((east.x - origin.x - 10.0).abs() < 1e-12 && (east.y - origin.y).abs() < 1e-12);
        assert!(View::Tilted.shows_height());
        assert_eq!(View::Tilted.flattening().unwrap(), "scale(1 0.77)");
        assert!(View::Tilted.scale_label().ends_with("east\u{2013}west"));
        assert_eq!(View::Top.scale_label(), "30 m");
    }

    #[test]
    fn ten_metres_of_height_is_six_and_a_half_metres_of_page_and_what_is_farther_north_is_higher() {
        // The foot of a 10 m post and its top.
        let foot = View::Tilted.project(Point::new(0.0, 0.0), 0.0);
        let top = View::Tilted.project(Point::new(0.0, 0.0), 10.0);
        assert!((top.y - foot.y - 6.427_876_096_865_393).abs() < 1e-9);
        // A point farther north is higher on the page: a nearer one hides what is behind it.
        let behind = View::Tilted.project(Point::new(0.0, 1.0), 0.0);
        assert!(behind.y > foot.y);
    }
}
