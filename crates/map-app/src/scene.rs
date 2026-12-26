//! What a frame shows, as a list of things to draw, in order. Deciding this is
//! arithmetic; the renderer only carries it out, so what is on screen (and in
//! which order) is tested without a GPU.
//!
//! The ground is the chunks' meshes (`terrain.rs`) put on the screen by the GPU
//! from the camera (`camera.rs`), and the walls of the rim, the pending hexagons
//! and the spots stand in the world the same way; the palette and, for `--seams`,
//! the page in one piece are drawn in window pixels.

use crate::birds::Species;
use crate::by_size::Steps;
use crate::camera::Camera;
use crate::carried::Carried;
use crate::chunks;
use crate::clouds::CloudWords;
use crate::debug_view::DebugView;
use crate::geometry::{MetreRect, PixelRect};
use crate::hidden::{self, Cover};
use crate::image::Image;
use crate::look::Look;
use crate::model::ModelledVertex;
use crate::passes::PassPlan;
use crate::plants;
use crate::props::{ChunkProps, Placed};
use crate::shadow_bar::Bar;
use crate::shelter::Shelter;
use crate::sight::Sight;
use crate::sun::Light;
use crate::terrain::{Terrain, WorldVertex};
use crate::tree_forms::{self, Drawn, OnScreen};
use crate::trees::{Standing, TreeInstance};
use crate::weather::{ShowerWords, Weather};
use crate::wet_ground;
use atrium_tiles::CurrentTides;
use atrium_tiles::{LandmarkKind, Piece};
use std::sync::Arc;

/// The colour of the window and of a place with no tile.
pub const BACKGROUND: [u8; 3] = [0xf4, 0xf1, 0xea];

/// The strip behind the palette's rows.
const PALETTE_BACKING: [u8; 3] = [0xe9, 0xe5, 0xda];

/// The scale's line, the colour of its number.
const SCALE_LINE: [u8; 3] = [0x2b, 0x2b, 0x26];

/// How far above the ground a hexagon lies, in metres: the pending hexagons are
/// draped on the ground by lookups every metre or so, which is the mesh to within
/// a few centimetres, and the spots lie on the paper; this keeps both from
/// fighting what is under them for the pixels, and is far too little to see.
pub const OVERLAY_LIFT_METRES: f64 = 0.05;

/// How many parts a side of the triangles a draped hexagon is cut to is cut
/// into: about a metre and a quarter, the spacing of the heights.
const DRAPE_PARTS: usize = 10;

/// The pictures the renderer holds, by what they are.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Slot {
    /// The page drawn in one piece, which only `--seams` shows, to compare the
    /// chunks with.
    SinglePiece,
    Palette,
    /// The scale's buttons and the panel with its number (`scale_bar_svg.rs`).
    Scale,
    /// The layers' button and panel (`layers_svg.rs`).
    Layers,
    /// The day's panel: its clock, the time and the tide (`day_panel_svg.rs`).
    DayPanel,
    /// The stats panel (`stats_svg.rs`).
    Stats,
}

/// A picture of a chunk's ground.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Surface {
    /// A chunk's picture, with its gutter left out.
    Chunk(Piece),
    /// The picture of a chunk's detail (`detail.rs`), the same part of it.
    Detail(Piece),
}

/// A chunk of the page that is shown, and whether it has a picture of its own
/// that is sharper than the chunk's.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ShownChunk {
    pub piece: Piece,
    pub detailed: bool,
}

/// A point of a flat shape on the screen: where it is in the window, how deep in
/// front of the camera (what the GPU's perspective divides by), and, for a
/// picture, which point of it. The depth of a point of the window itself is 1.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Vertex {
    pub position: [f32; 2],
    pub depth: f32,
    pub colour: [u8; 3],
    pub alpha: u8,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Corner {
    pub position: [f32; 2],
    pub depth: f32,
    pub uv: [f32; 2],
}

/// The least share of the window's pixels each way the world is drawn at (`Draw::WorldScale`): at a half a
/// retina screen's world has a plain point's pixels, and under it a line of a pixel is blurred over two.
pub const WORLD_SCALE_LEAST: f64 = 0.5;

/// Why `world_scale` is not a share the world can be drawn at, if it is not.
pub fn world_scale_refusal(world_scale: f64) -> Option<String> {
    (!(WORLD_SCALE_LEAST..=1.0).contains(&world_scale)).then(|| {
        format!("the world scale is a share from {WORLD_SCALE_LEAST} up to 1, not {world_scale}")
    })
}

/// What a `Draw::Modelled`'s triangles are models of, which says whose picture is on them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pictured {
    Landmark(LandmarkKind),
    Bird(Species),
}

impl Pictured {
    /// Every kind of thing drawn from a model, in the order of `place`.
    pub fn all() -> impl Iterator<Item = Pictured> {
        LandmarkKind::ALL
            .into_iter()
            .map(Pictured::Landmark)
            .chain(Species::ALL.into_iter().map(Pictured::Bird))
    }

    /// Its place among `all`.
    pub fn place(self) -> usize {
        match self {
            Pictured::Landmark(kind) => kind as usize,
            Pictured::Bird(species) => LandmarkKind::ALL.len() + species as usize,
        }
    }

    /// The picture of its model's colour.
    pub fn picture(self) -> &'static Image {
        match self {
            Pictured::Landmark(kind) => &crate::landmarks::model(kind).colour,
            Pictured::Bird(species) => &crate::birds::rigged(species).model.colour,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum Draw {
    /// The camera the world things that follow are seen from, and from what size on the screen
    /// their shaders draw a detail (`by_size.rs`).
    View(Camera, Steps),
    /// The ground that follows is painted over its drawing (`water.wgsl`), with the look's numbers (`look.rs`).
    /// Without it the ground is the generator's drawing and nothing else.
    GroundPaint(Arc<Look>),
    /// The living water that follows, at `seconds` of its clock, under the world's wind: the
    /// painted ground that follows has the water of its chunk painted over it too. Without it the water is the
    /// drawing's.
    Water {
        seconds: f32,
        /// How far the sea stands below high water, in metres (`tide.rs`).
        tide_fall: f32,
        /// The wind, and what has gone by with it (`carried.rs`).
        carried: Carried,
        debug: DebugView,
        /// Where the sea's waves get to under that wind (`shelter.rs`).
        shelter: Arc<Shelter>,
        /// The tides the map's sea current was solved at (`sea_current.rs`).
        tides: CurrentTides,
        /// The days since a storm the map says, whose swell the sea has (`waves::storm_swell`).
        days_since_storm: Option<u32>,
    },
    /// The passes over the finished frame that are on (`passes.rs`); not in the list when none is.
    Passes(Box<PassPlan>),
    /// The rain falling before the world (`rain.rs`): drawn last in it, hidden by what is nearer.
    Rain(f64),
    /// What follows (pictures and flat triangles in window pixels) is drawn over the finished
    /// frame: the passes over the frame do not blur or shade it, and it has the window's every pixel
    /// (`WorldScale`). The palette and the controls.
    Over,
    /// The world, up to `Over`, is drawn at this share of the window's pixels each way and then stretched over
    /// them, the controls drawn after it sharp: a retina screen's every pixel is four times the work of a
    /// point's for what is hardly seen sharper (Pascal: "54 fps way to slow", fullscreen at 3456 by 1960).
    /// Left out, all of them.
    WorldScale(f64),
    /// A picture stretched over a rectangle of the window.
    Quad { slot: Slot, rect: PixelRect },
    /// A picture on a convex polygon of the paper, given by its corners in
    /// window pixels, in order.
    Ground { slot: Slot, corners: Vec<Corner> },
    /// A chunk's ground: its mesh with its picture, a cell every `stride` metres (`terrain::STRIDES`,
    /// `terrain::mesh_stride`).
    Mesh { surface: Surface, stride: usize },
    /// The chunks of the map that are not in sight, with the metres of the cells each would have if one turned to it:
    /// nothing to draw, but what is to be ready (`grounds_gpu.rs`).
    GroundOutOfSight(Vec<(Piece, usize)>),
    /// Flat triangles in window pixels, three vertices each.
    Triangles(Vec<Vertex>),
    /// Opaque triangles standing in the world, three vertices each.
    Solid(Vec<WorldVertex>),
    /// The land and the sea past the map, three vertices each.
    Surroundings(Arc<[crate::surroundings::FarVertex]>),
    /// See-through triangles standing in the world, over what is solid.
    Overlay(Vec<WorldVertex>),
    /// See-through triangles standing in the world, drawn only where something stands before them: with the
    /// same triangles as an `Overlay`, the part of them that it does not show.
    Through(Vec<WorldVertex>),
    /// Opaque triangles of the models of a kind of landmark or of bird, painted with its picture (`landmarks`,
    /// `birds`).
    Modelled(Pictured, Arc<[ModelledVertex]>),
    /// The animals of the map in view (`animals`), their instances and their shadows.
    Animals(Arc<crate::animals::Drawing>),
    /// A chunk's timber props (`props`), drawn instanced.
    Props {
        piece: Piece,
        props: Arc<ChunkProps>,
        /// How many metres across a pixel is at its nearest, and where a detail of one metre is gone
        /// (`ChunkProps::seen`).
        footprint: f64,
        gone: f64,
    },
    /// The shadows on the ground of some of a chunk's trees (`Cast`).
    Shadows { piece: Piece, cast: Cast },
    /// The shadows by the sun of the landmarks (`landmarks::casters_on`), cast in the trees' pass.
    Casters(Arc<[TreeInstance]>),
    /// And those of what is straight and thin: the timber, and the wings of the birds.
    Bars(Vec<Bar>),
    /// The trees of a chunk that are in view, as much of each as its size on the screen where it
    /// stands asks for (`tree_forms::by_screen`): `order` holds their places among the chunk's trees
    /// (`widest_first`), the largest on the screen first, and `drawn` how many of them are drawn in
    /// each form. Solid, standing on the ground.
    Trees {
        piece: Piece,
        drawn: Drawn,
        order: Vec<u32>,
    },
    /// The small plants of a chunk (`plants.rs`), in the colours of the picture the chunk is
    /// drawn with: of each block that draws any, the first so many of its tufts, in the full strip
    /// or as one triangle each. Solid, standing on the ground.
    Plants {
        surface: Surface,
        blocks: Vec<plants::Block>,
    },
    /// The light is the sun's from here on (`sun.rs`): where it is and the colour of its direct
    /// light, for what is lit. Without it the light is the drawing's own.
    Light(Light),
    /// The weather, with what its clouds are (`clouds.rs`): nothing of them under a clear sky.
    Weather(Weather, CloudWords, ShowerWords),
    /// The water on the ground, for the renderer to hold (`wet_ground`).
    WetGround(wet_ground::Seen),
    /// Everything drawn so far is multiplied by this colour: the light of the hour on the world,
    /// before what lies over it (the palette, the scale) is drawn.
    Tint([u8; 3]),
}

/// Whose shadows a chunk's trees cast on the ground.
#[derive(Debug, Clone, PartialEq)]
pub enum Cast {
    /// By the drawing's own light: the shadows of the first so many of its trees, the widest first,
    /// see-through triangles over the ground.
    First(u32),
    /// By the sun, over the frame (`passes_gpu.rs`): the trees at these places among the chunk's,
    /// those in view and those out of it whose shadow reaches into it.
    Trees(Vec<u32>),
}

impl Cast {
    /// How many trees cast one.
    pub fn trees(&self) -> u32 {
        match self {
            Cast::First(trees) => *trees,
            Cast::Trees(order) => order.len() as u32,
        }
    }
}

/// A hexagon of the ground to fill with a colour, more or less see-through.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FlatHex {
    pub corners: [(f64, f64); 6],
    pub colour: [u8; 3],
    /// 255 is solid.
    pub alpha: u8,
    /// The tile is of another kind than the blueprint shows there: the trees the chunks still have on it are
    /// not drawn, or a tile painted over a wood would lie unseen under the wood until its blueprint came.
    pub cleared: bool,
}

impl FlatHex {
    /// Whether the point is on the hexagon.
    pub fn holds(&self, east: f64, north: f64) -> bool {
        hexagon_holds(&self.corners, east, north)
    }
}

/// Whether the point is on the hexagon of these corners: on the same side of each of its sides.
pub fn hexagon_holds(corners: &[(f64, f64); 6], east: f64, north: f64) -> bool {
    let side_of = |at: usize| {
        let (from, to) = (corners[at], corners[(at + 1) % 6]);
        (to.0 - from.0) * (north - from.1) - (to.1 - from.1) * (east - from.0)
    };
    (0..6).all(|at| side_of(at) >= 0.0) || (0..6).all(|at| side_of(at) <= 0.0)
}

pub struct Frame<'a> {
    pub window_height: f64,
    /// Present once the first blueprint has arrived.
    pub camera: Option<&'a Camera>,
    /// The chunks of the page that are shown, in any order.
    pub chunks: &'a [ShownChunk],
    /// The heights of the chunks that are shown, and their trees.
    pub terrain: &'a Terrain,
    /// The landmarks on it, placed (`landmarks::placed_on`): made again only when a chunk comes or goes.
    pub landmarks: &'a [(LandmarkKind, Arc<[ModelledVertex]>)],
    /// What casts the landmarks' shadows by the sun (`landmarks::casters_on`): made again with them.
    pub casters: &'a Arc<[TreeInstance]>,
    /// The timber props of the chunks, placed as they are first drawn.
    pub props: &'a Placed,
    /// The birds in the air at this frame's moment, by species (`birds::flying`): made again every frame.
    pub birds: &'a [(Species, Arc<[ModelledVertex]>)],
    /// What casts their shadows by the sun.
    pub birds_casting: &'a [Bar],
    /// The animals in view at this frame's moment (`animals::Animals::frame`), if any is.
    pub animals: Option<&'a Arc<crate::animals::Drawing>>,
    /// The ground the camera sees up to its far end, which decides whose trees are drawn (a tree is
    /// hundreds of triangles) and how coarse a chunk's mesh is. `None` draws every chunk's trees, in full.
    pub sight: Option<&'a Sight>,
    /// Every ground the screen can show, to the horizon (`Camera::ground_sight`): a chunk outside it has no
    /// mesh drawn. `None` draws them all.
    pub ground_sight: Option<&'a Sight>,
    /// From what size on the screen a thing, a line of it and its full form are drawn.
    pub steps: Steps,
    /// Whether the small plants are drawn (`plants.rs`).
    pub plants: bool,
    /// The share of their tufts that is drawn at the eye's height (`plants::share_at_height`): none asked for
    /// when it is 0, so a far view has no plants' data asked of any chunk.
    pub plants_share: f64,
    /// Whether the trees and their shadows are drawn.
    pub trees: bool,
    /// Whether the fences, gates, stiles and bridges are drawn.
    pub timber: bool,
    /// The light of the sun at the hour asked for (`sun.rs`); the drawing's own light when `None`.
    pub light: Option<Light>,
    /// The walls along the sides of tiles with no tile beside them (`walls::triangles`), made again only when
    /// those or a chunk change.
    pub walls: &'a [WorldVertex],
    /// Where the page in one piece is, instead of the chunks, when `--seams`
    /// asks for it.
    pub single_piece: Option<MetreRect>,
    /// Tiles that have changed and that the blueprint does not show yet: they lie
    /// on the ground where there is one.
    pub flat_hexes: &'a [FlatHex],
    /// The places a tile can be added: they lie on the paper, at height 0; the
    /// one under the pointer last.
    pub spots: &'a [FlatHex],
    /// The palette's picture size in physical pixels, when there is one.
    pub palette_size: Option<(f64, f64)>,
    /// How wide the strip is in physical pixels.
    pub palette_width: f64,
    /// The scale in the bottom right corner, if it is shown.
    pub scale: Option<ScaleBar>,
    /// Where the layers control's picture is, in physical pixels, once it is drawn.
    pub layers: Option<PixelRect>,
    /// Where the day's panel's picture is, in physical pixels, once it is drawn.
    pub day_panel: Option<PixelRect>,
    /// Where the stats panel's picture is, in physical pixels, while it is shown and drawn.
    pub stats: Option<PixelRect>,
    /// The look the ground is painted with over its drawing, or `None` for the drawing alone, its water too.
    pub ground_paint: Option<Arc<Look>>,
    /// The living water, or `None` for the drawing's water.
    pub water: Option<LivingWater>,
    /// The weather, of which a clear sky draws nothing.
    pub weather: Weather,
    pub clouds: CloudWords,
    /// The showers and the water on the ground, as the shaders are given them; the most it rains anywhere, in mm an
    /// hour; and that water, where there is any.
    pub shower: ShowerWords,
    pub heaviest_rain: f64,
    pub wet_ground: Option<wet_ground::Seen>,
    /// The passes over the finished frame, if any is on (`passes.rs`).
    pub passes: Option<PassPlan>,
    /// The circle where a person will stand, while one is being placed (`pin.rs`).
    pub pin: Vec<WorldVertex>,
    /// The light of the tile under the pointer (`hover.rs`), and the weaker light
    /// of it that is drawn where trees and plants stand before it: a tile of a wood is found by that one.
    pub hover: Vec<WorldVertex>,
    pub hover_through: Vec<WorldVertex>,
    /// The path being drawn, as a ribbon on the ground (`path_preview.rs`).
    pub path_preview: Vec<WorldVertex>,
    /// The sky behind the world, from eye height (`sky.rs`); none from above.
    pub sky: Vec<Vertex>,
    /// The sea and the land past the map's edge, from eye height (`surroundings/`); none from above.
    pub surroundings: Option<Arc<[crate::surroundings::FarVertex]>>,
    /// The share of the window's pixels each way the world is drawn at (`Draw::WorldScale`); 1 is all of them.
    pub world_scale: f64,
}

/// The scale of a frame (`scale_bar.rs`), in physical pixels of the window.
#[derive(Debug, Clone, PartialEq)]
pub struct ScaleBar {
    /// Where the picture of the buttons and the number is, once it is drawn.
    pub picture: Option<PixelRect>,
    /// The line and its end marks.
    pub strokes: Vec<PixelRect>,
}

/// The living water of a frame: its time in seconds, the wind it is under, what is shown of it and where the
/// sea's waves get to under that wind (`shelter.rs`).
#[derive(Debug, Clone)]
pub struct LivingWater {
    pub seconds: f32,
    pub tide_fall: f32,
    pub carried: Carried,
    pub debug: DebugView,
    pub shelter: Arc<Shelter>,
    pub tides: CurrentTides,
    pub days_since_storm: Option<u32>,
}

pub fn draw_list(frame: &Frame) -> Vec<Draw> {
    let mut draws = Vec::new();
    if let Some(camera) = frame.camera {
        draws.push(Draw::View(*camera, frame.steps));
        if let Some(plan) = frame.passes.clone() {
            draws.push(Draw::Passes(Box::new(plan)));
        }
        if let Some(light) = frame.light {
            draws.push(Draw::Light(light));
        }
        draws.push(Draw::Weather(frame.weather, frame.clouds, frame.shower));
        if let Some(seen) = frame.wet_ground.clone() {
            draws.push(Draw::WetGround(seen));
        }
        if let Some(look) = frame.ground_paint.clone() {
            draws.push(Draw::GroundPaint(look));
        }
        if let Some(water) = frame.water.clone() {
            draws.push(Draw::Water {
                seconds: water.seconds,
                tide_fall: water.tide_fall,
                carried: water.carried,
                debug: water.debug,
                shelter: water.shelter,
                tides: water.tides,
                days_since_storm: water.days_since_storm,
            });
        }
        // behind everything: the ground and what stands on it cover it
        if !frame.sky.is_empty() {
            draws.push(Draw::Triangles(frame.sky.clone()));
        }
        if let Some(page) = frame.single_piece {
            draws.extend(ground(
                camera,
                Slot::SinglePiece,
                page,
                [0.0, 0.0, 1.0, 1.0],
            ));
        } else {
            // the trees come before the ground: solid, they leave in the depth what they hide, and the GPU
            // then never shades the ground behind them, a wood's floor of moss the dearest of it (Pascal: "why
            // render that if we dont see it"). Their shadows are see-through and lie on every chunk's ground,
            // so they come after all of it. By a sun they are cast over the frame from the same list, and by
            // night there are none
            let in_sight = if frame.trees {
                standing_in_sight(frame, camera)
            } else {
                Vec::new()
            };
            let mut shadows = Vec::new();
            for stand in in_sight {
                if let Some(cast) = stand.cast.filter(|cast| cast.trees() > 0) {
                    shadows.push(Draw::Shadows {
                        piece: stand.piece,
                        cast,
                    });
                }
                // a chunk whose trees in the view are all hidden says so, for the count
                if !stand.drawn.is_nothing() || stand.drawn.hidden > 0 {
                    draws.push(Draw::Trees {
                        piece: stand.piece,
                        drawn: stand.drawn,
                        order: stand.order,
                    });
                }
                if !stand.trunks_only.is_empty() {
                    draws.push(Draw::Trees {
                        piece: stand.piece,
                        drawn: Drawn {
                            trunks: stand.trunks_only.len() as u32,
                            ..Drawn::default()
                        },
                        order: stand.trunks_only,
                    });
                }
            }
            // the ground is nearer the camera than the paper under it, by no more than this
            let highest = frame.terrain.highest();
            let mut out_of_sight = Vec::new();
            for chunk in frame.chunks {
                // a chunk out of sight is not drawn: each one drawn costs the CPU its draw, so the frame would
                // follow the chunks the page holds. The ground sight is the hull of the ground at the paper and at
                // the highest relief, so every ground the screen shows is in it
                if frame
                    .ground_sight
                    .is_some_and(|sight| !sight.sees(chunks::ground(chunk.piece)))
                {
                    let depth =
                        SEEN_SOONER * camera.distance_to(chunks::ground(chunk.piece), highest);
                    let pixels_per_metre = camera.pixels_per_metre_at(depth.max(NEAREST_METRES));
                    let stride = crate::terrain::mesh_stride(pixels_per_metre, &frame.steps);
                    out_of_sight.push((chunk.piece, stride));
                    continue;
                }
                // the scale where the chunk is nearest
                let pixels_per_metre = frame.sight.map_or(f64::INFINITY, |sight| {
                    camera
                        .nearest_depth(sight, chunks::ground(chunk.piece))
                        .map_or(0.0, |depth| {
                            camera.pixels_per_metre_at((depth - highest).max(NEAREST_METRES))
                        })
                });
                if frame.timber {
                    let props = frame.props.of(frame.terrain, chunk.piece);
                    let footprint = 1.0 / pixels_per_metre;
                    let gone = f64::from(frame.steps.detail_words()[1]);
                    if props.seen(footprint, gone) {
                        draws.push(Draw::Props {
                            piece: chunk.piece,
                            props,
                            footprint,
                            gone,
                        });
                    }
                }
                draws.push(Draw::Mesh {
                    stride: crate::terrain::mesh_stride(pixels_per_metre, &frame.steps),
                    surface: if chunk.detailed {
                        Surface::Detail(chunk.piece)
                    } else {
                        Surface::Chunk(chunk.piece)
                    },
                });
            }
            if !out_of_sight.is_empty() {
                draws.push(Draw::GroundOutOfSight(out_of_sight));
            }
            if !frame.walls.is_empty() {
                draws.push(Draw::Solid(frame.walls.to_vec()));
            }
            draws.extend(frame.landmarks.iter().map(|(kind, triangles)| {
                Draw::Modelled(Pictured::Landmark(*kind), triangles.clone())
            }));
            draws.extend(frame.birds.iter().map(|(species, triangles)| {
                Draw::Modelled(Pictured::Bird(*species), triangles.clone())
            }));
            draws.extend(
                frame
                    .animals
                    .map(|animals| Draw::Animals(Arc::clone(animals))),
            );
            draws.extend(frame.surroundings.clone().map(Draw::Surroundings));
            draws.extend(shadows);
            // the landmarks' shadows by the sun: few, so all of them, each one's box clipped to the screen
            let sun_casts = frame
                .light
                .is_some_and(|light| light.towards.is_some() && light.shade.is_some());
            if sun_casts && !frame.casters.is_empty() {
                draws.push(Draw::Casters(frame.casters.clone()));
            }
            let mut bars = timber_casting(frame, camera);
            if sun_casts {
                bars.extend(frame.birds_casting);
            }
            if !bars.is_empty() {
                draws.push(Draw::Bars(bars));
            }
        }
        let draped = triangles_on_ground(frame.flat_hexes, frame.terrain, DRAPE_PARTS);
        if !draped.is_empty() {
            draws.push(Draw::Overlay(draped));
        }
        let on_paper = triangles_on_ground(frame.spots, &Terrain::new(), 1);
        if !on_paper.is_empty() {
            draws.push(Draw::Overlay(on_paper));
        }
        // the plants are the last of the world: a pass over the frame reads the depth as it is before them
        // (`Renderer::draw`), so a field of tufts is ground to the occlusion and to the depth of field, and
        // being solid they look the same drawn after the trees and the see-through things as before them
        if frame.single_piece.is_none() && frame.plants && frame.plants_share > 0.0 {
            draws.extend(
                plants_in_sight(frame, camera)
                    .into_iter()
                    .map(|(surface, blocks)| Draw::Plants { surface, blocks }),
            );
        }
        // the light of the tile under the pointer and the person's circle over the grass, which would hide them
        if !frame.hover_through.is_empty() {
            draws.push(Draw::Through(frame.hover_through.clone()));
        }
        if !frame.hover.is_empty() {
            draws.push(Draw::Overlay(frame.hover.clone()));
        }
        if !frame.pin.is_empty() {
            draws.push(Draw::Overlay(frame.pin.clone()));
        }
        if !frame.path_preview.is_empty() {
            draws.push(Draw::Overlay(frame.path_preview.clone()));
        }
        if frame.heaviest_rain > 0.0 {
            draws.push(Draw::Rain(frame.heaviest_rain));
        }
    }
    if let (Some(light), true) = (frame.light, frame.camera.is_some()) {
        let byte = |share: f32| (share.clamp(0.0, 1.0) * 255.0).round() as u8;
        draws.push(Draw::Tint(light.tint.map(byte)));
    }
    if frame.world_scale < 1.0 {
        draws.push(Draw::WorldScale(frame.world_scale));
    }
    // the palette and the controls are drawn over the finished frame, once its passes have run, at the
    // window's own pixels however many the world is drawn at (`Draw::WorldScale`)
    draws.push(Draw::Over);
    draws.push(Draw::Triangles(rectangle(
        PixelRect {
            left: 0.0,
            top: 0.0,
            width: frame.palette_width,
            height: frame.window_height,
        },
        PALETTE_BACKING,
    )));
    if let Some((width, height)) = frame.palette_size {
        draws.push(Draw::Quad {
            slot: Slot::Palette,
            rect: PixelRect {
                left: 0.0,
                top: 0.0,
                width,
                height,
            },
        });
    }
    if let Some(rect) = frame.layers {
        draws.push(Draw::Quad {
            slot: Slot::Layers,
            rect,
        });
    }
    if let Some(rect) = frame.day_panel {
        draws.push(Draw::Quad {
            slot: Slot::DayPanel,
            rect,
        });
    }
    if let Some(rect) = frame.stats {
        draws.push(Draw::Quad {
            slot: Slot::Stats,
            rect,
        });
    }
    if let Some(scale) = &frame.scale {
        // the line lies on the picture's panel, so it waits for the picture
        if let Some(rect) = scale.picture {
            draws.push(Draw::Quad {
                slot: Slot::Scale,
                rect,
            });
            draws.push(Draw::Triangles(
                scale
                    .strokes
                    .iter()
                    .flat_map(|stroke| rectangle(*stroke, SCALE_LINE))
                    .collect(),
            ));
        }
    }
    draws
}

/// The chunks whose trees are drawn: those with trees whose ground, grown by
/// the widest crown, any of the camera's sight touches. A tree's foot is in its own
/// chunk and its crown may reach over the side by its radius; how high the trees
/// stand is the sight's own (`Camera::with_relief` knows the tallest).
/// What a frame draws of a chunk's trees (`standing_in_sight`).
struct StandInSight {
    piece: Piece,
    drawn: Drawn,
    order: Vec<u32>,
    cast: Option<Cast>,
    /// The trees whose crowns nearer crowns hide and whose trunks may show under them: drawn as their trunk
    /// alone (`hidden.rs`).
    trunks_only: Vec<u32>,
}

/// The chunks whose trees or whose trees' shadows are in sight, and of each what is drawn: every tree
/// judged where it stands, those out of the view left out (`Eye::depth_of_ball`), each as large as it
/// is on the screen there (`tree_forms::by_screen`). Judged by the chunk alone, all of the trees of a
/// chunk one walks in were drawn in full, the far ones too, as if they stood at one's feet.
/// How far out a crown is solid, as a share of its outline, for what it hides (`hidden.rs`): by eye, from the
/// near forms' clumps, which fill their crown's outline to near its edge.
const SOLID_CROWN: f64 = 0.85;

fn standing_in_sight(frame: &Frame, camera: &Camera) -> Vec<StandInSight> {
    /// What nearer crowns hide of a tree.
    #[derive(Clone, Copy, PartialEq)]
    enum Hidden {
        Whole,
        Crown,
    }
    /// A chunk judged: done (no sight to judge by), or its trees in the view and the shadows reaching into
    /// it, waiting for what nearer crowns hide (`hidden.rs`).
    enum Judged {
        Done(StandInSight),
        Waiting {
            piece: Piece,
            seen: Vec<(OnScreen, Standing)>,
            casters: Vec<u32>,
        },
    }
    // a crown is nearer the camera than the ground it stands on, by no more than this
    let tallest = frame.terrain.tallest();
    // the sun's way, when it casts shadows: a tree whose crown is out of sight may cast one into it
    let sun = frame
        .light
        .and_then(|light| Some((light.towards?, light.shade?)))
        .map(|(towards, _)| towards)
        // with dew, and on wet ground, the trees are given to the pass with no shadow to cast, by an upright sun: it
        // needs where the sky is hidden
        .or_else(|| {
            let asked = frame.weather.shade_dew() > 0.0 || frame.wet_ground.is_some();
            (frame.light.is_some() && asked).then_some([0.0, 0.0, 1.0])
        });
    let drawing_light = frame.light.is_none();
    let eye = camera.eye();
    // a tree on a tile that is of another kind now is gone, though its chunk has it until the blueprint comes:
    // not drawn, and no caster of a shadow. Asked only of the trees judged one by one: with no sight to judge
    // by (the tests) every tree of a chunk is drawn
    let cleared: Vec<&FlatHex> = frame.flat_hexes.iter().filter(|hex| hex.cleared).collect();
    let gone = |tree: &Standing| {
        cleared
            .iter()
            .any(|hex| hex.holds(tree.foot[0], tree.foot[1]))
    };
    let judged = frame
        .chunks
        .iter()
        .filter_map(|chunk| {
            let reach = frame.terrain.crown_reach(chunk.piece)?;
            let sizes = frame.terrain.tree_sizes(chunk.piece)?;
            let ground = chunks::ground(chunk.piece);
            let reached = MetreRect {
                west: ground.west - reach,
                south: ground.south - reach,
                east: ground.east + reach,
                north: ground.north + reach,
            };
            let Some(sight) = frame.sight else {
                let drawn = sizes.drawn(f64::INFINITY, &frame.steps);
                let order: Vec<u32> = (0..drawn.crowns).collect();
                let cast = match sun {
                    Some(_) => Some(Cast::Trees(order[..drawn.shadows as usize].to_vec())),
                    None => drawing_light.then_some(Cast::First(drawn.shadows)),
                };
                return Some(Judged::Done(StandInSight {
                    piece: chunk.piece,
                    drawn,
                    order,
                    cast,
                    trunks_only: Vec::new(),
                }));
            };
            let seen = sight.sees(reached);
            let shadow_seen = sun.is_some_and(|towards| {
                let (east, north) = shadow_reach(towards, tallest);
                sight.sees(MetreRect {
                    west: reached.west + east.min(0.0),
                    south: reached.south + north.min(0.0),
                    east: reached.east + east.max(0.0),
                    north: reached.north + north.max(0.0),
                })
            });
            if !seen && !shadow_seen {
                return None;
            }
            let standing = frame.terrain.standing(chunk.piece)?;
            let scale_of = |rect: MetreRect| {
                camera
                    .nearest_depth(sight, rect)
                    .map_or(f64::INFINITY, |depth| {
                        camera.pixels_per_metre_at((depth - tallest).max(NEAREST_METRES))
                    })
            };
            // no tree is larger on the screen than at the chunk's nearest point: of the widest first, only
            // those large enough there may be large enough where they stand
            let may_show = sizes.drawn(scale_of(reached), &frame.steps).crowns as usize;
            let pixels_per_metre =
                |depth: f64, near: f64| eye.pixels_per_metre_at((depth - near).max(NEAREST_METRES));
            let mut on_screen = Vec::new();
            let mut casters = Vec::new();
            for (place, tree) in standing.iter().enumerate().take(may_show) {
                if gone(tree) {
                    continue;
                }
                let place = place as u32;
                if seen && eye.depth_of_ball(tree.centre, tree.radius).is_some() {
                    // the crown's size where its nearest side is
                    let depth = eye.depth_at([tree.foot[0], tree.foot[1], tree.crown_middle]);
                    let scale = pixels_per_metre(depth, tree.crown_reach);
                    on_screen.push((
                        OnScreen {
                            tree: place,
                            crown: 2.0 * tree.crown_radius * scale,
                            trunk: 2.0 * tree.trunk_radius * scale,
                        },
                        *tree,
                    ));
                    continue;
                }
                // out of the view: its shadow may reach into it, a ball round the tree and the shadow's tip
                let Some(towards) = sun else {
                    continue;
                };
                let (east, north) = shadow_reach(towards, tree.top);
                let shadow_centre = [
                    tree.centre[0] + east / 2.0,
                    tree.centre[1] + north / 2.0,
                    (tree.centre[2] + tree.foot[2]) / 2.0,
                ];
                let shadow_radius = tree.radius + east.hypot(north) / 2.0;
                let seen_shadow =
                    eye.depth_of_ball(shadow_centre, shadow_radius)
                        .is_some_and(|depth| {
                            2.0 * tree.crown_radius * pixels_per_metre(depth, shadow_radius)
                                >= frame.steps.thing
                        });
                if seen_shadow {
                    casters.push(place);
                }
            }
            Some(Judged::Waiting {
                piece: chunk.piece,
                seen: on_screen,
                casters,
            })
        })
        .collect::<Vec<_>>();
    // the trees in the view nearest first: one whose box nearer crowns hide is left out, one whose crown
    // they hide is its trunk alone, and one drawn hides what is behind its crown's outline at `SOLID_CROWN`
    // of it, as deep as its far side
    let mut cover = Cover::new(hidden::COLUMNS, eye.aspect());
    // hidden whole, or only its crown: its trunk may show under the nearer crowns, between their trunks
    let hidden_of = |cover: &Cover, tree: &Standing| {
        let [east, north, foot] = tree.foot;
        let (west, east, south, north) = (
            east - tree.crown_radius,
            east + tree.crown_radius,
            north - tree.crown_radius,
            north + tree.crown_radius,
        );
        let crown_bottom = tree.crown_middle - tree.crown_half_height;
        let covered = |low: [f64; 3], high: [f64; 3]| {
            eye.view_rect_round_box(low, high)
                .is_some_and(|(rect, nearest)| cover.hides(rect, nearest))
        };
        if covered(
            [west, south, crown_bottom.min(foot)],
            [east, north, foot + tree.top],
        ) {
            Some(Hidden::Whole)
        } else if covered(
            [west, south, crown_bottom],
            [east, north, tree.crown_middle + tree.crown_half_height],
        ) {
            Some(Hidden::Crown)
        } else {
            None
        }
    };
    // each chunk's trees in one list: where a chunk's first is, and what is hidden of each
    let mut firsts = Vec::with_capacity(judged.len());
    let mut nearest_first: Vec<(f64, usize, usize)> = Vec::new();
    for (chunk, judged) in judged.iter().enumerate() {
        firsts.push(nearest_first.len());
        if let Judged::Waiting { seen, .. } = judged {
            for (at, (_, tree)) in seen.iter().enumerate() {
                nearest_first.push((eye.depth_at(tree.centre) - tree.radius, chunk, at));
            }
        }
    }
    // only a tree drawn seen near is worth the test: a far crown is two triangles, fewer than the test
    // costs; and only a crown two cells across can cover one wholly
    let near_from = tree_forms::near_from(&frame.steps);
    let covers_from = 2.0 * camera.area().width / hidden::COLUMNS as f64 / SOLID_CROWN;
    let mut hidden_trees: Vec<Option<Hidden>> = vec![None; nearest_first.len()];
    nearest_first.sort_by(|one, other| one.0.total_cmp(&other.0));
    for (_, chunk, at) in nearest_first {
        let Judged::Waiting { seen, .. } = &judged[chunk] else {
            continue;
        };
        let (on_screen, tree) = &seen[at];
        if on_screen.crown >= near_from {
            if let Some(hidden) = hidden_of(&cover, tree) {
                hidden_trees[firsts[chunk] + at] = Some(hidden);
                continue;
            }
        }
        if on_screen.crown >= frame.steps.thing.max(covers_from) {
            // the outline of a crown of its radius round and its half height up, seen from the eye's angle
            // over it: as tall as its half height seen level, as its radius from straight above
            let middle = [tree.foot[0], tree.foot[1], tree.crown_middle];
            let (along, below) = eye.level_and_below(middle);
            let distance = along.hypot(below);
            let (level, steep) = (along / distance.max(1e-9), below / distance.max(1e-9));
            let up = (tree.crown_half_height * level).hypot(tree.crown_radius * steep);
            let far = eye.depth_at(middle) + tree.crown_reach;
            if let Some(rect) = eye.view_rect_at(
                middle,
                SOLID_CROWN * tree.crown_radius,
                SOLID_CROWN * up,
                far,
            ) {
                cover.cover_ellipse(rect, far);
            }
        }
    }
    judged
        .into_iter()
        .enumerate()
        .map(|(chunk, judged)| match judged {
            Judged::Done(stand) => stand,
            Judged::Waiting {
                piece,
                seen,
                mut casters,
            } => {
                let mut on_screen = Vec::with_capacity(seen.len());
                let mut trunks_only = Vec::new();
                let mut hidden_here = 0;
                for (at, (tree, _)) in seen.into_iter().enumerate() {
                    let hidden = hidden_trees[firsts[chunk] + at];
                    if hidden.is_none() {
                        on_screen.push(tree);
                        continue;
                    }
                    hidden_here += 1;
                    if hidden == Some(Hidden::Crown) && tree.trunk >= frame.steps.line {
                        trunks_only.push(tree.tree);
                    }
                    if sun.is_some() {
                        // hidden, its shadow may still fall where it is seen
                        casters.push(tree.tree);
                    }
                }
                let (order, mut drawn) = tree_forms::by_screen(on_screen, &frame.steps);
                drawn.hidden = hidden_here;
                let cast = if sun.is_some() {
                    let mut shadows = order[..drawn.shadows as usize].to_vec();
                    shadows.extend(casters);
                    Some(Cast::Trees(shadows))
                } else if drawing_light {
                    // the triangles are the widest first: as far as the last drawn tree among them
                    Some(Cast::First(order.iter().max().map_or(0, |last| last + 1)))
                } else {
                    None
                };
                StandInSight {
                    piece,
                    drawn,
                    order,
                    cast,
                    trunks_only,
                }
            }
        })
        .collect()
}

/// How far east and north of a tree its shadow reaches at most, by a sun `towards` (east, north,
/// up), when nothing stands higher than `tallest` metres over the paper: the shadow of that height
/// as low as `passes.wgsl` looks for it.
fn shadow_reach(towards: [f32; 3], tallest: f64) -> (f64, f64) {
    let [east, north, up] = towards.map(f64::from);
    let along = (tallest + crate::passes::SHADOW_BELOW_THE_FOOT) / up.max(1.0e-3);
    (-east * along, -north * along)
}

/// The timber whose shadow by the sun reaches into the view: that of a chunk out of sight too, and each piece as much
/// as the piece is drawn (`props.wgsl`), so that a rail and its shadow fade together.
fn timber_casting(frame: &Frame, camera: &Camera) -> Vec<Bar> {
    let Some(towards) = frame
        .light
        .and_then(|light| light.shade.and(light.towards))
        .filter(|_| frame.timber)
    else {
        return Vec::new();
    };
    let eye = camera.eye();
    let [full, gone, ..] = frame.steps.detail_words();
    // the ground's highest, and what stands on it
    let (east, north) = shadow_reach(towards, frame.terrain.highest() + TIMBER_TALL);
    let mut casting = Vec::new();
    for chunk in frame.chunks {
        let ground = chunks::ground(chunk.piece);
        let reached = MetreRect {
            west: ground.west + east.min(0.0),
            south: ground.south + north.min(0.0),
            east: ground.east + east.max(0.0),
            north: ground.north + north.max(0.0),
        };
        if frame.sight.is_some_and(|sight| !sight.sees(reached)) {
            continue;
        }
        let props = frame.props.of(frame.terrain, chunk.piece);
        for (part, bar) in &props.bars {
            let middle = bar.middle.map(f64::from);
            let footprint =
                1.0 / camera.pixels_per_metre_at(eye.depth_at(middle).max(NEAREST_METRES));
            let thickness = f64::from(part.thickness());
            let strength = if frame.sight.is_none() || thickness == 0.0 {
                1.0
            } else {
                let share = (footprint / thickness - f64::from(full)) / f64::from(gone - full);
                let share = share.clamp(0.0, 1.0);
                1.0 - share * share * (3.0 - 2.0 * share)
            };
            if strength <= 0.0 {
                continue;
            }
            // a ball round it and its shadow's far end
            let (east, north) = shadow_reach(towards, middle[2] + TIMBER_TALL);
            let centre = [middle[0] + east / 2.0, middle[1] + north / 2.0, middle[2]];
            let radius = TIMBER_TALL + east.hypot(north) / 2.0;
            if frame.sight.is_some() && eye.depth_of_ball(centre, radius).is_none() {
                continue;
            }
            casting.push(Bar {
                strength: strength as f32,
                ..*bar
            });
        }
    }
    casting
}

/// No timber stands higher over the ground, and no piece is longer from its middle, in metres.
const TIMBER_TALL: f64 = 2.0;

/// The chunks that draw small plants, and for each the blocks of it that do with how many tufts
/// each asks for: those kept at the scale where the block is nearest (`plants::asked`), so no
/// tuft that is large enough anywhere on it is left out, and in which form (`plants::drawn_as`).
/// A block out of sight, one nothing grows in and one with nothing tall enough to be seen ask for
/// none.
fn plants_in_sight(frame: &Frame, camera: &Camera) -> Vec<(Surface, Vec<plants::Block>)> {
    // the ground is nearer the camera than the paper it lies over, by no more than this
    let highest = frame.terrain.tallest();
    // a block's nearest corner, not the nearest of what is seen of it: the same for one wholly in sight, nearer
    // (a few more tufts asked) for one across the screen's side, and no clipping for each of thousands of blocks
    let scale_of = |square: MetreRect| match frame.sight {
        None => Some(f64::INFINITY),
        Some(sight) => sight.sees(square).then(|| {
            let depth = camera.nearest_corner_depth(square);
            camera.pixels_per_metre_at((depth - highest).max(NEAREST_METRES))
        }),
    };
    frame
        .chunks
        .iter()
        .filter_map(|chunk| {
            let field = frame.terrain.plants(chunk.piece)?;
            let ground = chunks::ground(chunk.piece);
            // a chunk too far for its tallest plant has no block that is near enough
            let tallest = field
                .tallest()
                .iter()
                .fold(0.0_f32, |most, one| most.max(*one));
            if plants::asked(f64::from(tallest), scale_of(ground)?, &frame.steps) == 0 {
                return None;
            }
            let blocks: Vec<plants::Block> = field
                .tallest()
                .iter()
                .enumerate()
                .filter_map(|(block, tallest)| {
                    if *tallest <= 0.0 {
                        return None;
                    }
                    let (column, row) =
                        (block % plants::BLOCKS_ACROSS, block / plants::BLOCKS_ACROSS);
                    let west = ground.west + column as f64 * plants::BLOCK_SIDE;
                    let north = ground.north - row as f64 * plants::BLOCK_SIDE;
                    let square = MetreRect {
                        west,
                        south: north - plants::BLOCK_SIDE,
                        east: west + plants::BLOCK_SIDE,
                        north,
                    };
                    let scale = scale_of(square)?;
                    let tufts = plants::asked(f64::from(*tallest), scale, &frame.steps);
                    let share = frame.plants_share * f64::from(field.slots()[block]);
                    let tufts = (f64::from(tufts) * share).ceil() as u32;
                    (tufts > 0).then_some(plants::Block {
                        index: block as u32,
                        tufts,
                        drawn: plants::drawn_as(f64::from(*tallest), scale, &frame.steps),
                    })
                })
                .collect();
            let surface = if chunk.detailed {
                Surface::Detail(chunk.piece)
            } else {
                Surface::Chunk(chunk.piece)
            };
            (!blocks.is_empty()).then_some((surface, blocks))
        })
        .collect()
}

/// The least depth a chunk's scale is worked out at: nearer than this everything is in full
/// anyway, and a depth of nothing has no scale.
const NEAREST_METRES: f64 = 1.0;

/// The ground out of sight is held as if it were nearer than it is by this: a point as far off is less deep at a
/// corner of the view than in its middle, and a chunk one turns to should be ready wherever it comes in.
const SEEN_SOONER: f64 = 0.7;

/// A square of the paper with a picture on it, of which `uv` (left, top, right,
/// bottom, each from 0 to 1) is the square. Each corner is worked out from the
/// ground's own corner, so that two squares that share an edge on the ground
/// share it on the screen to the last bit, and no pixel falls between them.
/// Nothing if none of the square is in front of the camera.
fn ground(camera: &Camera, slot: Slot, square: MetreRect, uv: [f32; 4]) -> Option<Draw> {
    let outline = [
        (square.west, square.north),
        (square.east, square.north),
        (square.east, square.south),
        (square.west, square.south),
    ];
    let corners: Vec<Corner> = camera
        .in_front(&outline)
        .into_iter()
        .map(|(east, north)| {
            let at = camera.project_unclipped(east, north);
            let across = ((east - square.west) / square.width()) as f32;
            let down = ((square.north - north) / square.height()) as f32;
            Corner {
                position: [at.x as f32, at.y as f32],
                depth: at.depth as f32,
                uv: [
                    uv[0] + (uv[2] - uv[0]) * across,
                    uv[1] + (uv[3] - uv[1]) * down,
                ],
            }
        })
        .collect();
    (corners.len() >= 3).then_some(Draw::Ground { slot, corners })
}

/// The hexagons as triangles lying `OVERLAY_LIFT_METRES` over the ground of
/// `terrain` where it has some and over the paper where it has none. Each is six
/// triangles from its middle, each of them cut into `parts` squared small ones,
/// so that the vertices can follow the ground.
fn triangles_on_ground(hexes: &[FlatHex], terrain: &Terrain, parts: usize) -> Vec<WorldVertex> {
    let mut triangles = Vec::new();
    for hex in hexes {
        let colour = [
            premultiplied(hex.colour[0], hex.alpha),
            premultiplied(hex.colour[1], hex.alpha),
            premultiplied(hex.colour[2], hex.alpha),
            hex.alpha,
        ];
        let middle = (
            hex.corners.iter().map(|corner| corner.0).sum::<f64>() / 6.0,
            hex.corners.iter().map(|corner| corner.1).sum::<f64>() / 6.0,
        );
        let vertex = |at: (f64, f64)| WorldVertex {
            position: [
                at.0 as f32,
                at.1 as f32,
                (terrain.height_or_paper(at.0, at.1) + OVERLAY_LIFT_METRES) as f32,
            ],
            colour,
        };
        for at in 0..6 {
            let (from, to) = (hex.corners[at], hex.corners[(at + 1) % 6]);
            // the point `row` parts down the sector from its middle and `column` parts along that row
            let point = |row: usize, column: usize| {
                let down = row as f64 / parts as f64;
                let along = column as f64 / parts as f64;
                (
                    middle.0 + (from.0 - middle.0) * down + (to.0 - from.0) * along,
                    middle.1 + (from.1 - middle.1) * down + (to.1 - from.1) * along,
                )
            };
            for row in 0..parts {
                for column in 0..=row {
                    triangles.extend([
                        vertex(point(row, column)),
                        vertex(point(row + 1, column)),
                        vertex(point(row + 1, column + 1)),
                    ]);
                    if column < row {
                        triangles.extend([
                            vertex(point(row, column)),
                            vertex(point(row + 1, column + 1)),
                            vertex(point(row, column + 1)),
                        ]);
                    }
                }
            }
        }
    }
    triangles
}

fn premultiplied(channel: u8, alpha: u8) -> u8 {
    (u16::from(channel) * u16::from(alpha) / 255) as u8
}

fn rectangle(rect: PixelRect, colour: [u8; 3]) -> Vec<Vertex> {
    let (left, top) = (rect.left as f32, rect.top as f32);
    let (right, bottom) = (
        (rect.left + rect.width) as f32,
        (rect.top + rect.height) as f32,
    );
    let corner = |x: f32, y: f32| Vertex {
        position: [x, y],
        depth: 1.0,
        colour,
        alpha: 255,
    };
    vec![
        corner(left, top),
        corner(right, top),
        corner(right, bottom),
        corner(left, top),
        corner(right, bottom),
        corner(left, bottom),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chunks::{self, INNER_UV};
    use crate::fixtures::{highest_piece, started_terrain};
    use crate::look;
    use crate::rim::Side;
    use crate::wind::Wind;
    use atrium_tiles::Place;

    fn page() -> MetreRect {
        MetreRect {
            west: 0.0,
            south: 0.0,
            east: 300.0,
            north: 200.0,
        }
    }

    fn area() -> PixelRect {
        PixelRect {
            left: 440.0,
            top: 0.0,
            width: 1000.0,
            height: 700.0,
        }
    }

    /// The two chunks east of the origin and north of it: 0..256 m across, 0..128 m up.
    static CHUNKS: std::sync::LazyLock<[ShownChunk; 2]> = std::sync::LazyLock::new(|| {
        [Piece::new(0, -1), Piece::new(1, -1)].map(|piece| ShownChunk {
            piece,
            detailed: false,
        })
    });

    fn camera(tilt: f64, turn: f64) -> Camera {
        Camera::centred(page(), area(), (128.0, 64.0), 300.0, tilt, turn)
    }

    fn frame<'a>(
        camera: Option<&'a Camera>,
        flat: &'a [FlatHex],
        spots: &'a [FlatHex],
    ) -> Frame<'a> {
        static NO_TERRAIN: std::sync::LazyLock<Terrain> = std::sync::LazyLock::new(Terrain::new);
        static NO_PROPS: std::sync::LazyLock<Placed> = std::sync::LazyLock::new(Placed::default);
        static NO_CASTERS: std::sync::LazyLock<Arc<[TreeInstance]>> =
            std::sync::LazyLock::new(|| Arc::from([]));
        Frame {
            window_height: 700.0,
            camera,
            chunks: &*CHUNKS,
            terrain: &NO_TERRAIN,
            landmarks: &[],
            casters: &NO_CASTERS,
            props: &NO_PROPS,
            birds: &[],
            birds_casting: &[],
            animals: None,
            walls: &[],
            sight: None,
            ground_sight: None,
            single_piece: None,
            flat_hexes: flat,
            spots,
            palette_size: Some((440.0, 700.0)),
            palette_width: 440.0,
            scale: None,
            layers: None,
            day_panel: None,
            stats: None,
            steps: Steps::ALL_IN_FULL,
            plants: true,
            plants_share: 1.0,
            trees: true,
            timber: true,
            light: None,
            ground_paint: None,
            water: None,
            weather: Weather::default(),
            clouds: CloudWords::default(),
            shower: ShowerWords::default(),
            heaviest_rain: 0.0,
            wet_ground: None,
            passes: None,
            pin: Vec::new(),
            hover: Vec::new(),
            hover_through: Vec::new(),
            path_preview: Vec::new(),
            sky: Vec::new(),
            surroundings: None,
            world_scale: 1.0,
        }
    }

    /// What each thing is.
    #[derive(Debug, PartialEq)]
    enum Thing {
        View,
        Chunk,
        Picture(Slot),
        Flat,
        Wall,
        Overlay,
        Shadows,
        Trees,
        Plants,
        Light,
        Weather,
        Rain,
        Tint,
        Passes,
        WorldScale,
        GroundPaint,
        Water,
        Over,
    }

    fn things(draws: &[Draw]) -> Vec<Thing> {
        draws
            .iter()
            .filter(|draw| !matches!(draw, Draw::GroundOutOfSight(_)))
            .map(|draw| match draw {
                Draw::View(..) => Thing::View,
                Draw::GroundPaint(_) => Thing::GroundPaint,
                Draw::Water { .. } => Thing::Water,
                Draw::Quad { slot, .. } | Draw::Ground { slot, .. } => Thing::Picture(*slot),
                Draw::Mesh { .. } => Thing::Chunk,
                Draw::Triangles(_) => Thing::Flat,
                Draw::Solid(_)
                | Draw::Surroundings(_)
                | Draw::Modelled(..)
                | Draw::Animals(_)
                | Draw::Props { .. } => Thing::Wall,
                Draw::Overlay(_) | Draw::Through(_) => Thing::Overlay,
                Draw::Shadows { .. } | Draw::Casters(_) | Draw::Bars(_) => Thing::Shadows,
                Draw::Trees { .. } => Thing::Trees,
                Draw::Plants { .. } => Thing::Plants,
                Draw::Light(_) => Thing::Light,
                Draw::Weather(..) | Draw::WetGround(_) => Thing::Weather,
                Draw::Rain(_) => Thing::Rain,
                Draw::Tint(_) => Thing::Tint,
                Draw::Passes(_) => Thing::Passes,
                Draw::Over => Thing::Over,
                Draw::WorldScale(_) => Thing::WorldScale,
                Draw::GroundOutOfSight(_) => unreachable!("it draws nothing"),
            })
            .collect()
    }

    #[test]
    fn the_scale_is_drawn_last_and_over_the_finished_frame_once_its_picture_is_there() {
        let camera = camera(50.0, 0.0);
        let stroke = PixelRect {
            left: 1300.0,
            top: 660.0,
            width: 100.0,
            height: 2.0,
        };
        let mut with = frame(Some(&camera), &[], &[]);
        with.scale = Some(ScaleBar {
            picture: None,
            strokes: vec![stroke; 3],
        });
        // no picture yet: the line would lie on nothing
        assert!(!things(&draw_list(&with)).contains(&Thing::Picture(Slot::Scale)));
        with.scale = Some(ScaleBar {
            picture: Some(PixelRect {
                left: 1290.0,
                top: 584.0,
                width: 136.0,
                height: 102.0,
            }),
            strokes: vec![stroke; 3],
        });
        let draws = draw_list(&with);
        let things = things(&draws);
        assert_eq!(
            things[things.len() - 5..],
            [
                Thing::Over,
                Thing::Flat,
                Thing::Picture(Slot::Palette),
                Thing::Picture(Slot::Scale),
                Thing::Flat
            ]
        );
        // the line and its two end marks: three rectangles of two triangles
        let Some(Draw::Triangles(line)) = draws.last() else {
            panic!("the line is last");
        };
        assert_eq!(line.len(), 18);
        assert!(line.iter().all(|vertex| vertex.colour == SCALE_LINE));
    }

    fn hex_at(east: f64, north: f64, colour: [u8; 3], alpha: u8) -> FlatHex {
        let corners = Place::at(east, north).corners();
        FlatHex {
            corners,
            colour,
            alpha,
            cleared: false,
        }
    }

    fn page_corners(camera: &Camera, piece: Piece) -> Vec<Corner> {
        let Some(Draw::Ground { corners, .. }) =
            ground(camera, Slot::SinglePiece, chunks::ground(piece), INNER_UV)
        else {
            panic!("a chunk is in front of the camera");
        };
        corners
    }

    #[test]
    fn the_world_at_fewer_pixels_is_said_before_what_is_over_it_and_the_palette_stays_after() {
        let camera = camera(50.0, 0.0);
        let mut fewer = frame(Some(&camera), &[], &[]);
        assert!(!things(&draw_list(&fewer)).contains(&Thing::WorldScale));
        fewer.world_scale = 0.75;
        let list = things(&draw_list(&fewer));
        let place = |thing: Thing| list.iter().position(|one| *one == thing).unwrap();
        assert!(place(Thing::WorldScale) < place(Thing::Over), "{list:?}");
        assert!(
            place(Thing::Over) < place(Thing::Picture(Slot::Palette)),
            "{list:?}"
        );
        assert_eq!(world_scale_refusal(0.75), None);
        assert!(world_scale_refusal(0.4).is_some() && world_scale_refusal(1.5).is_some());
    }

    #[test]
    fn before_the_first_page_there_is_only_the_palette() {
        let draws = draw_list(&frame(None, &[], &[]));
        assert_eq!(
            things(&draws),
            [Thing::Over, Thing::Flat, Thing::Picture(Slot::Palette)]
        );
    }

    #[test]
    fn a_pass_over_the_frame_is_in_the_list_only_when_one_is_on() {
        let camera = camera(50.0, 0.0);
        let without = draw_list(&frame(Some(&camera), &[], &[]));
        assert!(!without.iter().any(|draw| matches!(draw, Draw::Passes(_))));
        let mut with = frame(Some(&camera), &[], &[]);
        with.passes = crate::passes::plan(
            crate::passes::Passes {
                dof: crate::passes::DepthOfField::Mild,
                occlusion: false,
            },
            DebugView::Off,
            &look::FRAME.defaults(),
            &camera.pass_view(),
            (1440, 900),
            None,
            None,
            [[0.0; 4]; crate::landmarks::LAMP_WORDS * crate::landmarks::MOST_LAMPS],
            CloudWords::default(),
            None,
            (false, false),
            &crate::weather::Weather::default(),
        );
        let draws = draw_list(&with);
        assert!(
            matches!(draws[1], Draw::Passes(_)),
            "right after the camera"
        );
        assert_eq!(&draws[2..], &without[1..], "nothing else changes");
    }

    #[test]
    fn the_clock_and_the_wind_come_right_after_the_camera_and_only_when_the_water_lives() {
        let camera = camera(50.0, 0.0);
        let mut with = frame(Some(&camera), &[], &[]);
        let carried = Carried::since_the_start(Wind::new(8.0, 90.0).unwrap(), None);
        let shelter = Arc::new(Shelter::open());
        with.water = Some(LivingWater {
            seconds: 2.5,
            tide_fall: 0.7,
            carried,
            debug: DebugView::Depth,
            shelter: shelter.clone(),
            tides: CurrentTides::default(),
            days_since_storm: None,
        });
        let draws = draw_list(&with);
        assert_eq!(draws[0], Draw::View(camera, Steps::ALL_IN_FULL));
        assert_eq!(
            draws[2],
            Draw::Water {
                seconds: 2.5,
                tide_fall: 0.7,
                carried,
                debug: DebugView::Depth,
                shelter,
                tides: CurrentTides::default(),
                days_since_storm: None,
            }
        );
        let without = draw_list(&frame(Some(&camera), &[], &[]));
        assert!(!without
            .iter()
            .any(|draw| matches!(draw, Draw::Water { .. })));
        // the rest is the same, so that a key press changes only how the ground is painted
        assert_eq!(&draws[1], &without[1]);
        assert_eq!(&draws[3..], &without[2..]);
    }

    #[test]
    fn a_chunk_out_of_sight_has_no_mesh_drawn() {
        let camera = camera(50.0, 0.0);
        let mut seen = frame(Some(&camera), &[], &[]);
        // the sight is the first chunk's ground alone: 0..128 m east, 0..128 m north
        let sight = Sight::of_rect(chunks::ground(CHUNKS[0].piece));
        seen.ground_sight = Some(&sight);
        let surfaces: Vec<Surface> = draw_list(&seen)
            .iter()
            .filter_map(|draw| match draw {
                Draw::Mesh { surface, .. } => Some(*surface),
                _ => None,
            })
            .collect();
        assert_eq!(surfaces, [Surface::Chunk(CHUNKS[0].piece)]);
    }

    #[test]
    fn a_frame_is_the_camera_then_each_chunks_mesh_then_the_palette() {
        let camera = camera(50.0, 0.0);
        let draws = draw_list(&frame(Some(&camera), &[], &[]));
        assert_eq!(
            things(&draws),
            [
                Thing::View,
                Thing::Weather,
                Thing::Chunk,
                Thing::Chunk,
                Thing::Over,
                Thing::Flat,
                Thing::Picture(Slot::Palette)
            ]
        );
        assert_eq!(draws[0], Draw::View(camera, Steps::ALL_IN_FULL));
        assert_eq!(
            draws[2],
            Draw::Mesh {
                surface: Surface::Chunk(CHUNKS[0].piece),
                stride: 1,
            }
        );
    }

    #[test]
    fn a_page_in_one_piece_lies_where_the_camera_puts_its_ground_corner_by_corner() {
        for (tilt, turn) in [(0.0, 0.0), (50.0, 0.0), (60.0, 40.0)] {
            let camera = camera(tilt, turn);
            let corners = page_corners(&camera, CHUNKS[0].piece);
            assert_eq!(corners.len(), 4);
            // north west, north east, south east, south west of the first chunk
            for (corner, (east, north)) in
                corners
                    .iter()
                    .zip([(0.0, 128.0), (128.0, 128.0), (128.0, 0.0), (0.0, 0.0)])
            {
                let at = camera.project(east, north).unwrap();
                assert_eq!(corner.position, [at.x as f32, at.y as f32], "{tilt} {turn}");
                assert_eq!(corner.depth, at.depth as f32);
            }
        }
    }

    #[test]
    fn at_tilt_0_a_square_is_a_rectangle_the_size_of_its_metres_at_the_scale() {
        let camera = camera(0.0, 0.0);
        let corners = page_corners(&camera, CHUNKS[0].piece);
        let scale = camera.pixels_per_metre() as f32;
        assert!((corners[1].position[0] - corners[0].position[0] - 128.0 * scale).abs() < 0.01);
        assert!((corners[2].position[1] - corners[1].position[1] - 128.0 * scale).abs() < 0.01);
        assert_eq!(corners[0].position[1], corners[1].position[1]);
        assert_eq!(corners[0].position[0], corners[3].position[0]);
        // the ground is all as deep as the camera is high
        assert!(corners
            .iter()
            .all(|corner| corner.depth == corners[0].depth));
    }

    #[test]
    fn a_squares_picture_is_its_inside_the_gutter_left_out() {
        let camera = camera(50.0, 0.0);
        let corners = page_corners(&camera, CHUNKS[0].piece);
        assert_eq!(corners[0].uv, [INNER_UV[0], INNER_UV[1]]);
        assert_eq!(corners[1].uv, [INNER_UV[2], INNER_UV[1]]);
        assert_eq!(corners[2].uv, [INNER_UV[2], INNER_UV[3]]);
        assert_eq!(corners[3].uv, [INNER_UV[0], INNER_UV[3]]);
    }

    /// Two squares that touch on the ground touch on the screen, to the last bit
    /// of the numbers the GPU gets, at any angle and zoom, so no pixel falls between them.
    #[test]
    fn squares_that_share_an_edge_share_it_on_the_screen() {
        let mut camera = camera(50.0, 0.0);
        for (zoom, turn) in [
            (1.0, 0.0),
            (1.37, 20.0),
            (0.61, -50.0),
            (3.3, 33.0),
            (7.77, 90.0),
        ] {
            camera.zoom_by(zoom);
            camera.pan_by_pixels(13.7, -8.3);
            camera.turn_by(turn);
            let west = page_corners(&camera, CHUNKS[0].piece);
            let east = page_corners(&camera, CHUNKS[1].piece);
            // the west chunk's east edge is the east chunk's west edge
            assert_eq!(
                west[1],
                Corner {
                    uv: west[1].uv,
                    ..east[0]
                },
                "zoom {zoom}"
            );
            assert_eq!(
                west[2],
                Corner {
                    uv: west[2].uv,
                    ..east[3]
                },
                "zoom {zoom}"
            );
        }
    }

    #[test]
    fn ground_behind_the_camera_is_cut_off_and_ground_wholly_behind_it_is_not_drawn() {
        let camera = camera(70.0, 0.0);
        // a square that straddles the line below the camera is cut to what is in front of it
        let straddling = ground(
            &camera,
            Slot::SinglePiece,
            MetreRect {
                west: 100.0,
                south: -2000.0,
                east: 230.0,
                north: 120.0,
            },
            [0.0, 0.0, 1.0, 1.0],
        );
        let Some(Draw::Ground { corners, .. }) = straddling else {
            panic!("part of it is in front");
        };
        assert!(corners.len() >= 4);
        assert!(corners.iter().all(|corner| corner.depth > 0.0));
        // and its picture still runs over the ground it has been cut from
        assert!(corners.iter().any(|corner| corner.uv[1] < 1.0));
        let behind = ground(
            &camera,
            Slot::SinglePiece,
            MetreRect {
                west: 100.0,
                south: -5000.0,
                east: 230.0,
                north: -4000.0,
            },
            [0.0, 0.0, 1.0, 1.0],
        );
        assert!(behind.is_none());
    }

    #[test]
    fn the_page_in_one_piece_is_drawn_instead_of_the_chunks_when_asked_for() {
        let camera = camera(0.0, 0.0);
        let mut single = frame(Some(&camera), &[], &[]);
        single.single_piece = Some(page());
        let draws = draw_list(&single);
        assert_eq!(
            things(&draws),
            [
                Thing::View,
                Thing::Weather,
                Thing::Picture(Slot::SinglePiece),
                Thing::Over,
                Thing::Flat,
                Thing::Picture(Slot::Palette)
            ]
        );
    }

    #[test]
    fn the_flat_hexes_and_then_the_spots_are_over_the_chunks_and_under_the_palette() {
        let camera = camera(0.0, 0.0);
        let pending = hex_at(10.0, -10.0, [1, 2, 3], 255);
        let spot = hex_at(40.0, -10.0, [255, 255, 255], 150);
        let frame = frame(
            Some(&camera),
            std::slice::from_ref(&pending),
            std::slice::from_ref(&spot),
        );
        let draws = draw_list(&frame);
        assert_eq!(
            things(&draws),
            [
                Thing::View,
                Thing::Weather,
                Thing::Chunk,
                Thing::Chunk,
                Thing::Overlay,
                Thing::Overlay,
                Thing::Over,
                Thing::Flat,
                Thing::Picture(Slot::Palette)
            ]
        );
        let (Draw::Overlay(first), Draw::Overlay(second)) = (&draws[4], &draws[5]) else {
            panic!("overlays");
        };
        assert_eq!(first[0].colour[3], 255);
        assert_eq!(second[0].colour[3], 150);
        // a see-through colour is multiplied by its alpha: the blending is of those
        assert_eq!(second[0].colour[0], (255u16 * 150 / 255) as u8);
    }

    #[test]
    fn a_chunk_with_detail_is_drawn_from_its_own_picture() {
        let camera = camera(50.0, 0.0);
        let chunks = [
            ShownChunk {
                piece: CHUNKS[0].piece,
                detailed: true,
            },
            CHUNKS[1],
        ];
        let mut detailed = frame(Some(&camera), &[], &[]);
        detailed.chunks = &chunks;
        let draws = draw_list(&detailed);
        let surfaces: Vec<Surface> = draws
            .iter()
            .filter_map(|draw| match draw {
                Draw::Mesh { surface, .. } => Some(*surface),
                _ => None,
            })
            .collect();
        assert_eq!(
            surfaces,
            [
                Surface::Detail(CHUNKS[0].piece),
                Surface::Chunk(CHUNKS[1].piece)
            ]
        );
    }

    #[test]
    #[ignore = "lays a map out with the generator, seconds each: cargo test -p atrium-map -- --ignored"]
    fn a_spot_is_six_triangles_on_the_paper_a_few_centimetres_up_whatever_the_ground() {
        let camera = camera(50.0, 20.0);
        let hex = hex_at(60.0, -60.0, [9, 8, 7], 128);
        // ground that rises under the spot does not lift it
        let terrain = started_terrain();
        let mut frame = frame(Some(&camera), &[], std::slice::from_ref(&hex));
        frame.terrain = terrain;
        let draws = draw_list(&frame);
        let Some(Draw::Overlay(vertices)) =
            draws.iter().find(|draw| matches!(draw, Draw::Overlay(_)))
        else {
            panic!("the spot");
        };
        assert_eq!(vertices.len(), 18);
        assert!(vertices
            .iter()
            .all(|vertex| (f64::from(vertex.position[2]) - OVERLAY_LIFT_METRES).abs() < 1e-6));
        let middle = hex.corners.iter().fold((0.0, 0.0), |sum, corner| {
            (sum.0 + corner.0 / 6.0, sum.1 + corner.1 / 6.0)
        });
        // the first triangle is the middle and the first side
        let first = vertices[0].position;
        assert!((f64::from(first[0]) - middle.0).abs() < 1e-4);
        assert!((f64::from(first[1]) - middle.1).abs() < 1e-4);
        assert_eq!(
            [vertices[1].position[0], vertices[1].position[1]],
            [hex.corners[0].0 as f32, hex.corners[0].1 as f32]
        );
    }

    /// The hexagon of a tile that is not drawn yet lies on the ground where there is
    /// some, a little above it, at every vertex.
    #[test]
    #[ignore = "lays a map out with the generator, seconds each: cargo test -p atrium-map -- --ignored"]
    fn a_pending_hexagon_is_draped_on_the_ground_it_stands_on() {
        let terrain = started_terrain();
        let (piece, (east, north, up)) = highest_piece();
        assert!(up > 3.0, "the start map has a hill: {up}");
        let hex = hex_at(east, north, [200, 0, 0], 255);
        let camera = Camera::centred(page(), area(), (east, north), 100.0, 50.0, 0.0);
        let mut frame = frame(Some(&camera), std::slice::from_ref(&hex), &[]);
        frame.terrain = terrain;
        let draws = draw_list(&frame);
        let Some(Draw::Overlay(vertices)) =
            draws.iter().find(|draw| matches!(draw, Draw::Overlay(_)))
        else {
            panic!("the hexagon");
        };
        assert_eq!(vertices.len(), 6 * DRAPE_PARTS * DRAPE_PARTS * 3);
        let mut lifted = 0;
        for vertex in vertices {
            let ground = terrain
                .height_or_paper(f64::from(vertex.position[0]), f64::from(vertex.position[1]));
            let over = f64::from(vertex.position[2]) - ground;
            assert!(
                (over - OVERLAY_LIFT_METRES).abs() < 1e-4,
                "{over} at {vertex:?} of {piece:?}"
            );
            lifted += usize::from(ground > 1.0);
        }
        assert!(
            lifted > vertices.len() / 2,
            "most of the hexagon is on high ground"
        );
        // and where there is no ground it lies on the paper
        let nowhere = hex_at(-5000.0, 5000.0, [200, 0, 0], 255);
        let mut empty = super::tests::frame(Some(&camera), std::slice::from_ref(&nowhere), &[]);
        empty.terrain = terrain;
        let draws = draw_list(&empty);
        let Some(Draw::Overlay(vertices)) =
            draws.iter().find(|draw| matches!(draw, Draw::Overlay(_)))
        else {
            panic!("the hexagon");
        };
        assert!(vertices
            .iter()
            .all(|vertex| (f64::from(vertex.position[2]) - OVERLAY_LIFT_METRES).abs() < 1e-6));
    }

    #[test]
    #[ignore = "lays a map out with the generator, seconds each: cargo test -p atrium-map -- --ignored"]
    fn walls_stand_after_the_chunks_and_before_the_overlays() {
        let terrain = started_terrain();
        let (_, (east, north, _)) = highest_piece();
        let camera = Camera::centred(page(), area(), (east, north), 100.0, 50.0, 0.0);
        let side = Side {
            kind: atrium_tiles::TileKind::Pasture,
            from: (east - 5.0, north),
            to: (east + 5.0, north),
        };
        let spot = hex_at(40.0, -10.0, [255, 255, 255], 150);
        let walls = crate::walls::triangles(&[side], terrain);
        let mut with_wall = frame(Some(&camera), &[], std::slice::from_ref(&spot));
        with_wall.terrain = terrain;
        with_wall.walls = &walls;
        let draws = things(&draw_list(&with_wall));
        let wall = draws
            .iter()
            .position(|thing| *thing == Thing::Wall)
            .unwrap();
        let overlay = draws
            .iter()
            .position(|thing| *thing == Thing::Overlay)
            .unwrap();
        let last_chunk = draws
            .iter()
            .rposition(|thing| *thing == Thing::Chunk)
            .unwrap();
        assert!(last_chunk < wall && wall < overlay);
    }

    /// Shown chunks of the start map, each as the screen lists them.
    fn started_chunks() -> Vec<ShownChunk> {
        crate::fixtures::started_pieces()
            .fingerprints()
            .map(|(piece, _)| ShownChunk {
                piece,
                detailed: false,
            })
            .collect()
    }

    fn started_page() -> MetreRect {
        let pieces: Vec<Piece> = started_chunks().iter().map(|chunk| chunk.piece).collect();
        let reach = |value: fn(MetreRect) -> f64, best: fn(f64, f64) -> f64, start: f64| {
            pieces
                .iter()
                .map(|piece| value(chunks::ground(*piece)))
                .fold(start, best)
        };
        MetreRect {
            west: reach(|ground| ground.west, f64::min, f64::MAX),
            south: reach(|ground| ground.south, f64::min, f64::MAX),
            east: reach(|ground| ground.east, f64::max, f64::MIN),
            north: reach(|ground| ground.north, f64::max, f64::MIN),
        }
    }

    #[test]
    fn the_sun_s_light_is_said_before_the_world_and_its_tint_lies_under_the_palette() {
        let camera = camera(50.0, 0.0);
        let mut lit = frame(Some(&camera), &[], &[]);
        assert!(
            !things(&draw_list(&lit)).contains(&Thing::Light),
            "the drawing's own light"
        );
        lit.light = Some(Light::at(19.0));
        let draws = draw_list(&lit);
        let list = things(&draws);
        let place = |thing: Thing| list.iter().position(|one| *one == thing).unwrap();
        assert_eq!(place(Thing::Light), 1, "{list:?}");
        assert!(place(Thing::Tint) < place(Thing::Flat), "{list:?}");
        assert!(place(Thing::Tint) < place(Thing::Picture(Slot::Palette)));
        // the tint is the light's, as bytes
        let tint = Light::at(19.0)
            .tint
            .map(|share| (share * 255.0).round() as u8);
        assert!(draws.contains(&Draw::Tint(tint)));
        // and nothing is tinted before there is a world to tint
        let mut empty = frame(None, &[], &[]);
        empty.light = Some(Light::at(19.0));
        assert!(!things(&draw_list(&empty)).contains(&Thing::Tint));
    }

    /// The pieces whose shadows and whose trees `draw_list` draws for `camera` in `light`.
    fn shadows_and_trees(camera: &Camera, light: Option<Light>) -> (Vec<Piece>, Vec<Piece>) {
        let chunks = started_chunks();
        let sight = camera.sight();
        let mut with_sight = frame(Some(camera), &[], &[]);
        with_sight.chunks = &chunks;
        with_sight.terrain = started_terrain();
        with_sight.sight = Some(&sight);
        with_sight.light = light;
        let (mut shadows, mut trees) = (Vec::new(), Vec::new());
        for draw in draw_list(&with_sight) {
            match draw {
                Draw::Shadows { piece, .. } => shadows.push(piece),
                Draw::Trees { piece, .. } => trees.push(piece),
                _ => {}
            }
        }
        (shadows, trees)
    }

    #[test]
    #[ignore = "lays a map out with the generator, seconds each: cargo test -p atrium-map -- --ignored"]
    fn a_tree_out_of_sight_casts_its_shadow_into_it_from_the_sun_s_side_and_by_night_none_does() {
        let target = (400.0, -300.0);
        let camera = Camera::centred(started_page(), area(), target, 150.0, 0.0, 0.0);
        let (drawn, trees) = shadows_and_trees(&camera, None);
        assert!(!trees.is_empty());
        assert_eq!(
            drawn, trees,
            "by the drawing's light, the shadows of the trees in sight"
        );
        let evening = Light::at(19.0);
        let (cast, evening_trees) = shadows_and_trees(&camera, Some(evening));
        assert_eq!(
            evening_trees, trees,
            "the sun does not change which trees are drawn"
        );
        let beyond: Vec<Piece> = cast
            .iter()
            .copied()
            .filter(|piece| !trees.contains(piece))
            .collect();
        assert!(
            !beyond.is_empty(),
            "the low sun's long shadows reach in from chunks out of sight"
        );
        let [east, north, _] = evening.towards.unwrap().map(f64::from);
        for piece in beyond {
            let ground = chunks::ground(piece);
            let middle = (
                (ground.west + ground.east) / 2.0 - target.0,
                (ground.south + ground.north) / 2.0 - target.1,
            );
            assert!(
                middle.0 * east + middle.1 * north > 0.0,
                "{piece:?} lies towards the sun"
            );
        }
        let (by_night, night_trees) = shadows_and_trees(&camera, Some(Light::at(0.0)));
        assert!(by_night.is_empty());
        assert_eq!(night_trees, trees);
    }

    /// How many of the start map's trees that stand on `hex` are drawn, and how many cast a shadow, in a frame
    /// that has `hex` as a tile not shown yet, seen from above it by `light`.
    fn trees_on(hex: FlatHex, light: Option<Light>) -> (usize, usize) {
        let chunks = started_chunks();
        let middle = (
            hex.corners.iter().map(|corner| corner.0).sum::<f64>() / 6.0,
            hex.corners.iter().map(|corner| corner.1).sum::<f64>() / 6.0,
        );
        let camera = Camera::centred(started_page(), area(), middle, 200.0, 0.0, 0.0);
        let sight = camera.sight();
        let flat = [hex];
        let mut with_sight = frame(Some(&camera), &flat, &[]);
        with_sight.chunks = &chunks;
        with_sight.terrain = started_terrain();
        with_sight.sight = Some(&sight);
        with_sight.light = light;
        let on_it = |piece: Piece, trees: &[u32]| {
            let standing = started_terrain()
                .standing(piece)
                .expect("a chunk with trees");
            trees
                .iter()
                .filter(|tree| {
                    let [east, north, _] = standing[**tree as usize].foot;
                    hex.holds(east, north)
                })
                .count()
        };
        let (mut drawn, mut casting) = (0, 0);
        for draw in draw_list(&with_sight) {
            match draw {
                Draw::Trees { piece, order, .. } => drawn += on_it(piece, &order),
                Draw::Shadows {
                    piece,
                    cast: Cast::Trees(order),
                } => casting += on_it(piece, &order),
                _ => {}
            }
        }
        (drawn, casting)
    }

    #[test]
    #[ignore = "lays a map out with the generator, seconds each: cargo test -p atrium-map -- --ignored"]
    fn the_trees_on_a_tile_that_is_of_another_kind_now_are_not_drawn_and_cast_no_shadow() {
        let foot = started_chunks()
            .iter()
            .find_map(|chunk| started_terrain().standing(chunk.piece)?.first())
            .expect("the start map has trees")
            .foot;
        let tile = |cleared: bool| FlatHex {
            cleared,
            ..hex_at(foot[0], foot[1], [0, 0, 0], 255)
        };
        let noon = Some(Light::at(12.0));
        // a tile that is only waiting for its blueprint (raised, say) keeps its trees
        for light in [None, noon] {
            assert!(trees_on(tile(false), light).0 > 0, "{light:?}");
            assert_eq!(trees_on(tile(true), light), (0, 0), "{light:?}");
        }
        assert!(trees_on(tile(false), noon).1 > 0, "its trees cast at noon");
    }

    #[test]
    fn a_hexagon_holds_the_points_on_it_whichever_way_round_its_corners_are() {
        let hex = hex_at(100.0, -100.0, [0, 0, 0], 255);
        let middle = Place::at(100.0, -100.0).centre();
        let mut turned = hex;
        turned.corners.reverse();
        for hex in [hex, turned] {
            assert!(hex.holds(middle.0, middle.1));
            for corner in hex.corners {
                // a little inside each corner, and as far outside it
                let towards = |share: f64| {
                    (
                        middle.0 + (corner.0 - middle.0) * share,
                        middle.1 + (corner.1 - middle.1) * share,
                    )
                };
                let (inside, outside) = (towards(0.99), towards(1.01));
                assert!(hex.holds(inside.0, inside.1));
                assert!(!hex.holds(outside.0, outside.1));
            }
        }
    }

    /// The pieces whose trees `draw_list` draws for `camera`, which knows `relief` of the ground.
    fn pieces_with_trees_drawn(camera: &Camera) -> Vec<Piece> {
        let chunks = started_chunks();
        let sight = camera.sight();
        let mut with_sight = frame(Some(camera), &[], &[]);
        with_sight.chunks = &chunks;
        with_sight.terrain = started_terrain();
        with_sight.sight = Some(&sight);
        draw_list(&with_sight)
            .into_iter()
            .filter_map(|draw| match draw {
                Draw::Trees { piece, .. } => Some(piece),
                _ => None,
            })
            .collect()
    }

    /// What `draw_list` draws of the start map's trees for `camera` with `steps`, counted.
    fn trees_counted(camera: &Camera, steps: Steps) -> crate::tree_forms::Counted {
        let chunks = started_chunks();
        let sight = camera.sight();
        let mut with_sight = frame(Some(camera), &[], &[]);
        with_sight.chunks = &chunks;
        with_sight.terrain = started_terrain();
        with_sight.sight = Some(&sight);
        with_sight.steps = steps;
        let mut counted = crate::tree_forms::Counted::default();
        for draw in draw_list(&with_sight) {
            if let Draw::Trees { drawn, .. } = draw {
                counted.add(&drawn);
            }
        }
        counted
    }

    #[test]
    #[ignore = "lays a map out with the generator, seconds each: cargo test -p atrium-map -- --ignored"]
    fn trees_are_drawn_in_full_from_near_and_simpler_or_not_at_all_from_afar() {
        let at = |metres_across: f64| {
            Camera::centred(
                started_page(),
                area(),
                (400.0, -300.0),
                metres_across,
                0.0,
                0.0,
            )
        };
        // 1000 pixels over 100 m: a crown of four metres is 40 pixels
        let near = trees_counted(&at(100.0), Steps::USUAL);
        assert!(near.full > near.far, "{near:?}");
        // the same trees, every one in full; under 128 pixels each has the fewer leaves at low quality
        assert_eq!(near.few_leaves, near.full, "{near:?}");
        assert_eq!(
            crate::tree_forms::Counted {
                few_leaves: 0,
                ..near
            },
            trees_counted(&at(100.0), Steps::ALL_IN_FULL)
        );
        // over 1000 m it is 4 pixels: drawn far, and still every tree in sight
        let far = trees_counted(&at(1000.0), Steps::USUAL);
        let far_in_full = trees_counted(&at(1000.0), Steps::ALL_IN_FULL);
        assert!(far.full == 0 && far.far > 0, "{far:?}");
        assert_eq!(
            far.shadows, far_in_full.shadows,
            "none is under a pixel yet"
        );
        assert!(far.triangles * 3 < far_in_full.triangles, "{far:?}");
        // a tenth of that again and a crown is under half a pixel: nothing of a tree is drawn
        let step = Steps {
            thing: 12.0,
            ..Steps::USUAL
        };
        let none = trees_counted(&at(1000.0), step);
        assert_eq!(none.shadows + none.far + none.trunks, 0, "{none:?}");
    }

    /// A tree whose crown shows on the screen is drawn, whichever chunk it is on and
    /// however low the camera: the worst case is a tall tree on a chunk whose ground is
    /// out of sight, because the camera is low and the tree stands over its edge.
    #[test]
    #[ignore = "lays a map out with the generator, seconds each: cargo test -p atrium-map -- --ignored"]
    fn every_tree_whose_crown_is_on_the_screen_is_drawn() {
        let terrain = started_terrain();
        let pieces = crate::fixtures::started_pieces();
        let page = started_page();
        let (mut shown, mut missed_by_a_ground_only_sight) = (0, 0);
        let views = [60.0_f64, 100.0, 200.0]
            .into_iter()
            .flat_map(|metres_across| {
                [66.0_f64, 70.0].into_iter().flat_map(move |tilt| {
                    (0..12).map(move |step| (metres_across, tilt, f64::from(step) * 30.0))
                })
            });
        for (metres_across, tilt, turn) in views {
            let targets = (0..4).flat_map(|east| {
                (0..4).map(move |north| {
                    (
                        50.0 + f64::from(east) * 90.0,
                        -40.0 - f64::from(north) * 70.0,
                    )
                })
            });
            for target in targets {
                let camera = Camera::centred(page, area(), target, metres_across, tilt, turn)
                    .with_relief(terrain.tallest());
                let ground_only = Camera::centred(page, area(), target, metres_across, tilt, turn)
                    .with_relief(terrain.highest());
                let drawn = pieces_with_trees_drawn(&camera);
                let drawn_flat = pieces_with_trees_drawn(&ground_only);
                for (piece, _) in pieces.fingerprints() {
                    for tree in pieces.trees(piece) {
                        let ground = terrain.height_or_paper(tree.east(), tree.north());
                        // the middle of the crown and the points of it a radius off
                        let middle = ground + tree.crown_middle();
                        let points = [
                            (tree.east(), tree.north(), ground + tree.height()),
                            (tree.east(), tree.north(), middle),
                            (tree.east() + tree.radius(), tree.north(), middle),
                            (tree.east() - tree.radius(), tree.north(), middle),
                            (tree.east(), tree.north() + tree.radius(), middle),
                            (tree.east(), tree.north() - tree.radius(), middle),
                        ];
                        let on_screen = points.iter().any(|(east, north, up)| {
                            let at = camera.project_at(*east, *north, *up);
                            at.depth > crate::camera::NEAR_METRES
                                && at.x > area().left
                                && at.x < area().left + area().width
                                && at.y > area().top
                                && at.y < area().top + area().height
                        });
                        if on_screen {
                            shown += 1;
                            assert!(
                                drawn.contains(&piece),
                                "a crown on the screen is on {piece:?}, whose trees are not drawn: tilt {tilt}, turn {turn}, {metres_across} m, at {target:?}"
                            );
                            missed_by_a_ground_only_sight +=
                                usize::from(!drawn_flat.contains(&piece));
                        }
                    }
                }
            }
        }
        assert!(shown > 100_000, "{shown} trees seen");
        // the control: the sight the camera had before trees (the ground's relief alone) misses some
        assert!(
            missed_by_a_ground_only_sight > 0,
            "the tops of the trees matter in these views: a camera that knows only the ground misses some"
        );
    }

    #[test]
    #[ignore = "lays a map out with the generator, seconds each: cargo test -p atrium-map -- --ignored"]
    fn trees_are_drawn_before_the_ground_and_their_shadows_after_all_of_it() {
        let terrain = started_terrain();
        let (_, (east, north, _)) = highest_piece();
        let camera = Camera::centred(started_page(), area(), (east, north), 150.0, 60.0, 0.0)
            .with_relief(terrain.tallest());
        let chunks = started_chunks();
        let sight = camera.sight();
        let mut standing = frame(Some(&camera), &[], &[]);
        standing.chunks = &chunks;
        standing.terrain = terrain;
        standing.sight = Some(&sight);
        let draws = draw_list(&standing);
        let list = things(&draws);
        let first = |wanted: Thing| list.iter().position(|thing| *thing == wanted).unwrap();
        let last = |wanted: Thing| list.iter().rposition(|thing| *thing == wanted).unwrap();
        // solid, they leave in the depth what they hide, and the ground behind them is never shaded
        assert!(last(Thing::Trees) < first(Thing::Chunk), "{list:?}");
        // the shadows are see-through and lie on every chunk's ground
        assert!(last(Thing::Chunk) < first(Thing::Shadows), "{list:?}");
        // a shadow for each chunk that draws trees; a chunk may draw a second list, of trunks alone
        let pieces = |trees: bool| {
            draws
                .iter()
                .filter_map(|draw| match draw {
                    Draw::Trees { piece, .. } if trees => Some(*piece),
                    Draw::Shadows { piece, .. } if !trees => Some(*piece),
                    _ => None,
                })
                .collect::<std::collections::BTreeSet<_>>()
        };
        assert_eq!(pieces(true), pieces(false));
    }

    #[test]
    #[ignore = "lays a map out with the generator, seconds each: cargo test -p atrium-map -- --ignored"]
    fn without_a_sight_every_chunk_with_trees_draws_them_and_one_without_trees_does_not() {
        let terrain = started_terrain();
        let chunks = started_chunks();
        let mut all = frame(None, &[], &[]);
        all.chunks = &chunks;
        all.terrain = terrain;
        assert!(
            draw_list(&all)
                .iter()
                .all(|draw| !matches!(draw, Draw::Trees { .. })),
            "no camera, no world"
        );
        let camera = Camera::centred(started_page(), area(), (200.0, -150.0), 300.0, 50.0, 0.0);
        let mut with_camera = frame(Some(&camera), &[], &[]);
        with_camera.chunks = &chunks;
        with_camera.terrain = terrain;
        let drawn: Vec<Piece> = draw_list(&with_camera)
            .into_iter()
            .filter_map(|draw| match draw {
                Draw::Trees { piece, .. } => Some(piece),
                _ => None,
            })
            .collect();
        let pieces = crate::fixtures::started_pieces();
        let with_trees = pieces
            .fingerprints()
            .filter(|(piece, _)| !pieces.trees(*piece).is_empty())
            .count();
        assert_eq!(drawn.len(), with_trees);
        assert!(with_trees < chunks.len(), "some chunk has no trees");
    }
}
