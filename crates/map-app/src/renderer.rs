//! Carries out a frame's list of things to draw (`scene.rs`) on the GPU. It
//! decides nothing: which pictures, where and in which order is the list's.

use std::collections::HashMap;
use std::ops::Range;
use std::sync::Arc;

use crate::model::ModelledVertex;
use crate::props::PropsGpu;

use bytemuck::{Pod, Zeroable};

use crate::carried::CarriedWords;
use crate::clouds::{self, CloudWords};
use crate::debug_view::DebugView;
use crate::geometry::PixelRect;
use crate::gpu::Gpu;
use crate::ground::Ground;
use crate::image::Image;
use crate::look::Look;
use crate::look_pipelines::LookPipelines;
use crate::looks::{self, Looks};
use crate::pass_timer::PassTimer;
use crate::passes_gpu::PassGpu;
use crate::plants::{self, PlantField};
use crate::rain;
use crate::scene::{Cast, Corner, Draw, Pictured, Slot, Surface, Vertex, BACKGROUND};
use crate::shaders;
use crate::shelter::{self, Shelter};
use crate::steep_shore::SpraySite;
use crate::terrain::{GroundMesh, WorldVertex};
use crate::tree_forms::{self, Drawn};
use crate::trees::{self, Stand, TreeInstance};
use crate::trees_shader;
use crate::tufts_gpu::{self, Growing, TuftsGpu};
use crate::water_field::WaterField;
use crate::water_shader;
use crate::weather::{AirWords, ShowerWords};
use crate::wet_ground;
use crate::wind::Wind;
use atrium_tiles::Piece;

/// Colours are bytes in the sRGB encoding all the way to the screen, so the
/// pictures and the target are not sRGB formats: nothing converts, and a
/// colour from the tiles crate comes out as that colour.
pub const PICTURE_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;

/// The depth buffer holds near / depth: 1 at the near distance and towards 0 far away, so
/// a nearer point is the greater (see `shader.wgsl`).
const DEPTH_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Depth32Float;

/// How many image slots there are (`slot_index`).
const SLOTS: usize = 6;

/// A vertex in window pixels, as the CPU has made its clip position.
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct ScreenVertex {
    /// Clip space, with w: see `shader.wgsl`.
    position: [f32; 4],
    uv: [f32; 2],
    colour: [u8; 4],
}

/// The byte of `WorldGpuVertex::shore`'s blue that says damp grassland; `vertex_ground` reads it apart from
/// pasture's 255 (and gives the fragment -1 for it).
const DAMP_CODE: u8 = 128;

/// A vertex in the world, in metres east, north and up.
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct WorldGpuVertex {
    position: [f32; 3],
    uv: [f32; 2],
    colour: [u8; 4],
    /// More of what the ground is, apart from `colour` so it never blends into its codes: in red whether it is a
    /// wood's floor (`Ground::floor`), where a wood meets a bog or a dune; in green how far into a bulb field
    /// the ground round it is (`Ground::bulbs`); in blue and alpha which way across that field's beds lie
    /// (`Ground::bed_direction`), its high and its low eight bits.
    kind: [u8; 4],
    /// The ground's rock (`Ground::rock`, `rock.rs`): in red its number (0 for none, read whole, not blended), in
    /// green whether it is a cliff's foot, in blue and alpha its slope east and north (`rock::gradient_byte`).
    /// Nothing but the ground has one: zero.
    rock: [u8; 4],
    /// What the shore is: in red how much of the ground is a strand (`Ground::strand`), in green how much of the
    /// sea's bed is mud (`Ground::sea_mud`), in blue whether it is plain pasture (`Ground::pasture`, 255) or damp
    /// grassland (`Ground::damp`, `DAMP_CODE`), in alpha how much it is a path of earth through grass or over sand
    /// (`Ground::earth_path`). Nothing but the ground has one: zero.
    shore: [u8; 4],
    /// What a field or a wild ground is: in red whether it is a cut hay meadow (`Ground::hay`), in green how much of it
    /// is an alder carr's (`Ground::carr`), in blue how far into a reed marsh (`Ground::reed_marsh`) and in alpha what it
    /// is of an orchard (`Ground::orchard`). Nothing but the ground has one: zero.
    field: [u8; 4],
}

/// What the world's vertex shader needs of the camera: `Camera::view_rows`.
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct ViewUniform {
    position: [f32; 4],
    row_x: [f32; 4],
    row_y: [f32; 4],
    row_depth: [f32; 4],
    /// Where the light is and how near to it a normal is lit; see `trees.rs`.
    light: [f32; 4],
    /// The tones of a crown and the width of its line; see `trees.rs`.
    tones: [f32; 4],
    /// For the living water: the time in seconds and the debug view's number (`water.wgsl`, `debug_view.rs`).
    water: [f32; 4],
    /// For every shader's detail: the two steps it is drawn by (`by_size::Steps::detail_words`).
    detail: [f32; 4],
    /// For what the wind moves on land: its speed and the way it goes (`Wind::words`).
    wind: [f32; 4],
    /// What else has gone by with the wind (`carried.rs`).
    carried: CarriedWords,
    /// The weather (`weather/`): in x the cloud cover, in y the rain in mm an hour, in z 1 for a walk and in w
    /// how wet the land is; nothing when clear.
    weather: [f32; 4],
    /// The air near the ground, for fog and dew.
    air: AirWords,
    /// The clouds (`clouds.rs`).
    clouds: CloudWords,
    /// For the small plants: `plants::words`.
    plants: [f32; 4],
    /// The colour of the direct light, which what is lit is mixed with, and in w whether anything
    /// is lit: white and 1 for the drawing's own light, the sun's at its hour (`sun.rs`).
    sun: [f32; 4],
    /// For the bare ground's relief: the sky's share of the light on level ground (`sun::sky_share`); then what
    /// a colour in the shadow of a thing is multiplied by (`sun::Light::shade`), for the shadows the ground's
    /// shader casts itself (a bulb field's beds on its paths), 1 with no shadows.
    ground: [f32; 4],
    /// The showers and the water on the ground (`shower.wgsl`).
    shower: ShowerWords,
}

/// A chunk's mesh on the GPU.
struct GpuGround {
    vertices: wgpu::Buffer,
    /// The triangles of a chunk with a cell left out or with much even ground (`GroundMesh::own_indices`); every
    /// other chunk draws the shared ones.
    own_indices: Option<(wgpu::Buffer, u32)>,
    /// Whether the shared triangles, at any stride, may be drawn for it.
    complete: bool,
    /// The looks it has, which its pipeline must have.
    looks: Looks,
    bytes: u64,
}

/// What grows in a chunk on the GPU (`plants::PlantField`) and where the chunk is.
struct GpuPlants {
    /// The forms that grow in it, which its pipelines must have.
    looks: Looks,
    bind_group: wgpu::BindGroup,
    _field: wgpu::Texture,
    _corner: wgpu::Buffer,
    bytes: u64,
}

/// A chunk's trees on the GPU: an instance of the shared crown and trunk for each,
/// and the triangles of their shadows.
struct GpuStand {
    /// The trees, kept here: a frame takes those it draws into one buffer (`frame_trees`), in the order
    /// it draws them in (`Draw::Trees`'s `order`).
    instances: Vec<TreeInstance>,
    shadows: wgpu::Buffer,
    shadow_vertices: u32,
    bytes: u64,
}

/// The shapes every tree is an instance of: points, and the triangles of them.
struct GpuShape {
    points: wgpu::Buffer,
    triangles: wgpu::Buffer,
    triangle_indices: u32,
}

struct GpuImage {
    bind_group: wgpu::BindGroup,
    /// Kept so the bind group's view stays valid.
    _texture: wgpu::Texture,
    /// The picture and its levels, in bytes.
    bytes: u64,
}

/// The view uniform's `water` words: the time in seconds and the number of the debug view (`water.wgsl`).
/// How high the drawing's own light stands, in radians (`trees::light_direction`).
fn drawn_light_elevation() -> f64 {
    f64::from(trees::light_direction()[2]).asin()
}

fn water_words(seconds: f32, debug: DebugView, tide_fall: f32) -> [f32; 4] {
    [seconds, debug.index() as f32, tide_fall, 0.0]
}

/// A picture of a chunk's water with what the shader reads it together with: the bind group has
/// the picture and the chunk's field.
struct GpuCover {
    bind_group: wgpu::BindGroup,
    /// Kept so the bind group's view stays valid.
    _texture: wgpu::Texture,
    bytes: u64,
}

/// How many textures a chunk's water has of what its sea's current is made of (`WaterField::current_bytes`), and
/// the binding of the water's group the first is at.
const CURRENT_TEXTURES: usize = crate::water_field::CURRENT_TEXTURES;
const FIRST_CURRENT_BINDING: u32 = 5;

/// The binding of the map of how near a steep shore each texel of a chunk's field is (`WaterField::shore_bytes`),
/// after the current's parts.
const SHORE_BINDING: u32 = FIRST_CURRENT_BINDING + CURRENT_TEXTURES as u32;

/// A chunk's water on the GPU (`water.wgsl`): its field, and the picture of where it is painted,
/// the chunk's own and, once there is one, the sharper one of its detail.
struct GpuWater {
    field: wgpu::TextureView,
    _field_texture: wgpu::Texture,
    /// How much of the tide's fall reaches each texel of the field, and how far it falls at most.
    tide: wgpu::TextureView,
    _tide_texture: wgpu::Texture,
    /// What the sea's current is made of beyond the field's flow (`WaterField::current_bytes`): the parts at
    /// the other tides, and the angled parts at each tide; the renderer's texel of nothing where the chunk has
    /// none.
    currents: [wgpu::TextureView; CURRENT_TEXTURES],
    current_textures: Option<Vec<wgpu::Texture>>,
    /// How near a steep shore each texel is (`WaterField::shore_bytes`); the renderer's texel of nothing (far)
    /// where none is.
    shore: wgpu::TextureView,
    shore_texture: Option<wgpu::Texture>,
    /// The places along its steep shores that throw spray (`WaterField::spray_sites`), and how many; none where
    /// it has no such shore.
    spray: Option<(wgpu::Buffer, u32)>,
    base: GpuCover,
    detail: Option<GpuCover>,
}

/// One run of vertices to draw with one pipeline.
enum Run {
    Picture {
        slot: Slot,
        vertices: Range<u32>,
    },
    Flat {
        vertices: Range<u32>,
    },
    /// What is drawn so far is multiplied by the vertices' colour.
    Tint {
        vertices: Range<u32>,
    },
    /// The runs after this one are drawn over the finished frame.
    Over,
    /// The world drawn at fewer pixels (`Draw::WorldScale`), stretched over the window before what is over it.
    Stretch {
        vertices: Range<u32>,
    },
    /// A chunk's ground; `living` when the water is to be painted over it where the chunk has any.
    Mesh {
        surface: Surface,
        living: bool,
        stride: usize,
    },
    Solid {
        vertices: Range<u32>,
    },
    Overlay {
        vertices: Range<u32>,
    },
    Through {
        vertices: Range<u32>,
    },
    /// The streaks of the rain, the instances of each of its two layers.
    Rain([Range<u32>; 2]),
    /// A chunk's timber props, from their instances (`PropsGpu`).
    Props {
        piece: Piece,
        footprint: f64,
        gone: f64,
    },
    /// A kind of landmark or of bird, with its model's picture, from its own buffer (`Renderer::modelled`).
    Modelled {
        kind: Pictured,
    },
    /// The animals of the map, drawn by their painter (`animals`).
    Animals,
    Shadows {
        piece: Piece,
        vertices: u32,
    },
    /// A chunk's trees: `drawn` counts from `first`, their place in the frame's trees.
    Trees {
        drawn: Drawn,
        first: u32,
    },
    /// Trees that cast the sun's shadow, at these places in the frame's trees.
    SunShadows {
        trees: Range<u32>,
    },
    /// The small plants of a chunk, in the colours of its picture: the draw's own index, whose
    /// blocks say which tufts.
    Plants {
        surface: Surface,
        draw: usize,
    },
}

/// The most the GPU may read along the long way of a picture seen at a slant: the
/// ground far down the screen is blurred across and not along without it.
const ANISOTROPY: u16 = 16;

/// Samples to a pixel of the frame. The ground is drawn as polygons whose edges
/// are not along the pixels once the camera is tilted or turned, and a flat hexagon's
/// edge is a staircase without them; the pictures on the ground are smoothed by
/// their own filtering, and the shared edges of two chunks stay watertight.
const SAMPLES: u32 = 4;

pub struct Renderer {
    gpu: Gpu,
    /// Pictures in window pixels: the palette, and the page in one piece.
    screen_picture_pipeline: wgpu::RenderPipeline,
    screen_flat_pipeline: wgpu::RenderPipeline,
    /// A flat fill that multiplies what is under it: the light of the hour over the world.
    screen_tint_pipeline: wgpu::RenderPipeline,
    /// The same two for what is drawn over the finished frame (`Draw::Over`).
    over_picture_pipeline: wgpu::RenderPipeline,
    over_flat_pipeline: wgpu::RenderPipeline,
    /// The chunks' meshes with their pictures.
    ground_pipelines: LookPipelines<GroundPipelines>,
    /// Whether a chunk is drawn with a version of the shaders that has its looks (`draw_by_looks`).
    by_looks: bool,
    ground_layouts: GroundLayouts,
    /// Opaque and see-through triangles in the world.
    solid_pipeline: wgpu::RenderPipeline,
    rain_pipeline: wgpu::RenderPipeline,
    cloud_map: CloudMap,
    /// The water on the ground as the shaders read it, and which picture of it that is (`wet_ground::Seen`).
    wet_texture: wgpu::Texture,
    wet_held: u64,
    overlay_pipeline: wgpu::RenderPipeline,
    /// The trees' shadows of the drawing's own light, which a cloud's shadow takes the place of.
    drawn_shadow_pipeline: wgpu::RenderPipeline,
    /// See-through triangles drawn only where something stands before them (`Draw::Through`).
    through_pipeline: wgpu::RenderPipeline,
    modelled_pipeline: wgpu::RenderPipeline,
    props_pipeline: wgpu::RenderPipeline,
    props: PropsGpu,
    /// Each kind of landmark's and of bird's triangles as the draw list has them, and the buffer they are in
    /// with how many vertices: written when the list's are other ones (for the landmarks when a chunk came or
    /// went; for the birds every frame, into the buffer they have while they are as many).
    modelled: Vec<(Pictured, Arc<[ModelledVertex]>, wgpu::Buffer, u32)>,
    /// The pictures of the models, by `Pictured::place`.
    model_pictures: Vec<GpuImage>,
    animals: crate::animals::Painter,
    /// Trees seen near, far crowns and trunks (`trees.wgsl`), replaced as a whole when the shader's
    /// text is.
    tree_pipelines: TreePipelines,
    tree_pipeline_layout: wgpu::PipelineLayout,
    trunk_shape: GpuShape,
    stands: HashMap<Piece, GpuStand>,
    /// The small plants (`plants.wgsl`): the pipelines of its own shader, replaced as a whole when
    /// the shader's text is, and each chunk's field.
    plants_pipelines: LookPipelines<PlantPipelines>,
    plants_pipeline_layout: wgpu::PipelineLayout,
    plants_layout: wgpu::BindGroupLayout,
    plants: HashMap<Piece, GpuPlants>,
    /// The frame's tufts, made before they are drawn.
    tufts: TuftsGpu,
    picture_layout: wgpu::BindGroupLayout,
    water_layout: wgpu::BindGroupLayout,
    /// A texel of nothing, which a chunk's water with no sea's current reads its current's parts from.
    no_current: wgpu::TextureView,
    _no_current_texture: wgpu::Texture,
    sampler: wgpu::Sampler,
    /// Reads a chunk's water field: smooth, and nothing past its sides.
    field_sampler: wgpu::Sampler,
    /// The water of each chunk that has any.
    waters: HashMap<Piece, GpuWater>,
    view_buffer: wgpu::Buffer,
    /// What the wind makes of the water (`water_shader::world`), and the wind it was made for.
    water_world_buffer: wgpu::Buffer,
    /// The wind and the days since a storm the water's uniform was last written for.
    water_world_wind: Option<(Wind, Option<u32>)>,
    /// Whether the water's uniform was last told that the map has slate.
    water_slate: bool,
    /// The tides of the sea's current last written to the water's uniform.
    water_tides: Option<atrium_tiles::CurrentTides>,
    /// The look the buffer holds after the wind's numbers (`look.rs`).
    water_look: Option<Arc<Look>>,
    /// Where the sea's waves get to (`shelter.rs`): one small texture for the whole map, and the
    /// shelter it holds.
    shelter_texture: wgpu::Texture,
    shelter: Option<Arc<Shelter>>,
    view_group: wgpu::BindGroup,
    images: [Option<GpuImage>; SLOTS],
    chunks: HashMap<Piece, GpuImage>,
    /// The chunks' own sharper pictures (`detail.rs`).
    details: HashMap<Piece, GpuImage>,
    grounds: HashMap<Piece, GpuGround>,
    /// The triangles of every chunk whose cells are all complete.
    /// The triangles of a complete chunk at each of `terrain::STRIDES`, and how many indices each has.
    shared_indices: Vec<(usize, wgpu::Buffer, u32)>,
    /// Whether the meshes are made flat: the chunks as squares of paper, for
    /// `--seams`, which compares them with the page in one piece.
    flat_ground: bool,
    screen_buffer: Option<(wgpu::Buffer, u64)>,
    /// The trees a frame draws, taken from the chunks' in the order it draws them in.
    frame_trees: Option<(wgpu::Buffer, u64)>,
    world_buffer: Option<(wgpu::Buffer, u64)>,
    /// What the frame is drawn into before it is resolved into the target: the
    /// colour samples, the depth samples and their size.
    samples: Option<Samples>,
    /// The passes over the finished frame, made when the first is asked for (`passes_gpu.rs`).
    passes: Option<PassGpu>,
    /// The world drawn at fewer pixels than the window's (`Draw::WorldScale`), before it is stretched over it.
    world_target: Option<WorldTarget>,
    /// The GPU's time for each pass of a frame, while profiling (`time_passes`).
    timer: Option<PassTimer>,
    target_format: wgpu::TextureFormat,
}

/// The finished world at `width` by `height`, bound as a picture to be stretched over the window.
struct WorldTarget {
    view: wgpu::TextureView,
    bind_group: wgpu::BindGroup,
    width: u32,
    height: u32,
}

struct Samples {
    colour: wgpu::TextureView,
    depth: wgpu::TextureView,
    width: u32,
    height: u32,
}

/// How a pipeline treats what is behind it and what it draws over.
#[derive(Clone, Copy)]
enum Depth {
    /// Drawn whatever is there, and leaves nothing: the window's own things.
    Ignored,
    /// Hides what is further and is hidden by what is nearer.
    Solid,
    /// Is hidden by what is nearer and hides nothing.
    Overlay,
    /// The other way round: drawn only where something nearer hides it, and hides nothing.
    Hidden,
    /// There is none: drawn over the finished frame, which has one sample and no depth.
    Absent,
}

/// What a render pipeline of the map is made of, apart from the shader's module and the
/// target's format.
struct Spec<'a> {
    label: &'a str,
    layout: &'a wgpu::PipelineLayout,
    vertex_entry: &'a str,
    buffers: &'a [Option<wgpu::VertexBufferLayout<'a>>],
    fragment_entry: &'a str,
    blend: Option<wgpu::BlendState>,
    write_mask: wgpu::ColorWrites,
    depth: Depth,
    alpha_to_coverage: bool,
    cull_mode: Option<wgpu::Face>,
    topology: wgpu::PrimitiveTopology,
    /// Which of the shader's looks are in it (`looks.rs`).
    looks: Looks,
}

/// The constant that leaves every look but `looks` out of a shader; none for all of them, as most shaders have no looks.
pub fn looks_constant(looks: Looks) -> Vec<(&'static str, f64)> {
    if looks == looks::ALL {
        Vec::new()
    } else {
        vec![(looks::NAME, f64::from(looks))]
    }
}

fn build_pipeline(
    device: &wgpu::Device,
    shader: &wgpu::ShaderModule,
    target_format: wgpu::TextureFormat,
    spec: &Spec,
) -> wgpu::RenderPipeline {
    let depth_stencil = |write: bool, compare: wgpu::CompareFunction| {
        Some(wgpu::DepthStencilState {
            format: DEPTH_FORMAT,
            depth_write_enabled: Some(write),
            depth_compare: Some(compare),
            stencil: wgpu::StencilState::default(),
            bias: wgpu::DepthBiasState::default(),
        })
    };
    let (depth_stencil, samples) = match spec.depth {
        Depth::Ignored => (depth_stencil(false, wgpu::CompareFunction::Always), SAMPLES),
        Depth::Solid => (depth_stencil(true, wgpu::CompareFunction::Greater), SAMPLES),
        Depth::Overlay => (
            depth_stencil(false, wgpu::CompareFunction::Greater),
            SAMPLES,
        ),
        Depth::Hidden => (
            depth_stencil(false, wgpu::CompareFunction::LessEqual),
            SAMPLES,
        ),
        Depth::Absent => (None, 1),
    };
    let looks = looks_constant(spec.looks);
    let compilation_options = || wgpu::PipelineCompilationOptions {
        constants: &looks,
        ..Default::default()
    };
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some(spec.label),
        layout: Some(spec.layout),
        vertex: wgpu::VertexState {
            module: shader,
            entry_point: Some(spec.vertex_entry),
            compilation_options: compilation_options(),
            buffers: spec.buffers,
        },
        primitive: wgpu::PrimitiveState {
            cull_mode: spec.cull_mode,
            topology: spec.topology,
            ..wgpu::PrimitiveState::default()
        },
        depth_stencil,
        multisample: wgpu::MultisampleState {
            count: samples,
            alpha_to_coverage_enabled: spec.alpha_to_coverage,
            ..wgpu::MultisampleState::default()
        },
        fragment: Some(wgpu::FragmentState {
            module: shader,
            entry_point: Some(spec.fragment_entry),
            compilation_options: compilation_options(),
            targets: &[Some(wgpu::ColorTargetState {
                format: target_format,
                blend: spec.blend,
                write_mask: spec.write_mask,
            })],
        }),
        multiview_mask: None,
        cache: None,
    })
}

/// The clouds' noise on the GPU (`clouds::noise_map`), and how it is read: between texels, repeating.
pub struct CloudMap {
    pub view: wgpu::TextureView,
    pub sampler: wgpu::Sampler,
}

fn upload_cloud_map(device: &wgpu::Device, queue: &wgpu::Queue) -> CloudMap {
    let size = wgpu::Extent3d {
        width: clouds::MAP_SIDE,
        height: clouds::MAP_SIDE,
        depth_or_array_layers: 1,
    };
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("the clouds' noise"),
        size,
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rg8Unorm,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
        texture_binding_view_dimension: None,
    });
    queue.write_texture(
        texture.as_image_copy(),
        clouds::noise_map(),
        wgpu::TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(2 * clouds::MAP_SIDE),
            rows_per_image: Some(clouds::MAP_SIDE),
        },
        size,
    );
    CloudMap {
        view: texture.create_view(&wgpu::TextureViewDescriptor::default()),
        sampler: device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("the clouds' noise"),
            address_mode_u: wgpu::AddressMode::Repeat,
            address_mode_v: wgpu::AddressMode::Repeat,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..wgpu::SamplerDescriptor::default()
        }),
    }
}

/// The rain's streaks: see-through, hidden by what is nearer, over everything else.
fn build_rain_pipeline(
    device: &wgpu::Device,
    shader: &wgpu::ShaderModule,
    layout: &wgpu::PipelineLayout,
    target_format: wgpu::TextureFormat,
) -> wgpu::RenderPipeline {
    build_pipeline(
        device,
        shader,
        target_format,
        &Spec {
            label: "rain",
            layout,
            vertex_entry: "rain_streak",
            buffers: &[],
            fragment_entry: "rain_colour",
            blend: Some(wgpu::BlendState::ALPHA_BLENDING),
            write_mask: wgpu::ColorWrites::COLOR,
            depth: Depth::Overlay,
            alpha_to_coverage: false,
            cull_mode: None,
            topology: wgpu::PrimitiveTopology::TriangleList,
            looks: looks::ALL,
        },
    )
}

/// The timber props: solid, their thin parts fading by alpha to coverage as a model seen in part does.
fn build_props_pipeline(
    device: &wgpu::Device,
    shader: &wgpu::ShaderModule,
    layout: &wgpu::PipelineLayout,
    target_format: wgpu::TextureFormat,
) -> wgpu::RenderPipeline {
    build_pipeline(
        device,
        shader,
        target_format,
        &Spec {
            label: "timber props",
            layout,
            vertex_entry: "vertex_prop",
            buffers: &crate::props::vertex_layouts(),
            fragment_entry: "modelled_main",
            blend: None,
            write_mask: wgpu::ColorWrites::COLOR,
            depth: Depth::Solid,
            alpha_to_coverage: true,
            cull_mode: None,
            topology: wgpu::PrimitiveTopology::TriangleList,
            looks: looks::ALL,
        },
    )
}

/// The vertices of the ground in the world: east, north and up, a picture point, a colour, a kind, a rock, a
/// shore, a field.
const WORLD_ATTRIBUTES: [wgpu::VertexAttribute; 7] = wgpu::vertex_attr_array![
    0 => Float32x3,
    1 => Float32x2,
    2 => Unorm8x4,
    3 => Unorm8x4,
    4 => Unorm8x4,
    5 => Unorm8x4,
    6 => Unorm8x4
];

fn world_vertex_layout() -> wgpu::VertexBufferLayout<'static> {
    wgpu::VertexBufferLayout {
        array_stride: std::mem::size_of::<WorldGpuVertex>() as u64,
        step_mode: wgpu::VertexStepMode::Vertex,
        attributes: &WORLD_ATTRIBUTES,
    }
}

/// A picture and its levels on the GPU, bound with the sampler for pictures.
fn upload_picture(
    gpu: &Gpu,
    layout: &wgpu::BindGroupLayout,
    sampler: &wgpu::Sampler,
    levels: &[Image],
) -> GpuImage {
    let texture = upload_levels(gpu, levels, "picture");
    let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
    let bind_group = gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("picture"),
        layout,
        entries: &[
            wgpu::BindGroupEntry {
                binding: 0,
                resource: wgpu::BindingResource::TextureView(&view),
            },
            wgpu::BindGroupEntry {
                binding: 1,
                resource: wgpu::BindingResource::Sampler(sampler),
            },
        ],
    });
    GpuImage {
        bind_group,
        _texture: texture,
        bytes: levels.iter().map(|image| image.pixels.len() as u64).sum(),
    }
}

/// A picture's levels as a texture on the GPU.
fn upload_levels(gpu: &Gpu, levels: &[Image], label: &str) -> wgpu::Texture {
    let base = &levels[0];
    let texture = gpu.device.create_texture(&wgpu::TextureDescriptor {
        label: Some(label),
        size: wgpu::Extent3d {
            width: base.width,
            height: base.height,
            depth_or_array_layers: 1,
        },
        mip_level_count: levels.len() as u32,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: PICTURE_FORMAT,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
        texture_binding_view_dimension: None,
    });
    for (level, image) in levels.iter().enumerate() {
        gpu.queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &texture,
                mip_level: level as u32,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            &image.pixels,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(image.width * 4),
                rows_per_image: Some(image.height),
            },
            wgpu::Extent3d {
                width: image.width,
                height: image.height,
                depth_or_array_layers: 1,
            },
        );
    }
    texture
}

/// The ground's pipelines (`water.wgsl`): replaced as a whole when the shader's text is.
struct GroundPipelines {
    /// The chunks' meshes with their pictures.
    dry: wgpu::RenderPipeline,
    /// The same with the water of the chunk painted over the picture.
    water: wgpu::RenderPipeline,
    /// The spray a storm throws up along a chunk's steep shores (`storm.wgsl`).
    spray: wgpu::RenderPipeline,
}

/// The layouts of the two.
#[derive(Clone)]
struct GroundLayouts {
    dry: wgpu::PipelineLayout,
    water: wgpu::PipelineLayout,
}

impl GroundPipelines {
    /// Each with only some of the looks, built as chunks ask for them.
    fn by_looks(
        device: &wgpu::Device,
        shader: &wgpu::ShaderModule,
        layouts: &GroundLayouts,
        target_format: wgpu::TextureFormat,
    ) -> LookPipelines<GroundPipelines> {
        let (device, shader, layouts) = (device.clone(), shader.clone(), layouts.clone());
        LookPipelines::new(&looks::ground_mixes(), move |looks| {
            let pipeline = |label, layout, fragment_entry| {
                build_pipeline(
                    &device,
                    &shader,
                    target_format,
                    // the ground replaces what it covers, as much of each sample as the picture's alpha
                    // says, and leaves the target's own alpha (1) alone
                    &Spec {
                        label,
                        layout,
                        vertex_entry: "vertex_ground",
                        buffers: &[Some(world_vertex_layout())],
                        fragment_entry,
                        blend: None,
                        write_mask: wgpu::ColorWrites::COLOR,
                        depth: Depth::Solid,
                        alpha_to_coverage: true,
                        cull_mode: None,
                        topology: wgpu::PrimitiveTopology::TriangleList,
                        looks,
                    },
                )
            };
            GroundPipelines {
                dry: pipeline("ground", &layouts.dry, "ground_main"),
                water: pipeline("ground with water", &layouts.water, "ground_water_main"),
                spray: spray_pipeline(&device, &shader, &layouts.water, target_format, looks),
            }
        })
    }
}

/// The pipeline of the spray: an instance a place (`steep_shore::SpraySite`), six corners each worked out in the
/// vertex shader, see-through over what is behind it and hidden by what is nearer.
fn spray_pipeline(
    device: &wgpu::Device,
    shader: &wgpu::ShaderModule,
    layout: &wgpu::PipelineLayout,
    target_format: wgpu::TextureFormat,
    looks: Looks,
) -> wgpu::RenderPipeline {
    let attributes = wgpu::vertex_attr_array![0 => Float32x4];
    build_pipeline(
        device,
        shader,
        target_format,
        &Spec {
            label: "spray",
            layout,
            vertex_entry: "spray_vertex",
            buffers: &[Some(wgpu::VertexBufferLayout {
                array_stride: std::mem::size_of::<SpraySite>() as u64,
                step_mode: wgpu::VertexStepMode::Instance,
                attributes: &attributes,
            })],
            fragment_entry: "spray_main",
            blend: Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING),
            write_mask: wgpu::ColorWrites::COLOR,
            depth: Depth::Overlay,
            alpha_to_coverage: false,
            cull_mode: None,
            topology: wgpu::PrimitiveTopology::TriangleList,
            looks,
        },
    )
}

/// The small plants' pipelines, with their own shader: replaced as a whole when the shader's text
/// is. A tuft has no vertices of its own, so neither has buffers.
struct PlantPipelines {
    /// What makes the tufts before they are drawn.
    make: wgpu::ComputePipeline,
    /// A tuft in full: an instance a tuft, each the strip of `TUFT_VERTICES`.
    strips: wgpu::RenderPipeline,
    /// A far tuft, one triangle: one list of `TRIANGLE_VERTICES` a tuft, not an instance a tuft.
    /// An instance of three points leaves most of the GPU's lanes empty: drawn so, the triangles
    /// were slower than the strips (2026-12-13, 17.2 ms a frame against 13.4), and as a list they
    /// cost a quarter of them.
    triangles: wgpu::RenderPipeline,
}

impl PlantPipelines {
    /// Each with only some of the forms, built as chunks ask for them.
    fn by_looks(
        device: &wgpu::Device,
        shader: &wgpu::ShaderModule,
        layout: &wgpu::PipelineLayout,
        make_layout: &wgpu::PipelineLayout,
        target_format: wgpu::TextureFormat,
    ) -> LookPipelines<PlantPipelines> {
        let (device, shader) = (device.clone(), shader.clone());
        let (layout, make_layout) = (layout.clone(), make_layout.clone());
        LookPipelines::new(&looks::tuft_mixes(), move |looks| {
            let pipeline = |label, vertex_entry, topology| {
                build_pipeline(
                    &device,
                    &shader,
                    target_format,
                    &Spec {
                        label,
                        layout: &layout,
                        vertex_entry,
                        buffers: &[],
                        fragment_entry: "tuft_main",
                        blend: None,
                        write_mask: wgpu::ColorWrites::COLOR,
                        depth: Depth::Solid,
                        alpha_to_coverage: false,
                        cull_mode: None,
                        topology,
                        looks,
                    },
                )
            };
            PlantPipelines {
                make: tufts_gpu::make_pipeline(&device, &shader, &make_layout, looks),
                // a tuft is one strip: each of its points is worked out once
                strips: pipeline(
                    "plants",
                    "vertex_tuft",
                    wgpu::PrimitiveTopology::TriangleStrip,
                ),
                triangles: pipeline(
                    "plants as triangles",
                    "vertex_far_tuft",
                    wgpu::PrimitiveTopology::TriangleList,
                ),
            }
        })
    }
}

/// The trees' pipelines (`trees.wgsl`): every tree is an instance of a shared shape (a form of the
/// ball for its crown, the cylinder for its trunk), with the line round a crown its larger copy seen
/// from inside.
struct TreePipelines {
    /// A crown not seen near: one quad turned to the camera, its ball worked out in its pixels.
    far_crown: wgpu::RenderPipeline,
    trunk: wgpu::RenderPipeline,
    /// A tree seen near: its wood, the dark insides of its clumps and its rosettes of leaves.
    near: wgpu::RenderPipeline,
}

impl TreePipelines {
    fn build(
        device: &wgpu::Device,
        shader: &wgpu::ShaderModule,
        layout: &wgpu::PipelineLayout,
        target_format: wgpu::TextureFormat,
    ) -> TreePipelines {
        let shape_attributes = wgpu::vertex_attr_array![0 => Float32x3];
        let shape_points = wgpu::VertexBufferLayout {
            array_stride: std::mem::size_of::<[f32; 3]>() as u64,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: &shape_attributes,
        };
        // the order of `TreeInstance`'s fields: foot and radius, the four sizes, the sink, three colours,
        // how it grows
        let instance_attributes = wgpu::vertex_attr_array![
            1 => Float32x4,
            2 => Float32x4,
            3 => Float32,
            4 => Unorm8x4,
            5 => Unorm8x4,
            6 => Unorm8x4,
            7 => Float32,
        ];
        let tree_instances = wgpu::VertexBufferLayout {
            array_stride: std::mem::size_of::<TreeInstance>() as u64,
            step_mode: wgpu::VertexStepMode::Instance,
            attributes: &instance_attributes,
        };
        let near_instances = wgpu::VertexBufferLayout {
            array_stride: std::mem::size_of::<TreeInstance>() as u64,
            step_mode: wgpu::VertexStepMode::Instance,
            attributes: &instance_attributes,
        };
        let far_instances = wgpu::VertexBufferLayout {
            array_stride: std::mem::size_of::<TreeInstance>() as u64,
            step_mode: wgpu::VertexStepMode::Instance,
            attributes: &instance_attributes,
        };
        let buffers = [Some(shape_points), Some(tree_instances)];
        let pipeline = |label: &str, vertex_entry: &str, fragment_entry: &str, cull: wgpu::Face| {
            build_pipeline(
                device,
                shader,
                target_format,
                &Spec {
                    label,
                    layout,
                    vertex_entry,
                    buffers: &buffers,
                    fragment_entry,
                    blend: None,
                    write_mask: wgpu::ColorWrites::COLOR,
                    depth: Depth::Solid,
                    alpha_to_coverage: false,
                    cull_mode: Some(cull),
                    topology: wgpu::PrimitiveTopology::TriangleList,
                    looks: looks::ALL,
                },
            )
        };
        TreePipelines {
            far_crown: build_pipeline(
                device,
                shader,
                target_format,
                &Spec {
                    label: "far tree crowns",
                    layout,
                    vertex_entry: "vertex_far_crown",
                    buffers: &[Some(far_instances)],
                    fragment_entry: "far_crown_main",
                    blend: None,
                    write_mask: wgpu::ColorWrites::COLOR,
                    depth: Depth::Solid,
                    alpha_to_coverage: true,
                    cull_mode: None,
                    topology: wgpu::PrimitiveTopology::TriangleList,
                    looks: looks::ALL,
                },
            ),
            trunk: pipeline(
                "tree trunks",
                "vertex_trunk",
                "tree_flat_main",
                wgpu::Face::Back,
            ),
            // the parts have no vertices of their own: the instance is the only buffer, and an edge is
            // as many of a pixel's samples as the part covers
            near: build_pipeline(
                device,
                shader,
                target_format,
                &Spec {
                    label: "trees seen near",
                    layout,
                    vertex_entry: "vertex_parts",
                    buffers: &[Some(near_instances)],
                    fragment_entry: "parts_main",
                    blend: None,
                    write_mask: wgpu::ColorWrites::COLOR,
                    depth: Depth::Solid,
                    alpha_to_coverage: true,
                    cull_mode: None,
                    topology: wgpu::PrimitiveTopology::TriangleList,
                    looks: looks::ALL,
                },
            ),
        }
    }
}

/// The vertices of a tuft: a strip of seven triangles (`plants.wgsl`), two points a level for four
/// levels and the tip. As a list of triangles it was 21, each point worked out two or three times.
const TUFT_VERTICES: u32 = 9;

/// The vertices of a far tuft: one triangle (`vertex_far_tuft` in `plants.wgsl`).
const TRIANGLE_VERTICES: u32 = 3;

/// A layout entry of one of the view's tiling pictures, which the water's shader reads in a storm.
fn storm_picture(binding: u32) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::FRAGMENT,
        ty: wgpu::BindingType::Texture {
            sample_type: wgpu::TextureSampleType::Float { filterable: true },
            view_dimension: wgpu::TextureViewDimension::D2,
            multisampled: false,
        },
        count: None,
    }
}

/// A tiling picture and its smaller copies on the GPU.
fn tiled_texture(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    label: &str,
    tile: &crate::storm_texture::Tile,
) -> wgpu::TextureView {
    let extent = |side: u32| wgpu::Extent3d {
        width: side,
        height: side,
        depth_or_array_layers: 1,
    };
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some(label),
        size: extent(tile.across as u32),
        mip_level_count: tile.levels.len() as u32,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba8Unorm,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
        texture_binding_view_dimension: None,
    });
    for (level, texels) in tile.levels.iter().enumerate() {
        let side = (tile.across >> level) as u32;
        queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &texture,
                mip_level: level as u32,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            texels,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(4 * side),
                rows_per_image: Some(side),
            },
            extent(side),
        );
    }
    texture.create_view(&wgpu::TextureViewDescriptor::default())
}

impl Renderer {
    pub fn new(gpu: Gpu, target_format: wgpu::TextureFormat) -> Renderer {
        let device = &gpu.device;
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("map shader"),
            source: wgpu::ShaderSource::Wgsl(
                shaders::joined(&shaders::ShaderId::Water.shader().compiled_in()).into(),
            ),
        });
        let picture_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("picture"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        });
        let view_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("view"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::VERTEX
                        | wgpu::ShaderStages::FRAGMENT
                        | wgpu::ShaderStages::COMPUTE,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
                // the wind's numbers, which only the water's shader reads, and its spray's corners
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
                // and where the sea's waves get to under it, over the whole map
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 3,
                    visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
                // the storm sea's two pictures (`storm_texture.rs`) and what reads them
                storm_picture(4),
                storm_picture(5),
                wgpu::BindGroupLayoutEntry {
                    binding: 6,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
                // the clouds' noise, which a crown far off asks in its vertex shader
                wgpu::BindGroupLayoutEntry {
                    binding: 7,
                    visibility: wgpu::ShaderStages::VERTEX_FRAGMENT | wgpu::ShaderStages::COMPUTE,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 8,
                    visibility: wgpu::ShaderStages::VERTEX_FRAGMENT | wgpu::ShaderStages::COMPUTE,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
                // the water on the ground
                wgpu::BindGroupLayoutEntry {
                    binding: 9,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
            ],
        });
        let water_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("water"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 3,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 4,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
            ]
            .into_iter()
            // what the sea's current is made of beyond its flow (`WaterField::current_bytes`), from binding 5
            .chain(
                (0..CURRENT_TEXTURES as u32).map(|texture| wgpu::BindGroupLayoutEntry {
                    binding: FIRST_CURRENT_BINDING + texture,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                }),
            )
            // how near a steep shore each texel is
            .chain(std::iter::once(wgpu::BindGroupLayoutEntry {
                binding: SHORE_BINDING,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Texture {
                    sample_type: wgpu::TextureSampleType::Float { filterable: true },
                    view_dimension: wgpu::TextureViewDimension::D2,
                    multisampled: false,
                },
                count: None,
            }))
            .collect::<Vec<_>>(),
        });
        let layout = |label: &str, groups: &[Option<&wgpu::BindGroupLayout>]| {
            device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some(label),
                bind_group_layouts: groups,
                immediate_size: 0,
            })
        };
        let screen_picture_layout = layout("screen picture", &[Some(&picture_layout)]);
        let screen_flat_layout = layout("screen flat", &[]);
        let ground_layout = layout("ground", &[Some(&picture_layout), Some(&view_layout)]);
        let ground_water_layout = layout(
            "ground with water",
            &[
                Some(&picture_layout),
                Some(&view_layout),
                Some(&water_layout),
            ],
        );
        let world_flat_layout = layout("world flat", &[None, Some(&view_layout)]);
        let plants_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("plant field"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::COMPUTE,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::COMPUTE,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
            ],
        });
        let plants_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("plants shader"),
            source: wgpu::ShaderSource::Wgsl(
                shaders::joined(&shaders::ShaderId::Plants.shader().compiled_in()).into(),
            ),
        });
        let tufts = TuftsGpu::new(device, &view_layout, &plants_layout);
        let plants_pipeline_layout = layout(
            "plants",
            &[
                Some(&picture_layout),
                Some(&view_layout),
                Some(&tufts.draw_layout),
            ],
        );
        let plants_pipelines = PlantPipelines::by_looks(
            device,
            &plants_shader,
            &plants_pipeline_layout,
            &tufts.make_pipeline_layout,
            target_format,
        );

        let screen_attributes =
            wgpu::vertex_attr_array![0 => Float32x4, 1 => Float32x2, 2 => Unorm8x4];
        let screen_vertices = wgpu::VertexBufferLayout {
            array_stride: std::mem::size_of::<ScreenVertex>() as u64,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: &screen_attributes,
        };
        let world_vertices = world_vertex_layout();
        let pipeline = |label: &str,
                        layout: &wgpu::PipelineLayout,
                        vertex_entry: &str,
                        buffers: &[Option<wgpu::VertexBufferLayout>],
                        fragment_entry: &str,
                        blend: Option<wgpu::BlendState>,
                        write_mask: wgpu::ColorWrites,
                        depth: Depth,
                        alpha_to_coverage: bool,
                        cull_mode: Option<wgpu::Face>| {
            build_pipeline(
                device,
                &shader,
                target_format,
                &Spec {
                    label,
                    layout,
                    vertex_entry,
                    buffers,
                    fragment_entry,
                    blend,
                    write_mask,
                    depth,
                    alpha_to_coverage,
                    cull_mode,
                    topology: wgpu::PrimitiveTopology::TriangleList,
                    looks: looks::ALL,
                },
            )
        };
        let premultiplied = Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING);
        let screen_picture_pipeline = pipeline(
            "screen pictures",
            &screen_picture_layout,
            "vertex_screen",
            &[Some(screen_vertices.clone())],
            "picture_main",
            premultiplied,
            wgpu::ColorWrites::ALL,
            Depth::Ignored,
            false,
            None,
        );
        let screen_flat_pipeline = pipeline(
            "screen flat fills",
            &screen_flat_layout,
            "vertex_screen",
            &[Some(screen_vertices.clone())],
            "flat_main",
            premultiplied,
            wgpu::ColorWrites::ALL,
            Depth::Ignored,
            false,
            None,
        );
        let multiplied = wgpu::BlendComponent {
            src_factor: wgpu::BlendFactor::Dst,
            dst_factor: wgpu::BlendFactor::Zero,
            operation: wgpu::BlendOperation::Add,
        };
        let screen_tint_pipeline = pipeline(
            "screen tint",
            &screen_flat_layout,
            "vertex_screen",
            &[Some(screen_vertices.clone())],
            "flat_main",
            Some(wgpu::BlendState {
                color: multiplied,
                alpha: multiplied,
            }),
            wgpu::ColorWrites::COLOR,
            Depth::Ignored,
            false,
            None,
        );
        let over_picture_pipeline = pipeline(
            "pictures over the frame",
            &screen_picture_layout,
            "vertex_screen",
            &[Some(screen_vertices.clone())],
            "picture_main",
            premultiplied,
            wgpu::ColorWrites::ALL,
            Depth::Absent,
            false,
            None,
        );
        let over_flat_pipeline = pipeline(
            "flat fills over the frame",
            &screen_flat_layout,
            "vertex_screen",
            &[Some(screen_vertices.clone())],
            "flat_main",
            premultiplied,
            wgpu::ColorWrites::ALL,
            Depth::Absent,
            false,
            None,
        );
        let ground_layouts = GroundLayouts {
            dry: ground_layout.clone(),
            water: ground_water_layout,
        };
        let ground_pipelines =
            GroundPipelines::by_looks(device, &shader, &ground_layouts, target_format);
        let solid_pipeline = pipeline(
            "world solid",
            &world_flat_layout,
            "vertex_world",
            &[Some(world_vertices.clone())],
            "solid_main",
            None,
            wgpu::ColorWrites::COLOR,
            Depth::Solid,
            false,
            None,
        );
        let overlay_pipeline = pipeline(
            "world overlay",
            &world_flat_layout,
            "vertex_world",
            &[Some(world_vertices.clone())],
            "flat_main",
            premultiplied,
            wgpu::ColorWrites::ALL,
            Depth::Overlay,
            false,
            None,
        );
        let drawn_shadow_pipeline = pipeline(
            "drawn tree shadows",
            &world_flat_layout,
            "vertex_world",
            &[Some(world_vertices.clone())],
            "drawn_shadow_main",
            premultiplied,
            wgpu::ColorWrites::ALL,
            Depth::Overlay,
            false,
            None,
        );
        let through_pipeline = pipeline(
            "world through",
            &world_flat_layout,
            "vertex_world",
            &[Some(world_vertices.clone())],
            "flat_main",
            premultiplied,
            wgpu::ColorWrites::ALL,
            Depth::Hidden,
            false,
            None,
        );
        // a model painted with its own picture, lit as a solid thing is; one seen in part (a bird coming into
        // sight) covers that share of a pixel's samples
        let modelled_pipeline = pipeline(
            "world modelled",
            &ground_layout,
            "vertex_world",
            &[Some(world_vertices.clone())],
            "modelled_main",
            None,
            wgpu::ColorWrites::COLOR,
            Depth::Solid,
            true,
            None,
        );
        let trees_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("trees shader"),
            source: wgpu::ShaderSource::Wgsl(
                shaders::joined(&shaders::ShaderId::Trees.shader().compiled_in()).into(),
            ),
        });
        let tree_pipelines =
            TreePipelines::build(device, &trees_shader, &world_flat_layout, target_format);
        let rain_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("rain shader"),
            source: wgpu::ShaderSource::Wgsl(
                shaders::joined(&shaders::ShaderId::Rain.shader().compiled_in()).into(),
            ),
        });
        let rain_pipeline =
            build_rain_pipeline(device, &rain_shader, &world_flat_layout, target_format);
        let shape = |label: &str, shape: trees::Shape| {
            let buffer = |bytes: &[u8], usage: wgpu::BufferUsages| {
                let buffer = device.create_buffer(&wgpu::BufferDescriptor {
                    label: Some(label),
                    size: (bytes.len() as u64).next_multiple_of(4),
                    usage: usage | wgpu::BufferUsages::COPY_DST,
                    mapped_at_creation: false,
                });
                gpu.queue.write_buffer(&buffer, 0, bytes);
                buffer
            };
            GpuShape {
                points: buffer(
                    bytemuck::cast_slice(&shape.points),
                    wgpu::BufferUsages::VERTEX,
                ),
                triangles: buffer(
                    bytemuck::cast_slice(&shape.triangles),
                    wgpu::BufferUsages::INDEX,
                ),
                triangle_indices: shape.triangles.len() as u32,
            }
        };
        let trunk_shape = shape("trunk", trees::trunk());
        let animals_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("animals shader"),
            source: wgpu::ShaderSource::Wgsl(
                shaders::joined(&shaders::ShaderId::Animals.shader().compiled_in()).into(),
            ),
        });
        let animals = crate::animals::Painter::new(
            device,
            &view_layout,
            &animals_shader,
            crate::animals::Target {
                format: target_format,
                depth_format: DEPTH_FORMAT,
                samples: SAMPLES,
            },
        );
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("pictures"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Linear,
            anisotropy_clamp: ANISOTROPY,
            ..wgpu::SamplerDescriptor::default()
        });
        let field_sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("water fields"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..wgpu::SamplerDescriptor::default()
        });
        // a texture is made with nothing in it: no current, and no steep shore near
        let no_current_texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("no sea's current"),
            size: wgpu::Extent3d {
                width: 1,
                height: 1,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba16Float,
            usage: wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });
        let no_current = no_current_texture.create_view(&wgpu::TextureViewDescriptor::default());
        let view_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("view"),
            size: std::mem::size_of::<ViewUniform>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let water_world_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("water world"),
            size: (water_shader::uniform_vecs() * 16) as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let shelter_texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("shelter"),
            size: wgpu::Extent3d {
                width: shelter::ACROSS as u32,
                height: shelter::ACROSS as u32,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::R8Unorm,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });
        let cloud_map = upload_cloud_map(device, &gpu.queue);
        let wet_texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("the water on the ground"),
            size: wgpu::Extent3d {
                width: wet_ground::MOST_ALONG,
                height: wet_ground::MOST_ALONG,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });
        let foam_view = tiled_texture(
            &gpu.device,
            &gpu.queue,
            "storm foam",
            &crate::storm_texture::foam(),
        );
        let waves_view = tiled_texture(
            &gpu.device,
            &gpu.queue,
            "storm waves",
            &crate::storm_texture::waves(),
        );
        let tiling_sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("tiling"),
            address_mode_u: wgpu::AddressMode::Repeat,
            address_mode_v: wgpu::AddressMode::Repeat,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Linear,
            ..Default::default()
        });
        let view_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("view"),
            layout: &view_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: view_buffer.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: water_world_buffer.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::TextureView(
                        &shelter_texture.create_view(&wgpu::TextureViewDescriptor::default()),
                    ),
                },
                wgpu::BindGroupEntry {
                    binding: 3,
                    resource: wgpu::BindingResource::Sampler(&field_sampler),
                },
                wgpu::BindGroupEntry {
                    binding: 4,
                    resource: wgpu::BindingResource::TextureView(&foam_view),
                },
                wgpu::BindGroupEntry {
                    binding: 5,
                    resource: wgpu::BindingResource::TextureView(&waves_view),
                },
                wgpu::BindGroupEntry {
                    binding: 6,
                    resource: wgpu::BindingResource::Sampler(&tiling_sampler),
                },
                // (the storm's pictures hold 4 to 6)
                wgpu::BindGroupEntry {
                    binding: 7,
                    resource: wgpu::BindingResource::TextureView(&cloud_map.view),
                },
                wgpu::BindGroupEntry {
                    binding: 8,
                    resource: wgpu::BindingResource::Sampler(&cloud_map.sampler),
                },
                wgpu::BindGroupEntry {
                    binding: 9,
                    resource: wgpu::BindingResource::TextureView(
                        &wet_texture.create_view(&wgpu::TextureViewDescriptor::default()),
                    ),
                },
            ],
        });
        let shared_indices = crate::terrain::STRIDES
            .into_iter()
            .map(|stride| {
                let indices = crate::terrain::stride_indices(stride);
                let buffer = device.create_buffer(&wgpu::BufferDescriptor {
                    label: Some("shared indices"),
                    size: (indices.len() * 2) as u64,
                    usage: wgpu::BufferUsages::INDEX | wgpu::BufferUsages::COPY_DST,
                    mapped_at_creation: false,
                });
                gpu.queue
                    .write_buffer(&buffer, 0, bytemuck::cast_slice(&indices));
                (stride, buffer, indices.len() as u32)
            })
            .collect();
        let props_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("props shader"),
            source: wgpu::ShaderSource::Wgsl(
                shaders::joined(&shaders::ShaderId::Props.shader().compiled_in()).into(),
            ),
        });
        let props_pipeline =
            build_props_pipeline(device, &props_shader, &ground_layout, target_format);
        // its smallest pictures would mix one strip of the atlas with the next
        let atlas = upload_picture(
            &gpu,
            &picture_layout,
            &sampler,
            &crate::props::atlas().with_levels(5),
        );
        let props = PropsGpu::new(&gpu.device, atlas.bind_group);
        let model_pictures = Pictured::all()
            .map(|kind| {
                upload_picture(
                    &gpu,
                    &picture_layout,
                    &sampler,
                    &kind.picture().clone().with_levels(usize::MAX),
                )
            })
            .collect();
        Renderer {
            screen_picture_pipeline,
            screen_flat_pipeline,
            screen_tint_pipeline,
            over_picture_pipeline,
            over_flat_pipeline,
            ground_pipelines,
            by_looks: false,
            ground_layouts,
            solid_pipeline,
            rain_pipeline,
            cloud_map,
            wet_texture,
            wet_held: 0,
            overlay_pipeline,
            drawn_shadow_pipeline,
            through_pipeline,
            modelled_pipeline,
            props_pipeline,
            props,
            modelled: Vec::new(),
            model_pictures,
            animals,
            tree_pipelines,
            tree_pipeline_layout: world_flat_layout,
            trunk_shape,
            stands: HashMap::new(),
            plants_pipelines,
            plants_pipeline_layout,
            plants_layout,
            plants: HashMap::new(),
            tufts,
            picture_layout,
            water_layout,
            no_current,
            _no_current_texture: no_current_texture,
            sampler,
            field_sampler,
            waters: HashMap::new(),
            view_buffer,
            water_world_buffer,
            water_world_wind: None,
            water_slate: false,
            water_tides: None,
            passes: None,
            timer: None,
            water_look: None,
            shelter_texture,
            shelter: None,
            view_group,
            images: [const { None }; SLOTS],
            chunks: HashMap::new(),
            details: HashMap::new(),
            grounds: HashMap::new(),
            shared_indices,
            flat_ground: false,
            screen_buffer: None,
            frame_trees: None,
            world_buffer: None,
            samples: None,
            world_target: None,
            target_format,
            gpu,
        }
    }

    /// Puts a new text of a shader in place of the one it has, which is kept if the new one does
    /// not build: the pipeline that uses the shader is made again from it, and nothing else of
    /// the renderer changes (the textures, the buffers and the other pipelines stay). The error is
    /// the GPU's own words if the text passed the check of `shaders::check` and the device
    /// still refused it.
    pub fn replace_shader(&mut self, id: shaders::ShaderId, source: &str) -> Result<(), String> {
        let device = &self.gpu.device;
        let scope = device.push_error_scope(wgpu::ErrorFilter::Validation);
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("map shader, reloaded"),
            source: wgpu::ShaderSource::Wgsl(source.into()),
        });
        // built first and kept only if the device says nothing against them
        enum Rebuilt {
            Water(LookPipelines<GroundPipelines>),
            Plants(LookPipelines<PlantPipelines>),
            Trees(TreePipelines),
            Rain(wgpu::RenderPipeline),
            Animals((wgpu::RenderPipeline, wgpu::RenderPipeline)),
            Props(wgpu::RenderPipeline),
        }
        let rebuilt = match id {
            shaders::ShaderId::Water => Rebuilt::Water(GroundPipelines::by_looks(
                device,
                &module,
                &self.ground_layouts,
                self.target_format,
            )),
            shaders::ShaderId::Plants => Rebuilt::Plants(PlantPipelines::by_looks(
                device,
                &module,
                &self.plants_pipeline_layout,
                &self.tufts.make_pipeline_layout,
                self.target_format,
            )),
            shaders::ShaderId::Trees => Rebuilt::Trees(TreePipelines::build(
                device,
                &module,
                &self.tree_pipeline_layout,
                self.target_format,
            )),
            shaders::ShaderId::Rain => Rebuilt::Rain(build_rain_pipeline(
                device,
                &module,
                &self.tree_pipeline_layout,
                self.target_format,
            )),
            shaders::ShaderId::Animals => Rebuilt::Animals(self.animals.rebuilt(device, &module)),
            shaders::ShaderId::Props => Rebuilt::Props(build_props_pipeline(
                device,
                &module,
                &self.ground_layouts.dry,
                self.target_format,
            )),
        };
        if let Some(why) = pollster::block_on(scope.pop()) {
            return Err(why.to_string());
        }
        match rebuilt {
            Rebuilt::Water(pipelines) => self.ground_pipelines.replace(pipelines),
            Rebuilt::Plants(pipelines) => self.plants_pipelines.replace(pipelines),
            Rebuilt::Trees(pipelines) => self.tree_pipelines = pipelines,
            Rebuilt::Rain(pipeline) => self.rain_pipeline = pipeline,
            Rebuilt::Animals(pipelines) => self.animals.keep(pipelines),
            Rebuilt::Props(pipeline) => self.props_pipeline = pipeline,
        }
        Ok(())
    }

    /// The format of what this renderer draws to: a window's surface, or `PICTURE_FORMAT`.
    pub fn target_format(&self) -> wgpu::TextureFormat {
        self.target_format
    }

    pub fn device(&self) -> &wgpu::Device {
        &self.gpu.device
    }

    /// Draws each chunk with a version of the shaders that has little more than its looks (`looks.rs`), or with the whole
    /// shaders; what it was. It is for a window and for a measurement. A picture is drawn with the whole ones: they
    /// are there at once, and the versions differ from them by the GPU's rounding in a pixel here and there.
    pub fn draw_by_looks(&mut self, on: bool) -> bool {
        std::mem::replace(&mut self.by_looks, on)
    }

    /// Takes in the versions that were built, and asks for those the chunks in `draws` need: what is never looked at
    /// has none built.
    fn take_versions(&mut self, draws: &[Draw]) {
        self.ground_pipelines.take_built();
        self.plants_pipelines.take_built();
        for draw in draws {
            match draw {
                Draw::Mesh { surface, .. } => {
                    let (Surface::Chunk(key) | Surface::Detail(key)) = surface;
                    if let Some(ground) = self.grounds.get(key) {
                        self.ground_pipelines.ask(ground.looks);
                        if self.waters.contains_key(key) {
                            let rough = self.rough_sea();
                            self.ground_pipelines.ask(ground.looks | rough);
                        }
                    }
                }
                Draw::Plants { surface, .. } => {
                    let (Surface::Chunk(key) | Surface::Detail(key)) = surface;
                    if let Some(plants) = self.plants.get(key) {
                        self.plants_pipelines.ask(plants.looks);
                    }
                }
                _ => {}
            }
        }
    }

    /// Waits until the versions that were asked for are built: a measurement draws a frame, which asks, and waits.
    pub fn finish_versions(&mut self) {
        self.ground_pipelines.finish();
        self.plants_pipelines.finish();
    }

    /// Times each pass of the frames drawn from now on, or stops; whether they are timed (the device
    /// may not be able to: `pass_timer.rs`).
    pub fn time_passes(&mut self, on: bool) -> bool {
        self.timer = on
            .then(|| PassTimer::new(&self.gpu.device, &self.gpu.queue))
            .flatten();
        self.timer.is_some()
    }

    /// Times the passes of the frames drawn from now on live, for the stats panel (`take_live_times`),
    /// or stops; whether they are timed. A profile's timer (`time_passes`) replaces this one.
    pub fn time_passes_live(&mut self, on: bool) -> bool {
        if on && self.timer.as_ref().is_some_and(PassTimer::is_live) {
            return true;
        }
        self.timer = on
            .then(|| PassTimer::new_live(&self.gpu.device, &self.gpu.queue))
            .flatten();
        self.timer.is_some()
    }

    /// Timed live: the GPU's times of the last frame it has given them for since the last call; never
    /// waits for the GPU.
    pub fn take_live_times(&mut self) -> Option<crate::pass_timer::FrameTimes> {
        let timer = self.timer.as_mut().filter(|timer| timer.is_live())?;
        timer.take_live(&self.gpu.device)
    }

    /// The GPU's time for each pass of the last frame drawn, when they are timed.
    pub fn pass_times(&mut self) -> Result<Vec<(&'static str, std::time::Duration)>, String> {
        match &mut self.timer {
            Some(timer) => timer.read(&self.gpu.device),
            None => Ok(Vec::new()),
        }
    }

    pub fn queue(&self) -> &wgpu::Queue {
        &self.gpu.queue
    }

    /// Makes the chunks' meshes that are made from now on flat.
    pub fn set_flat_ground(&mut self, flat: bool) {
        self.flat_ground = flat;
    }

    /// Replaces the picture in a slot. `levels` is the picture and its smaller
    /// versions (`Image::with_levels`), or the picture alone.
    pub fn set_image(&mut self, slot: Slot, levels: &[Image]) {
        self.images[slot_index(slot)] = Some(self.upload_picture(levels));
    }

    /// Replaces a chunk's picture, a chunk's levels (`chunks.rs`).
    pub fn set_chunk(&mut self, key: Piece, levels: &[Image]) {
        let image = self.upload_picture(levels);
        self.chunks.insert(key, image);
    }

    /// Replaces a chunk's ground, the mesh of its heights.
    pub fn set_ground(&mut self, key: Piece, heights: &Ground) {
        let mesh = GroundMesh::of(key, heights, self.flat_ground);
        let looks = looks::of_ground(&mesh.vertices);
        let vertices: Vec<WorldGpuVertex> = mesh
            .vertices
            .iter()
            .map(|vertex| WorldGpuVertex {
                position: vertex.position,
                uv: vertex.uv,
                // the ground's colour is not drawn: its red says whether it is bare dry sand (all), dry sand
                // grown on (three quarters), a bog's sphagnum (half) or trodden by a gate (a quarter), read apart in the vertex shader, its green how
                // much of it is grown over with grass the drawing does not have, its blue how much of it is a
                // landmark's concrete footing, its alpha how far a crop's tramline is, as a share of what is told
                colour: [
                    if vertex.bare_sand {
                        255
                    } else if vertex.moss {
                        128
                    } else if vertex.sand {
                        192
                    } else if vertex.trodden {
                        64
                    } else {
                        0
                    },
                    (vertex.grass * 255.0).round() as u8,
                    (vertex.footing * 255.0).round() as u8,
                    (vertex.tramline * 255.0).round() as u8,
                ],
                // its kind's red says whether it is a wood's floor (all) or how much of it is a groyne's stones (up
                // to half; the two never meet), its green how far into a bulb field it is, its blue and alpha which
                // way the beds lie
                kind: [
                    if vertex.floor {
                        255
                    } else {
                        (vertex.stones.clamp(0.0, 1.0) * 127.5).round() as u8
                    },
                    (vertex.bulbs * 255.0).round() as u8,
                    (vertex.bed_direction >> 8) as u8,
                    (vertex.bed_direction & 0xff) as u8,
                ],
                rock: vertex.rock,
                shore: [
                    (vertex.strand.clamp(0.0, 1.0) * 255.0).round() as u8,
                    (vertex.sea_mud.clamp(0.0, 1.0) * 255.0).round() as u8,
                    // a whole byte is pasture, a half one damp grassland
                    if vertex.pasture {
                        255
                    } else if vertex.damp {
                        DAMP_CODE
                    } else {
                        0
                    },
                    (vertex.earth_path.clamp(0.0, 1.0) * 255.0).round() as u8,
                ],
                field: [
                    if vertex.hay { 255 } else { 0 },
                    (vertex.carr * 255.0).round() as u8,
                    (vertex.reed_marsh.clamp(0.0, 1.0) * 255.0).round() as u8,
                    (vertex.orchard.clamp(0.0, 1.0) * 255.0).round() as u8,
                ],
            })
            .collect();
        let buffer = |label: &str, bytes: &[u8], usage: wgpu::BufferUsages| {
            let buffer = self.gpu.device.create_buffer(&wgpu::BufferDescriptor {
                label: Some(label),
                size: (bytes.len() as u64).next_multiple_of(4),
                usage: usage | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
            self.gpu.queue.write_buffer(&buffer, 0, bytes);
            buffer
        };
        let vertex_bytes: &[u8] = bytemuck::cast_slice(&vertices);
        let own_indices = mesh.own_indices.map(|mut indices| {
            let count = indices.len() as u32;
            // (what is written is whole words, and a corner is half of one)
            indices.resize(indices.len().next_multiple_of(2), 0);
            let bytes: &[u8] = bytemuck::cast_slice(&indices);
            (
                buffer("chunk indices", bytes, wgpu::BufferUsages::INDEX),
                count,
            )
        });
        let bytes = vertex_bytes.len() as u64
            + own_indices
                .as_ref()
                .map_or(0, |(_, count)| u64::from(*count) * 2);
        self.grounds.insert(
            key,
            GpuGround {
                vertices: buffer("chunk ground", vertex_bytes, wgpu::BufferUsages::VERTEX),
                own_indices,
                complete: mesh.complete,
                looks,
                bytes,
            },
        );
    }

    /// Makes the GPU hold the water on the ground as `seen` has it: nothing if it does, the rows that changed if it
    /// holds the picture before, or the whole of it.
    fn hold_wet_ground(&mut self, seen: &wet_ground::Seen) {
        if self.wet_held == seen.number {
            return;
        }
        let rows = if self.wet_held + 1 == seen.number {
            seen.rows.clone()
        } else {
            0..seen.down
        };
        // (a map past the most cells is dry there)
        let rows = rows.start..rows.end.min(wet_ground::MOST_ALONG);
        let across = seen.across.min(wet_ground::MOST_ALONG);
        if !rows.is_empty() {
            self.gpu.queue.write_texture(
                wgpu::TexelCopyTextureInfo {
                    texture: &self.wet_texture,
                    mip_level: 0,
                    origin: wgpu::Origin3d {
                        x: 0,
                        y: rows.start,
                        z: 0,
                    },
                    aspect: wgpu::TextureAspect::All,
                },
                &seen.bytes[(4 * seen.across * rows.start) as usize..],
                wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(4 * seen.across),
                    rows_per_image: Some(rows.len() as u32),
                },
                wgpu::Extent3d {
                    width: across,
                    height: rows.len() as u32,
                    depth_or_array_layers: 1,
                },
            );
        }
        self.wet_held = seen.number;
    }

    /// The memory the chunks' meshes take of the GPU's, in bytes, the shared triangles
    /// not counted.
    pub fn ground_bytes(&self) -> u64 {
        self.grounds.values().map(|ground| ground.bytes).sum()
    }

    pub fn remove_chunk(&mut self, key: Piece) {
        self.chunks.remove(&key);
        self.grounds.remove(&key);
        self.stands.remove(&key);
        self.waters.remove(&key);
        self.plants.remove(&key);
    }

    /// Replaces what grows in a chunk: its field as a texture, and where the chunk is. `None` for
    /// a chunk nothing grows in.
    pub fn set_plants(&mut self, key: Piece, field: Option<&PlantField>) {
        let Some(field) = field else {
            self.plants.remove(&key);
            return;
        };
        let across = PlantField::ACROSS as u32;
        let size = wgpu::Extent3d {
            width: across,
            height: across,
            depth_or_array_layers: 1,
        };
        let device = &self.gpu.device;
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("plant field"),
            size,
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba16Float,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });
        self.gpu.queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &texture,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            field.bytes(),
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(across * 8),
                rows_per_image: Some(across),
            },
            size,
        );
        let (east, north) = key.corner();
        let corner = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("plant chunk"),
            size: 16,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        self.gpu.queue.write_buffer(
            &corner,
            0,
            bytemuck::cast_slice(&[east as f32, north as f32, 0.0, 0.0]),
        );
        let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("plants"),
            layout: &self.plants_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(
                        &texture.create_view(&wgpu::TextureViewDescriptor::default()),
                    ),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: corner.as_entire_binding(),
                },
            ],
        });
        self.plants.insert(
            key,
            GpuPlants {
                looks: field.forms(),
                bind_group,
                _field: texture,
                _corner: corner,
                bytes: field.bytes().len() as u64 + 16,
            },
        );
    }

    /// Replaces a chunk's trees: one instance buffer for the chunk, and the buffer of
    /// the triangles of their shadows.
    pub fn set_trees(&mut self, key: Piece, stand: &Stand) {
        if stand.instances.is_empty() {
            self.stands.remove(&key);
            return;
        }
        let buffer = |label: &str, bytes: &[u8], usage: wgpu::BufferUsages| {
            let buffer = self.gpu.device.create_buffer(&wgpu::BufferDescriptor {
                label: Some(label),
                size: (bytes.len() as u64).next_multiple_of(4),
                usage: usage | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
            self.gpu.queue.write_buffer(&buffer, 0, bytes);
            buffer
        };
        let shadows: Vec<WorldGpuVertex> = stand
            .shadows
            .iter()
            .map(|vertex| WorldGpuVertex {
                position: vertex.position,
                uv: [0.0, 0.0],
                colour: vertex.colour,
                kind: [0; 4],
                rock: [0; 4],
                shore: [0; 4],
                field: [0; 4],
            })
            .collect();
        self.stands.insert(
            key,
            GpuStand {
                instances: stand.instances.clone(),
                shadows: buffer(
                    "chunk shadows",
                    bytemuck::cast_slice(&shadows),
                    wgpu::BufferUsages::VERTEX,
                ),
                shadow_vertices: shadows.len() as u32,
                bytes: (shadows.len() * std::mem::size_of::<WorldGpuVertex>()) as u64,
            },
        );
    }

    /// The memory the chunks' trees take of the GPU's, in bytes, and how many trees there are.
    pub fn tree_bytes(&self) -> (u64, u64) {
        (
            self.stands.values().map(|stand| stand.bytes).sum(),
            self.stands
                .values()
                .map(|stand| stand.instances.len() as u64)
                .sum(),
        )
    }

    /// Replaces a chunk's sharper picture, with its levels.
    pub fn set_detail(&mut self, key: Piece, levels: &[Image]) {
        let image = self.upload_picture(levels);
        self.details.insert(key, image);
    }

    pub fn remove_detail(&mut self, key: Piece) {
        self.details.remove(&key);
        if let Some(water) = self.waters.get_mut(&key) {
            water.detail = None;
        }
    }

    /// Replaces a chunk's water: its field (what the shader reads of each metre of it) and the
    /// chunk's own picture of where it is painted (`water_picture.rs`), with its levels; a chunk
    /// with no water has none.
    pub fn set_water(&mut self, key: Piece, water: Option<(&WaterField, &[Image])>) {
        let Some((field, cover)) = water else {
            self.waters.remove(&key);
            return;
        };
        let (texture, view) = self.field_texture(
            "water field",
            wgpu::TextureFormat::Rgba16Float,
            8,
            field.bytes(),
        );
        let (tide_texture, tide) = self.field_texture(
            "water tide",
            wgpu::TextureFormat::Rgba16Float,
            8,
            field.tide_bytes(),
        );
        let (currents, current_textures) = match field.current_bytes() {
            Some(bytes) => {
                let made = bytes.map(|bytes| {
                    self.field_texture(
                        "water current's parts",
                        wgpu::TextureFormat::Rgba16Float,
                        8,
                        bytes,
                    )
                });
                let views = made.each_ref().map(|(_, view)| view.clone());
                (
                    views,
                    Some(made.into_iter().map(|(texture, _)| texture).collect()),
                )
            }
            None => (
                [(); CURRENT_TEXTURES].map(|_| self.no_current.clone()),
                None,
            ),
        };
        let (shore, shore_texture) = match field.shore_bytes() {
            Some(bytes) => {
                let (texture, view) =
                    self.field_texture("water shore", wgpu::TextureFormat::Rg8Unorm, 2, bytes);
                (view, Some(texture))
            }
            None => (self.no_current.clone(), None),
        };
        let base = self.cover(&view, &tide, &currents, &shore, cover);
        let spray = (!field.spray_sites().is_empty()).then(|| {
            let buffer = wgpu::util::DeviceExt::create_buffer_init(
                &self.gpu.device,
                &wgpu::util::BufferInitDescriptor {
                    label: Some("spray sites"),
                    contents: bytemuck::cast_slice(field.spray_sites()),
                    usage: wgpu::BufferUsages::VERTEX,
                },
            );
            (buffer, field.spray_sites().len() as u32)
        });
        self.waters.insert(
            key,
            GpuWater {
                field: view,
                _field_texture: texture,
                tide,
                _tide_texture: tide_texture,
                currents,
                current_textures,
                shore,
                shore_texture,
                spray,
                base,
                detail: None,
            },
        );
    }

    /// Gives a chunk that has water a sharper picture of where it is painted, to go with its
    /// detail. Nothing if the chunk has no water here.
    pub fn set_water_detail(&mut self, key: Piece, cover: &[Image]) {
        let Some(water) = self.waters.get(&key) else {
            return;
        };
        let detail = self.cover(
            &water.field,
            &water.tide,
            &water.currents,
            &water.shore,
            cover,
        );
        if let Some(water) = self.waters.get_mut(&key) {
            water.detail = Some(detail);
        }
    }

    /// A texture of `WaterField::ACROSS` squared texels of `format`, `texel_bytes` each, from `bytes`.
    fn field_texture(
        &self,
        label: &str,
        format: wgpu::TextureFormat,
        texel_bytes: u32,
        bytes: &[u8],
    ) -> (wgpu::Texture, wgpu::TextureView) {
        let across = WaterField::ACROSS as u32;
        let size = wgpu::Extent3d {
            width: across,
            height: across,
            depth_or_array_layers: 1,
        };
        let texture = self.gpu.device.create_texture(&wgpu::TextureDescriptor {
            label: Some(label),
            size,
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });
        self.gpu.queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &texture,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            bytes,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(across * texel_bytes),
                rows_per_image: Some(across),
            },
            size,
        );
        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        (texture, view)
    }

    /// The look a chunk with water is drawn with besides its own while the wind makes a rough sea, or none.
    fn rough_sea(&self) -> looks::Looks {
        match self.water_world_wind {
            Some((wind, _)) if crate::storm::is_rough(wind.speed()) => looks::STORM,
            _ => 0,
        }
    }

    /// Whether the wind is strong enough for a storm's spray (`storm::strength`).
    fn storm_blows(&self) -> bool {
        self.water_world_wind
            .is_some_and(|(wind, _)| crate::storm::strength(wind.speed()) > 0.0)
    }

    /// The spray over every chunk of `runs` that has steep shores (`storm.wgsl`).
    fn draw_spray(&self, pass: &mut wgpu::RenderPass<'_>, runs: &[Run]) {
        let pipelines = self.ground_pipelines.best(looks::ALL);
        for run in runs {
            let Run::Mesh {
                surface,
                living: true,
                ..
            } = run
            else {
                continue;
            };
            let (key, image) = match *surface {
                Surface::Chunk(key) => (key, self.chunks.get(&key)),
                Surface::Detail(key) => (key, self.details.get(&key)),
            };
            let (Some(image), Some(water)) = (image, self.waters.get(&key)) else {
                continue;
            };
            let Some((sites, count)) = &water.spray else {
                continue;
            };
            pass.set_pipeline(&pipelines.spray);
            pass.set_bind_group(0, &image.bind_group, &[]);
            pass.set_bind_group(1, &self.view_group, &[]);
            pass.set_bind_group(2, &water.base.bind_group, &[]);
            pass.set_vertex_buffer(0, sites.slice(..));
            pass.draw(0..6, 0..*count);
        }
    }

    /// The picture of where water is painted, held together with a chunk's field, its tide and its sea's
    /// current's parts at the tides and of angled waves.
    fn cover(
        &self,
        field: &wgpu::TextureView,
        tide: &wgpu::TextureView,
        currents: &[wgpu::TextureView; CURRENT_TEXTURES],
        shore: &wgpu::TextureView,
        levels: &[Image],
    ) -> GpuCover {
        let texture = self.upload_levels(levels, "water picture");
        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        let bind_group = self
            .gpu
            .device
            .create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("water"),
                layout: &self.water_layout,
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: wgpu::BindingResource::TextureView(&view),
                    },
                    wgpu::BindGroupEntry {
                        binding: 1,
                        resource: wgpu::BindingResource::TextureView(field),
                    },
                    wgpu::BindGroupEntry {
                        binding: 2,
                        resource: wgpu::BindingResource::Sampler(&self.sampler),
                    },
                    wgpu::BindGroupEntry {
                        binding: 3,
                        resource: wgpu::BindingResource::Sampler(&self.field_sampler),
                    },
                    wgpu::BindGroupEntry {
                        binding: 4,
                        resource: wgpu::BindingResource::TextureView(tide),
                    },
                ]
                .into_iter()
                .chain(
                    currents
                        .iter()
                        .zip(0..)
                        .map(|(view, texture)| wgpu::BindGroupEntry {
                            binding: FIRST_CURRENT_BINDING + texture,
                            resource: wgpu::BindingResource::TextureView(view),
                        }),
                )
                .chain(std::iter::once(wgpu::BindGroupEntry {
                    binding: SHORE_BINDING,
                    resource: wgpu::BindingResource::TextureView(shore),
                }))
                .collect::<Vec<_>>(),
            });
        GpuCover {
            bind_group,
            _texture: texture,
            bytes: levels.iter().map(|image| image.pixels.len() as u64).sum(),
        }
    }

    /// The memory the chunks' water takes of the GPU's, in bytes: the chunks' own pictures and
    /// fields, and the sharper pictures of the detail.
    pub fn water_bytes(&self) -> (u64, u64) {
        // the field's four half floats and the tide's two, a texel
        let field = (WaterField::ACROSS * WaterField::ACROSS * (8 + 8)) as u64;
        let current = (WaterField::ACROSS * WaterField::ACROSS * 8 * CURRENT_TEXTURES) as u64;
        // how near a steep shore each texel is and how fresh, a byte each
        let shore = (WaterField::ACROSS * WaterField::ACROSS * 2) as u64;
        (
            self.waters
                .values()
                .map(|water| {
                    water.base.bytes
                        + field
                        + if water.current_textures.is_some() {
                            current
                        } else {
                            0
                        }
                        + if water.shore_texture.is_some() {
                            shore
                        } else {
                            0
                        }
                })
                .sum(),
            self.waters
                .values()
                .filter_map(|water| water.detail.as_ref().map(|cover| cover.bytes))
                .sum(),
        )
    }

    fn upload_picture(&self, levels: &[Image]) -> GpuImage {
        upload_picture(&self.gpu, &self.picture_layout, &self.sampler, levels)
    }

    /// What the renderer holds of the GPU's memory, by holder, in bytes: what it made itself and
    /// knows the size of. Not in it: the copies the uploads pass through, the pipelines, and what
    /// the driver keeps for itself.
    pub fn held(&self) -> Vec<(&'static str, u64)> {
        let pictures = |images: &HashMap<Piece, GpuImage>| -> u64 {
            images.values().map(|image| image.bytes).sum()
        };
        let (water, water_detail) = self.water_bytes();
        // four bytes of colour and four of depth a sample
        let frame = self.samples.as_ref().map_or(0, |samples| {
            u64::from(samples.width) * u64::from(samples.height) * u64::from(SAMPLES) * 8
        }) + self.world_target.as_ref().map_or(0, |world| {
            u64::from(world.width) * u64::from(world.height) * 4
        });
        vec![
            ("the chunks' pictures", pictures(&self.chunks)),
            ("the animals", self.animals.bytes()),
            ("their sharper pictures", pictures(&self.details)),
            ("the meshes", self.ground_bytes()),
            ("the trees", self.tree_bytes().0),
            (
                "the landmarks and the birds",
                self.modelled
                    .iter()
                    .map(|(.., count)| {
                        u64::from(*count) * std::mem::size_of::<WorldGpuVertex>() as u64
                    })
                    .sum(),
            ),
            (
                "their pictures",
                self.model_pictures
                    .iter()
                    .map(|picture| picture.bytes)
                    .sum(),
            ),
            ("the timber props", self.props.held()),
            (
                "the plants' fields",
                self.plants.values().map(|plants| plants.bytes).sum(),
            ),
            ("the frame's tufts", self.tufts.bytes()),
            ("the water's fields and pictures", water),
            ("the water's sharper pictures", water_detail),
            (
                "the palette, the scale and the paper",
                self.images.iter().flatten().map(|image| image.bytes).sum(),
            ),
            ("the frame's samples", frame),
            (
                "the passes' pictures of the frame",
                self.passes.as_ref().map_or(0, PassGpu::bytes),
            ),
            (
                "the frame's own vertices and trees",
                [&self.screen_buffer, &self.world_buffer, &self.frame_trees]
                    .into_iter()
                    .flatten()
                    .map(|(_, size)| *size)
                    .sum(),
            ),
        ]
    }

    /// Keeps a buffer for each kind of landmark and of bird in `draws`: the one held while its triangles are
    /// the same, the same one written again when they are others but as many (the birds, which move every
    /// frame), a new one when they are more or fewer; a kind no longer drawn is dropped.
    fn keep_modelled(&mut self, draws: &[Draw]) {
        let wanted: Vec<(Pictured, &Arc<[ModelledVertex]>)> = draws
            .iter()
            .filter_map(|draw| match draw {
                Draw::Modelled(kind, triangles) => Some((*kind, triangles)),
                _ => None,
            })
            .collect();
        let held = std::mem::take(&mut self.modelled);
        self.modelled = wanted
            .into_iter()
            .map(|(kind, triangles)| {
                let of_kind = held.iter().find(|(held_kind, ..)| *held_kind == kind);
                if let Some((_, held, buffer, count)) = of_kind {
                    if Arc::ptr_eq(held, triangles) {
                        return (kind, held.clone(), buffer.clone(), *count);
                    }
                }
                let vertices: Vec<WorldGpuVertex> = triangles
                    .iter()
                    .map(|vertex| WorldGpuVertex {
                        position: vertex.position,
                        uv: vertex.uv,
                        colour: vertex.colour,
                        kind: [0; 4],
                        rock: [0; 4],
                        shore: [0; 4],
                        field: [0; 4],
                    })
                    .collect();
                let buffer = match of_kind {
                    Some((.., buffer, count)) if *count as usize == vertices.len() => {
                        self.gpu
                            .queue
                            .write_buffer(buffer, 0, bytemuck::cast_slice(&vertices));
                        buffer.clone()
                    }
                    _ => wgpu::util::DeviceExt::create_buffer_init(
                        &self.gpu.device,
                        &wgpu::util::BufferInitDescriptor {
                            label: Some("models"),
                            contents: bytemuck::cast_slice(&vertices),
                            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
                        },
                    ),
                };
                (kind, triangles.clone(), buffer, vertices.len() as u32)
            })
            .collect();
    }

    /// A texture of a picture and its smaller levels.
    fn upload_levels(&self, levels: &[Image], label: &str) -> wgpu::Texture {
        upload_levels(&self.gpu, levels, label)
    }

    /// Draws the list into `target`, which is `width` by `height` pixels.
    pub fn draw(&mut self, target: &wgpu::TextureView, width: u32, height: u32, draws: &[Draw]) {
        self.keep_modelled(draws);
        self.animals.prepare(
            &self.gpu.device,
            &self.gpu.queue,
            draws.iter().find_map(|draw| match draw {
                Draw::Animals(animals) => Some(&**animals),
                _ => None,
            }),
        );
        self.props.keep(&self.gpu.device, draws);
        if self.by_looks {
            self.take_versions(draws);
        }
        // the looks to draw what has `looks` with
        let by_looks = self.by_looks;
        let wanted = |looks: Looks| if by_looks { looks } else { looks::ALL };
        // the world is drawn at its own size (`Draw::WorldScale`), and stretched over the window after
        let world_scale = draws.iter().find_map(|draw| match draw {
            Draw::WorldScale(scale) => Some(*scale),
            _ => None,
        });
        let (world_width, world_height) = world_scale.map_or((width, height), |scale| {
            crate::screen::world_size(f64::from(width), f64::from(height), scale)
        });
        let Listed {
            screen: screen_vertices,
            world: world_vertices,
            trees: frame_trees,
            runs,
            view,
        } = self.vertices_and_runs((world_width, world_height), (width, height), draws);
        if let Some(view) = view {
            self.gpu
                .queue
                .write_buffer(&self.view_buffer, 0, bytemuck::bytes_of(&view));
        }
        // a new wind is a few hundred bytes written over the old: nothing else changes with it
        let (wind, look, shelter, tides) = match draws.iter().find_map(|draw| match draw {
            Draw::Water {
                carried,
                look,
                shelter,
                tides,
                days_since_storm,
                ..
            } => Some(((carried.wind(), *days_since_storm), look, shelter, *tides)),
            _ => None,
        }) {
            Some((wind, look, shelter, tides)) => {
                (Some(wind), Some(look), Some(shelter), Some(tides))
            }
            None => (None, None, None, None),
        };
        // the map's tides of the sea's current, after the shelter's place: they change with the days since a
        // storm
        if let Some(tides) = tides.filter(|tides| self.water_tides != Some(*tides)) {
            self.gpu.queue.write_buffer(
                &self.water_world_buffer,
                ((water_shader::WIND_VECS + 1) * 16) as u64,
                bytemuck::cast_slice(&water_shader::tides(&tides)),
            );
            self.water_tides = Some(tides);
        }
        // whether there is slate anywhere, after the tides
        let slate = self
            .grounds
            .values()
            .any(|ground| looks::has_slate(ground.looks));
        if slate != self.water_slate {
            self.gpu.queue.write_buffer(
                &self.water_world_buffer,
                ((water_shader::WORLD_VECS - 1) * 16) as u64,
                bytemuck::cast_slice(&[[f32::from(slate), 0.0, 0.0, 0.0]]),
            );
            self.water_slate = slate;
        }
        // a new shelter (the wind turned, or a chunk changed) is 64 kB written over the old
        if let Some(shelter) = shelter.filter(|shelter| {
            !self
                .shelter
                .as_ref()
                .is_some_and(|held| Arc::ptr_eq(held, shelter))
        }) {
            let across = shelter::ACROSS as u32;
            self.gpu.queue.write_texture(
                wgpu::TexelCopyTextureInfo {
                    texture: &self.shelter_texture,
                    mip_level: 0,
                    origin: wgpu::Origin3d::ZERO,
                    aspect: wgpu::TextureAspect::All,
                },
                shelter.bytes(),
                wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(across),
                    rows_per_image: Some(across),
                },
                wgpu::Extent3d {
                    width: across,
                    height: across,
                    depth_or_array_layers: 1,
                },
            );
            self.gpu.queue.write_buffer(
                &self.water_world_buffer,
                (water_shader::WIND_VECS * 16) as u64,
                bytemuck::cast_slice(&shelter.place()),
            );
            self.shelter = Some(Arc::clone(shelter));
        }
        // a new look is as small a write, after the wind's numbers, and changes nothing else
        if let Some(look) = look.filter(|look| self.water_look.as_ref() != Some(*look)) {
            self.gpu.queue.write_buffer(
                &self.water_world_buffer,
                (water_shader::WORLD_VECS * 16) as u64,
                bytemuck::cast_slice(&look.words()),
            );
            self.water_look = Some(look.clone());
        }
        if let Some(wind) = wind.filter(|wind| self.water_world_wind != Some(*wind)) {
            self.gpu.queue.write_buffer(
                &self.water_world_buffer,
                0,
                bytemuck::cast_slice(&water_shader::world(wind.0, wind.1)),
            );
            self.water_world_wind = Some(wind);
        }
        upload(
            &self.gpu,
            &mut self.screen_buffer,
            "screen vertices",
            &screen_vertices,
        );
        upload(
            &self.gpu,
            &mut self.world_buffer,
            "world vertices",
            &world_vertices,
        );
        upload(
            &self.gpu,
            &mut self.frame_trees,
            "frame trees",
            &frame_trees,
        );
        match world_scale {
            Some(_)
                if self.world_target.as_ref().is_none_or(|held| {
                    (held.width, held.height) != (world_width, world_height)
                }) =>
            {
                let view = self
                    .gpu
                    .device
                    .create_texture(&wgpu::TextureDescriptor {
                        label: Some("the world at fewer pixels"),
                        size: wgpu::Extent3d {
                            width: world_width,
                            height: world_height,
                            depth_or_array_layers: 1,
                        },
                        mip_level_count: 1,
                        sample_count: 1,
                        dimension: wgpu::TextureDimension::D2,
                        format: self.target_format,
                        usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                            | wgpu::TextureUsages::TEXTURE_BINDING,
                        view_formats: &[],
                        texture_binding_view_dimension: None,
                    })
                    .create_view(&wgpu::TextureViewDescriptor::default());
                let bind_group = self
                    .gpu
                    .device
                    .create_bind_group(&wgpu::BindGroupDescriptor {
                        label: Some("the world at fewer pixels"),
                        layout: &self.picture_layout,
                        entries: &[
                            wgpu::BindGroupEntry {
                                binding: 0,
                                resource: wgpu::BindingResource::TextureView(&view),
                            },
                            wgpu::BindGroupEntry {
                                binding: 1,
                                resource: wgpu::BindingResource::Sampler(&self.sampler),
                            },
                        ],
                    });
                self.world_target = Some(WorldTarget {
                    view,
                    bind_group,
                    width: world_width,
                    height: world_height,
                });
            }
            Some(_) => {}
            None => self.world_target = None,
        }
        let (width, height) = (world_width, world_height);
        if self
            .samples
            .as_ref()
            .is_none_or(|held| (held.width, held.height) != (width, height))
        {
            let texture = |format: wgpu::TextureFormat, usage: wgpu::TextureUsages| {
                self.gpu
                    .device
                    .create_texture(&wgpu::TextureDescriptor {
                        label: Some("frame samples"),
                        size: wgpu::Extent3d {
                            width,
                            height,
                            depth_or_array_layers: 1,
                        },
                        mip_level_count: 1,
                        sample_count: SAMPLES,
                        dimension: wgpu::TextureDimension::D2,
                        format,
                        usage,
                        view_formats: &[],
                        texture_binding_view_dimension: None,
                    })
                    .create_view(&wgpu::TextureViewDescriptor::default())
            };
            self.samples = Some(Samples {
                colour: texture(self.target_format, wgpu::TextureUsages::RENDER_ATTACHMENT),
                // the depth can be read by a pass over the frame (`passes_gpu.rs`)
                depth: texture(
                    DEPTH_FORMAT,
                    wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
                ),
                width,
                height,
            });
        }
        if let Some(seen) = draws.iter().find_map(|draw| match draw {
            Draw::WetGround(seen) => Some(seen),
            _ => None,
        }) {
            self.hold_wet_ground(seen);
        }
        // a pass over the frame, if one is on: the colour is resolved into a texture of its own and the depth is kept
        let plan = draws.iter().find_map(|draw| match draw {
            Draw::Passes(plan) if plan.any() => Some(plan),
            _ => None,
        });
        if let Some(plan) = plan {
            let passes = self.passes.get_or_insert_with(|| {
                PassGpu::new(
                    &self.gpu.device,
                    self.target_format,
                    &self.cloud_map,
                    &self.wet_texture,
                )
            });
            passes.scene(&self.gpu.device, (width, height));
            passes.write(&self.gpu.queue, plan);
            if let Some(field) = &plan.ground_shadow {
                crate::frame_spans::timed("upload ground shadow", || {
                    passes.hold_ground(&self.gpu.device, &self.gpu.queue, field)
                });
            }
            crate::frame_spans::timed("upload dew shade", || {
                passes.hold_dew_shade(&self.gpu.device, &self.gpu.queue, plan.dew_shade.as_ref())
            });
            if let Some(field) = &plan.fog_ground {
                crate::frame_spans::timed("upload fog ground", || {
                    passes.hold_fog(&self.gpu.device, &self.gpu.queue, field)
                });
            }
        }
        let samples = self
            .samples
            .as_ref()
            .unwrap_or_else(|| unreachable!("made just above"));
        // where the finished world goes: the window, or the world's own target to be stretched over it
        let window = target;
        let target = self
            .world_target
            .as_ref()
            .map_or(window, |world| &world.view);
        let resolved = match (plan, &self.passes) {
            (Some(_), Some(passes)) => passes.scene_target(),
            _ => target,
        };
        let mut encoder = self
            .gpu
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("frame"),
            });
        // the frame's tufts are made first, for all the chunks at once
        let growing: Vec<(usize, Growing)> = runs
            .iter()
            .filter_map(|run| match run {
                Run::Plants { surface, draw } => match (surface, &draws[*draw]) {
                    (Surface::Chunk(key) | Surface::Detail(key), Draw::Plants { blocks, .. }) => {
                        let plants = self.plants.get(key)?;
                        Some((
                            *draw,
                            Growing {
                                pipeline: &self.plants_pipelines.best(wanted(plants.looks)).make,
                                field: &plants.bind_group,
                                blocks,
                            },
                        ))
                    }
                    _ => None,
                },
                _ => None,
            })
            .collect();
        let (draws_of, growing): (Vec<usize>, Vec<Growing>) = growing.into_iter().unzip();
        let timestamps = if growing.is_empty() {
            None
        } else {
            self.timer
                .as_mut()
                .and_then(|timer| timer.writes_compute("make tufts"))
        };
        let made = self.tufts.make(
            &self.gpu,
            &mut encoder,
            timestamps,
            &self.view_group,
            &growing,
        );
        let made: HashMap<usize, _> = draws_of.into_iter().zip(made).collect();
        // what is drawn into the frame itself: up to where the rest is drawn when the frame is finished
        let frame_end = runs
            .iter()
            .position(|run| matches!(run, Run::Over))
            .unwrap_or(runs.len());
        // with a pass over the frame on, the plants (the last of the world) are drawn in a pass of their own,
        // after the depth is read: to the occlusion and the depth of field a field of tufts is its ground
        let plants_from = plan.and_then(|_| {
            runs[..frame_end]
                .iter()
                .position(|run| matches!(run, Run::Plants { .. }))
        });
        let world_end = plants_from.unwrap_or(frame_end);
        // no hour is set: the drawing's own light, whose shadows are drawn over the ground with the things
        let drawn_light = !draws.iter().any(|draw| matches!(draw, Draw::Light(_)));
        let parts = [0..world_end, world_end..frame_end];
        let parts = &parts[..if plants_from.is_some() { 2 } else { 1 }];
        let [red, green, blue] = BACKGROUND.map(|channel| f64::from(channel) / 255.0);
        for (index, part) in parts.iter().enumerate() {
            let (first, last) = (index == 0, index + 1 == parts.len());
            let label = if index == 0 { "frame" } else { "frame: plants" };
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some(label),
                timestamp_writes: self.timer.as_mut().and_then(|timer| timer.writes(label)),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &samples.colour,
                    depth_slice: None,
                    resolve_target: last.then_some(resolved),
                    ops: wgpu::Operations {
                        load: if first {
                            wgpu::LoadOp::Clear(wgpu::Color {
                                r: red,
                                g: green,
                                b: blue,
                                a: 1.0,
                            })
                        } else {
                            wgpu::LoadOp::Load
                        },
                        // only the resolved picture is wanted, and the samples for the part that follows
                        store: if last {
                            wgpu::StoreOp::Discard
                        } else {
                            wgpu::StoreOp::Store
                        },
                    },
                })],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &samples.depth,
                    depth_ops: Some(wgpu::Operations {
                        // nothing is nearer than the near distance, where the depth is 1; 0 is infinitely far
                        load: if first {
                            wgpu::LoadOp::Clear(0.0)
                        } else {
                            wgpu::LoadOp::Load
                        },
                        // kept only for a pass over the frame to read, which it does after the first part, and, for
                        // a fog, once more when all is drawn
                        store: if plan.is_some() && first
                            || plan.is_some_and(|plan| plan.air_to_plants)
                        {
                            wgpu::StoreOp::Store
                        } else {
                            wgpu::StoreOp::Discard
                        },
                    }),
                    stencil_ops: None,
                }),
                ..wgpu::RenderPassDescriptor::default()
            });
            // the spray of a storm is drawn over all the ground, so after the last of its meshes
            let last_mesh = runs[part.clone()]
                .iter()
                .rposition(|run| matches!(run, Run::Mesh { living: true, .. }));
            for (at, run) in runs[part.clone()].iter().enumerate() {
                match run {
                    // drawn when the frame is finished, and the frame's own runs end before it
                    Run::Over | Run::Stretch { .. } => {}
                    Run::Picture { slot, vertices } => {
                        if let (Some(image), Some((buffer, _))) =
                            (&self.images[slot_index(*slot)], &self.screen_buffer)
                        {
                            pass.set_pipeline(&self.screen_picture_pipeline);
                            pass.set_vertex_buffer(0, buffer.slice(..));
                            pass.set_bind_group(0, &image.bind_group, &[]);
                            pass.draw(vertices.clone(), 0..1);
                        }
                    }
                    Run::Flat { vertices } => {
                        if let Some((buffer, _)) = &self.screen_buffer {
                            pass.set_pipeline(&self.screen_flat_pipeline);
                            pass.set_vertex_buffer(0, buffer.slice(..));
                            pass.draw(vertices.clone(), 0..1);
                        }
                    }
                    Run::Tint { vertices } => {
                        if let Some((buffer, _)) = &self.screen_buffer {
                            pass.set_pipeline(&self.screen_tint_pipeline);
                            pass.set_vertex_buffer(0, buffer.slice(..));
                            pass.draw(vertices.clone(), 0..1);
                        }
                    }
                    Run::Mesh {
                        surface,
                        living,
                        stride,
                    } => {
                        let (key, image) = match *surface {
                            Surface::Chunk(key) => (key, self.chunks.get(&key)),
                            Surface::Detail(key) => (key, self.details.get(&key)),
                        };
                        if let (Some(image), Some(ground)) = (image, self.grounds.get(&key)) {
                            let rough = if *living && self.waters.contains_key(&key) {
                                self.rough_sea()
                            } else {
                                0
                            };
                            let pipelines =
                                self.ground_pipelines.best(wanted(ground.looks | rough));
                            // the water of a chunk that has some is painted over its picture
                            match living.then(|| self.waters.get(&key)).flatten() {
                                Some(water) => {
                                    let cover = match surface {
                                        Surface::Detail(_) => water.detail.as_ref(),
                                        Surface::Chunk(_) => None,
                                    }
                                    .unwrap_or(&water.base);
                                    pass.set_pipeline(&pipelines.water);
                                    pass.set_bind_group(2, &cover.bind_group, &[]);
                                }
                                None => pass.set_pipeline(&pipelines.dry),
                            }
                            pass.set_bind_group(0, &image.bind_group, &[]);
                            pass.set_bind_group(1, &self.view_group, &[]);
                            pass.set_vertex_buffer(0, ground.vertices.slice(..));
                            // the coarsest held that is no coarser than asked, or its own if they are fewer
                            let shared = self
                                .shared_indices
                                .iter()
                                .rev()
                                .find(|(held, _, _)| ground.complete && held <= stride)
                                .map(|(_, indices, count)| (indices, *count));
                            let own = ground
                                .own_indices
                                .as_ref()
                                .map(|(indices, count)| (indices, *count));
                            let fewest = own
                                .into_iter()
                                .chain(shared)
                                .min_by_key(|(_, count)| *count);
                            if let Some((indices, count)) = fewest {
                                pass.set_index_buffer(indices.slice(..), wgpu::IndexFormat::Uint16);
                                pass.draw_indexed(0..count, 0, 0..1);
                            }
                        }
                    }
                    // with a sun, the shadows are cast by it over the frame (`passes_gpu.rs`)
                    Run::Shadows { .. } if plan.is_some_and(|plan| plan.masks_the_trees()) => {}
                    Run::Shadows { piece, vertices } => {
                        if let Some(stand) = self.stands.get(piece) {
                            pass.set_pipeline(&self.drawn_shadow_pipeline);
                            pass.set_bind_group(1, &self.view_group, &[]);
                            pass.set_vertex_buffer(0, stand.shadows.slice(..));
                            pass.draw(0..stand.shadow_vertices.min(*vertices), 0..1);
                        }
                    }
                    Run::Trees { drawn, first } => {
                        if let Some((frame_trees, _)) = &self.frame_trees {
                            pass.set_bind_group(1, &self.view_group, &[]);
                            pass.set_vertex_buffer(1, frame_trees.slice(..));
                            // the trunk, for the trees that have one; then every crown not seen near as
                            // one quad turned to the camera, its ball worked out in its pixels; a tree in
                            // full (the first) is its parts seen near instead, its wood with them
                            let held = |trees: Range<u32>| first + trees.start..first + trees.end;
                            let near = drawn.near();
                            let trunks = near.end.min(drawn.trunks)..drawn.trunks;
                            if !trunks.is_empty() {
                                pass.set_pipeline(&self.tree_pipelines.trunk);
                                pass.set_vertex_buffer(0, self.trunk_shape.points.slice(..));
                                pass.set_index_buffer(
                                    self.trunk_shape.triangles.slice(..),
                                    wgpu::IndexFormat::Uint16,
                                );
                                pass.draw_indexed(
                                    0..self.trunk_shape.triangle_indices,
                                    0,
                                    held(trunks),
                                );
                            }
                            let far = drawn.far();
                            if !far.is_empty() {
                                pass.set_pipeline(&self.tree_pipelines.far_crown);
                                pass.set_vertex_buffer(0, frame_trees.slice(..));
                                pass.draw(0..6, held(far));
                            }
                            if !near.is_empty() {
                                pass.set_pipeline(&self.tree_pipelines.near);
                                pass.set_vertex_buffer(0, frame_trees.slice(..));
                                // the widest with every leaf; the rest with fewer, drawn from the
                                // vertices after a full tree's, which is how the shader knows them
                                let leafy = near.start..near.end.min(drawn.leafy.max(near.start));
                                let few = leafy.end..near.end;
                                if !leafy.is_empty() {
                                    pass.draw(0..trees_shader::NEAR_VERTICES, held(leafy));
                                }
                                if !few.is_empty() {
                                    pass.draw(
                                        trees_shader::NEAR_VERTICES
                                            ..trees_shader::NEAR_VERTICES
                                                + trees_shader::FEW_LEAVES_VERTICES,
                                        held(few),
                                    );
                                }
                            }
                        }
                    }
                    Run::SunShadows { .. } => {}
                    Run::Plants { surface, draw } => {
                        let image = match surface {
                            Surface::Chunk(key) => self.chunks.get(key),
                            Surface::Detail(key) => self.details.get(key),
                        };
                        let (Surface::Chunk(key) | Surface::Detail(key)) = surface;
                        if let (Some(image), Some(plants), Some(tufts), Some(blocks)) = (
                            image,
                            self.plants.get(key),
                            self.tufts.draw_group(),
                            made.get(draw),
                        ) {
                            let pipelines = self.plants_pipelines.best(wanted(plants.looks));
                            pass.set_bind_group(0, &image.bind_group, &[]);
                            pass.set_bind_group(1, &self.view_group, &[]);
                            pass.set_bind_group(2, tufts, &[]);
                            // the strips, then the triangles: one change of pipeline a chunk
                            for as_triangles in [false, true] {
                                let mut chosen = false;
                                for block in blocks
                                    .iter()
                                    .filter(|block| block.as_triangles == as_triangles)
                                {
                                    let first = block.first;
                                    let last = first + block.count;
                                    if !chosen {
                                        pass.set_pipeline(if as_triangles {
                                            &pipelines.triangles
                                        } else {
                                            &pipelines.strips
                                        });
                                        chosen = true;
                                    }
                                    if as_triangles {
                                        pass.draw(
                                            first * TRIANGLE_VERTICES..last * TRIANGLE_VERTICES,
                                            0..1,
                                        );
                                    } else {
                                        pass.draw(0..TUFT_VERTICES, first..last);
                                    }
                                }
                            }
                        }
                    }
                    Run::Props {
                        piece,
                        footprint,
                        gone,
                    } => {
                        pass.set_pipeline(&self.props_pipeline);
                        pass.set_bind_group(1, &self.view_group, &[]);
                        self.props.draw(&mut pass, *piece, *footprint, *gone);
                    }
                    Run::Modelled { kind } => {
                        if let Some((_, _, buffer, count)) =
                            self.modelled.iter().find(|(held, ..)| held == kind)
                        {
                            pass.set_pipeline(&self.modelled_pipeline);
                            pass.set_bind_group(
                                0,
                                &self.model_pictures[kind.place()].bind_group,
                                &[],
                            );
                            pass.set_bind_group(1, &self.view_group, &[]);
                            pass.set_vertex_buffer(0, buffer.slice(..));
                            pass.draw(0..*count, 0..1);
                        }
                    }
                    Run::Animals => self.animals.draw(&mut pass, &self.view_group, drawn_light),
                    Run::Rain(layers) => {
                        pass.set_pipeline(&self.rain_pipeline);
                        pass.set_bind_group(1, &self.view_group, &[]);
                        for layer in layers.iter().filter(|layer| !layer.is_empty()) {
                            pass.draw(0..6, layer.clone());
                        }
                    }
                    Run::Solid { vertices }
                    | Run::Overlay { vertices }
                    | Run::Through { vertices } => {
                        let pipeline = match run {
                            Run::Solid { .. } => &self.solid_pipeline,
                            Run::Through { .. } => &self.through_pipeline,
                            _ => &self.overlay_pipeline,
                        };
                        if let Some((buffer, _)) = &self.world_buffer {
                            pass.set_pipeline(pipeline);
                            pass.set_bind_group(1, &self.view_group, &[]);
                            pass.set_vertex_buffer(0, buffer.slice(..));
                            pass.draw(vertices.clone(), 0..1);
                        }
                    }
                }
                if Some(at) == last_mesh && self.storm_blows() {
                    self.draw_spray(&mut pass, &runs[part.clone()]);
                }
            }
            drop(pass);
            if let (true, Some(plan), Some(passes)) = (first, plan, &self.passes) {
                passes.read_depth(
                    &self.gpu.device,
                    &mut encoder,
                    &samples.depth,
                    self.timer.as_mut(),
                );
                if plan.masks_the_trees() {
                    // the trees whose shadows are asked for, in the frame's trees, and the ground's
                    let casting = runs
                        .iter()
                        .filter_map(|run| match run {
                            Run::SunShadows { trees } => Some(trees.clone()),
                            _ => None,
                        })
                        .collect();
                    passes.draw_shadows(
                        &self.gpu.device,
                        &mut encoder,
                        self.frame_trees
                            .as_ref()
                            .map(|(buffer, _)| (buffer, casting)),
                        runs.iter()
                            .any(|run| matches!(run, Run::Animals))
                            .then(|| self.animals.shadows())
                            .flatten(),
                        plan.ground_shadow.is_some(),
                        self.timer.as_mut(),
                    );
                }
            }
        }
        if let (Some(plan), Some(passes)) = (plan, &self.passes) {
            passes.record(
                &self.gpu.device,
                &mut encoder,
                target,
                &samples.depth,
                plan,
                self.timer.as_mut(),
            );
        }
        if let (Some(world), Some((buffer, _))) = (&self.world_target, &self.screen_buffer) {
            let stretched = runs.iter().find_map(|run| match run {
                Run::Stretch { vertices } => Some(vertices.clone()),
                _ => None,
            });
            if let Some(vertices) = stretched {
                let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: Some("the world stretched"),
                    timestamp_writes: self
                        .timer
                        .as_mut()
                        .and_then(|timer| timer.writes("the world stretched")),
                    color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                        view: window,
                        depth_slice: None,
                        resolve_target: None,
                        ops: wgpu::Operations {
                            // every pixel is drawn over: nothing of the window's last frame is read
                            load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                            store: wgpu::StoreOp::Store,
                        },
                    })],
                    ..wgpu::RenderPassDescriptor::default()
                });
                pass.set_pipeline(&self.over_picture_pipeline);
                pass.set_vertex_buffer(0, buffer.slice(..));
                pass.set_bind_group(0, &world.bind_group, &[]);
                pass.draw(vertices, 0..1);
            }
        }
        let target = window;
        if let Some(first) = runs.iter().position(|run| matches!(run, Run::Over)) {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("over the frame"),
                timestamp_writes: self
                    .timer
                    .as_mut()
                    .and_then(|timer| timer.writes("over the frame")),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: target,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Load,
                        store: wgpu::StoreOp::Store,
                    },
                })],
                ..wgpu::RenderPassDescriptor::default()
            });
            if let Some((buffer, _)) = &self.screen_buffer {
                pass.set_vertex_buffer(0, buffer.slice(..));
                for run in &runs[first + 1..] {
                    match run {
                        Run::Picture { slot, vertices } => {
                            if let Some(image) = &self.images[slot_index(*slot)] {
                                pass.set_pipeline(&self.over_picture_pipeline);
                                pass.set_bind_group(0, &image.bind_group, &[]);
                                pass.draw(vertices.clone(), 0..1);
                            }
                        }
                        Run::Flat { vertices } => {
                            pass.set_pipeline(&self.over_flat_pipeline);
                            pass.draw(vertices.clone(), 0..1);
                        }
                        // only what is in window pixels is drawn over the frame
                        _ => {}
                    }
                }
            }
        }
        if let Some(timer) = &mut self.timer {
            timer.resolve(&mut encoder);
        }
        self.gpu.queue.submit([encoder.finish()]);
        if let Some(timer) = &mut self.timer {
            timer.submitted();
        }
    }

    /// The vertices the draws are made of (those in window pixels, and those in
    /// the world), the runs of them in order, and the camera's rows if the list has a camera.
    /// The vertices and runs of `draws`: what is in window pixels up to `Draw::Over` is in the world's
    /// (`world`, `Draw::WorldScale`), and after it in the window's.
    fn vertices_and_runs(&self, world: (u32, u32), window: (u32, u32), draws: &[Draw]) -> Listed {
        let (mut width, mut height) = world;
        let mut screen = Vec::new();
        let mut world = Vec::new();
        let mut trees = Vec::new();
        let mut walking = false;
        let mut runs = Vec::new();
        let mut view = None;
        let mut living = false;
        let world_vertex = |vertex: &WorldVertex| WorldGpuVertex {
            position: vertex.position,
            uv: [0.0, 0.0],
            colour: vertex.colour,
            kind: [0; 4],
            rock: [0; 4],
            shore: [0; 4],
            field: [0; 4],
        };
        for (index, draw) in draws.iter().enumerate() {
            let first = screen.len() as u32;
            let first_world = world.len() as u32;
            match draw {
                Draw::View(camera, steps) => {
                    walking = camera.pass_view().view.walking;
                    let rows = camera.view_rows(f64::from(width), f64::from(height));
                    view = Some(ViewUniform {
                        position: rows.position,
                        row_x: rows.row_x,
                        row_y: rows.row_y,
                        row_depth: rows.row_depth,
                        light: {
                            let [east, north, up] = trees::light_direction();
                            [east, north, up, trees::lit_cosine()]
                        },
                        tones: [
                            trees::LIT_WHITE as f32,
                            trees::UNDERSIDE_KEEPS as f32,
                            trees::UNDERSIDE_BELOW as f32,
                            trees::OUTLINE_WIDTH_METRES as f32,
                        ],
                        water: [0.0; 4],
                        detail: steps.detail_words(),
                        wind: [0.0; 4],
                        carried: CarriedWords::default(),
                        weather: [0.0; 4],
                        air: AirWords::default(),
                        clouds: CloudWords::default(),
                        plants: plants::words(camera.pixels_per_metre_at(1.0), steps),
                        sun: [1.0; 4],
                        ground: [
                            crate::sun::sky_share(drawn_light_elevation()) as f32,
                            1.0,
                            1.0,
                            1.0,
                        ],
                        shower: ShowerWords::default(),
                    });
                }
                Draw::Quad { slot, rect } => {
                    screen.extend(quad(*rect, [0.0, 0.0, 1.0, 1.0], width, height));
                    runs.push(Run::Picture {
                        slot: *slot,
                        vertices: first..first + 6,
                    });
                }
                Draw::Ground { slot, corners } => {
                    let corner = |Corner {
                                      position,
                                      depth,
                                      uv,
                                  }: &Corner| ScreenVertex {
                        position: clip(position[0], position[1], *depth, width, height),
                        uv: *uv,
                        colour: [255; 4],
                    };
                    for third in 1..corners.len() - 1 {
                        screen.extend([
                            corner(&corners[0]),
                            corner(&corners[third]),
                            corner(&corners[third + 1]),
                        ]);
                    }
                    runs.push(Run::Picture {
                        slot: *slot,
                        vertices: first..screen.len() as u32,
                    });
                }
                Draw::Passes(_) => {}
                Draw::Over => {
                    runs.push(Run::Over);
                    (width, height) = window;
                }
                Draw::WorldScale(_) => {
                    let (window_width, window_height) = window;
                    let whole = PixelRect {
                        left: 0.0,
                        top: 0.0,
                        width: f64::from(window_width),
                        height: f64::from(window_height),
                    };
                    screen.extend(quad(
                        whole,
                        [0.0, 0.0, 1.0, 1.0],
                        window_width,
                        window_height,
                    ));
                    runs.push(Run::Stretch {
                        vertices: first..first + 6,
                    });
                }
                Draw::Weather(weather, words, shower) => {
                    if let Some(view) = &mut view {
                        view.shower = *shower;
                        view.weather = [
                            weather.cover_between_cells() as f32,
                            weather.rain() as f32,
                            if walking { 1.0 } else { 0.0 },
                            weather.wetness() as f32,
                        ];
                        view.air = AirWords::of(weather);
                        let [ray_x, ray_y, ray_base] = clouds::pixel_rays(
                            [view.row_x, view.row_y, view.row_depth],
                            f64::from(width),
                            f64::from(height),
                        );
                        view.clouds = CloudWords {
                            ray_x,
                            ray_y,
                            ray_base,
                            ..*words
                        };
                        // under an overcast sky the light is even: no lit side, no lit tips and no shadow
                        // of a bed or a rock of its own
                        let flat = clouds::overcast(weather.cover_between_cells()) as f32;
                        view.light[3] += (2.0 - view.light[3]) * flat;
                        view.sun[3] *= 1.0 - flat;
                        for colour in &mut view.ground[1..] {
                            *colour += (1.0 - *colour) * flat;
                        }
                    }
                }
                // (in a shower as many as its heart has: the shader leaves out those of where it rains less)
                Draw::Rain(heaviest) => runs.push(Run::Rain(rain::streaks(*heaviest, walking))),
                Draw::WetGround(_) => {}
                Draw::Water {
                    seconds,
                    tide_fall,
                    carried,
                    debug,
                    ..
                } => {
                    living = true;
                    if let Some(view) = &mut view {
                        view.water = water_words(*seconds, *debug, *tide_fall);
                        view.wind = carried.wind_words(f64::from(*seconds));
                        view.carried = carried.words(f64::from(*seconds));
                    }
                }
                Draw::Mesh { surface, stride } => runs.push(Run::Mesh {
                    surface: *surface,
                    living,
                    stride: *stride,
                }),
                Draw::Shadows {
                    piece,
                    cast: Cast::First(trees),
                } => runs.push(Run::Shadows {
                    piece: *piece,
                    vertices: trees * (tree_forms::shadow_triangle_count() * 3) as u32,
                }),
                Draw::Animals(_) => runs.push(Run::Animals),
                Draw::Casters(casters) => {
                    let first = trees.len() as u32;
                    trees.extend(casters.iter().copied());
                    runs.push(Run::SunShadows {
                        trees: first..trees.len() as u32,
                    });
                }
                Draw::Shadows {
                    piece,
                    cast: Cast::Trees(order),
                } => {
                    if let Some(stand) = self.stands.get(piece) {
                        let first = trees.len() as u32;
                        trees.extend(taken(&stand.instances, order));
                        runs.push(Run::SunShadows {
                            trees: first..trees.len() as u32,
                        });
                    }
                }
                Draw::Light(light) => {
                    if let Some(view) = &mut view {
                        let [red, green, blue] = light.direct;
                        match light.towards {
                            Some([east, north, up]) => {
                                view.light = [east, north, up, trees::lit_cosine()];
                                view.sun = [red, green, blue, light.beam];
                                let [red, green, blue] = light.shade.unwrap_or([1.0; 3]);
                                view.ground = [light.sky_share, red, green, blue];
                            }
                            // the sun is down: no normal is as near to it as that
                            None => {
                                view.light = [0.0, 0.0, 1.0, 2.0];
                                view.sun = [red, green, blue, 0.0];
                                view.ground = [1.0, 0.0, 0.0, 0.0];
                            }
                        }
                    }
                }
                Draw::Tint(colour) => {
                    let (right, bottom) = (width as f32, height as f32);
                    let corners = [
                        [0.0, 0.0],
                        [right, 0.0],
                        [right, bottom],
                        [0.0, 0.0],
                        [right, bottom],
                        [0.0, bottom],
                    ];
                    screen.extend(corners.map(|[x, y]| ScreenVertex {
                        position: clip(x, y, 1.0, width, height),
                        uv: [0.0, 0.0],
                        colour: [colour[0], colour[1], colour[2], 255],
                    }));
                    runs.push(Run::Tint {
                        vertices: first..screen.len() as u32,
                    });
                }
                Draw::Plants { surface, .. } => runs.push(Run::Plants {
                    surface: *surface,
                    draw: index,
                }),
                Draw::Trees {
                    piece,
                    drawn,
                    order,
                } => {
                    if let Some(stand) = self.stands.get(piece) {
                        let first = trees.len() as u32;
                        trees.extend(taken(&stand.instances, order));
                        runs.push(Run::Trees {
                            drawn: *drawn,
                            first,
                        });
                    }
                }
                Draw::Triangles(triangles) => {
                    screen.extend(triangles.iter().map(
                        |Vertex {
                             position,
                             depth,
                             colour,
                             alpha,
                         }| ScreenVertex {
                            position: clip(position[0], position[1], *depth, width, height),
                            uv: [0.0, 0.0],
                            // the blending is of colours already multiplied by their alpha
                            colour: [
                                premultiplied(colour[0], *alpha),
                                premultiplied(colour[1], *alpha),
                                premultiplied(colour[2], *alpha),
                                *alpha,
                            ],
                        },
                    ));
                    runs.push(Run::Flat {
                        vertices: first..screen.len() as u32,
                    });
                }
                Draw::Solid(triangles) => {
                    world.extend(triangles.iter().map(world_vertex));
                    runs.push(Run::Solid {
                        vertices: first_world..world.len() as u32,
                    });
                }
                Draw::Overlay(triangles) => {
                    world.extend(triangles.iter().map(world_vertex));
                    runs.push(Run::Overlay {
                        vertices: first_world..world.len() as u32,
                    });
                }
                Draw::Through(triangles) => {
                    world.extend(triangles.iter().map(world_vertex));
                    runs.push(Run::Through {
                        vertices: first_world..world.len() as u32,
                    });
                }
                Draw::Modelled(kind, _) => runs.push(Run::Modelled { kind: *kind }),
                Draw::Props {
                    piece,
                    footprint,
                    gone,
                    ..
                } => runs.push(Run::Props {
                    piece: *piece,
                    footprint: *footprint,
                    gone: *gone,
                }),
            }
        }
        Listed {
            screen,
            world,
            trees,
            runs,
            view,
        }
    }
}

/// What a frame's draw list comes to for the GPU: the vertices in window pixels and in the world, the
/// trees it draws in the order it draws them, the runs that draw them, and the view.
struct Listed {
    screen: Vec<ScreenVertex>,
    world: Vec<WorldGpuVertex>,
    trees: Vec<TreeInstance>,
    runs: Vec<Run>,
    view: Option<ViewUniform>,
}

/// The trees of `instances` at the places `order` names, in its order; a place that is not there (a
/// chunk's trees changed since the draw list was made) is left out.
fn taken<'a>(
    instances: &'a [TreeInstance],
    order: &'a [u32],
) -> impl Iterator<Item = TreeInstance> + 'a {
    order
        .iter()
        .filter_map(|place| instances.get(*place as usize).copied())
}

/// Puts `vertices` in a buffer that is kept between frames.
fn upload<Vertex: Pod>(
    gpu: &Gpu,
    held: &mut Option<(wgpu::Buffer, u64)>,
    label: &str,
    vertices: &[Vertex],
) {
    if vertices.is_empty() {
        return;
    }
    let bytes: &[u8] = bytemuck::cast_slice(vertices);
    let needed = bytes.len() as u64;
    if held.as_ref().is_none_or(|(_, size)| *size < needed) {
        // doubled, so a frame with a few more hexagons than the last does not make a buffer each time
        let size = needed.next_power_of_two().max(4096);
        *held = Some((
            gpu.device.create_buffer(&wgpu::BufferDescriptor {
                label: Some(label),
                size,
                usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            }),
            size,
        ));
    }
    if let Some((buffer, _)) = held {
        gpu.queue.write_buffer(buffer, 0, bytes);
    }
}

/// A slot's place among the images: a match, so a new slot is refused until it has one (a list of them
/// once missed the stats panel's and the window panicked when it was shown).
fn slot_index(slot: Slot) -> usize {
    match slot {
        Slot::SinglePiece => 0,
        Slot::Palette => 1,
        Slot::Scale => 2,
        Slot::Layers => 3,
        Slot::DayPanel => 4,
        Slot::Stats => 5,
    }
}

fn premultiplied(channel: u8, alpha: u8) -> u8 {
    (u16::from(channel) * u16::from(alpha) / 255) as u8
}

/// A point of the window at `depth` in front of the camera (1 for the window's
/// own things) as the GPU wants it: multiplied by w, which is the depth.
fn clip(x: f32, y: f32, depth: f32, width: u32, height: u32) -> [f32; 4] {
    [
        (x / width as f32 * 2.0 - 1.0) * depth,
        (1.0 - y / height as f32 * 2.0) * depth,
        0.0,
        depth,
    ]
}

/// A rectangle of two triangles showing the part `uv` (left, top, right, bottom,
/// each from 0 to 1) of a picture.
fn quad(rect: PixelRect, uv: [f32; 4], width: u32, height: u32) -> [ScreenVertex; 6] {
    let [uv_left, uv_top, uv_right, uv_bottom] = uv;
    let (left, top) = (rect.left as f32, rect.top as f32);
    let (right, bottom) = (
        (rect.left + rect.width) as f32,
        (rect.top + rect.height) as f32,
    );
    let corner = |x: f32, y: f32, u: f32, v: f32| ScreenVertex {
        position: clip(x, y, 1.0, width, height),
        uv: [u, v],
        colour: [255; 4],
    };
    [
        corner(left, top, uv_left, uv_top),
        corner(right, top, uv_right, uv_top),
        corner(right, bottom, uv_right, uv_bottom),
        corner(left, top, uv_left, uv_top),
        corner(right, bottom, uv_right, uv_bottom),
        corner(left, bottom, uv_left, uv_bottom),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_word_of_the_view_is_where_the_shaders_read_it() {
        use crate::carried::CarriedWords;
        use crate::shaders::{laid_out, laid_out_in_rust};
        for shader in shaders::LIST {
            let module = shaders::check(&shader.compiled_in()).unwrap();
            let view = laid_out_in_rust!(ViewUniform: position, row_x, row_y, row_depth, light, tones, water, detail,
                wind, carried, weather, air, clouds, plants, sun, ground, shower);
            assert_eq!(laid_out(&module, "View"), view);
            let carried = laid_out_in_rust!(CarriedWords: shift, way_seconds, waves, waves_shift);
            assert_eq!(laid_out(&module, "Carried"), carried);
            let air = laid_out_in_rust!(AirWords: visibility, fog_depth, fog_extinction, dew, temperature);
            assert_eq!(laid_out(&module, "Air"), air);
            let shower = laid_out_in_rust!(ShowerWords: rain, way, drift, ground);
            assert_eq!(laid_out(&module, "Shower"), shower);
        }
    }

    #[test]
    fn the_debug_view_reaches_the_view_uniform_next_to_the_time() {
        for view in DebugView::ALL {
            let words = water_words(2.5, view, 0.0);
            assert_eq!(words[0], 2.5);
            assert_eq!(words[1], view.index() as f32);
        }
        assert_eq!(
            water_words(0.0, DebugView::Off, 0.0)[1],
            0.0,
            "off is the zero the shader tests for"
        );
    }
}
