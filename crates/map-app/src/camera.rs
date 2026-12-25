//! Where the map is on the screen: a camera that looks at a point of the ground
//! from a distance, tilted and turned, with perspective. Pure arithmetic, so
//! what a scroll, a pinch, a drag or a click means is tested without a window.
//!
//! The world is east, north, up in metres. The point looked at, the target, is at
//! height 0 wherever the ground rises under it: the camera model stays a plain
//! one, and heights are metres on top of it. The camera looks at `target` from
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
//!
//! **Walking** the camera is a person standing on the ground instead (`Camera::walking`): the
//! target is where they stand, the eye is `EYE_HEIGHT_METRES` above the ground there, and the
//! tilt goes past level (90) to `MOST_WALK_TILT_DEGREES`, so the view can hold the horizon and
//! the sky over it. The scale and the distance are then those at `WALK_FOCUS_METRES`, and what
//! the camera sees ends `WALK_FAR_METRES` away.

use crate::geometry::{MetreRect, PixelRect};
use crate::hidden::ViewRect;
use crate::sight::{clip_half_plane, convex_hull, Sight};

/// From the top of the screen to its bottom.
pub const FIELD_OF_VIEW_DEGREES: f64 = 35.0;

/// The lowest the camera goes: 0 is straight down.
pub const MOST_TILT_DEGREES: f64 = 70.0;

/// The tilt the app starts at and the `T` key goes to.
pub const TILTED_DEGREES: f64 = 50.0;

/// How high a standing person's eyes are above the ground, in metres. Pascal's (2026-12-13): a
/// tall person's, over the average adult's 1.5 to 1.7 m, so the view clears the tall grass.
pub const EYE_HEIGHT_METRES: f64 = 1.9;

/// Walking, the camera looks from straight down (0) through level (90) to 30 degrees above the
/// horizon.
pub const MOST_WALK_TILT_DEGREES: f64 = 120.0;

/// The tilt a walk starts at: 5 degrees below level, where the eyes rest when walking. By eye.
pub const WALK_TILT_DEGREES: f64 = 85.0;

/// Walking, the field of view from the top of the screen to the bottom. Wider than the map's,
/// which is a long lens looking down on a model: at eye height that is binoculars.
pub const WALK_FIELD_OF_VIEW_DEGREES: f64 = 60.0;

/// Walking, the distance the scale is said at and what stands for the distance to the target.
/// By eye: a few houses away.
pub(crate) const WALK_FOCUS_METRES: f64 = 20.0;

/// Walking, what the camera sees ends this far away: past the far side of the start map.
pub const WALK_FAR_METRES: f64 = 3000.0;

/// How far a ray above the horizon is followed for `ground_sight`: past any map.
const HORIZON_METRES: f64 = 1.0e6;

/// How far under the eye the highest ground a ray can meet is taken (`sight_within`): any small
/// height, so that a ray going down meets it close in front.
const EYE_CLEARANCE: f64 = 0.01;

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

/// Physical pixels to the metre at the target: about 9 m across a screen 1440 pixels wide, near enough to see a
/// tussock's blades and the cushions of a bog's moss. It was 48 (30 m across, a hex of a thousand pixels) while the
/// drawing was the finest detail there was; the plants have detail to a few centimetres (Pascal 2026-12-15, of the
/// bog's moss: "I think we need to get a bit closer").
pub const MOST_PIXELS_PER_METRE: f64 = 160.0;

/// The part of the map area that the page fills when it is fitted; the rest is a
/// margin so the rim of the page is not on the window's edge.
const FIT_FILL: f64 = 0.96;

/// What the vertex shader of the ground needs (see `Camera::view_rows`): the
/// camera's position and the near distance in `position.w`, and three rows that
/// give clip x, clip y and depth from a point's offset from the camera.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ViewRows {
    pub position: [f32; 4],
    pub row_x: [f32; 4],
    pub row_y: [f32; 4],
    pub row_depth: [f32; 4],
}

/// A ground point on the screen: window pixels, and how far in front of the
/// camera it is along the line of sight (what perspective divides by).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Projected {
    pub x: f64,
    pub y: f64,
    pub depth: f64,
}

/// A camera in the terms the command line and the tools say it: the ground point looked at, the metres
/// of ground across the map area there, and the angles in degrees (`--view`, `--tilt`, `--turn`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CameraView {
    pub east: f64,
    pub north: f64,
    pub metres_across: f64,
    pub tilt_degrees: f64,
    pub turn_degrees: f64,
    /// A person standing at `east`, `north` instead of a camera looking at it from a distance:
    /// `metres_across` is then what the screen shows `WALK_FOCUS_METRES` away.
    pub walking: bool,
}

/// A camera as a pass over the finished frame uses it: the point of the world at a pixel whose depth along the
/// way the camera looks is `z` is `position + z * (forward + right_per_pixel * (x - centre.0) - up_per_pixel * (y - centre.1))`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PassView {
    pub position: [f64; 3],
    pub forward: [f64; 3],
    pub right_per_pixel: [f64; 3],
    pub up_per_pixel: [f64; 3],
    pub centre: (f64, f64),
    /// The pixels the map is drawn in: the palette's strip is outside it.
    pub area: PixelRect,
    /// The distance to the point the camera looks at, which is the focus.
    pub focus_distance: f64,
    /// The depth buffer holds `near / z`.
    pub near: f64,
    /// Where the camera is and how it looks: the zoom and the tilt.
    pub view: CameraView,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Camera {
    page: MetreRect,
    area: PixelRect,
    target: (f64, f64),
    pixels_per_metre: f64,
    tilt: f64,
    turn: f64,
    /// How high the ground rises at most, in metres: the sight is of the ground
    /// at 0 and of the ground at this height, since a hill at the bottom of the
    /// screen is seen nearer than the paper under it would be.
    relief: f64,
    /// Walking: the height of the eye, in metres; the person stands at `target`.
    eye: Option<f64>,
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
    /// The same camera on a screen of `scale` of the pixels each way (`Draw::WorldScale`): the world is drawn
    /// and judged by its size at the pixels it is drawn in.
    pub fn scaled(self, scale: f64) -> Camera {
        Camera {
            area: PixelRect {
                left: self.area.left * scale,
                top: self.area.top * scale,
                width: self.area.width * scale,
                height: self.area.height * scale,
            },
            pixels_per_metre: self.pixels_per_metre * scale,
            ..self
        }
    }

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
            relief: 0.0,
            eye: None,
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

    /// The same camera for ground that rises as high as `highest` metres.
    pub fn with_relief(self, highest: f64) -> Camera {
        Camera {
            relief: highest.max(0.0),
            ..self
        }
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
            relief: 0.0,
            eye: None,
        };
        camera.keep_inside_limits();
        camera
    }

    /// A person standing at `standing` on ground `ground_height` metres high, looking
    /// `tilt_degrees` from straight down (90 is level) and `turn_degrees` round from north.
    pub fn walking(
        page: MetreRect,
        area: PixelRect,
        standing: (f64, f64),
        ground_height: f64,
        tilt_degrees: f64,
        turn_degrees: f64,
    ) -> Camera {
        let mut camera = Camera {
            page,
            area,
            target: standing,
            pixels_per_metre: 1.0,
            tilt: tilt_degrees.to_radians(),
            turn: turn_degrees.to_radians().rem_euclid(std::f64::consts::TAU),
            relief: 0.0,
            eye: Some(ground_height + EYE_HEIGHT_METRES),
        };
        camera.keep_inside_limits();
        camera
    }

    /// Whether the camera is a person standing on the ground.
    pub fn is_walking(&self) -> bool {
        self.eye.is_some()
    }

    /// Walking: the person goes `forward_metres` the way they face (back if negative) and
    /// `right_metres` to their right, and stays on the page. Their eyes are put back over the
    /// ground with `stand_on`.
    pub fn walk_by(&mut self, forward_metres: f64, right_metres: f64) {
        let (sine, cosine) = self.turn.sin_cos();
        self.target.0 += forward_metres * sine + right_metres * cosine;
        self.target.1 += forward_metres * cosine - right_metres * sine;
        self.keep_inside_limits();
    }

    /// Walking: the ground where the person stands is `ground_height` metres high.
    pub fn stand_on(&mut self, ground_height: f64) {
        if self.eye.is_some() {
            self.eye = Some(ground_height + EYE_HEIGHT_METRES);
        }
    }

    /// What the camera looks at and from where, as `Camera::centred` takes it.
    pub fn view(&self) -> CameraView {
        CameraView {
            east: self.target.0,
            north: self.target.1,
            metres_across: self.area.width / self.pixels_per_metre(),
            tilt_degrees: self.tilt.to_degrees(),
            turn_degrees: self.turn.to_degrees(),
            walking: self.is_walking(),
        }
    }

    /// The pixels the map is drawn in.
    pub fn area(&self) -> PixelRect {
        self.area
    }

    /// The point of the ground the camera looks at.
    pub fn target(&self) -> (f64, f64) {
        self.target
    }

    /// Pixels to the metre across the screen at the target.
    pub fn pixels_per_metre(&self) -> f64 {
        if self.is_walking() {
            self.focal() / WALK_FOCUS_METRES
        } else {
            self.pixels_per_metre
        }
    }

    #[cfg(test)]
    pub fn relief_for_test(&self) -> f64 {
        self.relief
    }

    pub fn tilt_degrees(&self) -> f64 {
        self.tilt.to_degrees()
    }

    pub fn turn_degrees(&self) -> f64 {
        self.turn.to_degrees()
    }

    /// Pixels from the middle of the area to its top at a depth of one metre.
    fn focal(&self) -> f64 {
        self.area.height / 2.0 / (self.field_of_view_degrees().to_radians() / 2.0).tan()
    }

    /// From the top of the screen to the bottom: the map's, or the walk's.
    pub fn field_of_view_degrees(&self) -> f64 {
        if self.is_walking() {
            WALK_FIELD_OF_VIEW_DEGREES
        } else {
            FIELD_OF_VIEW_DEGREES
        }
    }

    /// How far the camera is from the target, in metres.
    pub fn distance(&self) -> f64 {
        self.focal() / self.pixels_per_metre()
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
        if let Some(height) = self.eye {
            return [self.target.0, self.target.1, height];
        }
        let (forward, _, _) = self.axes();
        let distance = self.distance();
        [
            self.target.0 - distance * forward[0],
            self.target.1 - distance * forward[1],
            -distance * forward[2],
        ]
    }

    /// Where a point of the paper (height 0) is in the window, or `None` if it
    /// is not in front of the camera.
    pub fn project(&self, east: f64, north: f64) -> Option<Projected> {
        let at = self.project_unclipped(east, north);
        (at.depth > NEAR_METRES).then_some(at)
    }

    /// The part of a polygon of paper that is in front of the camera: what can be
    /// projected. At height 0 how deep a point is is linear in its east and
    /// north, and cutting a polygon at the near depth keeps it a polygon.
    pub fn in_front(&self, outline: &[(f64, f64)]) -> Vec<(f64, f64)> {
        clip_half_plane(outline, |(east, north)| {
            self.project_unclipped(east, north).depth - NEAR_METRES
        })
    }

    /// As `project`, for a point that may be behind the camera, where `x` and
    /// `y` mean nothing.
    pub fn project_unclipped(&self, east: f64, north: f64) -> Projected {
        self.project_at(east, north, 0.0)
    }

    /// As `project_unclipped`, for a point `height` metres up.
    pub fn project_at(&self, east: f64, north: f64, height: f64) -> Projected {
        let (forward, right, up) = self.axes();
        let position = self.position();
        let offset = [
            east - position[0],
            north - position[1],
            height - position[2],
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

    /// The ray through a point of the window: where it starts (the camera) and
    /// the way it goes, in metres east, north and up.
    pub fn ray(&self, x: f64, y: f64) -> ([f64; 3], [f64; 3]) {
        let (forward, right, up) = self.axes();
        let (middle_x, middle_y) = self.area.centre();
        let focal = self.focal();
        let across = x - middle_x;
        let upward = -(y - middle_y);
        let direction: Vector =
            std::array::from_fn(|at| forward[at] * focal + right[at] * across + up[at] * upward);
        (self.position(), direction)
    }

    /// The paper at a point of the window, in metres east and north: the ray
    /// through the pixel onto the plane at height 0. `None` where the ray misses
    /// it, as it does above the horizon.
    pub fn ground_at(&self, x: f64, y: f64) -> Option<(f64, f64)> {
        self.plane_at(x, y, 0.0)
    }

    /// Where the ray through a point of the window meets the plane `height`
    /// metres up, in metres east and north.
    pub fn plane_at(&self, x: f64, y: f64, height: f64) -> Option<(f64, f64)> {
        let (position, ray) = self.ray(x, y);
        if ray[2] >= 0.0 {
            return None;
        }
        let along = (height - position[2]) / ray[2];
        (along > 0.0).then(|| (position[0] + along * ray[0], position[1] + along * ray[1]))
    }

    /// What a vertex shader needs to put a point of the world on the screen, for
    /// a target of `width` by `height` pixels. The same arithmetic as
    /// `project_at`, written as rows that are multiplied by the point's offset
    /// from the camera: the clip x and y are already multiplied by the depth, which
    /// is w, so that the GPU's divide by w and its perspective-correct
    /// interpolation of the picture are the camera's.
    pub fn view_rows(&self, width: f64, height: f64) -> ViewRows {
        let (forward, right, up) = self.axes();
        let (middle_x, middle_y) = self.area.centre();
        let focal = self.focal();
        let row_x: Vector = std::array::from_fn(|at| {
            (2.0 * middle_x / width - 1.0) * forward[at] + 2.0 * focal / width * right[at]
        });
        let row_y: Vector = std::array::from_fn(|at| {
            (1.0 - 2.0 * middle_y / height) * forward[at] + 2.0 * focal / height * up[at]
        });
        let position = self.position();
        let narrow = |vector: Vector| [vector[0] as f32, vector[1] as f32, vector[2] as f32, 0.0];
        ViewRows {
            position: [
                position[0] as f32,
                position[1] as f32,
                position[2] as f32,
                NEAR_METRES as f32,
            ],
            row_x: narrow(row_x),
            row_y: narrow(row_y),
            row_depth: narrow(forward),
        }
    }

    /// What a pass over the finished frame needs of the camera (`passes.rs`): where a pixel is in the world
    /// from its depth, and the zoom and the tilt that decide how much depth of field there is.
    pub fn pass_view(&self) -> PassView {
        let (forward, right, up) = self.axes();
        let focal = self.focal();
        let per_pixel = |axis: Vector| axis.map(|component| component / focal);
        PassView {
            position: self.position(),
            forward,
            right_per_pixel: per_pixel(right),
            up_per_pixel: per_pixel(up),
            centre: self.area.centre(),
            area: self.area,
            focus_distance: self.distance(),
            near: NEAR_METRES,
            view: self.view(),
        }
    }

    /// The ground the screen covers, as a polygon, ending at a far distance: the
    /// paper and the ground as high as the camera's relief.
    pub fn sight(&self) -> Sight {
        self.sight_within(FAR_DISTANCES)
    }

    /// Every ground the screen can show, out to the horizon: the sight without its far end, whose rays
    /// above the horizon go on the way they point. It decides which chunks have their ground drawn; a
    /// ground beyond `sight`'s far end is still seen, a row of pixels at the horizon.
    pub fn ground_sight(&self) -> Sight {
        let position = self.position();
        let top = self.relief.min(position[2] - EYE_CLEARANCE).max(0.0);
        let corners = [
            (self.area.left, self.area.top),
            (self.area.left + self.area.width, self.area.top),
            (
                self.area.left + self.area.width,
                self.area.top + self.area.height,
            ),
            (self.area.left, self.area.top + self.area.height),
        ];
        let mut points: Vec<(f64, f64)> = Vec::new();
        for (x, y) in corners {
            let (_, ray) = self.ray(x, y);
            let heading = ray[0].hypot(ray[1]).max(1e-9);
            for height in [0.0, top] {
                points.push(self.plane_at(x, y, height).unwrap_or((
                    position[0] + HORIZON_METRES * ray[0] / heading,
                    position[1] + HORIZON_METRES * ray[1] / heading,
                )));
            }
        }
        // a straight edge of the screen is a straight line on the ground, and it ends at the horizon where the
        // edge crosses it: not where the corner above the horizon points
        let (forward, _, up) = self.axes();
        if up[2].abs() > 1e-9 {
            let horizon = self.area.centre().1 + forward[2] * self.focal() / up[2];
            if horizon > self.area.top && horizon < self.area.top + self.area.height {
                for x in [self.area.left, self.area.left + self.area.width] {
                    let (_, ray) = self.ray(x, horizon);
                    let heading = ray[0].hypot(ray[1]).max(1e-9);
                    points.push((
                        position[0] + HORIZON_METRES * ray[0] / heading,
                        position[1] + HORIZON_METRES * ray[1] / heading,
                    ));
                }
            }
        }
        Sight::new(convex_hull(points), self.target)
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
        let far = if self.is_walking() {
            WALK_FAR_METRES
        } else {
            far_distances * self.distance()
        };
        let corners = [
            (self.area.left, self.area.top),
            (self.area.left + self.area.width, self.area.top),
            (
                self.area.left + self.area.width,
                self.area.top + self.area.height,
            ),
            (self.area.left, self.area.top + self.area.height),
        ];
        // each corner of the screen meets the paper and the highest ground in two
        // places; the hull of them all is every ground the screen can show
        // A ray going down meets ground only below the eye, so the highest ground is taken no higher than just under
        // it. A person walking on raised ground has trees taller than their eyes: a plane over the eye is met by no
        // ray, every corner fell back to the far point, and the ground at their feet was out of sight (no plants
        // near them, 2026-12-16).
        let top = self.relief.min(position[2] - EYE_CLEARANCE).max(0.0);
        let mut points: Vec<(f64, f64)> = Vec::new();
        for (x, y) in corners {
            for height in [0.0, top] {
                points.push(self.plane_at(x, y, height).unwrap_or_else(|| {
                    // above the horizon: as far as the far distance, the way the ray points
                    let (middle_x, _) = self.area.centre();
                    let side = if x < middle_x { -1.0 } else { 1.0 };
                    let right = (heading.1, -heading.0);
                    (
                        position[0] + far * (heading.0 + side * right.0),
                        position[1] + far * (heading.1 + side * right.1),
                    )
                }));
            }
        }
        let polygon = convex_hull(points);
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

    /// How deep the nearest corner of a square of the paper is: depth is linear over the paper, so its least is at
    /// a corner. Where the whole square is in view it is `nearest_depth`; where some is out of it, it may be nearer
    /// than what is seen, never further. Four dot products where `nearest_depth` clips the square to the sight.
    pub fn nearest_corner_depth(&self, square: MetreRect) -> f64 {
        [
            (square.west, square.north),
            (square.east, square.north),
            (square.east, square.south),
            (square.west, square.south),
        ]
        .into_iter()
        .map(|(east, north)| self.project_unclipped(east, north).depth)
        .fold(f64::INFINITY, f64::min)
    }

    /// How far the eye is from the nearest a point over a square of the paper can be, up to `highest` metres high:
    /// whichever way the camera looks, nothing there is less deep than its share of this at the view's corner.
    pub fn distance_to(&self, square: MetreRect, highest: f64) -> f64 {
        let [east, north, up] = self.position();
        let aside = (square.west - east).max(east - square.east).max(0.0);
        let along = (square.south - north).max(north - square.north).max(0.0);
        aside.hypot(along).hypot((up - highest).max(0.0))
    }

    /// The camera's place, its axes and the view's edges, worked out once for the many questions a frame asks of
    /// them (one for each tree in sight).
    pub fn eye(&self) -> Eye {
        let (forward, right, up) = self.axes();
        let focal = self.focal();
        Eye {
            position: self.position(),
            forward,
            right,
            up,
            focal,
            slope_across: self.area.width / 2.0 / focal,
            slope_up: self.area.height / 2.0 / focal,
        }
    }

    /// Pixels to the metre across the screen at a depth.
    pub fn pixels_per_metre_at(&self, depth: f64) -> f64 {
        self.focal() / depth
    }

    /// The map follows the fingers: the ground that was `delta` pixels
    /// away (the other way) comes to the middle of the area.
    pub fn pan_by_pixels(&mut self, delta_x: f64, delta_y: f64) {
        if self.is_walking() {
            self.drag_flat(delta_x, delta_y);
            return;
        }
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
        if self.is_walking() {
            return;
        }
        self.pixels_per_metre *= factor;
        self.keep_inside_limits();
    }

    /// Grabs the ground: moves the camera along it so that `held`, a point of the
    /// ground (east, north, up) that was under the pointer when it was grabbed, is
    /// under the point `x`, `y` now, at any tilt and turn and at any height: the
    /// ray through the pointer is cut by the plane at the height of `held`, and
    /// the camera moves by the way from there to `held`. Says whether the ray
    /// meets that plane; if it does not (above the horizon) nothing moved.
    pub fn drag_ground(&mut self, held: [f64; 3], x: f64, y: f64) -> bool {
        // walking, the ground under the pointer is far off and races: the person walks instead
        if self.is_walking() {
            return false;
        }
        let Some(now) = self.plane_at(x, y, held[2]) else {
            return false;
        };
        self.target.0 += held[0] - now.0;
        self.target.1 += held[1] - now.1;
        self.keep_inside_limits();
        true
    }

    /// The ground follows the pointer by `delta_x`, `delta_y` pixels at the scale
    /// of the point looked at, along the way the view looks and across it: for a
    /// pointer that is not over the ground.
    pub fn drag_flat(&mut self, delta_x: f64, delta_y: f64) {
        let (sine, cosine) = self.turn.sin_cos();
        let (across, along) = (
            delta_x / self.pixels_per_metre(),
            delta_y / self.pixels_per_metre(),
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
        let most_tilt = if self.is_walking() {
            MOST_WALK_TILT_DEGREES
        } else {
            MOST_TILT_DEGREES
        };
        self.tilt = self.tilt.clamp(0.0, most_tilt.to_radians());
        self.target.0 = self.target.0.clamp(self.page.west, self.page.east);
        self.target.1 = self.target.1.clamp(self.page.south, self.page.north);
    }
}

fn fit_scale(page: MetreRect, area: PixelRect) -> f64 {
    (area.width / page.width()).min(area.height / page.height()) * FIT_FILL
}

/// What a camera's view is from (`Camera::eye`): its sines, cosines and tangent once, not for each tree.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Eye {
    position: Vector,
    forward: Vector,
    right: Vector,
    up: Vector,
    focal: f64,
    /// How far out the view's side and top edges are for each metre of depth.
    slope_across: f64,
    slope_up: f64,
}

impl Eye {
    /// How deep a point (east, north, up) is, along the way the camera looks.
    pub fn depth_at(&self, point: [f64; 3]) -> f64 {
        dot(
            [
                point[0] - self.position[0],
                point[1] - self.position[1],
                point[2] - self.position[2],
            ],
            self.forward,
        )
    }

    /// How deep the middle of a ball of `radius` metres round `centre` (east, north, up) is, if any of it
    /// is in the view: in front of the near plane and inside each edge of the map area. A test of the ball
    /// against the view's planes, so a ball beside a corner may pass that is not quite in it, never the
    /// other way.
    pub fn depth_of_ball(&self, centre: [f64; 3], radius: f64) -> Option<f64> {
        let offset = [
            centre[0] - self.position[0],
            centre[1] - self.position[1],
            centre[2] - self.position[2],
        ];
        let depth = dot(offset, self.forward);
        if depth + radius <= NEAR_METRES {
            return None;
        }
        // each edge's plane through the eye: across is how far out the ball's middle is, slope the edge's
        let inside = |across: f64, slope: f64| {
            (across.abs() - depth * slope) / (1.0 + slope * slope).sqrt() <= radius
        };
        let inside_both = inside(dot(offset, self.right), self.slope_across)
            && inside(dot(offset, self.up), self.slope_up);
        inside_both.then_some(depth)
    }

    /// Pixels to the metre across the screen at a depth.
    pub fn pixels_per_metre_at(&self, depth: f64) -> f64 {
        self.focal / depth
    }

    /// How far from the eye `point` is along the ground, and how far below the eye.
    pub fn level_and_below(&self, point: [f64; 3]) -> (f64, f64) {
        (
            (point[0] - self.position[0]).hypot(point[1] - self.position[1]),
            self.position[2] - point[2],
        )
    }

    /// How many times as wide as it is high the view is.
    pub fn aspect(&self) -> f64 {
        self.slope_across / self.slope_up
    }

    /// The offset of `centre` across, up and along the way the camera looks.
    fn offset(&self, centre: [f64; 3]) -> (f64, f64, f64) {
        let offset = [
            centre[0] - self.position[0],
            centre[1] - self.position[1],
            centre[2] - self.position[2],
        ];
        (
            dot(offset, self.right),
            dot(offset, self.up),
            dot(offset, self.forward),
        )
    }

    /// The rectangle of the view (`hidden::ViewRect`) a box from `low` to `high` (east, north, up) covers at
    /// most, and how deep its nearest point is: the rectangle round its corners. `None` when a corner is
    /// nearer than the near distance, where a rectangle means nothing.
    pub fn view_rect_round_box(&self, low: [f64; 3], high: [f64; 3]) -> Option<(ViewRect, f64)> {
        // the corners as the middle and a step along each axis, each across, up and deep: a corner is the
        // middle's three plus or minus each step's, with no product of its own (thousands a frame)
        let middle = [0, 1, 2].map(|axis| (low[axis] + high[axis]) / 2.0);
        let (across, up, depth) = self.offset(middle);
        let steps = [0, 1, 2].map(|axis| {
            let half = (high[axis] - low[axis]) / 2.0;
            [
                self.right[axis] * half,
                self.up[axis] * half,
                self.forward[axis] * half,
            ]
        });
        let mut rect = ViewRect {
            left: f64::INFINITY,
            right: f64::NEG_INFINITY,
            bottom: f64::INFINITY,
            top: f64::NEG_INFINITY,
        };
        let mut nearest = f64::INFINITY;
        for corner in 0..8 {
            let (mut corner_across, mut corner_up, mut corner_depth) = (across, up, depth);
            for (axis, step) in steps.iter().enumerate() {
                let sign = if corner >> axis & 1 == 0 { -1.0 } else { 1.0 };
                corner_across += sign * step[0];
                corner_up += sign * step[1];
                corner_depth += sign * step[2];
            }
            if corner_depth <= NEAR_METRES {
                return None;
            }
            nearest = nearest.min(corner_depth);
            let (x, y) = (
                corner_across / corner_depth / self.slope_across,
                corner_up / corner_depth / self.slope_up,
            );
            rect.left = rect.left.min(x);
            rect.right = rect.right.max(x);
            rect.bottom = rect.bottom.min(y);
            rect.top = rect.top.max(y);
        }
        Some((rect, nearest))
    }

    /// The rectangle of the view `across` metres to each side and `up` metres up and down of `middle`, as
    /// seen at `depth` metres deep: what a crown there covers of the view.
    pub fn view_rect_at(
        &self,
        middle: [f64; 3],
        across: f64,
        up: f64,
        depth: f64,
    ) -> Option<ViewRect> {
        let (middle_across, middle_up, middle_depth) = self.offset(middle);
        if middle_depth <= NEAR_METRES || depth <= NEAR_METRES {
            return None;
        }
        let (centre_across, centre_up) = (
            middle_across / middle_depth / self.slope_across,
            middle_up / middle_depth / self.slope_up,
        );
        let (half_across, half_up) = (
            across / depth / self.slope_across,
            up / depth / self.slope_up,
        );
        Some(ViewRect {
            left: centre_across - half_across,
            right: centre_across + half_across,
            bottom: centre_up - half_up,
            top: centre_up + half_up,
        })
    }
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
                assert!(camera.drag_ground([held.0, held.1, 0.0], x, y));
                close(pixel(&camera, held.0, held.1), (x, y));
            }
        }
    }

    #[test]
    fn a_pointer_above_the_horizon_grabs_nothing_and_a_flat_drag_moves_by_the_scale_at_the_target()
    {
        let mut camera = Camera::centred(page(), area(), (250.0, 180.0), 120.0, 70.0, 0.0);
        assert!(!camera.drag_ground([250.0, 180.0, 0.0], 820.0, -100_000.0));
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
    fn a_camera_at_fewer_pixels_puts_every_point_at_its_share_of_the_pixels_and_sees_the_same_ground(
    ) {
        for camera in [
            Camera::walking(page(), area(), (100.0, 100.0), 2.0, 90.0, 30.0),
            Camera::fitted(page(), area(), 50.0, 20.0),
        ] {
            let scaled = camera.scaled(0.75);
            let (seen, seen_scaled) = (camera.sight(), scaled.sight());
            assert_eq!(seen.polygon().len(), seen_scaled.polygon().len());
            for (one, other) in seen.polygon().iter().zip(seen_scaled.polygon()) {
                assert!(
                    (one.0 - other.0).abs() < 1e-6 && (one.1 - other.1).abs() < 1e-6,
                    "the ground seen does not change: {one:?} {other:?}"
                );
            }
            for (east, north) in [(120.0, 140.0), (60.0, 30.0), (150.0, 80.0)] {
                let (Some(full), Some(fewer)) =
                    (camera.project(east, north), scaled.project(east, north))
                else {
                    continue;
                };
                assert!((fewer.x - 0.75 * full.x).abs() < 1e-6, "{full:?} {fewer:?}");
                assert!((fewer.y - 0.75 * full.y).abs() < 1e-6, "{full:?} {fewer:?}");
                assert!((fewer.depth - full.depth).abs() < 1e-9);
            }
        }
    }

    #[test]
    fn a_ball_is_in_view_when_any_of_it_is_and_not_when_it_is_behind_or_beside() {
        let walking = Camera::walking(page(), area(), (100.0, 100.0), 2.0, 90.0, 30.0);
        for camera in cameras().into_iter().chain([walking]) {
            let (forward, right, _) = camera.axes();
            let eye = camera.position();
            let ahead = |metres: f64, aside: f64| {
                [
                    eye[0] + forward[0] * metres + right[0] * aside,
                    eye[1] + forward[1] * metres + right[1] * aside,
                    eye[2] + forward[2] * metres + right[2] * aside,
                ]
            };
            let depth = camera
                .eye()
                .depth_of_ball(ahead(50.0, 0.0), 1.0)
                .expect("straight ahead");
            assert!((depth - 50.0).abs() < 1e-6);
            assert_eq!(
                camera.eye().depth_of_ball(ahead(-50.0, 0.0), 1.0),
                None,
                "behind"
            );
            // the right edge at 50 m is this far aside; a ball just past it is out, one reaching over it in
            let edge = 50.0 * camera.area().width / 2.0 / camera.focal();
            assert_eq!(
                camera.eye().depth_of_ball(ahead(50.0, edge + 2.0), 1.0),
                None,
                "beside"
            );
            assert!(
                camera
                    .eye()
                    .depth_of_ball(ahead(50.0, edge + 0.5), 1.0)
                    .is_some(),
                "over the edge"
            );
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
    fn the_ground_sight_holds_the_sight_and_goes_on_to_the_horizon() {
        let level = Camera::walking(page(), area(), (100.0, 100.0), 2.0, 90.0, 0.0);
        let (sight, ground) = (level.sight(), level.ground_sight());
        // north is straight ahead at turn 0: ground 10 km on, in the middle of the screen, is at the
        // horizon, where `sight` ends at `WALK_FAR_METRES`
        let horizon = MetreRect {
            west: 90.0,
            south: 10_000.0,
            east: 110.0,
            north: 10_020.0,
        };
        assert!(!sight.sees(horizon));
        assert!(ground.sees(horizon));
        // and nothing behind the person is, nor ground far to the side of what the screen holds
        let behind = MetreRect {
            west: 90.0,
            south: -10_020.0,
            east: 110.0,
            north: -10_000.0,
        };
        assert!(!ground.sees(behind));
        // every pixel of the screen that meets the ground, at any turn and tilt, shows ground that is in it
        let area = area();
        for (tilt, turn) in [(85.0, 0.0), (90.0, 70.0), (100.0, 200.0)] {
            let camera = Camera::walking(page(), area, (100.0, 100.0), 2.0, tilt, turn);
            let ground = camera.ground_sight();
            for column in 0..=10 {
                for row in 0..=10 {
                    let (x, y) = (
                        area.left + area.width * f64::from(column) / 10.0,
                        area.top + area.height * f64::from(row) / 10.0,
                    );
                    // a ray a hair under the horizon meets the ground light years away
                    let Some((east, north)) = camera
                        .ground_at(x, y)
                        .filter(|(east, north)| (east - 100.0).hypot(north - 100.0) < 100_000.0)
                    else {
                        continue;
                    };
                    let tiny = MetreRect {
                        west: east - 0.01,
                        south: north - 0.01,
                        east: east + 0.01,
                        north: north + 0.01,
                    };
                    assert!(ground.sees(tiny), "{tilt} {turn} {x},{y} at {east},{north}");
                }
            }
        }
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
    fn a_squares_nearest_corner_is_its_nearest_seen_depth_when_all_of_it_is_seen_and_never_further()
    {
        for (tilt, turn) in [(0.0, 0.0), (45.0, 30.0), (65.0, 200.0)] {
            let camera = Camera::centred(page(), area(), (250.0, 180.0), 120.0, tilt, turn);
            let sight = camera.sight();
            let mut whole = 0;
            for west in (0..500).step_by(16) {
                for south in (0..400).step_by(16) {
                    let square = MetreRect {
                        west: f64::from(west),
                        south: f64::from(south),
                        east: f64::from(west + 16),
                        north: f64::from(south + 16),
                    };
                    let Some(seen) = camera.nearest_depth(&sight, square) else {
                        continue;
                    };
                    let corner = camera.nearest_corner_depth(square);
                    assert!(corner <= seen + 1e-9, "{tilt} {turn} {square:?}");
                    let clipped = sight.clipped(square);
                    let clipped_area = clipped
                        .iter()
                        .zip(clipped.iter().cycle().skip(1))
                        .map(|(from, to)| from.0 * to.1 - to.0 * from.1)
                        .sum::<f64>()
                        .abs()
                        / 2.0;
                    if (clipped_area - 256.0).abs() < 1e-6 {
                        whole += 1;
                        assert!((corner - seen).abs() < 1e-6, "{tilt} {turn} {square:?}");
                    }
                }
            }
            assert!(whole > 10, "{tilt} {turn}");
        }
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

    /// A point on a hill, `height` metres up, that is under the pointer when it is grabbed
    /// stays under the pointer as it moves, at any tilt and turn: the camera moves by the
    /// way from where the pointer's ray meets the plane at that height to the point.
    #[test]
    fn grabbing_ground_at_a_height_keeps_it_under_the_pointer() {
        for mut camera in cameras() {
            let height = 14.0;
            let held = [240.0, 170.0, height];
            let at = camera.project_at(held[0], held[1], height);
            for (x, y) in [(at.x + 60.0, at.y - 20.0), (at.x - 200.0, at.y + 50.0)] {
                assert!(camera.drag_ground(held, x, y));
                let now = camera.project_at(held[0], held[1], height);
                close((now.x, now.y), (x, y));
            }
        }
    }

    #[test]
    fn a_point_up_a_hill_is_projected_up_and_away_from_the_paper_under_it() {
        let camera = Camera::centred(page(), area(), (250.0, 180.0), 120.0, 60.0, 0.0);
        let flat = camera.project_at(250.0, 200.0, 0.0);
        let raised = camera.project_at(250.0, 200.0, 10.0);
        assert!(raised.y < flat.y, "higher is up the screen");
        assert!(
            raised.depth < flat.depth,
            "and nearer to a camera that is above it"
        );
        // from straight above, a point up in the air is nearer and bigger about the middle
        let top = Camera::centred(page(), area(), (250.0, 180.0), 120.0, 0.0, 0.0);
        let (middle_x, _) = area().centre();
        let off_centre = top.project_at(300.0, 180.0, 0.0);
        let raised_off_centre = top.project_at(300.0, 180.0, 10.0);
        assert!(raised_off_centre.x - middle_x > off_centre.x - middle_x);
    }

    /// The rows the vertex shader multiplies are the arithmetic of `project_at`: what
    /// the GPU puts on the screen is what the CPU says is there.
    #[test]
    fn the_shaders_rows_put_a_point_where_the_camera_projects_it() {
        let (width, height) = (1440.0, 900.0);
        for camera in cameras() {
            let rows = camera.view_rows(width, height);
            for (east, north, up) in [
                (250.0, 180.0, 0.0),
                (210.0, 230.0, 12.0),
                (300.0, 120.0, 3.5),
            ] {
                let offset: [f64; 3] = [
                    east - f64::from(rows.position[0]),
                    north - f64::from(rows.position[1]),
                    up - f64::from(rows.position[2]),
                ];
                let times = |row: [f32; 4]| -> f64 {
                    (0..3).map(|at| offset[at] * f64::from(row[at])).sum()
                };
                let (clip_x, clip_y, depth) =
                    (times(rows.row_x), times(rows.row_y), times(rows.row_depth));
                let at = camera.project_at(east, north, up);
                assert!(
                    (depth - at.depth).abs() < 1e-3 * at.depth,
                    "{depth} {}",
                    at.depth
                );
                // the GPU divides by w and maps -1..1 to the target
                let (x, y) = (
                    (clip_x / depth * 0.5 + 0.5) * width,
                    (0.5 - clip_y / depth * 0.5) * height,
                );
                assert!(
                    (x - at.x).abs() < 0.05 && (y - at.y).abs() < 0.05,
                    "{x},{y} {at:?}"
                );
            }
            // clip z / w is near / depth, and the near distance is clipped by the hardware's z <= w
            assert_eq!(rows.position[3], NEAR_METRES as f32);
        }
    }

    /// A hill at the bottom of the screen is seen nearer than the paper under the
    /// ray would be; the sight takes in the ground at the highest height as well
    /// as the paper, so a chunk that only the hill's foot is in is not left out.
    #[test]
    fn a_20_metre_hill_at_the_near_edge_of_the_screen_is_in_sight_at_the_lowest_tilt() {
        for metres_across in [60.0, 160.0, 600.0] {
            for turn in [0.0, 70.0, 180.0] {
                let flat =
                    Camera::centred(page(), area(), (250.0, 180.0), metres_across, 70.0, turn);
                let raised = flat.with_relief(20.0);
                let corners = [
                    (221.0, 799.0),
                    (1419.0, 799.0),
                    (820.0, 799.0),
                    (500.0, 700.0),
                ];
                for (x, y) in corners {
                    // where the ray meets a hill's top 20 m up: nearer than where it meets the paper
                    let (east, north) = flat.plane_at(x, y, 20.0).unwrap();
                    let tiny = MetreRect {
                        west: east - 0.01,
                        south: north - 0.01,
                        east: east + 0.01,
                        north: north + 0.01,
                    };
                    assert!(
                        raised.sight().sees(tiny),
                        "{metres_across} m, turn {turn}, {x},{y}"
                    );
                }
                // that is the case the flat sight misses: the hill's top is nearer than the paper's edge
                let (east, north) = flat.plane_at(820.0, 799.0, 20.0).unwrap();
                let tiny = MetreRect {
                    west: east - 0.01,
                    south: north - 0.01,
                    east: east + 0.01,
                    north: north + 0.01,
                };
                assert!(
                    !flat.sight().sees(tiny),
                    "{metres_across} m, turn {turn}: the paper's sight already had it"
                );
            }
        }
    }

    #[test]
    fn walking_the_eye_is_a_persons_height_over_the_ground_and_level_puts_the_horizon_in_the_middle(
    ) {
        let standing = (100.0, 100.0);
        let camera = Camera::walking(page(), area(), standing, 3.0, 90.0, 0.0);
        assert!(camera.is_walking());
        let eye = camera.position();
        assert_eq!(eye, [100.0, 100.0, 3.0 + EYE_HEIGHT_METRES]);
        // a point at the eye's height far ahead is at the middle of the screen: the horizon
        let ahead = camera.project_at(100.0, 2000.0, eye[2]);
        close((ahead.x, ahead.y), camera.area().centre());
        // the ground ahead is below it, and the ground under the feet is behind the screen
        let ground = camera.project_at(100.0, 150.0, 3.0);
        assert!(ground.y > ahead.y);
        assert!(camera.project_at(100.0, 99.0, 3.0).depth < 0.0);
        // the view says where the person stands, and that they do
        let view = camera.view();
        assert!(view.walking && (view.east, view.north) == standing);
    }

    #[test]
    fn walking_on_raised_ground_under_trees_taller_than_the_eyes_the_ground_at_the_feet_is_in_sight(
    ) {
        // on ground 7 m high, the eyes at 8.9 m, the relief with the treetops 25 m
        let camera =
            Camera::walking(page(), area(), (100.0, 100.0), 7.0, 92.0, 0.0).with_relief(25.0);
        let sight = camera.sight();
        let ahead = MetreRect {
            west: 98.0,
            south: 103.0,
            east: 102.0,
            north: 105.0,
        };
        assert!(
            sight.sees(ahead),
            "the ground a few metres ahead is in sight"
        );
    }

    /// Walking at any turn and any tilt from looking down to a little up, the ground a few metres
    /// ahead is in sight. One turn in a few and scattered tilts lost it all to a corner written
    /// twice by the far clip (`sight::clip_convex`), so a walk flickered (2026-12-16).
    #[test]
    fn walking_at_any_turn_and_tilt_the_ground_ahead_is_in_sight() {
        let mut lost = Vec::new();
        for turn_step in 0..72 {
            let turn = f64::from(turn_step) * 5.0 + 0.37;
            for tilt_step in 0..9000 {
                let tilt = 60.0 + f64::from(tilt_step) * 0.005;
                let camera = Camera::walking(page(), area(), (100.0, 100.0), 0.5, tilt, turn)
                    .with_relief(20.0);
                let (sine, cosine) = turn.to_radians().sin_cos();
                let (east, north) = (100.0 + 8.0 * sine, 100.0 + 8.0 * cosine);
                let ahead = MetreRect {
                    west: east - 1.0,
                    south: north - 1.0,
                    east: east + 1.0,
                    north: north + 1.0,
                };
                if !camera.sight().sees(ahead) {
                    lost.push((turn, tilt));
                }
            }
        }
        assert!(
            lost.is_empty(),
            "{} lost, first {:?}",
            lost.len(),
            &lost[..lost.len().min(5)]
        );
    }

    #[test]
    fn walking_the_camera_may_look_up_and_sees_far_and_the_zoom_does_not_move_it() {
        let mut camera = Camera::walking(page(), area(), (100.0, 100.0), 0.0, 150.0, 0.0);
        assert!((camera.tilt_degrees() - MOST_WALK_TILT_DEGREES).abs() < 1e-9);
        camera.tilt_by(-30.0);
        // what is seen reaches the far side of the page, past what a distance of 20 m would
        let sight = camera.sight();
        let far_side = MetreRect {
            west: 95.0,
            south: 365.0,
            east: 105.0,
            north: 375.0,
        };
        assert!(sight.sees(far_side), "the page's far side is in sight");
        let before = camera;
        camera.zoom_by(2.0);
        assert_eq!(camera, before);
        // a camera that is not walking still stops at its lowest tilt
        let looking = Camera::centred(page(), area(), (100.0, 100.0), 100.0, 90.0, 0.0);
        assert!(!looking.is_walking());
        assert!((looking.tilt_degrees() - MOST_TILT_DEGREES).abs() < 1e-9);
    }
}
