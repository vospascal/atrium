//! What a person asks the app to draw, as the command line reads it: the map to start from and the
//! picture to make. They are here, apart from the command line, because the drawing code (`picture`,
//! `seams`, `headless`) and the control surface take them and must not reach back into the parser.

use std::path::PathBuf;

use atrium_tiles::{Place, Start, TileKind, Way};

use crate::camera::{CameraView, TILTED_DEGREES, WALK_TILT_DEGREES};
use crate::debug_view::DebugView;
use crate::palette::Choice;
use crate::weather::{Moment, Pins};

#[derive(Debug, Clone, PartialEq)]
pub struct MapSource {
    pub start: Start,
    /// The columns and rows `start` was made from (a `Start` does not say them).
    pub start_size: (usize, usize),
    pub seed: u64,
    pub file: Option<PathBuf>,
    /// Begin from one tile of this kind instead of the start map.
    pub blank: Option<TileKind>,
}

#[derive(Debug, PartialEq)]
pub struct ViewRequest {
    pub east: f64,
    pub north: f64,
    pub metres_across: f64,
    /// A person standing at `east`, `north` (`--walk`): `metres_across` is then not said.
    pub walking: bool,
}

#[derive(Debug, PartialEq)]
pub struct Paint {
    pub place: Place,
    pub choice: Choice,
}

#[derive(Debug, PartialEq)]
pub struct PictureRequest {
    pub output: PathBuf,
    pub width: u32,
    pub height: u32,
    pub scale_factor: f64,
    pub view: Option<ViewRequest>,
    pub tilt: Option<f64>,
    pub turn: Option<f64>,
    pub pointer: Option<(f64, f64)>,
    /// The person's circle lies at the pointer, as while their button places them (`--placing`).
    pub placing: bool,
    pub paints: Vec<Paint>,
    /// Ways to draw after the paints, in order (`--way`).
    pub ways: Vec<Way>,
    /// Whether the path the generator makes is kept (`--no-generated-path` erases it, before the ways).
    pub generated_path: bool,
    /// How many days it is since a storm (`--storm`), said after the ways: the beach's bar and muis follow it.
    pub days_since_storm: Option<u32>,
    pub choice: Choice,
    pub unrefreshed: bool,
    pub patched: bool,
    pub seams: bool,
    /// The living water's time in seconds.
    pub seconds: f64,
    /// Whether the living water is painted over the drawing's water.
    pub living_water: bool,
    /// The time the weather is worked out for (`--weather-at`), or the plain day; and what is held of it, the wind
    /// (`--wind`), the sky (`--weather`) and any value (`--pin`).
    pub weather_at: Option<Moment>,
    pub pins: Pins,
    /// What the water shows in place of the look (`debug_view.rs`).
    pub debug: DebugView,
    /// The passes over the finished frame (`passes.rs`).
    pub passes: crate::passes::Passes,
    /// From what size on the screen things are drawn (`by_size.rs`).
    pub steps: crate::by_size::Steps,
    /// Whether the ground is painted over the generator's drawing (`--no-ground-paint` leaves the drawing alone).
    pub ground_paint: bool,
    /// Whether the small plants are drawn (`plants.rs`).
    pub plants: bool,
    /// Whether the trees and their shadows are drawn.
    pub trees: bool,
    /// Whether the fences, gates, stiles and bridges are drawn (`--no-timber` leaves them out).
    pub timber: bool,
    /// Whether the birds that come into the view from afar are drawn (`birds/sky.rs`).
    pub birds: bool,
    /// Whether the animals of the map are drawn (`animals`).
    pub animals: bool,
    /// The hour of the day the light is the sun's of (`sun.rs`); the drawing's own light without.
    pub hour: Option<f64>,
    /// The tide in hours after high water (`tide.rs`).
    pub tide: f64,
    /// The share of the pixels each way the world is drawn at (`Draw::WorldScale`).
    pub world_scale: f64,
}

impl PictureRequest {
    /// The camera the picture is from, if one is asked for: from the tilt a view or a walk starts
    /// at unless `--tilt` says another.
    pub fn camera_view(&self) -> Option<CameraView> {
        self.view.as_ref().map(|view| CameraView {
            east: view.east,
            north: view.north,
            metres_across: view.metres_across,
            tilt_degrees: self.tilt.unwrap_or(if view.walking {
                WALK_TILT_DEGREES
            } else {
                TILTED_DEGREES
            }),
            turn_degrees: self.turn.unwrap_or(0.0),
            walking: view.walking,
        })
    }
}

pub fn pair<T: std::str::FromStr>(
    text: &str,
    separator: char,
    option: &str,
    shape: &str,
) -> Result<(T, T), String> {
    text.split_once(separator)
        .and_then(|(first, second)| Some((first.trim().parse().ok()?, second.trim().parse().ok()?)))
        .ok_or_else(|| format!("{option} wants {shape}, not `{text}`"))
}

/// The coast of `--coast <name>`.
pub fn coast_named(name: &str) -> Result<atrium_tiles::Coast, String> {
    atrium_tiles::Coast::from_name(name).ok_or_else(|| {
        format!(
            "--coast wants one of {}, not `{name}`",
            atrium_tiles::Coast::ALL
                .map(atrium_tiles::Coast::name)
                .join(", ")
        )
    })
}
