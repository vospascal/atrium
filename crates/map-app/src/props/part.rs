//! The parts the timber props are put together from: one small model each (`art/map/models/timber-*.glb`,
//! made by `scripts/timber-props.py`), all painted from one atlas. A model's x is the way it is laid, y to
//! its side and z up; a bay's x runs from 0 to 1 and is stretched from post to post, the rest is in metres.

use std::sync::OnceLock;

use crate::image::Image;
use crate::model::{self, File};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Part {
    Post,
    RailBay,
    WireBay,
    HandrailBay,
    BridgePost,
    GateNarrow,
    GateWide,
    Stile,
    BridgeDeck,
    BridgeEnd,
    BridgePile,
}

/// A corner of a part's triangles, as the GPU is given it.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, bytemuck::Pod, bytemuck::Zeroable)]
pub struct PartVertex {
    pub position: [f32; 3],
    pub uv: [f32; 2],
    pub normal: [f32; 3],
    /// The part's `thickness`.
    pub thickness: f32,
}

impl Part {
    pub const ALL: [Part; 11] = [
        Part::Post,
        Part::RailBay,
        Part::WireBay,
        Part::HandrailBay,
        Part::BridgePost,
        Part::GateNarrow,
        Part::GateWide,
        Part::Stile,
        Part::BridgeDeck,
        Part::BridgeEnd,
        Part::BridgePile,
    ];

    fn glb(self) -> &'static [u8] {
        macro_rules! timber {
            ($name:literal) => {
                include_bytes!(concat!("../../../../art/map/models/timber-", $name, ".glb"))
            };
        }
        match self {
            Part::Post => timber!("post"),
            Part::RailBay => timber!("rail-bay"),
            Part::WireBay => timber!("wire-bay"),
            Part::HandrailBay => timber!("handrail-bay"),
            Part::BridgePost => timber!("bridge-post"),
            Part::GateNarrow => timber!("gate-narrow"),
            Part::GateWide => timber!("gate-wide"),
            Part::Stile => timber!("stile"),
            Part::BridgeDeck => timber!("bridge-deck"),
            Part::BridgeEnd => timber!("bridge-end"),
            Part::BridgePile => timber!("bridge-pile"),
        }
    }

    /// How thick its thin members are, in metres: as a pixel comes to that size they fade out, by the
    /// shaders' rule for every detail (`detail_seen`), and do not shimmer. 0 for what is always drawn: a
    /// bridge, which carries the path over the water.
    pub fn thickness(self) -> f32 {
        match self {
            Part::Post => 0.15,
            Part::BridgePost => 0.14,
            Part::HandrailBay => 0.09,
            Part::RailBay | Part::Stile => 0.08,
            Part::GateNarrow | Part::GateWide => 0.075,
            // a strand is drawn this thick, ten times a real one, to be seen at all from close by
            Part::WireBay => 0.03,
            Part::BridgeDeck | Part::BridgeEnd | Part::BridgePile => 0.0,
        }
    }

    /// Its triangles, three corners each, read once.
    pub fn vertices(self) -> &'static [PartVertex] {
        static READ: [OnceLock<Vec<PartVertex>>; Part::ALL.len()] =
            [const { OnceLock::new() }; Part::ALL.len()];
        READ[self as usize].get_or_init(|| {
            let (points, triangles) = File::read(self.glb())
                .and_then(|file| model::mesh(&file))
                .unwrap_or_else(|why| panic!("a timber model in the program does not read: {why}"));
            triangles
                .iter()
                .flatten()
                .map(|&index| {
                    let point = points[index as usize];
                    // glTF's y is up and its z south
                    let turned = |[x, y, z]: [f32; 3]| [x, -z, y];
                    PartVertex {
                        position: turned(point.position),
                        uv: point.uv,
                        normal: turned(point.normal),
                        thickness: self.thickness(),
                    }
                })
                .collect()
        })
    }
}

/// The one picture every part is painted from.
pub fn atlas() -> Image {
    Image::from_png(include_bytes!(
        "../../../../art/map/models/timber-atlas.png"
    ))
    .unwrap_or_else(|why| panic!("the timber atlas in the program does not read: {why}"))
}
