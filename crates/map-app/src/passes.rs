//! The passes over the finished frame, and the decisions that are pure: depth of field and ambient occlusion.
//!
//! A pass is not a shader of a chunk: it reads the frame's colour and depth after everything is drawn (`passes_gpu.rs`
//! does it on the GPU, `passes.wgsl` is its shader). What is decided *before* the GPU is here, so that it is tested
//! without a device: which modes there are, **how much depth of field there is for a zoom and a tilt**
//! (`dof_strength`), and what a pass is given (`plan`, `PassUniform`). The numbers of taste are in `frame.look`.
//!
//! The rule for depth of field, stated once: it is strong when the camera is close and tilted (a miniature), and
//! nothing from straight above or with the whole map in view.
//! - the tilt's share is 0 up to `TILT_NONE_BELOW` (8 degrees from straight down), 1 from `TILT_FULL_FROM` (45), a
//!   smooth step between;
//! - the zoom's share is 1 up to `ZOOM_FULL_BELOW` (180 m across the map area), 0 from `ZOOM_NONE_ABOVE` (700 m), a
//!   smooth step between;
//! - the strength is their product, and the widest blur of the mode (`frame.look`, in pixels of a screen 900 high,
//!   scaled by the height) is multiplied by it.

use std::sync::Arc;

use bytemuck::{Pod, Zeroable};

use crate::camera::PassView;
use crate::carried::{Carried, CarriedWords};
use crate::clouds::{self, CloudWords};
use crate::debug_view::DebugView;
use crate::fog::{self, FogWords};
use crate::fog_field::FogField;
use crate::ground_shadow::{self, GroundShadow};
use crate::landmarks::LampsTold;
use crate::look::{self, Look};
use crate::rain;
use crate::shaders::{self, File, Part};
use crate::sun::Light;
use crate::weather::{AirWords, Bolt, ShowerWords, Weather, BOLT_POINTS};

/// Depth of field up to this tilt from straight above is nothing.
pub const TILT_NONE_BELOW: f64 = 8.0;
/// and from this tilt it has its whole strength.
pub const TILT_FULL_FROM: f64 = 45.0;
/// Depth of field with this many metres across the map area or fewer has its whole strength,
pub const ZOOM_FULL_BELOW: f64 = 180.0;
/// and with this many or more (the whole start map is 1000) there is none.
pub const ZOOM_NONE_ABOVE: f64 = 700.0;

/// The depth of field modes: none, a mild one, and a strong tilt-shift one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DepthOfField {
    Off,
    Mild,
    TiltShift,
}

impl DepthOfField {
    pub const ALL: [DepthOfField; 3] = [
        DepthOfField::Off,
        DepthOfField::Mild,
        DepthOfField::TiltShift,
    ];

    pub fn name(self) -> &'static str {
        match self {
            DepthOfField::Off => "off",
            DepthOfField::Mild => "mild",
            DepthOfField::TiltShift => "tilt",
        }
    }

    pub fn from_name(name: &str) -> Option<DepthOfField> {
        DepthOfField::ALL
            .into_iter()
            .find(|mode| mode.name() == name)
    }

    /// The names, for a message that says what is allowed.
    pub fn names() -> String {
        DepthOfField::ALL.map(DepthOfField::name).join(", ")
    }

    /// The mode the `F` key goes to: off, mild, tilt, off.
    pub fn next(self) -> DepthOfField {
        match self {
            DepthOfField::Off => DepthOfField::Mild,
            DepthOfField::Mild => DepthOfField::TiltShift,
            DepthOfField::TiltShift => DepthOfField::Off,
        }
    }
}

/// Which passes are on (the `F` and `O` keys, `--dof`, `--ao`, `world {"dof", "ao"}`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Passes {
    pub dof: DepthOfField,
    pub occlusion: bool,
}

impl Passes {
    /// No pass at all: what a look is judged with in the bench, unless a scenario says otherwise.
    pub const NONE: Passes = Passes {
        dof: DepthOfField::Off,
        occlusion: false,
    };

    /// What the app starts with, in a window, in a picture and for the tools: the ambient occlusion, and no
    /// depth of field. Pascal's words: both on (2026-12-10, before there was grass), both off (2026-12-11:
    /// on the grass the occlusion "brakes it a lot" and the depth of field was "not very nice"), and the
    /// occlusion on again once the plants were out of the depth it reads (2026-12-12).
    pub const START: Passes = Passes {
        dof: DepthOfField::Off,
        occlusion: true,
    };
}

fn smooth_step(from: f64, to: f64, value: f64) -> f64 {
    let along = ((value - from) / (to - from)).clamp(0.0, 1.0);
    along * along * (3.0 - 2.0 * along)
}

/// How much of a mode's widest blur there is for a camera `tilt_degrees` from straight down with
/// `metres_across` of the map area in view: 0 to 1. See the rule at the top of the file.
pub fn dof_strength(tilt_degrees: f64, metres_across: f64) -> f64 {
    let tilt = smooth_step(TILT_NONE_BELOW, TILT_FULL_FROM, tilt_degrees);
    let zoom = 1.0 - smooth_step(ZOOM_FULL_BELOW, ZOOM_NONE_ABOVE, metres_across);
    tilt * zoom
}

/// How far below the lower of a tree's foot and the paper its shadow is looked for, in metres: the beds of
/// ditches and canals lie under the paper, and a shadow on water falls on its bed.
pub const SHADOW_BELOW_THE_FOOT: f64 = 3.0;

/// The corners of the grid over the frame that the showers' veils are worked out on (`make_veils`), across and down,
/// and the distances from the eye with the eye itself.
pub const VEIL_CORNERS: [u32; 3] = [129, 81, 9];
/// How much of a shower's veil is shown over the map from above, where all of it would hide the land under a shower's
/// heart. By eye.
const VEIL_FROM_ABOVE: f32 = 0.6;
/// The same of a thunderstorm's, which is whole over all of a map and as dark as its cloud makes it: more of it would
/// leave no colour of the land to tell. By eye.
const STORM_VEIL_FROM_ABOVE: f32 = 0.45;

/// What `passes.wgsl`'s uniform holds before the look's numbers: written once a frame.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Pod, Zeroable)]
pub struct PassUniform {
    /// Width, height, and their inverses.
    pub size: [f32; 4],
    /// The map area in pixels: left, top, right, bottom.
    pub area: [f32; 4],
    /// The camera's place, and the near distance the depth buffer is made with.
    pub position: [f32; 4],
    pub forward: [f32; 4],
    /// Per pixel at a depth of one metre.
    pub right: [f32; 4],
    pub up: [f32; 4],
    /// The middle of the area in pixels.
    pub centre: [f32; 4],
    /// Depth of field: the distance to the focus in metres, the widest blur in pixels of this screen (the mode's,
    /// with the rule's strength), the sharp share and the share of full blur; 0 as the radius is no pass.
    pub dof: [f32; 4],
    /// Ambient occlusion: 1 if it is applied, the debug view the pass shows (0 none, 1 circle, 2 occlusion), and the
    /// mode's widest blur in pixels of this screen without the rule's strength (what the circle view is a share of),
    /// and 1 when the occlusion pass runs.
    pub ao: [f32; 4],
    /// The direction towards the sun (east, north, up), and 1 when the trees' shadows are drawn.
    pub sun: [f32; 4],
    /// What a colour in a shadow is multiplied by, red, green and blue (`Light::shade`).
    pub shade: [f32; 4],
    /// The ground's shadow (`ground_shadow.rs`): the west and north of its field's north west texel, the metres a
    /// texel, and 1 when it is drawn (`PassPlan::with_ground_shadow`).
    pub ground: [f32; 4],
    /// The haze far land fades into while walking: its colour (the sky's at the horizon) and how far one can
    /// see in metres: the weather's, or `haze_visibility` where the damp takes more and the rest is the fog's
    /// (`fog::haze_excess`); 0 as the distance is no haze.
    pub haze: [f32; 4],
    /// What the haze takes out of red, green and blue against that distance (`haze::by_colour`).
    pub haze_ways: [f32; 4],
    /// Walking, the light's tint the sky is freed of (1 in the last place): the sky's colours are its own at
    /// each hour, and a sunset's sky is far brighter than the land under it, which the tint darkens.
    pub sky: [f32; 4],
    /// The wind the trees' shadows sway in (`Wind::words`), and in the first place the world's time in seconds:
    /// none of either is a calm (`PassPlan::in_wind`).
    pub wind: [f32; 4],
    pub carried: CarriedWords,
    pub seconds: [f32; 4],
    /// The air near the ground, for fog and dew (`PassPlan::in_weather`).
    pub air: AirWords,
    /// The dew (`dew.wgsl`): the mm on grass in shadow, the two numbers of `detail_seen` and 1 walking.
    pub dew: [f32; 4],
    /// The sun's direction for the dew's glints, whether or not its shadows show; all 0 when it is down.
    pub dew_sun: [f32; 4],
    /// The hour's light tint, which the dew's colour takes and its grass is told apart through.
    pub dew_tint: [f32; 4],
    /// Where the crowns' shade on the dew is (`dew_shade.rs`): its west and north edge and one over its width and
    /// height, in metres; all 0 when there is none.
    pub dew_map: [f32; 4],
    /// The fog and the damp's haze (`fog.rs`).
    pub fog: FogWords,
    /// The clouds (`clouds.rs`): a sun's shadow is not seen where a cloud's is.
    pub clouds: CloudWords,
    /// The lighthouses' lamps, as `landmarks::lamps_told` tells them: none by day.
    pub lamps: LampsTold,
    /// The showers and the water on the ground (`PassPlan::in_showers`).
    pub shower: ShowerWords,
    /// What a shower seen from outside is: its colour in the hour's light, and the share of it that is shown.
    pub veil: [f32; 4],
    /// What a colour under a thunderstorm's darkest cloud is multiplied by.
    pub storm_shade: [f32; 4],
    /// The flash of lightning that is alight (`PassPlan::lit_by`): its place and how bright its light is.
    pub flash: [f32; 4],
    /// The hour's tint its light frees a colour of, and 1 if it reaches the ground.
    pub flash_tint: [f32; 4],
    /// Its channel; all nothing without one.
    pub bolt: Bolt,
}

/// A flash of lightning as a frame sees it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Lightning {
    /// Where its light comes from: east, north, up, in metres.
    pub place: [f64; 3],
    /// How bright it is at this moment, 0 to 1.
    pub light: f64,
    /// Its channel to the ground, if it reaches it.
    pub channel: Option<Bolt>,
}

/// The vertices that draw a channel (`vs_bolt`): a quad for each piece.
pub const BOLT_VERTICES: u32 = 6 * (BOLT_POINTS as u32 - 1);

/// The colour of the light under a thunderstorm against a clear day's, by its mean: a little green and blue. By eye.
const STORM_COLOUR: [f32; 3] = [0.94, 1.01, 1.05];
/// How much of its darkness there is with the sun down, when the light is dark already. By eye.
const STORM_AT_NIGHT: f64 = 0.45;
/// From this sine of the sun's height on it is whole.
const STORM_WHOLE_FROM: f64 = 0.25;

/// What a colour under a thunderstorm's darkest cloud is multiplied by in `light`.
fn storm_shade(look: &Look, light: Option<&Light>) -> [f32; 4] {
    let up = light.map_or(1.0, |light| {
        light.towards.map_or(0.0, |towards| f64::from(towards[2]))
    });
    let whole = STORM_AT_NIGHT + (1.0 - STORM_AT_NIGHT) * (up / STORM_WHOLE_FROM).clamp(0.0, 1.0);
    let dark = (1.0 - look.scalar("storm_light")) * whole as f32;
    let [red, green, blue] =
        STORM_COLOUR.map(|colour| (1.0 - dark) * (1.0 + (colour - 1.0) * dark / 0.4));
    [red, green, blue, 0.0]
}

/// What a pass over the frame is given, decided before the GPU: the camera's terms and the numbers of the
/// modes. `None` from `plan` is no pass, and the frame is drawn straight to the target as it always was.
#[derive(Debug, Clone, PartialEq)]
pub struct PassPlan {
    /// The numbers as the shader reads them, for a target of the size `plan` was given.
    pub uniform: PassUniform,
    pub depth_of_field: bool,
    pub occlusion: bool,
    /// The trees' shadows by the sun, which need the depth as the occlusion does: there is a sun, and its
    /// shadows can be seen.
    pub shadows: bool,
    /// The ground's shadow under that sun, when some ground stands in its way (`with_ground_shadow`).
    pub ground_shadow: Option<Arc<GroundShadow>>,
    /// The far land fading into the sky's haze, from eye height.
    pub haze: bool,
    /// The fog or a damp haze over the map (`fog.rs`), and the ground it lies on once it is given (`with_fog_ground`).
    pub fog: bool,
    /// Whether the air is measured to the plants too: walking. From above a tuft is as far off as its ground to
    /// within a metre or two, and keeping and reading the depth after the plants costs.
    pub air_to_plants: bool,
    pub fog_ground: Option<Arc<FogField>>,
    /// The light of a lighthouse in the haze: a lamp shows.
    pub lamps: bool,
    /// The clouds are seen: in the sky of a walk, or from above them.
    pub clouds: bool,
    /// Dew is drawn (`dew.wgsl`): the shadows' mask is made for it, under a sun or not.
    pub dew: bool,
    /// It rains in showers, whose veils are seen (`make_veils`).
    pub veils: bool,
    /// The ground is wet place by place: what is under a crown is told from the rest by the trees' mask.
    pub covers: bool,
    /// A flash of lightning is alight, and it has a channel to draw (`vs_bolt`).
    pub lightning: bool,
    pub bolt: bool,
    /// A debug view of the rain or the ground's water, which the last pass draws.
    pub shows_rain: bool,
    /// The crowns' shade on the dew, when some is kept.
    pub dew_shade: Option<Arc<crate::dew_shade::ShadeMap>>,
    /// `frame.look`.
    pub look: Arc<Look>,
}

impl PassPlan {
    /// Whether the passes are on for any reason (a debug view of them counts).
    pub fn any(&self) -> bool {
        self.depth_of_field
            || self.occlusion
            || self.shadows
            || self.haze
            || self.fog
            || self.lamps
            || self.clouds
            || self.dew
            || self.veils
            || self.lightning
            || self.covers
            || self.shows_rain
    }

    /// Whether the pass that lays all the others together runs.
    pub fn composes(&self) -> bool {
        self.occlusion
            || self.shadows
            || self.haze
            || self.fog
            || self.lamps
            || self.dew
            || self.veils
            || self.lightning
            || self.covers
            || self.shows_rain
    }

    /// Whether the falling rain is drawn over the finished frame, as there is a fog or a haze to see it through, and
    /// not in the map's own.
    pub fn draws_the_rain(&self) -> bool {
        self.fog
    }

    /// Whether the mask of the trees is made: for their shadows, or for where the sky is hidden.
    pub fn masks_the_trees(&self) -> bool {
        self.shadows || self.dew || self.covers
    }

    /// The plan with the showers of `words` and their water on the ground.
    pub fn in_showers(mut self, words: ShowerWords) -> PassPlan {
        self.uniform.shower = words;
        self.uniform.seconds[1] = if self.covers { 1.0 } else { 0.0 };
        if self.veils {
            let from_above =
                VEIL_FROM_ABOVE + (STORM_VEIL_FROM_ABOVE - VEIL_FROM_ABOVE) * words.storm[3];
            let shown = if self.haze { 1.0 } else { from_above };
            let [red, green, blue, _] = self.uniform.dew_tint;
            // (walking, the sky at the horizon is its own colour and not the tinted one's)
            let light = if self.haze {
                [1.0; 3]
            } else {
                [red, green, blue]
            };
            let colour = [0, 1, 2].map(|at| rain::HAZE_GREY[at] * light[at]);
            let mixed = [0, 1, 2].map(|at| {
                if self.haze {
                    0.5 * (colour[at] + self.uniform.haze[at])
                } else {
                    colour[at]
                }
            });
            self.uniform.veil = [mixed[0], mixed[1], mixed[2], shown];
        }
        self
    }

    /// The plan with the lightning that is alight. (There is none without a storm, whose rain or cloud has the last pass
    /// run anyway; so a plan is never made for a flash alone.)
    pub fn lit_by(mut self, lightning: Option<&Lightning>) -> PassPlan {
        let strength = self.look.scalar("lightning");
        if let Some(lightning) = lightning.filter(|_| strength > 0.0) {
            let [east, north, up] = lightning.place.map(|part| part as f32);
            self.uniform.flash = [east, north, up, strength * lightning.light as f32];
            let [red, green, blue, _] = self.uniform.dew_tint;
            let grounded = if lightning.channel.is_some() {
                1.0
            } else {
                0.0
            };
            self.uniform.flash_tint = [red, green, blue, grounded];
            if let Some(channel) = lightning.channel {
                self.uniform.bolt = channel;
                self.bolt = true;
            }
            self.lightning = true;
        }
        self
    }

    /// The plan with the air of `weather`: its rain in the walk's haze (`rain::haze`); its damp and fog are
    /// `plan`'s.
    pub fn in_weather(mut self, weather: &Weather) -> PassPlan {
        self.uniform.air = AirWords::of(weather);
        self.uniform.seconds[2] = weather.rain() as f32;
        // (in a shower the veil is the rain's haze)
        let rain = if self.veils { 0.0 } else { weather.rain() };
        if self.haze && rain > 0.0 {
            let [red, green, blue, visibility] = self.uniform.haze;
            let [light @ .., _] = self.uniform.dew_tint;
            let (colour, visibility) =
                rain::haze([red, green, blue], f64::from(visibility), rain, light);
            // (rain is of large drops, and takes all colours alike)
            let of_the_haze = visibility as f32 / self.uniform.haze[3];
            for way in &mut self.uniform.haze_ways[..3] {
                *way = 1.0 + (*way - 1.0) * of_the_haze;
            }
            self.uniform.haze = [colour[0], colour[1], colour[2], visibility as f32];
        }
        self
    }

    /// The plan with the ground the fog lies on, its banks drifted as far as the air has gone.
    pub fn with_fog_ground(mut self, field: Option<Arc<FogField>>, air: [f32; 2]) -> PassPlan {
        if let Some(field) = field.filter(|_| self.fog) {
            let [west, north, cell] = field.place();
            self.uniform.fog.place = [west, north, cell, 1.0];
            self.uniform.fog.drift[0] = air[0];
            self.uniform.fog.drift[1] = air[1];
            let [east, north, ..] = self.uniform.position;
            // with no coast on the map a bank off the sea is a fog everywhere
            match field.coast() {
                Some([east, north]) => {
                    self.uniform.fog.coast[0] = east;
                    self.uniform.fog.coast[1] = north;
                }
                None => self.uniform.fog.drift[3] = 0.0,
            }
            // (the top of a bank off the sea is level: it is measured from the sea)
            let [ground, low] = field.under_the_eye(f64::from(east), f64::from(north));
            self.uniform.fog.away[3] = low;
            self.uniform.fog.front[3] = ground * (1.0 - self.uniform.fog.drift[3]);
            self.fog_ground = Some(field);
        }
        self
    }

    /// The plan with the trees' shadows swaying as the trees do.
    pub fn in_wind(mut self, carried: &Carried, seconds: f32) -> PassPlan {
        self.uniform.wind = carried.wind_words(f64::from(seconds));
        self.uniform.carried = carried.words(f64::from(seconds));
        self.uniform.seconds[0] = seconds;
        self
    }

    /// The plan with the ground's shadow of the sun it casts shadows by, if there is such a sun and the field has
    /// ground in its way somewhere: otherwise it is as it was, and the pass reads no field.
    pub fn with_ground_shadow(mut self, field: Option<Arc<GroundShadow>>) -> PassPlan {
        if let Some(field) = field.filter(|field| self.shadows && field.any()) {
            let [west, north, cell] = field.place();
            self.uniform.ground = [west, north, cell, 1.0];
            self.ground_shadow = Some(field);
        }
        self
    }
}

/// What the dew's drawing needs besides the air (`PassPlan::in_weather` puts the dew in the sun there).
#[derive(Debug, Clone)]
pub struct DewOnGrass {
    /// The dew on grass in shadow, in mm.
    pub shade: f32,
    /// How long the crowns have kept the sun off each place (`dew_shade.rs`).
    pub shaded: Option<Arc<crate::dew_shade::ShadeMap>>,
    /// The two numbers of `detail_seen` (`by_size::Steps::detail_words`).
    pub detail: [f32; 2],
}

/// The plan for a frame of `size` pixels seen from `view` in `light` (the drawing's own when `None`), with the
/// lighthouses' `lamps` as they are told at this moment, or `None` if nothing is to be done: both passes off, no debug view of one and no sun's shadow to see, or a debug view of
/// the water, which shows what the shader is given and is not blurred or shaded. A debug view of a pass turns its
/// pass on whatever the setting (`circle` shows the mild mode's circle when the mode is off). The trees' shadows
/// by the sun are not a setting: they are the sun's whenever there is one high enough to cast them.
// each argument is a thing of its own the frame is seen in; a struct of them would be built only to call this
#[allow(clippy::too_many_arguments)]
pub fn plan(
    passes: Passes,
    debug: DebugView,
    frame_look: &Arc<Look>,
    view: &PassView,
    size: (u32, u32),
    light: Option<&Light>,
    haze: Option<[f32; 3]>,
    lamps: LampsTold,
    clouds: CloudWords,
    dew: Option<DewOnGrass>,
    (veils, covers): (bool, bool),
    weather: &Weather,
) -> Option<PassPlan> {
    if debug.for_water() != DebugView::Off {
        return None;
    }
    let circle = debug == DebugView::Circle;
    let occlusion_view = debug == DebugView::Occlusion;
    let mode = match (passes.dof, circle) {
        (DepthOfField::Off, true) => DepthOfField::Mild,
        (mode, _) => mode,
    };
    let depth_of_field = mode != DepthOfField::Off;
    let occlusion = passes.occlusion || occlusion_view;
    let sun = light.and_then(|light| Some((light.towards?, light.shade?)));
    // the haze is of a walk: from above the map is a model on a table, with no air between
    let haze = haze.filter(|_| view.view.walking);
    let haze_visibility = crate::haze::visibility(
        weather,
        f64::from(frame_look.scalar("haze_visibility")) * 1000.0,
    );
    let tint = light.map_or([1.0; 3], |light| light.tint);
    let words = crate::landmarks::LAMP_WORDS;
    let lamps_show = (0..lamps.len() / words).any(|index| lamps[words * index][3] > 0.0);
    let shows_rain = matches!(debug, DebugView::Rain | DebugView::Puddles);
    let clouds_seen = clouds::seen(&clouds, view.view.walking, view.position[2]);
    let fog = fog::words(weather, light, frame_look);
    let fog_view = debug == DebugView::Fog;
    let mut fog = fog;
    // the shader measures the air to the samples' depth, the plants in it, when this is 1
    fog.towards[3] = if view.view.walking { 1.0 } else { 0.0 };
    if !depth_of_field
        && !fog.any()
        && !fog_view
        && !occlusion
        && sun.is_none()
        && haze.is_none()
        && !lamps_show
        && !clouds_seen
        && dew.is_none()
        && !veils
        && !covers
        && !shows_rain
    {
        return None;
    }
    let (width, height) = (size.0 as f32, size.1 as f32);
    let (blur, band, full_at) = match mode {
        DepthOfField::Off => (0.0, 0.0, 1.0),
        DepthOfField::Mild => (
            frame_look.scalar("dof_mild_blur"),
            frame_look.scalar("dof_mild_band"),
            frame_look.scalar("dof_mild_full_at"),
        ),
        DepthOfField::TiltShift => (
            frame_look.scalar("dof_strong_blur"),
            frame_look.scalar("dof_strong_band"),
            frame_look.scalar("dof_strong_full_at"),
        ),
    };
    // a person's eyes see the land sharp: the blur is the tilted map's, a model's on a table
    let strength = if view.view.walking {
        0.0
    } else {
        dof_strength(view.view.tilt_degrees, view.view.metres_across) as f32
    };
    let radius = blur * strength * height / 900.0;
    let narrow = |vector: [f64; 3], last: f64| {
        [
            vector[0] as f32,
            vector[1] as f32,
            vector[2] as f32,
            last as f32,
        ]
    };
    let uniform = PassUniform {
        size: [width, height, 1.0 / width, 1.0 / height],
        area: [
            view.area.left as f32,
            view.area.top as f32,
            (view.area.left + view.area.width) as f32,
            (view.area.top + view.area.height) as f32,
        ],
        position: narrow(view.position, view.near),
        forward: narrow(view.forward, 0.0),
        right: narrow(view.right_per_pixel, 0.0),
        up: narrow(view.up_per_pixel, 0.0),
        centre: [view.centre.0 as f32, view.centre.1 as f32, 0.0, 0.0],
        dof: [view.focus_distance as f32, radius, band, full_at],
        ao: [
            if passes.occlusion { 1.0 } else { 0.0 },
            match debug {
                DebugView::Circle => 1.0,
                DebugView::Occlusion => 2.0,
                DebugView::Dew => 3.0,
                DebugView::Fog => 4.0,
                DebugView::Rain => 5.0,
                DebugView::Puddles => 6.0,
                _ => 0.0,
            },
            blur * height / 900.0,
            if occlusion { 1.0 } else { 0.0 },
        ],
        // the trees' mask is made for the dew and for wet ground even where no shadow shows, and its sun then stands upright
        sun: sun.map_or(
            [
                0.0,
                0.0,
                if dew.is_some() || covers { 1.0 } else { 0.0 },
                0.0,
            ],
            |([east, north, up], _)| [east, north, up, 1.0],
        ),
        shade: sun.map_or([1.0; 4], |(_, [red, green, blue])| [red, green, blue, 1.0]),
        ground: [0.0; 4],
        haze: haze.map_or([0.0; 4], |[red, green, blue]| {
            [red, green, blue, haze_visibility as f32]
        }),
        haze_ways: {
            let [red, green, blue] = crate::haze::by_colour(haze_visibility);
            [red as f32, green as f32, blue as f32, 0.0]
        },
        sky: if haze.is_some() {
            [tint[0], tint[1], tint[2], 1.0]
        } else {
            [1.0, 1.0, 1.0, 0.0]
        },
        wind: [0.0; 4],
        carried: CarriedWords::default(),
        seconds: [0.0; 4],
        air: AirWords::default(),
        dew: dew.as_ref().map_or([0.0; 4], |dew| {
            let walking = if view.view.walking { 1.0 } else { 0.0 };
            [dew.shade, dew.detail[0], dew.detail[1], walking]
        }),
        dew_sun: light
            .and_then(|light| light.towards)
            .map_or([0.0; 4], |[east, north, up]| [east, north, up, 0.0]),
        dew_map: dew
            .as_ref()
            .and_then(|dew| dew.shaded.as_ref())
            .map_or([0.0; 4], |map| {
                let wide = map.cell * f64::from(map.across);
                let high = map.cell * f64::from(map.down);
                [
                    map.west as f32,
                    map.north as f32,
                    (1.0 / wide) as f32,
                    (1.0 / high) as f32,
                ]
            }),
        dew_tint: [tint[0], tint[1], tint[2], 0.0],
        fog,
        clouds,
        lamps,
        shower: ShowerWords::default(),
        veil: [0.0; 4],
        storm_shade: storm_shade(frame_look, light),
        flash: [0.0; 4],
        flash_tint: [0.0; 4],
        bolt: [[0.0; 4]; BOLT_POINTS],
    };
    Some(PassPlan {
        uniform,
        depth_of_field: depth_of_field && (radius > 0.0 || circle),
        occlusion,
        shadows: sun.is_some(),
        ground_shadow: None,
        haze: haze.is_some(),
        fog: fog.any() || fog_view,
        air_to_plants: (fog.any() || fog_view) && view.view.walking,
        fog_ground: None,
        lamps: lamps_show,
        clouds: clouds_seen,
        dew: dew.is_some(),
        veils,
        covers,
        lightning: false,
        bolt: false,
        shows_rain,
        dew_shade: dew.and_then(|dew| dew.shaded),
        look: frame_look.clone(),
    })
}

/// The passes' own files; the clouds', the showers', the wind's and the air's are the map's shaders' too.
const DEW: File = File {
    name: "dew.wgsl",
    compiled_in: include_str!("dew.wgsl"),
};
/// The streaks of falling rain, which the map's own shader for them has too.
pub const FALLING: File = File {
    name: "falling.wgsl",
    compiled_in: include_str!("falling.wgsl"),
};
const FOG: File = File {
    name: "fog.wgsl",
    compiled_in: include_str!("fog.wgsl"),
};
const PASSES: File = File {
    name: "passes.wgsl",
    compiled_in: include_str!("passes.wgsl"),
};

/// The shader's text as the program was built with it.
pub fn shader_text() -> String {
    let parts = parts(&|file| Ok(file.compiled_in.to_string()));
    shaders::joined(&parts.unwrap_or_else(|_| unreachable!("a compiled-in file reads")))
}

/// The shader in its parts, each file read by `read`: the constants and the look's functions in front of `passes.wgsl`.
pub fn parts(read: &dyn Fn(&File) -> Result<String, String>) -> Result<Vec<Part>, String> {
    let mut text = String::new();
    text.push_str(&format!(
        "// the points of a flash's channel (`weather/bolt.rs`)\nconst BOLT_POINTS: u32 = {BOLT_POINTS};\n"
    ));
    text.push_str(&format!(
        "// how many lamps the pass is told of (`landmarks::MOST_LAMPS`), in how many words each\nconst LAMPS: i32 = {};\nconst LAMP_WORDS: i32 = {};\nconst LAMP_VECS: u32 = {};\n",
        crate::landmarks::MOST_LAMPS,
        crate::landmarks::LAMP_WORDS,
        crate::landmarks::MOST_LAMPS * crate::landmarks::LAMP_WORDS
    ));
    text.push_str("// a fixed light's sectors (`landmarks::LAMP_SECTORS`): from and to which bearing, radians from its tower's way, and its colour and how bright it is (candela)\n");
    text.push_str(&format!(
        "const SECTORS: array<vec4<f32>, {count}> = array<vec4<f32>, {count}>(",
        count = 2 * crate::landmarks::LAMP_SECTORS.len()
    ));
    for (index, (from, to, [red, green, blue], range)) in
        crate::landmarks::LAMP_SECTORS.iter().enumerate()
    {
        let separator = if index == 0 { "" } else { ", " };
        text.push_str(&format!(
            "{separator}vec4<f32>({:?}, {:?}, 0.0, 0.0), vec4<f32>({red:?}, {green:?}, {blue:?}, {:?})",
            from.to_radians() as f32,
            to.to_radians() as f32,
            crate::landmarks::lamp_intensity(*range) as f32,
        ));
    }
    text.push_str(&format!(
        ");\nconst SECTOR_COUNT: i32 = {};\n",
        crate::landmarks::LAMP_SECTORS.len()
    ));
    text.push_str(&format!(
        "// the tangent of the sun's angular radius (`sun::ANGULAR_RADIUS_DEGREES`): the penumbra's spread\nconst SUN_SPREAD: f32 = {:?};\n",
        crate::shadow_bar::sun_spread()
    ));
    let covers = |name: &str, [whole, none]: [f32; 2]| {
        format!("const {name}: vec2<f32> = vec2<f32>({whole:?}, {none:?});\n")
    };
    text.push_str("// how far out a crown covers the ground under it, whole and not at all, in its radii (`sun_grid.rs`)\n");
    text.push_str(&covers("WET_COVERS", crate::sun_grid::WET_COVERS));
    text.push_str(&covers("DEW_COVERS", crate::sun_grid::DEW_COVERS));
    text.push_str(&format!(
        "// the ground's shadow's field (`ground_shadow.rs`): the least distance from what casts it and its codes a doubling, the metres a unit of the water's surface, and the surface where there is no water\nconst GROUND_AWAY_LEAST: f32 = {:?};\nconst GROUND_AWAY_STEPS: f32 = {:?};\nconst GROUND_WATER_UNIT: f32 = {:?};\nconst GROUND_DRY: i32 = {};\n",
        ground_shadow::AWAY_LEAST as f32,
        ground_shadow::AWAY_STEPS_A_DOUBLING as f32,
        ground_shadow::WATER_UNIT as f32,
        ground_shadow::DRY,
    ));
    text.push_str(&format!(
        "// the grid the showers' veils are worked out on\nconst VEIL_CORNERS: vec3<u32> = vec3<u32>({}u, {}u, {}u);\n",
        VEIL_CORNERS[0], VEIL_CORNERS[1], VEIL_CORNERS[2]
    ));
    text.push_str(&look::FRAME.wgsl());
    text.push_str(&clouds::constants());
    text.push_str(&fog::constants());
    text.push_str(&rain::layers());
    text.push_str(&crate::weather::shower_constants());
    text.push_str(&crate::tree_species::wgsl());
    let mut parts = vec![Part {
        name: "constants written from Rust".into(),
        text,
    }];
    for file in [
        &shaders::CLOUDS,
        &shaders::SHOWER,
        &shaders::WIND,
        &shaders::AIR,
        &DEW,
        &FOG,
        &FALLING,
        &PASSES,
    ] {
        parts.push(Part {
            name: file.name.into(),
            text: read(file)?,
        });
    }
    Ok(parts)
}

/// The `vec4`s of the look in the uniform after the `PassUniform`.
pub fn look_vecs() -> usize {
    look::FRAME.schema().len()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// No lamp shows.
    const NO_LAMPS: LampsTold =
        [[0.0; 4]; crate::landmarks::LAMP_WORDS * crate::landmarks::MOST_LAMPS];
    use crate::camera::Camera;
    use crate::geometry::{MetreRect, PixelRect};

    fn view(tilt_degrees: f64, metres_across: f64) -> PassView {
        let page = MetreRect {
            west: -500.0,
            south: -500.0,
            east: 500.0,
            north: 500.0,
        };
        let area = PixelRect {
            left: 220.0,
            top: 0.0,
            width: 1220.0,
            height: 900.0,
        };
        Camera::centred(page, area, (0.0, 0.0), metres_across, tilt_degrees, 0.0).pass_view()
    }

    #[test]
    fn a_storm_darkens_the_land_less_at_night_and_a_flash_can_be_switched_off() {
        let look = look::FRAME.defaults();
        let grey = |light: Option<&Light>| storm_shade(&look, light)[1];
        let [noon, night] = [12.0, 0.0].map(Light::at);
        assert!((grey(Some(&noon)) - look.scalar("storm_light")).abs() < 0.03);
        assert!(grey(Some(&night)) > grey(Some(&noon)) + 0.1);
        assert!(grey(Some(&night)) < 1.0);
    }

    #[test]
    fn every_word_of_a_pass_is_where_its_shader_reads_it() {
        use crate::shaders::{check, laid_out, laid_out_in_rust, Part};
        let text = Part {
            name: "passes.wgsl".into(),
            text: shader_text(),
        };
        let mut read = laid_out(&check(&[text]).unwrap(), "Params");
        // the look comes after what is written from the struct (`look_vecs`)
        let whole = read.pop().unwrap().1;
        let (name, look) = read.pop().unwrap();
        assert_eq!((name.as_str(), whole), ("look", look + 16 * look_vecs()));
        read.push((String::new(), look));
        let written = laid_out_in_rust!(PassUniform: size, area, position, forward, right, up, centre, dof, ao, sun,
            shade, ground, haze, haze_ways, sky, wind, carried, seconds, air, dew, dew_sun, dew_tint, dew_map, fog, clouds, lamps,
            shower, veil, storm_shade, flash, flash_tint, bolt);
        assert_eq!(read, written);
    }

    #[test]
    fn the_shader_is_valid_wgsl_and_has_the_entry_points_the_gpu_side_asks_for() {
        let module = crate::shaders::check(&[crate::shaders::Part {
            name: "passes.wgsl".into(),
            text: shader_text(),
        }])
        .unwrap_or_else(|why| panic!("{why}"));
        let names: Vec<&str> = module
            .entry_points
            .iter()
            .map(|entry| entry.name.as_str())
            .collect();
        for wanted in [
            "vs_full",
            "fs_linear",
            "fs_occlusion",
            "fs_compose",
            "fs_compose_showers",
            "fs_compose_dew",
            "fs_compose_showers_and_dew",
            "fs_blur",
            "fs_shadow",
            "fs_shadow_count",
            "count_casters",
            "give_places",
            "list_casters",
        ] {
            assert!(names.contains(&wanted), "{wanted} in {names:?}");
        }
        // the look's numbers in the uniform are the schema's, one vec4 each
        assert_eq!(look_vecs(), look::FRAME.schema().len());
        assert!(shader_text().contains("FRAME_LOOK_VECS"));
    }

    #[test]
    fn straight_above_there_is_no_depth_of_field_whatever_the_zoom() {
        for metres_across in [20.0, 100.0, 180.0, 400.0, 1000.0] {
            assert_eq!(dof_strength(0.0, metres_across), 0.0);
            assert_eq!(dof_strength(8.0, metres_across), 0.0);
        }
    }

    #[test]
    fn zoomed_out_past_700_metres_there_is_none_whatever_the_tilt() {
        for tilt in [0.0, 20.0, 45.0, 60.0, 80.0] {
            assert_eq!(dof_strength(tilt, 700.0), 0.0);
            assert_eq!(dof_strength(tilt, 1000.0), 0.0);
        }
    }

    #[test]
    fn close_and_tilted_it_is_whole_and_between_it_rises_smoothly() {
        assert_eq!(dof_strength(45.0, 180.0), 1.0);
        assert_eq!(dof_strength(60.0, 100.0), 1.0);
        // in the tilt: no step, never down as the camera tilts more, 0 to 1
        let mut last = 0.0;
        for step in 0..=90 {
            let strength = dof_strength(f64::from(step), 150.0);
            assert!((0.0..=1.0).contains(&strength));
            assert!(strength >= last, "{step} degrees: {strength} after {last}");
            assert!(strength - last < 0.06, "a jump at {step} degrees");
            last = strength;
        }
        // in the zoom: never more as the camera goes out
        let mut last = 1.0;
        for across in (100..=900).step_by(10) {
            let strength = dof_strength(50.0, f64::from(across));
            assert!(strength <= last, "{across} m: {strength} after {last}");
            assert!(last - strength < 0.06, "a jump at {across} m");
            last = strength;
        }
        // half way is half: the smooth step's middle is a half of each
        let middle = dof_strength(26.5, 440.0);
        assert!((middle - 0.25).abs() < 0.02, "{middle}");
    }

    #[test]
    fn the_modes_are_named_and_the_key_goes_round() {
        for mode in DepthOfField::ALL {
            assert_eq!(DepthOfField::from_name(mode.name()), Some(mode));
        }
        assert_eq!(DepthOfField::from_name("strong"), None);
        let mut mode = DepthOfField::Off;
        let mut seen = vec![];
        for _ in 0..3 {
            mode = mode.next();
            seen.push(mode);
        }
        assert_eq!(
            seen,
            [
                DepthOfField::Mild,
                DepthOfField::TiltShift,
                DepthOfField::Off
            ]
        );
    }

    #[test]
    fn a_sun_that_casts_shadows_is_a_pass_with_both_settings_off_and_the_drawing_s_light_is_not() {
        let look = look::FRAME.defaults();
        let view = view(50.0, 150.0);
        let off = Passes::NONE;
        let at = |light: Option<&Light>, debug| {
            plan(
                off,
                debug,
                &look,
                &view,
                (1440, 900),
                light,
                None,
                NO_LAMPS,
                CloudWords::default(),
                None,
                (false, false),
                &crate::weather::Weather::default(),
            )
        };
        assert!(at(None, DebugView::Off).is_none(), "the drawing's light");
        let evening = Light::at(18.0);
        let planned = at(Some(&evening), DebugView::Off).unwrap();
        assert!(planned.shadows && planned.any());
        assert!(!planned.occlusion && !planned.depth_of_field);
        let towards = evening.towards.unwrap();
        assert_eq!(
            planned.uniform.sun,
            [towards[0], towards[1], towards[2], 1.0]
        );
        assert_eq!(planned.uniform.shade[..3], evening.shade.unwrap());
        assert_eq!(planned.uniform.ao[3], 0.0, "the occlusion does not run");
        // none by night, and none over a debug view of the water
        assert!(at(Some(&Light::at(0.0)), DebugView::Off).is_none());
        assert!(at(Some(&evening), DebugView::Depth).is_none());
    }

    #[test]
    fn the_app_starts_with_the_occlusion_and_no_depth_of_field_and_the_bench_with_neither() {
        assert_eq!(
            (Passes::START.dof, Passes::START.occlusion),
            (DepthOfField::Off, true)
        );
        assert_eq!(
            (Passes::NONE.dof, Passes::NONE.occlusion),
            (DepthOfField::Off, false)
        );
    }

    #[test]
    fn with_both_passes_on_both_are_planned_and_a_water_debug_view_has_neither() {
        let look = look::FRAME.defaults();
        let view = view(50.0, 150.0);
        let start = Passes {
            dof: DepthOfField::Mild,
            occlusion: true,
        };
        let planned = plan(
            start,
            DebugView::Off,
            &look,
            &view,
            (1440, 900),
            None,
            None,
            NO_LAMPS,
            CloudWords::default(),
            None,
            (false, false),
            &crate::weather::Weather::default(),
        )
        .unwrap();
        assert!(planned.depth_of_field && planned.occlusion);
        // what the shader is given is shown as it is, not blurred and not shaded
        for water_view in [DebugView::Depth, DebugView::Shelter, DebugView::Slope] {
            assert!(plan(
                start,
                water_view,
                &look,
                &view,
                (1440, 900),
                None,
                None,
                NO_LAMPS,
                CloudWords::default(),
                None,
                (false, false),
                &crate::weather::Weather::default(),
            )
            .is_none());
        }
        // a pass's own view is still drawn
        assert!(plan(
            start,
            DebugView::Circle,
            &look,
            &view,
            (1440, 900),
            None,
            None,
            NO_LAMPS,
            CloudWords::default(),
            None,
            (false, false),
            &crate::weather::Weather::default(),
        )
        .is_some());
    }

    #[test]
    fn with_both_passes_off_there_is_no_plan_and_a_debug_view_of_a_pass_makes_one() {
        let look = look::FRAME.defaults();
        let view = view(50.0, 150.0);
        let off = Passes::NONE;
        assert!(plan(
            off,
            DebugView::Off,
            &look,
            &view,
            (1440, 900),
            None,
            None,
            NO_LAMPS,
            CloudWords::default(),
            None,
            (false, false),
            &crate::weather::Weather::default(),
        )
        .is_none());
        // a water debug view is not a pass
        assert!(plan(
            off,
            DebugView::Depth,
            &look,
            &view,
            (1440, 900),
            None,
            None,
            NO_LAMPS,
            CloudWords::default(),
            None,
            (false, false),
            &crate::weather::Weather::default(),
        )
        .is_none());
        let circle = plan(
            off,
            DebugView::Circle,
            &look,
            &view,
            (1440, 900),
            None,
            None,
            NO_LAMPS,
            CloudWords::default(),
            None,
            (false, false),
            &crate::weather::Weather::default(),
        )
        .unwrap();
        assert!(circle.depth_of_field && !circle.occlusion);
        assert_eq!(circle.uniform.ao[1], 1.0);
        let occlusion = plan(
            off,
            DebugView::Occlusion,
            &look,
            &view,
            (1440, 900),
            None,
            None,
            NO_LAMPS,
            CloudWords::default(),
            None,
            (false, false),
            &crate::weather::Weather::default(),
        )
        .unwrap();
        assert!(occlusion.occlusion && !occlusion.depth_of_field);
        assert_eq!(occlusion.uniform.ao[1], 2.0);
    }

    #[test]
    fn the_blur_is_the_modes_width_by_the_rule_and_by_the_screens_height() {
        let look = look::FRAME.defaults();
        let close = view(50.0, 150.0);
        let mild = Passes {
            dof: DepthOfField::Mild,
            occlusion: false,
        };
        let strong = Passes {
            dof: DepthOfField::TiltShift,
            occlusion: false,
        };
        let at = |passes, view: &PassView, height| {
            plan(
                passes,
                DebugView::Off,
                &look,
                view,
                (1440, height),
                None,
                None,
                NO_LAMPS,
                CloudWords::default(),
                None,
                (false, false),
                &crate::weather::Weather::default(),
            )
        };
        let mild_900 = at(mild, &close, 900).unwrap();
        assert!((mild_900.uniform.dof[1] - look.scalar("dof_mild_blur")).abs() < 1e-5);
        let strong_900 = at(strong, &close, 900).unwrap();
        assert!(strong_900.uniform.dof[1] > mild_900.uniform.dof[1]);
        assert!(
            (at(mild, &close, 1800).unwrap().uniform.dof[1] / mild_900.uniform.dof[1] - 2.0).abs()
                < 1e-4
        );
        // from straight above, or the whole map in view, the mode asks for no blur: nothing to draw
        assert!(!at(mild, &view(0.0, 150.0), 900).unwrap().depth_of_field);
        assert!(!at(strong, &view(50.0, 1000.0), 900).unwrap().depth_of_field);
        // the focus is the distance to the point the camera looks at
        assert!((mild_900.uniform.dof[0] - close.focus_distance as f32).abs() < 1e-3);
    }

    #[test]
    fn a_pixel_at_the_middle_is_the_ground_point_looked_at() {
        let view = view(50.0, 150.0);
        // the middle of the area, at the focus distance along the way the camera looks, is the target
        let z = view.focus_distance;
        let point: Vec<f64> = (0..3)
            .map(|axis| view.position[axis] + z * view.forward[axis])
            .collect();
        assert!(point[0].abs() < 1e-6 && point[1].abs() < 1e-6 && point[2].abs() < 1e-6);
    }

    #[test]
    fn walking_the_far_land_fades_into_the_horizons_haze_and_the_sky_is_freed_of_the_tint_and_from_above_neither(
    ) {
        let look = look::FRAME.defaults();
        let page = MetreRect {
            west: -500.0,
            south: -500.0,
            east: 500.0,
            north: 500.0,
        };
        let area = PixelRect {
            left: 220.0,
            top: 0.0,
            width: 1220.0,
            height: 900.0,
        };
        let walking = Camera::walking(page, area, (0.0, 0.0), 0.0, 90.0, 0.0).pass_view();
        let off = Passes {
            dof: DepthOfField::Off,
            occlusion: false,
        };
        let haze = [0.8, 0.85, 0.9];
        let dusk = Light::at(20.8);
        let planned = plan(
            off,
            DebugView::Off,
            &look,
            &walking,
            (1440, 900),
            Some(&dusk),
            Some(haze),
            NO_LAMPS,
            CloudWords::default(),
            None,
            (false, false),
            &crate::weather::Weather::default(),
        )
        .expect("the haze is a pass of its own");
        assert!(planned.any() && planned.haze);
        let uniform = planned.uniform;
        assert_eq!(uniform.haze[..3], haze);
        let clear = crate::weather::Weather::default();
        assert_eq!(
            uniform.haze[3],
            crate::haze::visibility(&clear, 10_000.0) as f32
        );
        assert_eq!(uniform.sky, [dusk.tint[0], dusk.tint[1], dusk.tint[2], 1.0]);
        // from above there is no air between the eye and the model
        let above = view(50.0, 200.0);
        assert!(plan(
            off,
            DebugView::Off,
            &look,
            &above,
            (1440, 900),
            None,
            Some(haze),
            NO_LAMPS,
            CloudWords::default(),
            None,
            (false, false),
            &crate::weather::Weather::default(),
        )
        .is_none());
        // Koschmieder: at the visibility a thing keeps 2 % of its own colour
        let visibility = f64::from(uniform.haze[3]);
        assert!(((-3.912 * visibility / visibility).exp() - 0.02).abs() < 0.001);
    }
}
