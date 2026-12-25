//! What stands on the map drawn from a model of its own (`Pieces::landmarks`): the beach posts and the
//! lighthouse, Pascal's models made light in Blender (`scripts/optimize-model.py`), each drawn with its
//! own picture. A landmark is lit as the map lights a thing that stands: the side towards the drawing's
//! light a little whiter and the side away from it darker, with the trees' tones (`trees.rs`). Its foot
//! is on the drawn ground, or on the generator's bed where it says one (`Landmark::bed`: a groyne's poles in
//! the sea). Each kind's model and size are in a file of its own; this one places them.
//! Pure: the triangles are a function of where the landmarks are, of the ground and of the models.

mod beach_post;
mod chalk_blocks;
mod chalk_singles;
mod groyne_poles;
mod groyne_stones;
mod lamp;
mod lighthouse;
mod offshore_lighthouse;
mod round_bale;
mod slate_boulders;

use std::sync::{Arc, OnceLock};

use atrium_tiles::{LandmarkKind, Piece, Pieces};

use crate::model::{Model, ModelledVertex};
use crate::plants::PlantField;
use crate::terrain::Terrain;
use crate::trees;

pub use lamp::{
    intensity as lamp_intensity, told as lamps_told, Lamp, Told as LampsTold, MOST as MOST_LAMPS,
    SECTORS as LAMP_SECTORS, WORDS as LAMP_WORDS,
};

/// How a kind of landmark is made: its model, how high it stands over its foot, how wide it is (`None`:
/// as wide as its model is for that height), how far it goes into the ground, in metres, and what its foot
/// stands on.
pub struct Form {
    pub model: &'static [u8],
    pub height: f64,
    pub width: Option<f64>,
    pub sunk: f64,
    pub stands: Stands,
    /// Whether it lies on a patch of its own shade (`shade_under`): a thing low on the ground that the plants
    /// round it would otherwise show standing on nothing.
    pub shaded: bool,
    /// What shape casts its shadow by the sun (`casters_on`).
    pub casts: Casts,
}

/// The shape a landmark's shadow by the sun is cast by, in the trees' shadow pass (`passes.wgsl`, `fs_shadow`),
/// as a crown and a trunk are: the pass tests a way to the sun against an ellipsoid and an upright cylinder, so a
/// landmark is given as one of those, of its model's size.
pub enum Casts {
    /// An upright cylinder as high as it stands and as wide as its model is round its middle half of its height,
    /// with its top rounded: a post, a lighthouse's tower.
    Upright,
    /// An ellipsoid as high and, on average, as wide as it: a round bale lying on the field.
    Lying,
    /// Each piece of its model, a set of triangles joined to each other and to no others, as an upright cylinder as
    /// high as the piece stands over the ground under it and as wide as it is round its middle half: a groyne's
    /// stretch of poles, each pole a piece (`poles`).
    EachPiece,
    /// None of its own.
    Nothing,
}

/// What a landmark's foot stands on.
pub enum Stands {
    /// The lowest of the drawn ground under its rim.
    OnTheGround,
    /// The foot of the mound of the sea's bed the generator raised under it (`LandmarkKind::mound`),
    /// whatever the drawn ground: the offshore lighthouse at low water, in its heap of stones.
    OnItsMound,
    /// Each point of it on the ground under that point, so a long thing follows the ground's fall along it: a
    /// stretch of a groyne's poles going down with the bed.
    AlongTheGround,
}

/// The form of a kind of landmark.
fn form(kind: LandmarkKind) -> &'static Form {
    match kind {
        LandmarkKind::BeachPost => &beach_post::FORM,
        LandmarkKind::Lighthouse => &lighthouse::FORM,
        LandmarkKind::OffshoreLighthouse => &offshore_lighthouse::FORM,
        LandmarkKind::RoundBale => &round_bale::FORM,
        LandmarkKind::GroynePoles => &groyne_poles::FORM,
        LandmarkKind::GroyneStones => &groyne_stones::FORM,
        LandmarkKind::ChalkBlocks => &chalk_blocks::FORM,
        LandmarkKind::ChalkSingles => &chalk_singles::FORM,
        LandmarkKind::SlateBoulders => &slate_boulders::FORM,
    }
}

/// How high a kind of landmark stands over its foot, in metres.
pub fn height(kind: LandmarkKind) -> f64 {
    form(kind).height
}

/// The model of a kind of landmark, read once.
pub fn model(kind: LandmarkKind) -> &'static Model {
    static READ: [OnceLock<Model>; LandmarkKind::ALL.len()] =
        [const { OnceLock::new() }; LandmarkKind::ALL.len()];
    READ[kind as usize].get_or_init(|| {
        let mut model = Model::read(form(kind).model).unwrap_or_else(|why| {
            panic!(
                "the {} model in the program does not read: {why}",
                kind.name()
            )
        });
        if kind == LandmarkKind::RoundBale {
            round_bale::gild(&mut model.colour);
        }
        model
    })
}

/// Every landmark on the held chunks, placed: by kind, the triangles of all of that kind. Shared, as it is made
/// again only when a chunk comes or goes (`Screen`) and the renderer keeps its buffer while it is the same.
pub type Placed = Arc<[(LandmarkKind, Arc<[ModelledVertex]>)]>;

/// `triangles`, shared.
pub fn placed_on(terrain: &Terrain) -> Placed {
    triangles(terrain)
        .into_iter()
        .map(|(kind, triangles)| (kind, Arc::from(triangles)))
        .collect()
}

/// The triangles of every landmark on `terrain`'s held chunks, by kind, kinds with none left out.
pub fn triangles(terrain: &Terrain) -> Vec<(LandmarkKind, Vec<ModelledVertex>)> {
    let mut by_kind: Vec<(LandmarkKind, Vec<ModelledVertex>)> = Vec::new();
    for landmark in terrain.landmarks() {
        let kind = landmark.kind();
        let index = match by_kind.iter().position(|(held, _)| *held == kind) {
            Some(index) => index,
            None => {
                by_kind.push((kind, Vec::new()));
                by_kind.len() - 1
            }
        };
        placed(
            kind,
            landmark.east(),
            landmark.north(),
            landmark.turn(),
            ground_under(&landmark, terrain),
            &mut by_kind[index].1,
        );
    }
    by_kind.sort_by_key(|(kind, _)| *kind);
    by_kind
}

/// What casts the sun's shadow of each landmark on `terrain`'s held chunks that casts one (`Casts`), as the trees'
/// shadow pass is given a tree: no colours, as the pass only reads the shape.
pub fn casters_on(terrain: &Terrain) -> Vec<trees::TreeInstance> {
    let mut casters = Vec::new();
    for landmark in terrain.landmarks() {
        let kind = landmark.kind();
        let form = form(kind);
        let ground = ground_under(&landmark, terrain);
        let (east, north) = (landmark.east(), landmark.north());
        let height = form.height;
        match form.casts {
            Casts::Nothing => {}
            Casts::Upright => casters.push(upright(
                [east, north, foot(kind, east, north, &ground)],
                upright_radius(kind),
                height,
            )),
            Casts::Lying => {
                let half = (height / 2.0) as f32;
                casters.push(trees::TreeInstance {
                    radius: lying_radius(kind) as f32,
                    crown_middle: half,
                    crown_half_height: half,
                    trunk_radius: 0.0,
                    trunk_height: 0.0,
                    ..upright([east, north, foot(kind, east, north, &ground)], 0.0, 0.0)
                });
            }
            Casts::EachPiece => {
                let (model, form) = (model(kind), form);
                let (least, most) = model.bounds();
                let middle = |axis: usize| f64::from(least[axis] + most[axis]) / 2.0;
                let across = f64::from((most[0] - least[0]).max(most[2] - least[2]));
                let tall = (form.height + form.sunk) / f64::from(most[1] - least[1]);
                let wide = form.width.map_or(tall, |width| width / across);
                let (sin, cos) = landmark.turn().sin_cos();
                for piece in pieces(kind) {
                    let (x, z) = (piece.centre[0] - middle(0), -(piece.centre[1] - middle(2)));
                    let at = [
                        east + (x * cos - z * sin) * wide,
                        north + (x * sin + z * cos) * wide,
                    ];
                    let under = ground(at[0], at[1]);
                    // the piece stands from the ground to its top, which is the sunk foot's level plus its own height
                    let top = under - form.sunk + (piece.top - f64::from(least[1])) * tall;
                    if top > under {
                        casters.push(upright(
                            [at[0], at[1], under],
                            piece.radius * wide,
                            top - under,
                        ));
                    }
                }
            }
        }
    }
    casters
}

/// The ground a landmark stands on: the generator's bed where it says one (`Landmark::bed`: a groyne's poles in the
/// sea), wherever the drawn ground is, and the drawn ground elsewhere.
fn ground_under<'a>(
    landmark: &'a atrium_tiles::Landmark,
    terrain: &'a Terrain,
) -> impl Fn(f64, f64) -> f64 + 'a {
    let (sin, cos) = landmark.turn().sin_cos();
    move |east, north| match landmark.bed() {
        Some(bed) => bed.at((east - landmark.east()) * cos + (north - landmark.north()) * sin),
        None => terrain.height_or_paper(east, north),
    }
}

/// An upright cylinder standing on `foot` (east, north, up), `radius` wide and `height` high with its top rounded,
/// as the trees' shadow pass is given a trunk and crown: no colours, as the pass only reads the shape.
fn upright(foot: [f64; 3], radius: f64, height: f64) -> trees::TreeInstance {
    let (radius, height) = (radius as f32, height as f32);
    trees::TreeInstance {
        foot: foot.map(|part| part as f32),
        radius,
        crown_middle: height - radius,
        crown_half_height: radius,
        trunk_radius: radius,
        trunk_height: height - radius,
        trunk_sink: 0.0,
        crown_colour: [0; 4],
        outline_colour: [0; 4],
        trunk_colour: [0; 4],
        // no tree: it casts and does not sway
        growth: -1.0,
    }
}

/// A piece of a model (`Casts::EachPiece`), in the model's own units and axes: the middle of its points across
/// (x and z), how far they reach from it round the middle half of its height (the middle of their reaches), and
/// its highest point (y).
#[derive(Debug, Clone, Copy)]
struct ModelPiece {
    centre: [f64; 2],
    radius: f64,
    top: f64,
}

/// The pieces of `kind`'s model, found once: the sets of its points joined by its triangles.
fn pieces(kind: LandmarkKind) -> &'static [ModelPiece] {
    static FOUND: [OnceLock<Vec<ModelPiece>>; LandmarkKind::ALL.len()] =
        [const { OnceLock::new() }; LandmarkKind::ALL.len()];
    FOUND[kind as usize].get_or_init(|| pieces_of(model(kind)))
}

/// The pieces of `model`: its points joined by its triangles and to the points at the same place (a model's points
/// are split where its picture or its normals are, so a pole came out as twelve pieces), less a flat piece (a
/// tenth of the model's height or less: a pole's cap under its foot, in the sand), each set with the middle of its points across, how far
/// they reach round its middle half of its height and its top.
fn pieces_of(model: &Model) -> Vec<ModelPiece> {
    let mut parent: Vec<usize> = (0..model.points.len()).collect();
    fn root(parent: &mut [usize], mut index: usize) -> usize {
        while parent[index] != index {
            parent[index] = parent[parent[index]];
            index = parent[index];
        }
        index
    }
    let mut at_place: std::collections::HashMap<[i64; 3], usize> = Default::default();
    for (index, point) in model.points.iter().enumerate() {
        let place = point
            .position
            .map(|part| (f64::from(part) * 1e4).round() as i64);
        let first = *at_place.entry(place).or_insert(index);
        let (first, other) = (root(&mut parent, first), root(&mut parent, index));
        parent[other] = first;
    }
    for triangle in &model.triangles {
        let first = root(&mut parent, triangle[0] as usize);
        for &corner in &triangle[1..] {
            let other = root(&mut parent, corner as usize);
            parent[other] = first;
        }
    }
    let mut sets: std::collections::BTreeMap<usize, Vec<[f32; 3]>> = Default::default();
    for index in 0..model.points.len() {
        let set = root(&mut parent, index);
        sets.entry(set)
            .or_default()
            .push(model.points[index].position);
    }
    let (least, most) = model.bounds();
    let flat = 0.1 * (most[1] - least[1]);
    sets.into_values()
        .filter(|points| {
            let heights = points.iter().map(|point| point[1]);
            heights.clone().fold(f32::MIN, f32::max) - heights.fold(f32::MAX, f32::min) > flat
        })
        .map(|points| {
            let count = points.len() as f64;
            let centre = [0, 2].map(|axis| {
                points
                    .iter()
                    .map(|point| f64::from(point[axis]))
                    .sum::<f64>()
                    / count
            });
            let low = points.iter().map(|point| point[1]).fold(f32::MAX, f32::min);
            let top = points.iter().map(|point| point[1]).fold(f32::MIN, f32::max);
            let (from, to) = (low + 0.25 * (top - low), low + 0.75 * (top - low));
            let mut reaches: Vec<f64> = points
                .iter()
                .filter(|point| (from..=to).contains(&point[1]))
                .map(|point| {
                    (f64::from(point[0]) - centre[0]).hypot(f64::from(point[2]) - centre[1])
                })
                .collect();
            reaches.sort_by(f64::total_cmp);
            ModelPiece {
                centre,
                radius: reaches.get(reaches.len() / 2).copied().unwrap_or(0.0),
                top: f64::from(top),
            }
        })
        .collect()
}

/// How far a landmark's model reaches from its upright axis round the middle half of its height, as it stands: the
/// middle of how far its points there reach, so a gallery, a lantern or a door's step does not make its tower wider.
fn upright_radius(kind: LandmarkKind) -> f64 {
    let (model, form) = (model(kind), form(kind));
    let (least, most) = model.bounds();
    let tall = (form.height + form.sunk) / f64::from(most[1] - least[1]);
    let across = f64::from((most[0] - least[0]).max(most[2] - least[2]));
    let wide = form.width.map_or(tall, |width| width / across);
    let (centre_x, centre_z) = ((least[0] + most[0]) / 2.0, (least[2] + most[2]) / 2.0);
    let (low, high) = (
        least[1] + 0.25 * (most[1] - least[1]),
        least[1] + 0.75 * (most[1] - least[1]),
    );
    let mut reaches: Vec<f32> = model
        .points
        .iter()
        .filter(|point| (low..=high).contains(&point.position[1]))
        .map(|point| (point.position[0] - centre_x).hypot(point.position[2] - centre_z))
        .collect();
    if reaches.is_empty() {
        return rim(kind);
    }
    reaches.sort_by(f32::total_cmp);
    f64::from(reaches[reaches.len() / 2]) * wide
}

/// How far a lying landmark reaches from its middle across, on average over its two ways across, as it stands.
fn lying_radius(kind: LandmarkKind) -> f64 {
    let (model, form) = (model(kind), form(kind));
    let (least, most) = model.bounds();
    let tall = (form.height + form.sunk) / f64::from(most[1] - least[1]);
    let across = f64::from((most[0] - least[0]).max(most[2] - least[2]));
    let wide = form.width.map_or(tall, |width| width / across);
    f64::from((most[0] - least[0]) + (most[2] - least[2])) / 4.0 * wide
}

/// The lamps of the lighthouses on `terrain`'s held chunks: each in the middle of its lantern over the tower's
/// foot as it is placed (`placed`).
pub fn lamps_on(terrain: &Terrain) -> Vec<Lamp> {
    terrain
        .landmarks()
        .filter_map(|landmark| {
            let beacon = lamp::beacon(landmark.kind())?;
            let foot = foot(
                landmark.kind(),
                landmark.east(),
                landmark.north(),
                |east, north| terrain.height_or_paper(east, north),
            );
            Some(Lamp {
                at: [
                    landmark.east(),
                    landmark.north(),
                    foot + beacon.lamp_at * form(landmark.kind()).height,
                ],
                turn: landmark.turn(),
                beacon,
            })
        })
        .collect()
}

/// The colour of the concrete footing round a lighthouse's foot (`lighthouse::FOOTING`): a weathered light
/// grey, by eye.
pub const FOOTING_COLOUR: [u8; 3] = [0xb4, 0xb0, 0xa6];

/// The ground round a lighthouse's foot on a piece, a sample a metre row by row from the north side, as a
/// field's: its concrete footing (`lighthouse::FOOTING`), and its dune grown over with grass round that
/// (`lighthouse::GRASS`).
pub struct DuneGrass {
    /// How much of the ground at each sample is grown over: the drawn ground is greened by as much.
    pub share: Vec<f32>,
    /// Whether each sample grows tufts of grass.
    pub tufts: Vec<bool>,
    /// How much of the ground at each sample is the footing's concrete.
    pub footing: Vec<f32>,
}

/// How far a landmark's model reaches from its middle, in metres, as it stands (`placed`).
fn rim(kind: LandmarkKind) -> f64 {
    let (model, form) = (model(kind), form(kind));
    let (least, most) = model.bounds();
    let across = f64::from((most[0] - least[0]).max(most[2] - least[2]));
    let tall = (form.height + form.sunk) / f64::from(most[1] - least[1]);
    let wide = form.width.map_or(tall, |width| width / across);
    across * wide / 2.0
}

/// The grass round the lighthouses of `piece` and of the pieces round it, so it goes on over a piece's side.
pub fn grass_round_the_lighthouse(pieces: &Pieces, piece: Piece) -> DuneGrass {
    let across = PlantField::ACROSS;
    let mut grass = DuneGrass {
        share: vec![0.0; across * across],
        tufts: vec![false; across * across],
        footing: vec![0.0; across * across],
    };
    let footing = rim(LandmarkKind::Lighthouse) + lighthouse::FOOTING;
    let (west, north) = piece.corner();
    for column_step in -1..=1 {
        for row_step in -1..=1 {
            let near = Piece::new(piece.column() + column_step, piece.row() + row_step);
            for landmark in pieces.landmarks(near) {
                if landmark.kind() != LandmarkKind::Lighthouse {
                    continue;
                }
                for index in 0..across * across {
                    let (east, at_north) = (
                        west + (index % across) as f64,
                        north - (index / across) as f64,
                    );
                    let distance = (east - landmark.east()).hypot(at_north - landmark.north());
                    // the concrete's edge over the metre between two samples
                    let concrete = (footing + 0.5 - distance).clamp(0.0, 1.0) as f32;
                    grass.footing[index] = grass.footing[index].max(concrete);
                    let share = lighthouse::grass_share(distance) as f32 * (1.0 - concrete);
                    grass.share[index] = grass.share[index].max(share);
                    grass.tufts[index] |=
                        concrete == 0.0 && lighthouse::grassed(distance, chance(east, at_north));
                }
            }
        }
    }
    grass
}

/// A number from 0 to 1 of a sample of the world, the same whichever piece asks (a hash of where it is).
fn chance(east: f64, north: f64) -> f64 {
    let mut hash = (east.round() as i64 as u64).wrapping_mul(0x9e37_79b9_7f4a_7c15)
        ^ (north.round() as i64 as u64).wrapping_mul(0xc2b2_ae3d_27d4_eb4f);
    hash ^= hash >> 31;
    hash = hash.wrapping_mul(0xbf58_476d_1ce4_e5b9);
    hash ^= hash >> 29;
    (hash >> 11) as f64 / (1u64 << 53) as f64
}

/// How a point of a model whose normal (east, north, up) is `normal` is lit, as its colour: in red what
/// share of the picture's colour it keeps, in green how much it is mixed with white (`modelled_main` in
/// `shader.wgsl`). Whiter towards the light, darker away from it, the crowns' tones. The drawing's light
/// is nearly overhead, so every upright side faces it nearly square-on: how far it faces the light is
/// measured against the light's lean (`facing` over its horizontal part), and the change is spread over
/// half of that, so the round side of a tower goes from lit to shade over a quarter of the way round. A
/// change over a narrow turn showed every wobble of the lighthouse's decimated wall as a streak.
pub fn lit(normal: [f64; 3]) -> [u8; 4] {
    let light = trees::light_direction().map(f64::from);
    let facing = normal[0] * light[0] + normal[1] * light[1] + normal[2] * light[2];
    let lean = light[0].hypot(light[1]).max(1e-9);
    let share = (facing / lean + 0.5).clamp(0.0, 1.0);
    let share = share * share * (3.0 - 2.0 * share);
    let keeps = trees::UNDERSIDE_KEEPS + (1.0 - trees::UNDERSIDE_KEEPS) * share;
    let white = trees::LIT_WHITE * share;
    [
        (keeps * 255.0).round() as u8,
        (white * 255.0).round() as u8,
        0,
        255,
    ]
}

/// How high the foot of a landmark of `kind` at `east`, `north` is, on the ground `ground` says: the lowest of
/// the ground at its middle and round its rim, or the foot of its mound.
fn foot(kind: LandmarkKind, east: f64, north: f64, ground: impl Fn(f64, f64) -> f64) -> f64 {
    let rim = rim(kind);
    match form(kind).stands {
        Stands::OnItsMound => kind
            .mound()
            .map_or_else(|| ground(east, north), |mound| mound.foot_level),
        Stands::AlongTheGround => ground(east, north),
        Stands::OnTheGround => (0..8)
            .map(|step| {
                let angle = f64::from(step) * std::f64::consts::FRAC_PI_4;
                ground(east + rim * angle.cos(), north + rim * angle.sin())
            })
            .fold(ground(east, north), f64::min),
    }
}

/// A landmark of `kind` whose foot is at `east`, `north`, on the ground `ground` says: its model made
/// `Form::height` high over its foot and `Form::sunk` under it, as wide as `Form::width` or its model's
/// proportion, the foot at the lowest of the ground at its middle and round its rim so no side of it hangs
/// over a slope, turned `turn` counter-clockwise seen from above. glTF's axes are x east, y up and z south.
fn placed(
    kind: LandmarkKind,
    east: f64,
    north: f64,
    turn: f64,
    ground: impl Fn(f64, f64) -> f64,
    into: &mut Vec<ModelledVertex>,
) {
    let (model, form) = (model(kind), form(kind));
    let (least, most) = model.bounds();
    let middle = |axis: usize| f64::from(least[axis] + most[axis]) / 2.0;
    let across = f64::from((most[0] - least[0]).max(most[2] - least[2]));
    let tall = (form.height + form.sunk) / f64::from(most[1] - least[1]);
    let wide = form.width.map_or(tall, |width| width / across);
    let (sin, cos) = turn.sin_cos();
    let foot = foot(kind, east, north, &ground);
    let points: Vec<ModelledVertex> = model
        .points
        .iter()
        .map(|point| {
            let [x, y, z] = point.position.map(f64::from);
            let [normal_x, normal_y, normal_z] = point.normal.map(f64::from);
            // a normal under a stretch is stretched by its inverse
            let normal = [normal_x / wide, -normal_z / wide, normal_y / tall];
            let length = normal.iter().map(|part| part * part).sum::<f64>().sqrt();
            let turned =
                |east: f64, north: f64| [east * cos - north * sin, east * sin + north * cos];
            let [normal_east, normal_north] = turned(normal[0], normal[1]);
            let normal = [normal_east, normal_north, normal[2]];
            let [out_east, out_north] = turned((x - middle(0)) * wide, -(z - middle(2)) * wide);
            let foot = match form.stands {
                Stands::AlongTheGround => ground(east + out_east, north + out_north),
                Stands::OnTheGround | Stands::OnItsMound => foot,
            };
            ModelledVertex {
                position: [
                    (east + out_east) as f32,
                    (north + out_north) as f32,
                    (foot - form.sunk + (y - f64::from(least[1])) * tall) as f32,
                ],
                uv: point.uv,
                colour: lit(normal.map(|part| part / length.max(1e-9))),
            }
        })
        .collect();
    into.extend(
        model
            .triangles
            .iter()
            .flat_map(|triangle| triangle.map(|index| points[index as usize])),
    );
    if form.shaded {
        let long = f64::from(most[0] - least[0]) * wide;
        let tall = form.height + form.sunk;
        shade_under(model, east, north, turn, long, tall, &ground, into);
    }
}

/// How many sides the patch of shade under a landmark has (`shade_under`), how much longer it is than the thing
/// along its axis and how much of its width across it is, how far it is moved away from the light, and how far
/// over the ground it lies, in metres; and the share of the picture's colour it keeps. A round bale lying on
/// stubble presses the straw flat under it and shades the ground round its foot: from above, a dark patch about
/// its own length and most of its width, the drawing's light being nearly overhead. All by eye (Pascal 2026-12-15:
/// "they look like they're kind of floating").
const SHADE_SIDES: usize = 24;
const SHADE_LONGER: f64 = 1.08;
const SHADE_ACROSS: f64 = 0.85;
const SHADE_AWAY: f64 = 0.12;
const SHADE_OVER: f64 = 0.03;
const SHADE_KEEPS: f64 = 0.38;

/// A patch of shade on the ground under a landmark lying at `east`, `north` with its axis turned `turn` from east,
/// `long` along its axis and `across` it: a rounded oblong, a fan of `SHADE_SIDES` triangles following the ground
/// just over it, in the colour of its model's side darkened (its picture where a side of it is), so the plants
/// round it stand over the patch and it sits in them.
#[allow(clippy::too_many_arguments)]
fn shade_under(
    model: &Model,
    east: f64,
    north: f64,
    turn: f64,
    long: f64,
    across: f64,
    ground: &impl Fn(f64, f64) -> f64,
    into: &mut Vec<ModelledVertex>,
) {
    let side = model
        .points
        .iter()
        .min_by(|one, other| one.normal[1].abs().total_cmp(&other.normal[1].abs()))
        .map_or([0.5, 0.5], |point| point.uv);
    let light = trees::light_direction().map(f64::from);
    let lean = light[0].hypot(light[1]).max(1e-9);
    let (middle_east, middle_north) = (
        east - light[0] / lean * SHADE_AWAY,
        north - light[1] / lean * SHADE_AWAY,
    );
    let (sin, cos) = turn.sin_cos();
    let at = |east: f64, north: f64| ModelledVertex {
        position: [
            east as f32,
            north as f32,
            (ground(east, north) + SHADE_OVER) as f32,
        ],
        uv: side,
        colour: [(SHADE_KEEPS * 255.0).round() as u8, 0, 0, 255],
    };
    let rim: Vec<ModelledVertex> = (0..SHADE_SIDES)
        .map(|step| {
            let angle = std::f64::consts::TAU * step as f64 / SHADE_SIDES as f64;
            // a superellipse: squarer than an ellipse, as the foot of a cylinder lying down is
            let (along, out) = (
                angle.cos().signum() * angle.cos().abs().sqrt() * 0.5 * long * SHADE_LONGER,
                angle.sin().signum() * angle.sin().abs().sqrt() * 0.5 * across * SHADE_ACROSS,
            );
            at(
                middle_east + along * cos - out * sin,
                middle_north + along * sin + out * cos,
            )
        })
        .collect();
    let middle = at(middle_east, middle_north);
    for step in 0..SHADE_SIDES {
        into.extend([middle, rim[step], rim[(step + 1) % SHADE_SIDES]]);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_landmark_stands_its_height_over_its_foot_and_goes_into_the_ground() {
        for kind in LandmarkKind::ALL {
            let form = form(kind);
            let mut into = Vec::new();
            placed(kind, 10.0, -20.0, 0.0, |_, _| 1.5, &mut into);
            // on the ground 1.5 m up, or at its mound's foot whatever the ground
            let foot = kind.mound().map_or(1.5, |mound| mound.foot_level);
            let shade = if form.shaded { SHADE_SIDES * 3 } else { 0 };
            assert_eq!(into.len(), model(kind).triangles.len() * 3 + shade);
            let ups: Vec<f64> = into
                .iter()
                .map(|vertex| f64::from(vertex.position[2]))
                .collect();
            let highest = ups.iter().copied().fold(f64::MIN, f64::max);
            let lowest = ups.iter().copied().fold(f64::MAX, f64::min);
            assert!(
                (highest - (foot + form.height)).abs() < 1e-3,
                "{kind:?} {highest}"
            );
            assert!(
                (lowest - (foot - form.sunk)).abs() < 1e-3,
                "{kind:?} {lowest}"
            );
        }
    }

    #[test]
    fn a_kind_stands_on_its_mound_exactly_when_the_generator_raises_one_under_it() {
        for kind in LandmarkKind::ALL {
            let on_its_mound = matches!(form(kind).stands, Stands::OnItsMound);
            assert_eq!(on_its_mound, kind.mound().is_some(), "{kind:?}");
        }
    }

    #[test]
    fn a_beach_post_is_as_wide_as_it_is_said_and_the_lighthouse_as_its_model() {
        let width = |kind: LandmarkKind| {
            let mut into = Vec::new();
            placed(kind, 0.0, 0.0, 0.0, |_, _| 0.0, &mut into);
            // the wider of its two ways across, which is what `Form::width` says
            [0, 1]
                .map(|axis| {
                    let along = into.iter().map(|vertex| f64::from(vertex.position[axis]));
                    along.clone().fold(f64::MIN, f64::max) - along.fold(f64::MAX, f64::min)
                })
                .into_iter()
                .fold(0.0, f64::max)
        };
        assert!((width(LandmarkKind::BeachPost) - 0.25).abs() < 0.01);
        // the tower 34.7 m high is about 8 m across, as the real one
        let tower = width(LandmarkKind::Lighthouse);
        assert!((6.0..10.0).contains(&tower), "{tower}");
    }

    #[test]
    fn a_tower_casts_its_shadow_as_wide_as_its_middle_and_a_bale_as_wide_as_it_is() {
        // a tower is narrower round its middle than its foot with its footing and steps, and is most of it; a post
        // is 0.25 m, a bale 1.45 m high and about as long
        let lighthouse = upright_radius(LandmarkKind::Lighthouse);
        let foot = rim(LandmarkKind::Lighthouse);
        assert!(
            lighthouse < foot && lighthouse > 0.6 * foot,
            "{lighthouse} of {foot}"
        );
        let post = upright_radius(LandmarkKind::BeachPost);
        // (its points are its corners, so the cylinder is as wide as the square post seen corner on, 0.35 m)
        assert!((0.12..=0.18).contains(&post), "{post}");
        let bale = lying_radius(LandmarkKind::RoundBale);
        assert!((0.5..=0.9).contains(&bale), "{bale}");
    }

    #[test]
    fn a_stretch_of_a_groyne_casts_each_of_its_ninety_poles_as_a_pole() {
        // the model is 90 copies of a post (`groyne_poles.rs`), 20 to 25 cm across and standing 1.4 to 2.0 m out
        // of the sand, 0.4 m into it, a few broken off short (`scripts/groyne-poles.py`)
        let (model, form) = (
            model(LandmarkKind::GroynePoles),
            form(LandmarkKind::GroynePoles),
        );
        let (least, most) = model.bounds();
        let tall = (form.height + form.sunk) / f64::from(most[1] - least[1]);
        let poles = pieces(LandmarkKind::GroynePoles);
        assert_eq!(poles.len(), 90);
        for pole in poles {
            let across = 2.0 * pole.radius * tall;
            let out = (pole.top - f64::from(least[1])) * tall - form.sunk;
            assert!((0.15..=0.3).contains(&across), "{across}");
            assert!((0.5..=2.05).contains(&out), "{out}");
        }
    }

    #[test]
    fn a_bale_turned_a_quarter_lies_with_its_axis_east_west() {
        // turned a quarter, its extent east-west and north-south swap
        let extent = |turn: f64| {
            let mut into = Vec::new();
            placed(
                LandmarkKind::RoundBale,
                0.0,
                0.0,
                turn,
                |_, _| 0.0,
                &mut into,
            );
            [0, 1].map(|axis| {
                let along = into.iter().map(|vertex| f64::from(vertex.position[axis]));
                along.clone().fold(f64::MIN, f64::max) - along.fold(f64::MAX, f64::min)
            })
        };
        let (straight, quarter) = (extent(0.0), extent(std::f64::consts::FRAC_PI_2));
        assert!((straight[0] - quarter[1]).abs() < 1e-3 && (straight[1] - quarter[0]).abs() < 1e-3);
        // a bale is 1.2 to 1.8 m across
        let across = straight[0].max(straight[1]);
        assert!((1.1..1.9).contains(&across), "{across}");
    }

    #[test]
    fn the_foot_is_at_the_lowest_of_the_ground_under_it() {
        // on a slope rising east 1 in 4, the lighthouse's foot is the ground at its west rim
        let mut into = Vec::new();
        placed(
            LandmarkKind::Lighthouse,
            0.0,
            0.0,
            0.0,
            |east, _| 10.0 + east / 4.0,
            &mut into,
        );
        let lowest = into
            .iter()
            .map(|vertex| f64::from(vertex.position[2]))
            .fold(f64::MAX, f64::min);
        let west = into
            .iter()
            .map(|vertex| f64::from(vertex.position[0]))
            .fold(f64::MAX, f64::min);
        assert!(
            (lowest - (10.0 + west / 4.0 - lighthouse::FORM.sunk)).abs() < 0.2,
            "{lowest} {west}"
        );
    }

    #[test]
    fn the_side_towards_the_light_is_lighter_than_the_side_away() {
        // the drawing's light is from the north-west and high
        let west = lit([-1.0, 0.0, 0.0]);
        let east = lit([1.0, 0.0, 0.0]);
        let top = lit([0.0, 0.0, 1.0]);
        assert!(
            west[1] > 0 && east[1] == 0 && east[0] < west[0],
            "{west:?} {east:?}"
        );
        assert_eq!(top, west);
    }
}
