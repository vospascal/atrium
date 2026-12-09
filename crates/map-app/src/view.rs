//! Where the map is on the screen: which point of the ground is at the middle
//! of the map area and how many pixels a metre is. Pure arithmetic, so what a
//! scroll, a pinch or a click means is tested without a window.

use crate::geometry::{MetreRect, PixelRect};

/// The whole page may be shown at half the size that fits it, and no smaller:
/// further out the map is a speck and easy to lose.
const SMALLEST_FRACTION_OF_FIT: f64 = 0.5;

/// Physical pixels to the metre. A hex is about 20 m across, so this is a hex
/// of a thousand pixels: past any detail the drawing has.
const MOST_PIXELS_PER_METRE: f64 = 48.0;

/// The part of the window's map area that the page fills when it is fitted;
/// the rest is a margin so the rim of the page is not on the window's edge.
const FIT_FILL: f64 = 0.96;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct View {
    page: MetreRect,
    area: PixelRect,
    centre_east: f64,
    centre_north: f64,
    pixels_per_metre: f64,
}

impl View {
    /// The whole page in the middle of the area.
    pub fn fitted(page: MetreRect, area: PixelRect) -> View {
        let (centre_east, centre_north) = page.centre();
        View {
            page,
            area,
            centre_east,
            centre_north,
            pixels_per_metre: fit_scale(page, area),
        }
    }

    /// The same place and scale in an area of another size or another page, kept inside the limits.
    pub fn moved_to(self, page: MetreRect, area: PixelRect) -> View {
        let mut view = View { page, area, ..self };
        view.keep_inside_limits();
        view
    }

    /// A view that shows `metres_across` metres of the area's width, centred on a point.
    pub fn centred(
        page: MetreRect,
        area: PixelRect,
        east: f64,
        north: f64,
        metres_across: f64,
    ) -> View {
        let mut view = View {
            page,
            area,
            centre_east: east,
            centre_north: north,
            pixels_per_metre: area.width / metres_across.max(f64::EPSILON),
        };
        view.keep_inside_limits();
        view
    }

    pub fn area(&self) -> PixelRect {
        self.area
    }

    pub fn pixels_per_metre(&self) -> f64 {
        self.pixels_per_metre
    }

    /// The ground at a point of the window, in metres east and north.
    pub fn metres_at(&self, x: f64, y: f64) -> (f64, f64) {
        let (middle_x, middle_y) = self.area.centre();
        (
            self.centre_east + (x - middle_x) / self.pixels_per_metre,
            self.centre_north - (y - middle_y) / self.pixels_per_metre,
        )
    }

    /// Where a point of the ground is in the window.
    pub fn pixel_at(&self, east: f64, north: f64) -> (f64, f64) {
        let (middle_x, middle_y) = self.area.centre();
        (
            middle_x + (east - self.centre_east) * self.pixels_per_metre,
            middle_y - (north - self.centre_north) * self.pixels_per_metre,
        )
    }

    /// The ground the area shows.
    pub fn visible(&self) -> MetreRect {
        let (west, north) = self.metres_at(self.area.left, self.area.top);
        let (east, south) = self.metres_at(
            self.area.left + self.area.width,
            self.area.top + self.area.height,
        );
        MetreRect {
            west,
            south,
            east,
            north,
        }
    }

    /// The map follows the fingers: it moves by this many pixels.
    pub fn pan_by_pixels(&mut self, delta_x: f64, delta_y: f64) {
        self.centre_east -= delta_x / self.pixels_per_metre;
        self.centre_north += delta_y / self.pixels_per_metre;
        self.keep_inside_limits();
    }

    /// Scale by `factor` and keep the ground under the point where it is.
    pub fn zoom_about(&mut self, x: f64, y: f64, factor: f64) {
        let (east, north) = self.metres_at(x, y);
        self.pixels_per_metre *= factor;
        self.pixels_per_metre = self
            .pixels_per_metre
            .clamp(self.smallest(), MOST_PIXELS_PER_METRE);
        let (middle_x, middle_y) = self.area.centre();
        self.centre_east = east - (x - middle_x) / self.pixels_per_metre;
        self.centre_north = north + (y - middle_y) / self.pixels_per_metre;
        self.keep_inside_limits();
    }

    fn smallest(&self) -> f64 {
        fit_scale(self.page, self.area) * SMALLEST_FRACTION_OF_FIT
    }

    /// The scale is within its limits and the middle of the area is on the page:
    /// the map can be pushed to an edge of the window but not out of it.
    fn keep_inside_limits(&mut self) {
        self.pixels_per_metre = self
            .pixels_per_metre
            .clamp(self.smallest(), MOST_PIXELS_PER_METRE);
        self.centre_east = self.centre_east.clamp(self.page.west, self.page.east);
        self.centre_north = self.centre_north.clamp(self.page.south, self.page.north);
    }
}

fn fit_scale(page: MetreRect, area: PixelRect) -> f64 {
    (area.width / page.width()).min(area.height / page.height()) * FIT_FILL
}

#[cfg(test)]
mod tests {
    use super::*;

    fn page() -> MetreRect {
        MetreRect {
            west: -50.0,
            south: -20.0,
            east: 550.0,
            north: 380.0,
        }
    }

    fn area() -> PixelRect {
        PixelRect {
            left: 220.0,
            top: 0.0,
            width: 1200.0,
            height: 800.0,
        }
    }

    fn close(left: (f64, f64), right: (f64, f64)) {
        assert!(
            (left.0 - right.0).abs() < 1e-6 && (left.1 - right.1).abs() < 1e-6,
            "{left:?} is not {right:?}"
        );
    }

    #[test]
    fn a_fitted_view_shows_the_whole_page_in_the_middle_of_the_area() {
        let view = View::fitted(page(), area());
        close(view.metres_at(820.0, 400.0), (250.0, 180.0));
        let visible = view.visible();
        assert!(visible.west < page().west && visible.east > page().east);
        assert!(visible.south < page().south && visible.north > page().north);
    }

    #[test]
    fn a_screen_point_goes_to_metres_and_back() {
        let mut view = View::fitted(page(), area());
        view.zoom_about(500.0, 300.0, 3.0);
        for (x, y) in [(220.0, 0.0), (900.0, 450.0), (1400.0, 790.0)] {
            let (east, north) = view.metres_at(x, y);
            close(view.pixel_at(east, north), (x, y));
        }
    }

    #[test]
    fn north_is_up_the_screen() {
        let view = View::fitted(page(), area());
        let (_, upper) = view.metres_at(820.0, 100.0);
        let (_, lower) = view.metres_at(820.0, 700.0);
        assert!(upper > lower);
    }

    #[test]
    fn zooming_keeps_the_ground_under_the_pointer_where_it_is() {
        let mut view = View::fitted(page(), area());
        let pointer = (400.0, 250.0);
        let before = view.metres_at(pointer.0, pointer.1);
        view.zoom_about(pointer.0, pointer.1, 2.5);
        close(view.metres_at(pointer.0, pointer.1), before);
        view.zoom_about(pointer.0, pointer.1, 0.8);
        close(view.metres_at(pointer.0, pointer.1), before);
    }

    #[test]
    fn panning_moves_the_map_with_the_fingers() {
        let mut view = View::fitted(page(), area());
        let before = view.pixel_at(250.0, 180.0);
        view.pan_by_pixels(30.0, -20.0);
        close(
            view.pixel_at(250.0, 180.0),
            (before.0 + 30.0, before.1 - 20.0),
        );
    }

    #[test]
    fn the_scale_stays_between_the_limits() {
        let mut view = View::fitted(page(), area());
        let fitted = view.pixels_per_metre();
        view.zoom_about(800.0, 400.0, 1e-6);
        assert!((view.pixels_per_metre() - fitted * SMALLEST_FRACTION_OF_FIT).abs() < 1e-9);
        view.zoom_about(800.0, 400.0, 1e9);
        assert_eq!(view.pixels_per_metre(), MOST_PIXELS_PER_METRE);
    }

    #[test]
    fn the_map_cannot_be_pushed_out_of_the_window() {
        let mut view = View::fitted(page(), area());
        view.zoom_about(800.0, 400.0, 4.0);
        view.pan_by_pixels(1e9, 1e9);
        let (east, north) = view.metres_at(820.0, 400.0);
        assert!(east >= page().west && east <= page().east);
        assert!(north >= page().south && north <= page().north);
        view.pan_by_pixels(-1e9, -1e9);
        let (east, north) = view.metres_at(820.0, 400.0);
        assert!(east >= page().west && east <= page().east);
        assert!(north >= page().south && north <= page().north);
    }

    #[test]
    fn a_view_can_be_asked_for_by_centre_and_width() {
        let view = View::centred(page(), area(), 100.0, 50.0, 120.0);
        close(view.metres_at(820.0, 400.0), (100.0, 50.0));
        let visible = view.visible();
        assert!((visible.width() - 120.0).abs() < 1e-9);
    }

    #[test]
    fn a_wider_page_leaves_the_camera_where_it_was() {
        let view = View::centred(page(), area(), 100.0, 50.0, 120.0);
        let wider = MetreRect {
            west: -80.0,
            north: 400.0,
            ..page()
        };
        let moved = view.moved_to(wider, area());
        for (x, y) in [(220.0, 0.0), (820.0, 400.0), (1400.0, 790.0)] {
            close(moved.metres_at(x, y), view.metres_at(x, y));
        }
    }

    #[test]
    fn a_new_area_keeps_the_place_and_the_limits_follow_it() {
        let view = View::centred(page(), area(), 100.0, 50.0, 120.0);
        let smaller = PixelRect {
            width: 600.0,
            height: 400.0,
            ..area()
        };
        let moved = view.moved_to(page(), smaller);
        close(moved.metres_at(520.0, 200.0), (100.0, 50.0));
    }
}
