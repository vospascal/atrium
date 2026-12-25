//! The timber props (`Pieces::props`): fences, gates, stiles and bridges, put together from a few small
//! models (`part.rs`) and drawn instanced: a chunk's are placed once on its ground and drawn with one call
//! for each part (`draw.rs`, `props.wgsl`). The generator says where each stands; a file for each kind here
//! says of which parts. Pure but for `draw.rs`: the instances are a function of the props and the ground.

mod bars;
mod bay;
mod bridge;
mod draw;
mod gate;
mod part;
mod post;
mod stile;

use std::collections::HashMap;
use std::ops::Range;
use std::sync::{Arc, Mutex};

use atrium_tiles::{Piece, Prop, PropKind};

use crate::shadow_bar::Bar;
use crate::terrain::Terrain;

pub use draw::{vertex_layouts, PropsGpu};
pub use part::{atlas, Part};

/// The constants `props.wgsl` is built with: the light and the tones a landmark is lit with
/// (`landmarks::lit`), after those the shared file asks for.
pub fn constants() -> String {
    let mut text = crate::trees_shader::constants();
    let light = crate::trees::light_direction();
    text.push_str(&format!(
        "const PROP_LIGHT: vec3<f32> = vec3<f32>({:?}, {:?}, {:?});\n\
         const PROP_KEEPS: f32 = {:?};\n\
         const PROP_WHITE: f32 = {:?};\n",
        light[0],
        light[1],
        light[2],
        crate::trees::UNDERSIDE_KEEPS as f32,
        crate::trees::LIT_WHITE as f32,
    ));
    text
}

/// One part placed: its model's x goes along `along` for each unit of it, z along `up`, and y to the left
/// of the two, `side` times as wide; `tone` lightens or darkens it.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, bytemuck::Pod, bytemuck::Zeroable)]
pub struct Instance {
    pub origin: [f32; 3],
    pub side: f32,
    pub along: [f32; 3],
    pub tone: f32,
    pub up: [f32; 3],
}

/// A chunk's parts placed, those of one kind together.
#[derive(Debug, Default, PartialEq)]
pub struct ChunkProps {
    pub instances: Vec<Instance>,
    /// Which of `instances` are of each part that has any.
    pub parts: Vec<(Part, Range<u32>)>,
    /// What casts their shadows by the sun, each with the part it is of.
    pub bars: Vec<(Part, Bar)>,
}

impl ChunkProps {
    /// `props` placed on `ground`.
    pub fn of(props: &[Prop], ground: impl Fn(f64, f64) -> f64) -> ChunkProps {
        let mut scene = Scene {
            ground: &ground,
            ways: ways_of(props),
            placed: Vec::new(),
        };
        for prop in props {
            match prop.kind() {
                PropKind::Post => post::place(prop.from(), &mut scene),
                PropKind::RailBay => bay::place(Part::RailBay, prop, &mut scene),
                PropKind::WireBay => bay::place(Part::WireBay, prop, &mut scene),
                PropKind::Gate => gate::place(prop, &mut scene),
                PropKind::Stile => stile::place(prop, &mut scene),
                PropKind::Bridge | PropKind::PlankBridge => bridge::place(prop, &mut scene),
            }
        }
        let mut chunk = ChunkProps {
            bars: scene
                .placed
                .iter()
                .flat_map(|(part, instance)| bars::of(*part, instance).map(|bar| (*part, bar)))
                .collect(),
            ..ChunkProps::default()
        };
        for part in Part::ALL {
            let first = chunk.instances.len() as u32;
            chunk.instances.extend(
                scene
                    .placed
                    .iter()
                    .filter(|(of, _)| *of == part)
                    .map(|(_, instance)| *instance),
            );
            let end = chunk.instances.len() as u32;
            if end > first {
                chunk.parts.push((part, first..end));
            }
        }
        chunk
    }

    /// Whether any of it is drawn where a pixel at its nearest is `footprint` metres across and a detail
    /// of one metre is gone at `gone` (`Steps::detail_words`).
    pub fn seen(&self, footprint: f64, gone: f64) -> bool {
        self.parts
            .iter()
            .any(|(part, _)| seen(*part, footprint, gone))
    }
}

/// The same for one part.
pub fn seen(part: Part, footprint: f64, gone: f64) -> bool {
    part.thickness() == 0.0 || footprint < f64::from(part.thickness()) * gone
}

/// What the kinds' files place their parts in.
struct Scene<'a> {
    ground: &'a dyn Fn(f64, f64) -> f64,
    /// The way of the fence at each post's place that a bay, a gate or a stile ends at.
    ways: HashMap<(i64, i64), f64>,
    placed: Vec<(Part, Instance)>,
}

/// A place to a tenth of a metre: two ends of props at one post are one place.
fn place_of(at: (f64, f64)) -> (i64, i64) {
    ((at.0 * 10.0).round() as i64, (at.1 * 10.0).round() as i64)
}

fn ways_of(props: &[Prop]) -> HashMap<(i64, i64), f64> {
    let mut ways = HashMap::new();
    for prop in props {
        if matches!(
            prop.kind(),
            PropKind::RailBay | PropKind::WireBay | PropKind::Stile
        ) {
            let (from, to) = (prop.from(), prop.to());
            let way = (to.1 - from.1).atan2(to.0 - from.0);
            ways.insert(place_of(from), way);
            ways.insert(place_of(to), way);
        }
    }
    ways
}

impl Scene<'_> {
    fn ground(&self, at: (f64, f64)) -> f64 {
        (self.ground)(at.0, at.1)
    }

    fn way_at(&self, at: (f64, f64)) -> Option<f64> {
        self.ways.get(&place_of(at)).copied()
    }

    /// A number from 0 to 1 that is the same for the same place and `salt`: what makes each one its own.
    fn chance(&self, at: (f64, f64), salt: u64) -> f64 {
        let (east, north) = place_of(at);
        let mut mixed = (east as u64).wrapping_mul(0x9e37_79b9_7f4a_7c15)
            ^ (north as u64).wrapping_mul(0xc2b2_ae3d_27d4_eb4f)
            ^ salt.wrapping_mul(0x1656_67b1_9e37_79f9);
        mixed = (mixed ^ (mixed >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        mixed = (mixed ^ (mixed >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        ((mixed ^ (mixed >> 31)) >> 11) as f64 / (1u64 << 53) as f64
    }

    /// Timber is not all one tone.
    fn tone(&self, at: (f64, f64)) -> f64 {
        0.91 + 0.15 * self.chance(at, 9)
    }

    fn add(
        &mut self,
        part: Part,
        origin: [f64; 3],
        along: [f64; 3],
        up: [f64; 3],
        side: f64,
        tone: f64,
    ) {
        self.placed.push((
            part,
            Instance {
                origin: origin.map(|value| value as f32),
                side: side as f32,
                along: along.map(|value| value as f32),
                tone: tone as f32,
                up: up.map(|value| value as f32),
            },
        ));
    }
}

/// The placed props of the chunks, each placed when a frame first draws it and kept until its ground, or a
/// neighbour's that a bay may reach onto, changes.
#[derive(Default)]
pub struct Placed {
    chunks: Mutex<HashMap<Piece, Arc<ChunkProps>>>,
}

impl Placed {
    /// The parts of `piece`, on `terrain`.
    pub fn of(&self, terrain: &Terrain, piece: Piece) -> Arc<ChunkProps> {
        let mut chunks = self
            .chunks
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        Arc::clone(chunks.entry(piece).or_insert_with(|| {
            Arc::new(ChunkProps::of(terrain.props(piece), |east, north| {
                terrain.height_or_paper(east, north)
            }))
        }))
    }

    /// The ground of `piece` came, went or changed.
    pub fn changed(&mut self, piece: Piece) {
        let chunks = self
            .chunks
            .get_mut()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        chunks.retain(|held, _| {
            (held.column() - piece.column()).abs() > 1 || (held.row() - piece.row()).abs() > 1
        });
    }
}

#[cfg(test)]
mod tests;
