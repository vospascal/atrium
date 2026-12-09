//! Where the map is on the screen: a camera that looks at a point of the ground
//! from a distance, tilted and turned, with perspective. Pure arithmetic, so
//! what a scroll, a pinch, a drag or a click means is tested without a window.
//!
//! The world is east, north, up in metres; the ground is the plane at the height
//! `ground_height` gives (0 for now). The camera looks at `target` from
//! `distance` metres away. Its tilt is the angle between the line of sight and
//! straight down (0 is the top view, `MOST_TILT_DEGREES` is the lowest the camera
//! goes) and its turn is the heading of the view, round the vertical: 0 looks
//! north, so north is up the screen, 90 looks east.
//!
//! The field of view is `FIELD_OF_VIEW_DEGREES` from the top of the screen to
//! the bottom. At 35 degrees the perspective is plain without bending what is
//! near the edges (a wide lens makes a map of straight fences look like a
//! fish-eye), and at the lowest tilt, 70, the top of the screen still looks 87.5
//! degrees from straight down, so every pixel of the screen has ground behind it.
//!
//! The scale of the map is how many pixels a metre is at the target, across the
//! screen. Zoom limits are limits of that, as they were of the top view.

use crate::geometry::{MetreRect, PixelRect};
use crate::sight::{clip_half_plane, Sight};

/// From the top of the screen to its bottom.
pub const FIELD_OF_VIEW_DEGREES: f64 = 35.0;

/// The lowest the camera goes: 0 is straight down.
pub const MOST_TILT_DEGREES: f64 = 70.0;

/// The tilt the app starts at and the `T` key goes to.
pub const TILTED_DEGREES: f64 = 50.0;

/// Nearer than this to the camera, in metres of depth, nothing is drawn.
pub const NEAR_METRES: f64 = 0.5;

/// What the camera sees of the ground ends this many distances (`distance()`)
/// from it. At the lowest tilt the top of the screen reaches the ground 7.8
/// distances out, so within the limits the whole screen is in sight; the far end
/// is there so that the sight is a bounded polygon whatever the limits are.
const FAR_DISTANCES: f64 = 10.0;

/// The whole page may be shown at half the size that fits it from above, and no
/// smaller: further out the map is a speck and easy to lose.
const SMALLEST_FRACTION_OF_FIT: f64 = 0.5;

/// Physical pixels to the metre at the target. A hex is about 20 m across, so
/// this is a hex of a thousand pixels: past any detail the drawing has.
pub const MOST_PIXELS_PER_METRE: f64 = 48.0;

/// The part of the map area that the page fills when it is fitted; the rest is a
/// margin so the rim of the page is not on the window's edge.
const FIT_FILL: f64 = 0.96;

/// The height of the ground at a point, in metres. The ground is flat for now;
/// every place that puts a ground point in the world asks here, so that
/// height has one place to come in.
pub fn ground_height(_east: f64, _north: f64) -> f64 {
    0.0
}

/// A ground point on the screen: window pixels, and how far in front of the
/// camera it is along the line of sight (what perspective divides by).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Projected {
    pub x: f64,
    pub y: f64,
    pub depth: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Camera {
    page: MetreRect,
    area: PixelRect,
    target: (f64, f64),
    pixels_per_metre: f64,
    tilt: f64,
    turn: f64,
}

type Vector = [f64; 3];

fn dot(a: Vector, b: Vector) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn cross(a: Vector, b: Vector) -> Vector {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

impl Camera {
    /// The whole page in the middle of the area, seen from `tilt_degrees`, north up,
    /// from far enough that all of it is in the area.
    pub fn fitted(
        page: MetreRect,
        area: PixelRect,
        tilt_degrees: f64,
        turn_degrees: f64,
    ) -> Camera {
        let mut camera = Camera {
            page,
            area,
            target: page.centre(),
            pixels_per_metre: fit_scale(page, area),
            tilt: tilt_degrees.to_radians(),
            turn: turn_degrees.to_radians().rem_euclid(std::f64::consts::TAU),
        };
        camera.keep_inside_limits();
        while camera.pixels_per_metre > camera.smallest() && !camera.shows_every_corner() {
            camera.pixels_per_metre *= 0.96;
        }
        camera.keep_inside_limits();
        camera
    }

    fn shows_every_corner(&self) -> bool {
        // half a pixel of slack: from above the page touches the margin exactly, and a fit that
        // tipped over by rounding would shrink every top view by a step
        let (margin_x, margin_y) = (
            self.area.width * (1.0 - FIT_FILL) / 2.0 - 0.5,
            self.area.height * (1.0 - FIT_FILL) / 2.0 - 0.5,
        );
        [
            (self.page.west, self.page.north),
            (self.page.east, self.page.north),
            (self.page.east, self.page.south),
            (self.page.west, self.page.south),
        ]
        .into_iter()
        .all(|(east, north)| {
            self.project(east, north).is_some_and(|at| {
                at.x >= self.area.left + margin_x
                    && at.x <= self.area.left + self.area.width - margin_x
                    && at.y >= self.area.top + margin_y
                    && at.y <= self.area.top + self.area.height - margin_y
            })
        })
    }

    /// The same place, scale and angles in an area of another size or another page,
    /// kept inside the limits.
    pub fn moved_to(self, page: MetreRect, area: PixelRect) -> Camera {
        let mut camera = Camera { page, area, ..self };
        camera.keep_inside_limits();
        camera
    }

    /// A camera looking at a point of the ground with `metres_across` metres of
    /// ground across the area's width at that point.
    pub fn centred(
        page: MetreRect,
        area: PixelRect,
        target: (f64, f64),
        metres_across: f64,
        tilt_degrees: f64,
        turn_degrees: f64,
    ) -> Camera {
        let mut camera = Camera {
            page,
            area,
            target,
            pixels_per_metre: area.width / metres_across.max(f64::EPSILON),
            tilt: tilt_degrees.to_radians(),
            turn: turn_degrees.to_radians().rem_euclid(std::f64::consts::TAU),
        };
        camera.keep_inside_limits();
        camera
    }

    #[cfg(test)]
    pub fn area(&self) -> PixelRect {
        self.area
    }

    /// The point of the ground the camera looks at.
    #[cfg(test)]
    pub fn target(&self) -> (f64, f64) {
        self.target
    }

    /// Pixels to the metre across the screen at the target.
    #[cfg(test)]
    pub fn pixels_per_metre(&self) -> f64 {
        self.pixels_per_metre
    }

    #[cfg(test)]
    pub fn tilt_degrees(&self) -> f64 {
        self.tilt.to_degrees()
    }

    #[cfg(test)]
    pub fn turn_degrees(&self) -> f64 {
        self.turn.to_degrees()
    }

    /// Pixels from the middle of the area to its top at a depth of one metre.
    fn focal(&self) -> f64 {
        self.area.height / 2.0 / (FIELD_OF_VIEW_DEGREES.to_radians() / 2.0).tan()
    }

    /// How far the camera is from the target, in metres.
    pub fn distance(&self) -> f64 {
        self.focal() / self.pixels_per_metre
    }

    /// The way the camera looks, to its right and to the top of its screen.
    fn axes(&self) -> (Vector, Vector, Vector) {
        let heading = (self.turn.sin(), self.turn.cos());
        let forward = [
            self.tilt.sin() * heading.0,
            self.tilt.sin() * heading.1,
            -self.tilt.cos(),
        ];
        let right = [heading.1, -heading.0, 0.0];
        (forward, right, cross(right, forward))
    }

    fn position(&self) -> Vector {
        let (forward, _, _) = self.axes();
        let distance = self.distance();
        let height = ground_height(self.target.0, self.target.1);
        [
            self.target.0 - distance * forward[0],
            self.target.1 - distance * forward[1],
            height - distance * forward[2],
        ]
    }

    /// Where a point of the ground is in the window, or `None` if it is not in
    /// front of the camera.
    pub fn project(&self, east: f64, north: f64) -> Option<Projected> {
        let at = self.project_unclipped(east, north);
        (at.depth > NEAR_METRES).then_some(at)
    }

    /// The part of a polygon of ground that is in front of the camera: what can be
    /// projected. The ground is flat, so how deep a point is is linear in its
    /// east and north, and cutting a polygon at the near depth keeps it a polygon.
    pub fn in_front(&self, outline: &[(f64, f64)]) -> Vec<(f64, f64)> {
        clip_half_plane(outline, |(east, north)| {
            self.project_unclipped(east, north).depth - NEAR_METRES
        })
    }

    /// As `project`, for a point that may be behind the camera, where `x` and
    /// `y` mean nothing.
    pub fn project_unclipped(&self, east: f64, north: f64) -> Projected {
        let (forward, right, up) = self.axes();
        let position = self.position();
        let offset = [
            east - position[0],
            north - position[1],
            ground_height(east, north) - position[2],
        ];
        let depth = dot(offset, forward);
        let (middle_x, middle_y) = self.area.centre();
        let focal = self.focal();
        Projected {
            x: middle_x + focal * dot(offset, right) / depth,
            y: middle_y - focal * dot(offset, up) / depth,
            depth,
        }
    }

    /// The ground at a point of the window, in metres east and north: the ray
    /// through the pixel onto the ground. `None` where the ray misses it, as it
    /// does above the horizon.
    pub fn ground_at(&self, x: f64, y: f64) -> Option<(f64, f64)> {
        let (forward, right, up) = self.axes();
        let (middle_x, middle_y) = self.area.centre();
        let focal = self.focal();
        let across = x - middle_x;
        let upward = -(y - middle_y);
        let ray: Vector =
            std::array::from_fn(|at| forward[at] * focal + right[at] * across + up[at] * upward);
        let position = self.position();
        // the ground is flat: it is where the height is what `ground_height` says at the target
        let height = ground_height(self.target.0, self.target.1);
        if ray[2] >= 0.0 {
            return None;
        }
        let along = (height - position[2]) / ray[2];
        (along > 0.0).then(|| (position[0] + along * ray[0], position[1] + along * ray[1]))
    }

    /// The ground the screen covers, as a polygon, ending at a far distance.
    pub fn sight(&self) -> Sight {
        self.sight_within(FAR_DISTANCES)
    }

    /// The ground the screen covers up to `far_distances` distances from the camera.
    fn sight_within(&self, far_distances: f64) -> Sight {
        let (forward, _, _) = self.axes();
        let position = self.position();
        let heading = {
            let length = forward[0].hypot(forward[1]);
            if length < 1e-9 {
                // looking straight down: any way is forward, and nothing is clipped
                (0.0, 1.0)
            } else {
                (forward[0] / length, forward[1] / length)
            }
        };
        let far = far_distances * self.distance();
        let corners = [
            (self.area.left, self.area.top),
            (self.area.left + self.area.width, self.area.top),
            (
                self.area.left + self.area.width,
                self.area.top + self.area.height,
            ),
            (self.area.left, self.area.top + self.area.height),
        ];
        let polygon: Vec<(f64, f64)> = corners
            .iter()
            .map(|(x, y)| {
                self.ground_at(*x, *y).unwrap_or_else(|| {
                    // above the horizon: as far as the far distance, the way the ray points
                    let (middle_x, _) = self.area.centre();
                    let side = if *x < middle_x { -1.0 } else { 1.0 };
                    let right = (heading.1, -heading.0);
                    (
                        position[0] + far * (heading.0 + side * right.0),
                        position[1] + far * (heading.1 + side * right.1),
                    )
                })
            })
            .collect();
        let behind_far = |point: (f64, f64)| {
            far - ((point.0 - position[0]) * heading.0 + (point.1 - position[1]) * heading.1)
        };
        Sight::new(clip_half_plane(&polygon, behind_far), self.target)
    }

    /// How many metres of depth the nearest ground of `square` that is in
    /// `sight` is from the camera, or `None` if none is.
    pub fn nearest_depth(&self, sight: &Sight, square: MetreRect) -> Option<f64> {
        let visible = sight.clipped(square);
        visible
            .iter()
            .map(|(east, north)| self.project_unclipped(*east, *north).depth)
            .min_by(f64::total_cmp)
    }

    /// Pixels to the metre across the screen at a depth.
    pub fn pixels_per_metre_at(&self, depth: f64) -> f64 {
        self.focal() / depth
    }

    /// The map follows the fingers: the ground that was `delta` pixels
    /// away (the other way) comes to the middle of the area.
    pub fn pan_by_pixels(&mut self, delta_x: f64, delta_y: f64) {
        let (middle_x, middle_y) = self.area.centre();
        let (Some(held), Some(coming)) = (
            self.ground_at(middle_x, middle_y),
            self.ground_at(middle_x - delta_x, middle_y - delta_y),
        ) else {
            return;
        };
        self.target.0 += coming.0 - held.0;
        self.target.1 += coming.1 - held.1;
        self.keep_inside_limits();
    }

    /// Scale by `factor` about the point looked at, which stays in the middle of
    /// the area: zooming and turning are both round the middle of the map view.
    pub fn zoom_by(&mut self, factor: f64) {
        self.pixels_per_metre *= factor;
        self.keep_inside_limits();
    }

    /// Grabs the ground: moves the camera along it so that `held`, a point of the
    /// ground that was under the pointer when it was grabbed, is under the point
    /// `x`, `y` now, at any tilt and turn. Says whether the ray through the point
    /// meets the ground; if it does not (above the horizon) nothing moved.
    pub fn drag_ground(&mut self, held: (f64, f64), x: f64, y: f64) -> bool {
        let Some(now) = self.ground_at(x, y) else {
            return false;
        };
        self.target.0 += held.0 - now.0;
        self.target.1 += held.1 - now.1;
        self.keep_inside_limits();
        true
    }

    /// The ground follows the pointer by `delta_x`, `delta_y` pixels at the scale
    /// of the point looked at, along the way the view looks and across it: for a
    /// pointer that is not over the ground.
    pub fn drag_flat(&mut self, delta_x: f64, delta_y: f64) {
        let (sine, cosine) = self.turn.sin_cos();
        let (across, along) = (
            delta_x / self.pixels_per_metre,
            delta_y / self.pixels_per_metre,
        );
        self.target.0 += -across * cosine + along * sine;
        self.target.1 += across * sine + along * cosine;
        self.keep_inside_limits();
    }

    /// Turn the view round the target by `degrees` (positive turns the view to the east).
    pub fn turn_by(&mut self, degrees: f64) {
        self.turn = (self.turn + degrees.to_radians()).rem_euclid(std::f64::consts::TAU);
    }

    /// Tilt the view by `degrees` (positive is lower), within the limits.
    pub fn tilt_by(&mut self, degrees: f64) {
        self.tilt += degrees.to_radians();
        self.keep_inside_limits();
    }

    /// Goes between the top view and the tilted one, keeping the target.
    pub fn toggle_tilt(&mut self) {
        self.tilt = if self.tilt > 1e-6 {
            0.0
        } else {
            TILTED_DEGREES.to_radians()
        };
    }

    fn smallest(&self) -> f64 {
        fit_scale(self.page, self.area) * SMALLEST_FRACTION_OF_FIT
    }

    /// The scale and the tilt are within their limits and the target is on the
    /// page: the map can be pushed to an edge of the window but not out of it.
    fn keep_inside_limits(&mut self) {
        self.pixels_per_metre = self
            .pixels_per_metre
            .clamp(self.smallest(), MOST_PIXELS_PER_METRE);
        self.tilt = self.tilt.clamp(0.0, MOST_TILT_DEGREES.to_radians());
        self.target.0 = self.target.0.clamp(self.page.west, self.page.east);
        self.target.1 = self.target.1.clamp(self.page.south, self.page.north);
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

    fn pixel(camera: &Camera, east: f64, north: f64) -> (f64, f64) {
        let at = camera.project(east, north).expect("in front");
        (at.x, at.y)
    }

    /// Cameras at different angles, all looking at a point well inside the page.
    fn cameras() -> Vec<Camera> {
        let mut cameras = Vec::new();
        for (tilt, turn) in [
            (0.0, 0.0),
            (50.0, 0.0),
            (60.0, 40.0),
            (70.0, 200.0),
            (30.0, 90.0),
        ] {
            cameras.push(Camera::centred(
                page(),
                area(),
                (250.0, 180.0),
                120.0,
                tilt,
                turn,
            ));
        }
        cameras
    }

    /// The old top view: the target in the middle of the area, and the scale
    /// the same everywhere.
    #[test]
    fn at_tilt_0_and_turn_0_the_picture_is_the_top_view_at_the_same_metres_across() {
        let camera = Camera::centred(page(), area(), (100.0, 50.0), 120.0, 0.0, 0.0);
        let scale = area().width / 120.0;
        assert!((camera.pixels_per_metre() - scale).abs() < 1e-9);
        let (middle_x, middle_y) = area().centre();
        for (east, north) in [(100.0, 50.0), (140.0, 20.0), (-20.0, 140.0), (300.0, -10.0)] {
            let expected = (
                middle_x + (east - 100.0) * scale,
                middle_y - (north - 50.0) * scale,
            );
            close(pixel(&camera, east, north), expected);
        }
        // and the other way: a pixel to metres as the top view had it
        close(
            camera.ground_at(300.0, 500.0).unwrap(),
            (
                100.0 + (300.0 - middle_x) / scale,
                50.0 - (500.0 - middle_y) / scale,
            ),
        );
    }

    #[test]
    fn a_screen_point_goes_to_the_ground_and_back_at_every_angle() {
        for camera in cameras() {
            for (x, y) in [
                (220.0, 0.0),
                (820.0, 400.0),
                (1400.0, 790.0),
                (500.0, 100.0),
            ] {
                let ground = camera
                    .ground_at(x, y)
                    .expect("the ground is under the pixel");
                close(pixel(&camera, ground.0, ground.1), (x, y));
            }
        }
    }

    #[test]
    fn the_target_is_in_the_middle_of_the_area() {
        for camera in cameras() {
            let (east, north) = camera.target();
            close(pixel(&camera, east, north), area().centre());
        }
    }

    #[test]
    fn north_is_up_the_screen_at_turn_0_and_the_turn_is_the_way_the_view_looks() {
        let north_up = Camera::centred(page(), area(), (250.0, 180.0), 120.0, 50.0, 0.0);
        assert!(pixel(&north_up, 250.0, 200.0).1 < pixel(&north_up, 250.0, 160.0).1);
        assert!(pixel(&north_up, 270.0, 180.0).0 > pixel(&north_up, 230.0, 180.0).0);
        // looking east: east is up the screen and north is to the left
        let east_up = Camera::centred(page(), area(), (250.0, 180.0), 120.0, 50.0, 90.0);
        assert!(pixel(&east_up, 270.0, 180.0).1 < pixel(&east_up, 230.0, 180.0).1);
        assert!(pixel(&east_up, 250.0, 200.0).0 < pixel(&east_up, 250.0, 160.0).0);
    }

    #[test]
    fn tilted_ground_that_is_further_away_is_smaller_and_nearer_is_bigger() {
        let camera = Camera::centred(page(), area(), (250.0, 180.0), 120.0, 60.0, 0.0);
        let width_at = |north: f64| {
            let left = pixel(&camera, 240.0, north).0;
            let right = pixel(&camera, 260.0, north).0;
            right - left
        };
        assert!(width_at(220.0) < width_at(180.0) && width_at(180.0) < width_at(140.0));
    }

    #[test]
    fn a_pointer_above_the_horizon_misses_the_ground() {
        let camera = Camera::centred(page(), area(), (250.0, 180.0), 120.0, 70.0, 0.0);
        // the top of the area still looks at the ground at the lowest tilt
        assert!(camera.ground_at(820.0, 0.0).is_some());
        // a pointer far above it looks over the horizon
        assert!(camera.ground_at(820.0, -50_000.0).is_none());
        assert!(camera.ground_at(820.0, -1_000.0).is_none());
    }

    #[test]
    fn a_point_behind_the_camera_is_not_projected() {
        let camera = Camera::centred(page(), area(), (250.0, 180.0), 120.0, 60.0, 0.0);
        // the camera is south of the target looking north: far to the south is behind it
        assert!(camera.project(250.0, -10_000.0).is_none());
        assert!(camera.project(250.0, 400.0).is_some());
    }

    #[test]
    fn metres_across_is_the_ground_across_the_area_at_the_target_at_any_tilt() {
        for tilt in [0.0, 30.0, 60.0] {
            let camera = Camera::centred(page(), area(), (250.0, 180.0), 120.0, tilt, 0.0);
            let (middle_x, middle_y) = area().centre();
            let left = camera.ground_at(middle_x - 600.0, middle_y).unwrap();
            let right = camera.ground_at(middle_x + 600.0, middle_y).unwrap();
            assert!((right.0 - left.0 - 120.0).abs() < 1e-6, "tilt {tilt}");
            assert!((right.1 - left.1).abs() < 1e-6);
        }
    }

    #[test]
    fn zooming_is_about_the_point_looked_at_which_stays_in_the_middle() {
        for mut camera in cameras() {
            let target = camera.target();
            let scale = camera.pixels_per_metre();
            camera.zoom_by(2.5);
            assert!((camera.pixels_per_metre() / scale - 2.5).abs() < 1e-9);
            assert_eq!(camera.target(), target);
            close(pixel(&camera, target.0, target.1), area().centre());
            camera.zoom_by(0.4);
            assert!((camera.pixels_per_metre() / scale - 1.0).abs() < 1e-9);
        }
    }

    #[test]
    fn turning_and_tilting_keep_the_point_looked_at_in_the_middle_of_the_area() {
        for mut camera in cameras() {
            let target = camera.target();
            camera.turn_by(37.0);
            camera.tilt_by(-12.0);
            assert_eq!(camera.target(), target);
            close(pixel(&camera, target.0, target.1), area().centre());
        }
    }

    #[test]
    fn grabbing_the_ground_keeps_the_ground_under_the_pointer_at_any_tilt_and_turn() {
        for mut camera in cameras() {
            let start = (700.0, 500.0);
            let held = camera.ground_at(start.0, start.1).unwrap();
            for (x, y) in [(760.0, 480.0), (500.0, 600.0), (900.0, 300.0)] {
                assert!(camera.drag_ground(held, x, y));
                close(pixel(&camera, held.0, held.1), (x, y));
            }
        }
    }

    #[test]
    fn a_pointer_above_the_horizon_grabs_nothing_and_a_flat_drag_moves_by_the_scale_at_the_target()
    {
        let mut camera = Camera::centred(page(), area(), (250.0, 180.0), 120.0, 70.0, 0.0);
        assert!(!camera.drag_ground((250.0, 180.0), 820.0, -100_000.0));
        assert_eq!(camera.target(), (250.0, 180.0));
        let scale = camera.pixels_per_metre();
        // the ground follows the pointer: right moves the target west, down moves it north
        camera.drag_flat(scale * 10.0, scale * 5.0);
        let (east, north) = camera.target();
        assert!((east - 240.0).abs() < 1e-9 && (north - 185.0).abs() < 1e-9);
        // and turned to look east, down moves the target east
        let mut turned = Camera::centred(page(), area(), (250.0, 180.0), 120.0, 70.0, 90.0);
        turned.drag_flat(0.0, scale * 5.0);
        let (east, north) = turned.target();
        assert!((east - 255.0).abs() < 1e-9 && (north - 180.0).abs() < 1e-9);
    }

    #[test]
    fn panning_moves_the_map_with_the_fingers_in_the_top_view() {
        let mut camera = Camera::centred(page(), area(), (250.0, 180.0), 120.0, 0.0, 0.0);
        let before = pixel(&camera, 250.0, 180.0);
        camera.pan_by_pixels(30.0, -20.0);
        close(
            pixel(&camera, 250.0, 180.0),
            (before.0 + 30.0, before.1 - 20.0),
        );
    }

    #[test]
    fn panning_a_tilted_view_brings_the_ground_a_finger_away_to_the_middle() {
        for mut camera in cameras() {
            let (middle_x, middle_y) = area().centre();
            let (delta_x, delta_y) = (40.0, -25.0);
            let coming = camera
                .ground_at(middle_x - delta_x, middle_y - delta_y)
                .unwrap();
            camera.pan_by_pixels(delta_x, delta_y);
            close(pixel(&camera, coming.0, coming.1), (middle_x, middle_y));
        }
    }

    #[test]
    fn scrolling_up_a_tilted_view_goes_along_the_ground_the_way_the_view_looks() {
        // fingers moving down the screen bring the ground from the far side nearer: the target moves away
        let mut camera = Camera::centred(page(), area(), (250.0, 180.0), 120.0, 50.0, 0.0);
        camera.pan_by_pixels(0.0, 100.0);
        assert!(camera.target().1 > 180.0);
        assert!((camera.target().0 - 250.0).abs() < 1e-9);
        let mut turned = Camera::centred(page(), area(), (250.0, 180.0), 120.0, 50.0, 90.0);
        turned.pan_by_pixels(0.0, 100.0);
        assert!(turned.target().0 > 250.0);
        assert!((turned.target().1 - 180.0).abs() < 1e-9);
    }

    #[test]
    fn the_limits_hold_for_scale_tilt_and_where_the_target_is() {
        let mut camera = Camera::fitted(page(), area(), 50.0, 0.0);
        camera.tilt_by(1000.0);
        assert!((camera.tilt_degrees() - MOST_TILT_DEGREES).abs() < 1e-9);
        camera.tilt_by(-1000.0);
        assert_eq!(camera.tilt_degrees(), 0.0);
        camera.zoom_by(1e9);
        assert_eq!(camera.pixels_per_metre(), MOST_PIXELS_PER_METRE);
        camera.zoom_by(1e-9);
        assert!(camera.pixels_per_metre() < MOST_PIXELS_PER_METRE / 10.0);
        let smallest = camera.pixels_per_metre();
        camera.zoom_by(0.5);
        assert_eq!(camera.pixels_per_metre(), smallest);
        for sign in [1.0, -1.0] {
            camera.pan_by_pixels(sign * 1e7, sign * 1e7);
            let (east, north) = camera.target();
            assert!(east >= page().west && east <= page().east);
            assert!(north >= page().south && north <= page().north);
        }
    }

    #[test]
    fn turning_wraps_and_keeps_the_target() {
        let mut camera = Camera::centred(page(), area(), (250.0, 180.0), 120.0, 50.0, 350.0);
        camera.turn_by(20.0);
        assert!((camera.turn_degrees() - 10.0).abs() < 1e-9);
        camera.turn_by(-30.0);
        assert!((camera.turn_degrees() - 340.0).abs() < 1e-9);
        assert_eq!(camera.target(), (250.0, 180.0));
    }

    #[test]
    fn the_tilt_key_goes_between_the_top_view_and_fifty_degrees_and_keeps_the_target() {
        let mut camera = Camera::centred(page(), area(), (250.0, 180.0), 120.0, 20.0, 30.0);
        camera.toggle_tilt();
        assert_eq!(camera.tilt_degrees(), 0.0);
        camera.toggle_tilt();
        assert!((camera.tilt_degrees() - TILTED_DEGREES).abs() < 1e-9);
        assert_eq!(camera.target(), (250.0, 180.0));
        close(pixel(&camera, 250.0, 180.0), area().centre());
    }

    #[test]
    fn a_fitted_view_shows_the_whole_page_at_any_tilt() {
        for tilt in [0.0, 50.0, 70.0] {
            let camera = Camera::fitted(page(), area(), tilt, 0.0);
            for (east, north) in [
                (page().west, page().north),
                (page().east, page().north),
                (page().east, page().south),
                (page().west, page().south),
            ] {
                let at = camera.project(east, north).expect("in front");
                assert!(
                    at.x > area().left && at.x < area().left + area().width,
                    "tilt {tilt}"
                );
                assert!(
                    at.y > area().top && at.y < area().top + area().height,
                    "tilt {tilt}"
                );
            }
        }
    }

    #[test]
    fn the_top_view_sees_the_rectangle_the_old_view_showed() {
        let camera = Camera::centred(page(), area(), (100.0, 50.0), 120.0, 0.0, 0.0);
        let sight = camera.sight();
        let scale = camera.pixels_per_metre();
        let (west, north) = (100.0 - 600.0 / scale, 50.0 + 400.0 / scale);
        assert!(sight.sees(MetreRect {
            west: west + 0.1,
            south: north - 1.0,
            east: west + 1.0,
            north: north - 0.1
        }));
        assert!(!sight.sees(MetreRect {
            west: west - 20.0,
            south: north - 1.0,
            east: west - 0.1,
            north: north - 0.1
        }));
        assert!((crate::sight::area(sight.polygon()) - 120.0 * 80.0).abs() < 1e-6);
    }

    #[test]
    fn what_is_seen_is_what_the_pixels_of_the_area_cover() {
        for camera in cameras() {
            let sight = camera.sight();
            assert!(sight.sees(MetreRect {
                west: camera.target().0 - 0.1,
                south: camera.target().1 - 0.1,
                east: camera.target().0 + 0.1,
                north: camera.target().1 + 0.1
            }));
            // every pixel of the area has ground behind it, and that ground is in sight
            for (x, y) in [
                (221.0, 1.0),
                (1419.0, 1.0),
                (1419.0, 799.0),
                (221.0, 799.0),
                (820.0, 2.0),
            ] {
                let (east, north) = camera.ground_at(x, y).unwrap();
                let tiny = MetreRect {
                    west: east - 0.01,
                    south: north - 0.01,
                    east: east + 0.01,
                    north: north + 0.01,
                };
                let distance = camera.distance();
                let far = FAR_DISTANCES * distance;
                let (forward, _, _) = camera.axes();
                let position = camera.position();
                let ahead = (east - position[0]) * forward[0] + (north - position[1]) * forward[1];
                let heading = forward[0].hypot(forward[1]);
                let within_far = heading < 1e-9 || ahead / heading <= far;
                if within_far {
                    assert!(camera.sight().sees(tiny), "{x},{y} at {east},{north}");
                }
            }
        }
    }

    #[test]
    fn at_the_lowest_tilt_the_whole_screen_is_in_sight_and_the_sight_is_a_wedge() {
        let camera = Camera::centred(page(), area(), (250.0, 180.0), 120.0, 70.0, 0.0);
        let sight = camera.sight();
        let position = camera.position();
        let reach = 7.8 * camera.distance();
        // the top of the screen is the furthest ground, and it is within the far distance
        let top = camera.ground_at(820.0, 0.0).unwrap();
        assert!((top.1 - position[1] - reach).abs() < 0.05 * reach);
        assert!(sight
            .polygon()
            .iter()
            .any(|corner| (corner.1 - top.1).abs() < 1e-6));
        // and the polygon is wider at the far end than the near
        let width_at = |north: f64| {
            let ground = crate::sight::clip_convex(
                &[
                    (-1e6, north - 0.01),
                    (1e6, north - 0.01),
                    (1e6, north + 0.01),
                    (-1e6, north + 0.01),
                ],
                sight.polygon(),
            );
            let east: Vec<f64> = ground.iter().map(|point| point.0).collect();
            east.iter().cloned().fold(f64::MIN, f64::max)
                - east.iter().cloned().fold(f64::MAX, f64::min)
        };
        assert!(width_at(300.0) > width_at(120.0));
    }

    #[test]
    fn a_nearer_far_distance_cuts_the_sight_there() {
        let camera = Camera::centred(page(), area(), (250.0, 180.0), 120.0, 70.0, 0.0);
        let position = camera.position();
        let far = 3.0 * camera.distance();
        let cut = camera.sight_within(3.0);
        assert!(!cut.polygon().is_empty());
        for (_, north) in cut.polygon() {
            assert!(north - position[1] <= far + 1e-6);
        }
        assert!(cut
            .polygon()
            .iter()
            .any(|(_, north)| (north - position[1] - far).abs() < 1e-6));
        // ground beyond is not in the cut sight and is in the whole one
        let beyond = MetreRect {
            west: 240.0,
            south: position[1] + far + 10.0,
            east: 260.0,
            north: position[1] + far + 20.0,
        };
        assert!(!cut.sees(beyond));
        assert!(camera.sight().sees(beyond));
    }

    #[test]
    fn the_nearest_ground_of_a_square_is_nearer_in_a_tilted_view_and_the_distance_in_the_top_view()
    {
        let top = Camera::centred(page(), area(), (250.0, 180.0), 120.0, 0.0, 0.0);
        let square = MetreRect {
            west: 200.0,
            south: 150.0,
            east: 300.0,
            north: 250.0,
        };
        let depth = top.nearest_depth(&top.sight(), square).unwrap();
        assert!((depth - top.distance()).abs() < 1e-6);
        let tilted = Camera::centred(page(), area(), (250.0, 180.0), 120.0, 60.0, 0.0);
        let near = tilted.nearest_depth(&tilted.sight(), square).unwrap();
        let far_square = MetreRect {
            south: 230.0,
            north: 330.0,
            ..square
        };
        let far = tilted.nearest_depth(&tilted.sight(), far_square).unwrap();
        assert!(near < far);
        // a square out of sight has no depth
        let away = MetreRect {
            west: 5000.0,
            south: 5000.0,
            east: 5100.0,
            north: 5100.0,
        };
        assert!(tilted.nearest_depth(&tilted.sight(), away).is_none());
        // the scale there is the scale at the target scaled by the depth
        let scale = tilted.pixels_per_metre_at(near);
        assert!((scale - tilted.pixels_per_metre() * tilted.distance() / near).abs() < 1e-9);
    }

    #[test]
    fn a_new_area_keeps_the_place_and_the_scale() {
        let camera = Camera::centred(page(), area(), (100.0, 50.0), 120.0, 0.0, 0.0);
        let scale = camera.pixels_per_metre();
        let smaller = PixelRect {
            width: 600.0,
            height: 400.0,
            ..area()
        };
        let moved = camera.moved_to(page(), smaller);
        assert_eq!(moved.pixels_per_metre(), scale);
        close(pixel(&moved, 100.0, 50.0), smaller.centre());
    }

    #[test]
    fn height_comes_from_one_function() {
        assert_eq!(ground_height(12.0, -3.0), 0.0);
    }
}
