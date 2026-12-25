//! The chunks' ground on the GPU: for each chunk one mesh, of the level it is seen at (`terrain::mesh_stride`), and no
//! other. The ground itself (`Ground`) is kept by the terrain, so any level is made when it is asked for; the full mesh
//! of a chunk is 0.7 MB, a far one a twentieth of it.
//!
//! A window gives workers (`make_on`): a mesh is then made and written by one of them, and the one held is drawn until
//! it is ready, so a change of level costs the frame's thread nothing. With none (pictures, the bench, the headless
//! tools) each is made on the spot, exactly the level the frame asks for.

use std::collections::{BTreeMap, HashMap};
use std::ops::Range;
use std::slice::from_ref;
use std::sync::mpsc::Receiver;
use std::sync::Arc;

use atrium_tiles::Piece;
use wgpu::util::{BufferInitDescriptor, DeviceExt};

use crate::derived::Worker;
use crate::far_ground::{Beside, FarGround, Runs, Side};
use crate::ground::Ground;
use crate::looks::{self, Looks};
use crate::renderer::{WorldGpuVertex, DAMP_CODE};
use crate::scene::{Draw, Surface};
use crate::terrain::{complete_indices, GroundMesh, MeshVertex};

/// How many workers a window has for the meshes: after a jump from the whole map to the ground some forty chunks are
/// wanted in full at once, a millisecond or two each.
pub const WORKERS: usize = 4;

/// How many meshes a worker is given at once: enough to be busy until the next frame gives more, few enough that a
/// chunk that is wanted sooner does not wait behind many.
const ASKED_OF_A_WORKER: usize = 4;

pub struct GroundsGpu {
    chunks: HashMap<Piece, Chunk>,
    /// The triangles of every chunk in full whose cells are all there.
    whole: (wgpu::Buffer, u32),
    /// Whether the meshes are made flat (`GroundMesh::of`).
    flat: bool,
    workers: Vec<Worker>,
    asked: Vec<Asked>,
    /// The chunks drawn in this frame, each of which meets those beside it, and the metres of a cell asked of each.
    drawn: HashMap<Piece, usize>,
}

struct Chunk {
    ground: Arc<Ground>,
    /// Whether some of it is slate, which the water's shader is told of the whole map.
    slate: bool,
    held: Option<Held>,
}

struct Held {
    stride: usize,
    /// Whether it is of the chunk's ground as it is, and not as it was before an edit.
    fresh: bool,
    mesh: Mesh,
}

/// A mesh a worker is making.
struct Asked {
    piece: Piece,
    stride: usize,
    worker: usize,
    waited: Receiver<Mesh>,
}

/// A chunk's mesh on the GPU.
struct Mesh {
    vertices: wgpu::Buffer,
    triangles: Triangles,
    /// The looks it has, which its pipeline must have.
    looks: Looks,
    bytes: u64,
}

enum Triangles {
    /// Those all full chunks share.
    Whole,
    /// Of a chunk in full with a cell left out or with much even ground (`GroundMesh::own_indices`).
    Own(wgpu::Buffer, u32),
    Far(wgpu::Buffer, Box<Runs>),
}

impl Mesh {
    fn of(device: &wgpu::Device, piece: Piece, ground: &Ground, flat: bool, stride: usize) -> Mesh {
        let buffer = |label: &str, contents: &[u8], usage: wgpu::BufferUsages| {
            device.create_buffer_init(&BufferInitDescriptor {
                label: Some(label),
                contents,
                usage,
            })
        };
        let indices_of = |mut indices: Vec<u16>| {
            // (what is written is whole words, and a corner is half of one)
            indices.resize(indices.len().next_multiple_of(2), 0);
            buffer(
                "chunk indices",
                bytemuck::cast_slice(&indices),
                wgpu::BufferUsages::INDEX,
            )
        };
        let full = GroundMesh::of(piece, ground, flat);
        let looks = looks::of_ground(&full.vertices);
        let (vertices, triangles): (Vec<WorldGpuVertex>, Triangles) = if stride > 1 {
            let far = FarGround::of(&full, ground, stride);
            (
                far.points
                    .iter()
                    .map(|point| gpu_vertex(&full.vertices[usize::from(*point)]))
                    .collect(),
                Triangles::Far(indices_of(far.indices), Box::new(far.runs)),
            )
        } else {
            let own = full.own_indices(ground);
            (
                full.vertices.iter().map(gpu_vertex).collect(),
                own.map_or(Triangles::Whole, |own| {
                    let count = own.len() as u32;
                    Triangles::Own(indices_of(own), count)
                }),
            )
        };
        let vertices = buffer(
            "chunk ground",
            bytemuck::cast_slice(&vertices),
            wgpu::BufferUsages::VERTEX,
        );
        let bytes = vertices.size()
            + match &triangles {
                Triangles::Whole => 0,
                Triangles::Own(indices, _) | Triangles::Far(indices, _) => indices.size(),
            };
        Mesh {
            vertices,
            triangles,
            looks,
            bytes,
        }
    }
}

/// A sample as the shader is given it.
fn gpu_vertex(vertex: &MeshVertex) -> WorldGpuVertex {
    WorldGpuVertex {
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
    }
}

impl GroundsGpu {
    pub fn new(device: &wgpu::Device) -> GroundsGpu {
        let whole = complete_indices();
        GroundsGpu {
            chunks: HashMap::new(),
            whole: (
                device.create_buffer_init(&BufferInitDescriptor {
                    label: Some("shared indices"),
                    contents: bytemuck::cast_slice(&whole),
                    usage: wgpu::BufferUsages::INDEX,
                }),
                whole.len() as u32,
            ),
            flat: false,
            workers: Vec::new(),
            asked: Vec::new(),
            drawn: HashMap::new(),
        }
    }

    /// Whether the meshes that are made from now on lie flat: the ground as the paper.
    pub fn set_flat(&mut self, flat: bool) {
        self.flat = flat;
    }

    /// From now on the meshes are made by these, or on the spot if there are none; what was before.
    pub fn make_on(&mut self, workers: Vec<Worker>) -> Vec<Worker> {
        // (what is on its way is not waited for: the workers it was asked of may not be these)
        self.asked.clear();
        std::mem::replace(&mut self.workers, workers)
    }

    /// Replaces a chunk's ground. What it has of it before is drawn until the new is made.
    pub fn set(&mut self, piece: Piece, ground: &Arc<Ground>) {
        self.asked.retain(|asked| asked.piece != piece);
        let held = self
            .chunks
            .remove(&piece)
            .and_then(|chunk| chunk.held)
            .map(|held| Held {
                fresh: false,
                ..held
            });
        self.chunks.insert(
            piece,
            Chunk {
                slate: looks::ground_has_slate(ground),
                ground: Arc::clone(ground),
                held,
            },
        );
    }

    pub fn remove(&mut self, piece: Piece) {
        self.asked.retain(|asked| asked.piece != piece);
        self.chunks.remove(&piece);
    }

    /// The memory the meshes take of the GPU's, in bytes, the shared triangles not counted.
    pub fn bytes(&self) -> u64 {
        self.held().map(|held| held.mesh.bytes).sum()
    }

    /// How many chunks have a mesh with cells of each so many metres.
    pub fn strides(&self) -> BTreeMap<usize, usize> {
        let mut strides = BTreeMap::new();
        for held in self.held() {
            *strides.entry(held.stride).or_insert(0) += 1;
        }
        strides
    }

    /// The chunks of this frame that have coarser ground than it asked for, their mesh being made: how many times as
    /// coarse each is, or `None` where there is no mesh yet.
    pub fn awaited(&self) -> impl Iterator<Item = Option<usize>> + '_ {
        self.drawn.iter().filter_map(|(piece, asked)| {
            let held = self.chunks.get(piece).and_then(|chunk| chunk.held.as_ref());
            match held.map(|held| held.stride / asked) {
                Some(0 | 1) => None,
                times => Some(times),
            }
        })
    }

    fn held(&self) -> impl Iterator<Item = &Held> {
        self.chunks.values().filter_map(|chunk| chunk.held.as_ref())
    }

    pub fn any_slate(&self) -> bool {
        self.chunks.values().any(|chunk| chunk.slate)
    }

    /// The looks of a chunk's ground, if it has a mesh.
    pub fn looks(&self, piece: Piece) -> Option<Looks> {
        Some(self.chunks.get(&piece)?.held.as_ref()?.mesh.looks)
    }

    /// Makes what is held what the frame of `draws` asks for: at once with no workers, else as they get to it.
    pub fn hold(&mut self, device: &wgpu::Device, draws: &[Draw]) {
        let seen = || {
            draws.iter().filter_map(|draw| match draw {
                Draw::Mesh {
                    surface: Surface::Chunk(piece) | Surface::Detail(piece),
                    stride,
                } => Some((*piece, *stride)),
                _ => None,
            })
        };
        if self.workers.is_empty() {
            for (piece, stride) in seen() {
                let flat = self.flat;
                if let Some(chunk) = self.chunks.get_mut(&piece) {
                    if !chunk.has(stride) {
                        chunk.held = Some(Held {
                            stride,
                            fresh: true,
                            mesh: Mesh::of(device, piece, &chunk.ground, flat, stride),
                        });
                    }
                }
            }
        } else {
            self.take_made();
            let unseen = draws.iter().flat_map(|draw| match draw {
                Draw::GroundOutOfSight(chunks) => chunks.as_slice(),
                _ => &[],
            });
            self.ask(device, seen().chain(unseen.copied()));
        }
        self.drawn = seen().collect();
    }

    fn take_made(&mut self) {
        let chunks = &mut self.chunks;
        let mut replaced = Vec::new();
        self.asked.retain(|asked| match asked.waited.try_recv() {
            Ok(mesh) => {
                if let Some(chunk) = chunks.get_mut(&asked.piece) {
                    replaced.extend(chunk.held.replace(Held {
                        stride: asked.stride,
                        fresh: true,
                        mesh,
                    }));
                }
                false
            }
            Err(std::sync::mpsc::TryRecvError::Empty) => true,
            Err(std::sync::mpsc::TryRecvError::Disconnected) => false,
        });
        // letting go of the buffers of a dozen meshes takes 1 to 2 ms, so a worker does it
        if let Some(worker) = self.workers.first().filter(|_| !replaced.is_empty()) {
            worker.run(move || drop(replaced));
        }
    }

    /// Asks the workers for the meshes that are `wanted` and not held, those much too coarse first.
    fn ask(&mut self, device: &wgpu::Device, wanted: impl Iterator<Item = (Piece, usize)>) {
        let most = self.workers.len() * ASKED_OF_A_WORKER;
        if self.asked.len() >= most {
            return;
        }
        let mut missing: Vec<(usize, Piece, usize)> = wanted
            .filter_map(|(piece, stride)| {
                let chunk = self.chunks.get(&piece)?;
                let on_its_way = self.asked.iter().any(|asked| asked.piece == piece);
                (!chunk.has(stride) && !on_its_way).then(|| (chunk.urgency(stride), piece, stride))
            })
            .collect();
        // (in a stable order: of two as urgent, one in sight comes first)
        missing.sort_by_key(|(urgency, ..)| std::cmp::Reverse(*urgency));
        for (_, piece, stride) in missing.into_iter().take(most - self.asked.len()) {
            let given = |worker: usize| {
                self.asked
                    .iter()
                    .filter(|asked| asked.worker == worker)
                    .count()
            };
            let Some(worker) = (0..self.workers.len()).min_by_key(|worker| given(*worker)) else {
                return;
            };
            let ground = Arc::clone(&self.chunks[&piece].ground);
            let (device, flat) = (device.clone(), self.flat);
            self.asked.push(Asked {
                piece,
                stride,
                worker,
                waited: self.workers[worker]
                    .run(move || Mesh::of(&device, piece, &ground, flat, stride)),
            });
        }
    }

    /// Draws a chunk's ground, with the pipeline and the groups that are set.
    pub fn draw(&self, pass: &mut wgpu::RenderPass<'_>, piece: Piece) {
        let mesh = |piece: &Piece| Some(&self.chunks.get(piece)?.held.as_ref()?.mesh);
        let Some(Mesh {
            vertices,
            triangles,
            ..
        }) = mesh(&piece)
        else {
            return;
        };
        pass.set_vertex_buffer(0, vertices.slice(..));
        let mut draw = |indices: &wgpu::Buffer, runs: &[Range<u32>]| {
            pass.set_index_buffer(indices.slice(..), wgpu::IndexFormat::Uint16);
            for run in runs {
                pass.draw_indexed(run.clone(), 0, 0..1);
            }
        };
        match triangles {
            Triangles::Whole => draw(&self.whole.0, from_ref(&(0..self.whole.1))),
            Triangles::Own(indices, count) => draw(indices, from_ref(&(0..*count))),
            Triangles::Far(indices, runs) => {
                let beside = Side::ALL.map(|side| {
                    let (columns, rows) = side.step();
                    let there = Piece::new(piece.column() + columns, piece.row() + rows);
                    match self
                        .drawn
                        .get_key_value(&there)
                        .and_then(|(there, _)| mesh(there))
                    {
                        None => Beside::Nothing,
                        Some(mesh) => match &mesh.triangles {
                            Triangles::Whole | Triangles::Own(..) => Beside::Full,
                            Triangles::Far(_, runs) => Beside::Far(runs),
                        },
                    }
                });
                draw(indices, &runs.beside(beside));
            }
        }
    }
}

impl Chunk {
    /// Whether the mesh it holds is of its ground as it is, with cells of `stride` metres.
    fn has(&self, stride: usize) -> bool {
        self.held
            .as_ref()
            .is_some_and(|held| held.fresh && held.stride == stride)
    }

    /// How soon it needs a mesh of `stride`: first if it has none or an old one, then the more often the wanted cells
    /// go in those it has; last a coarser one.
    fn urgency(&self, stride: usize) -> usize {
        match &self.held {
            Some(held) if held.fresh => held.stride / stride,
            _ => usize::MAX,
        }
    }
}
