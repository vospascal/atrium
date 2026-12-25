//! The stone of a slate face: the sizes of its blocks and joints, written in front of the ground's shader (`constants`),
//! and, for the tests, the twin of the shader's own working (`slate_cell` and the joints of `slate_slabs` in
//! `water.wgsl`): which block of the pattern a point lies in, how far the block's edge is, and where the stone is drawn
//! dark. What a person sees between the blocks is so checked without a window, and a test holds the twin to the shader.
//!
//! The wall is one height field: no block is a solid of its own, and what looked like a gap or a sliver between two of
//! them is this pattern or the ground under it (`Ground::with_rock_to_the_sea`).

use std::fmt::Write;

/// The frame of the beds, unit vectors (east, north, up): along the strike (215 degrees from east, `kinds/slate.rs`),
/// square to the beds, and down the dip of 55 degrees (`rock::SLATE`).
const BED_STRIKE: [f32; 3] = [-0.819, -0.574, 0.0];
const BED_NORMAL: [f32; 3] = [0.470, -0.671, 0.574];
const BED_DIP: [f32; 3] = [0.329, -0.470, -0.820];

/// A lattice of cells: their size along the strike, across the beds and down the dip in metres, how far a cell's
/// middle is moved within its place, and the salt of its numbers.
#[derive(Debug, Clone, Copy)]
struct Lattice {
    size: [f32; 3],
    spread: f32,
    salt: u32,
}

const SLABS: Lattice = Lattice {
    size: [11.0, 3.6, 24.0],
    spread: 0.75,
    salt: 2601,
};
const BLOCKS: Lattice = Lattice {
    size: [3.6, 2.0, 8.0],
    spread: 0.6,
    salt: 2611,
};

/// The share of the edges between slabs that open as deep gaps, and their half width from above, in metres at most.
const GAP_SHARE: f32 = 0.5;
const GAP_WIDTH: f32 = 0.5;
/// The half width of a joint between two blocks in metres: the least, how much more the widest is, and how much a deep
/// gap adds to it seen near.
const JOINT: f32 = 0.04;
const JOINT_MORE: f32 = 0.09;
const JOINT_DEEP: f32 = 0.1;
/// The share of the joints that are deep seen near, and over how many metres such a one opens and closes, in the middle.
const DEEP_SHARE: f32 = 0.35;
const DEEP_LONG: f32 = 7.0;
/// How dark the faintest joint is seen near, of the darkest.
const JOINT_SEEN: f32 = 0.55;
/// Under how many metres a pixel the stone is drawn in its near form, and over how many as from above. A walker's
/// pixel is about 0.9 mm for every metre it is away on a window 1200 pixels wide, so the one is some 45 m off and the
/// other 90 m; the approved pictures from above have larger pixels.
const NEAR: f32 = 0.04;
const FAR: f32 = 0.08;
/// How much farther than the nearest middle of a cell, in cells, another may be for the edge between them to be looked
/// for past the eight cells round a point: the edge is then under a tenth of a cell away, 0.2 m of a block.
const EDGE_REACH: f32 = 0.2;

/// The numbers above as WGSL constants, written in front of the ground's shader.
pub fn constants() -> String {
    let mut text = String::new();
    let vector = |values: [f32; 3]| {
        let [east, north, up] = values;
        format!("vec3<f32>({east:?}, {north:?}, {up:?})")
    };
    for (name, values) in [
        ("BED_STRIKE", BED_STRIKE),
        ("BED_NORMAL", BED_NORMAL),
        ("BED_DIP", BED_DIP),
        ("SLATE_SLAB", SLABS.size),
        ("SLATE_BLOCK", BLOCKS.size),
    ] {
        let _ = writeln!(text, "const {name}: vec3<f32> = {};", vector(values));
    }
    for (name, value) in [
        ("SLATE_SLAB_SPREAD", SLABS.spread),
        ("SLATE_BLOCK_SPREAD", BLOCKS.spread),
        ("SLATE_GAP_SHARE", GAP_SHARE),
        ("SLATE_GAP_WIDTH", GAP_WIDTH),
        ("SLATE_JOINT", JOINT),
        ("SLATE_JOINT_MORE", JOINT_MORE),
        ("SLATE_JOINT_DEEP", JOINT_DEEP),
        ("SLATE_DEEP_SHARE", DEEP_SHARE),
        ("SLATE_DEEP_LONG", DEEP_LONG),
        ("SLATE_JOINT_SEEN", JOINT_SEEN),
        ("SLATE_NEAR", NEAR),
        ("SLATE_FAR", FAR),
        ("SLATE_EDGE_REACH", EDGE_REACH),
    ] {
        let _ = writeln!(text, "const {name}: f32 = {value:?};");
    }
    let _ = writeln!(text, "const SLATE_SLAB_SALT: u32 = {}u;", SLABS.salt);
    let _ = writeln!(text, "const SLATE_BLOCK_SALT: u32 = {}u;", BLOCKS.salt);
    text
}

#[cfg(test)]
mod tests {
    use super::*;

    const ALL: std::ops::RangeInclusive<i32> = -2..=3;

    /// A cell, its middle in cells, and how far that is from a point, squared.
    type Middle = ([i32; 3], [f32; 3], f32);

    /// A point of a lattice: the cell it lies in, the metres to its nearest edge, the way to it
    /// and the edge's own numbers.
    #[derive(Debug, Clone, Copy)]
    struct Found {
        cell: [i32; 3],
        edge: f32,
        outward: [f32; 3],
        pair: [f32; 4],
    }

    fn dot(one: [f32; 3], other: [f32; 3]) -> f32 {
        one[0] * other[0] + one[1] * other[1] + one[2] * other[2]
    }

    fn pcg(value: u32) -> u32 {
        let state = value.wrapping_mul(747_796_405).wrapping_add(2_891_336_453);
        let word = ((state >> ((state >> 28) + 4)) ^ state).wrapping_mul(277_803_737);
        (word >> 22) ^ word
    }

    fn hash4(cell: [i32; 2], salt: u32) -> [f32; 4] {
        let first =
            pcg((cell[0] as u32).wrapping_add(pcg((cell[1] as u32).wrapping_add(pcg(salt)))));
        let second = pcg(first);
        let third = pcg(second);
        [first, second, third, pcg(third)].map(|number| (number >> 8) as f32 / 16_777_216.0)
    }

    fn slate_hash(cell: [i32; 3], salt: u32) -> [f32; 3] {
        let add = [
            salt,
            1_013_904_223,
            salt.wrapping_mul(747_796_405).wrapping_add(2_891_336_453),
        ];
        let mut v: [u32; 3] = std::array::from_fn(|axis| {
            (cell[axis] as u32)
                .wrapping_mul(1_664_525)
                .wrapping_add(add[axis])
        });
        let round = |v: &mut [u32; 3]| {
            v[0] = v[0].wrapping_add(v[1].wrapping_mul(v[2]));
            v[1] = v[1].wrapping_add(v[2].wrapping_mul(v[0]));
            v[2] = v[2].wrapping_add(v[0].wrapping_mul(v[1]));
        };
        round(&mut v);
        v = v.map(|number| number ^ (number >> 16));
        round(&mut v);
        v.map(|number| (number >> 8) as f32 / 16_777_216.0)
    }

    impl Lattice {
        /// `world` in the lattice's own cells.
        fn at(&self, world: [f32; 3]) -> [f32; 3] {
            [
                dot(world, BED_STRIKE) / self.size[0],
                dot(world, BED_NORMAL) / self.size[1],
                dot(world, BED_DIP) / self.size[2],
            ]
        }

        /// The middle of a cell and how far it is from `at`, squared.
        fn middle(&self, cell: [i32; 3], at: [f32; 3]) -> ([f32; 3], f32) {
            let moved = slate_hash(cell, self.salt);
            let middle: [f32; 3] = std::array::from_fn(|axis| {
                cell[axis] as f32 + 0.5 + self.spread * (moved[axis] - 0.5)
            });
            let apart: [f32; 3] = std::array::from_fn(|axis| at[axis] - middle[axis]);
            (middle, dot(apart, apart))
        }

        /// The two nearest middles among the cells of `box_of` along each way from the first the shader looks in.
        fn nearest(
            &self,
            world: [f32; 3],
            box_of: [std::ops::RangeInclusive<i32>; 3],
        ) -> [Middle; 2] {
            let at = self.at(world);
            let first = at.map(|along| (along - 0.5).floor() as i32);
            let far = ([0i32; 3], [0.0f32; 3], 1.0e9f32);
            let (mut nearest, mut next) = (far, far);
            let [across, down, up] = box_of;
            for up in up {
                for down in down.clone() {
                    for across in across.clone() {
                        let cell = [first[0] + across, first[1] + down, first[2] + up];
                        let (centre, distance) = self.middle(cell, at);
                        if distance < nearest.2 {
                            next = nearest;
                            nearest = (cell, centre, distance);
                        } else if distance < next.2 {
                            next = (cell, centre, distance);
                        }
                    }
                }
            }
            [nearest, next]
        }

        /// The cell of `world` as the shader finds it, seen near.
        fn cell(&self, world: [f32; 3]) -> Found {
            let at = self.at(world);
            let [nearest, next] = self.nearest(world, [0..=1, 0..=1, 0..=1]);
            let reach = next.2.sqrt().min(nearest.2.sqrt() + EDGE_REACH);
            let box_of = at.map(|along| {
                let along = along - 0.5 - (along - 0.5).floor();
                let low = along + 1.0 - 0.5 * self.spread < reach;
                let high = 2.0 - along - 0.5 * self.spread < reach;
                -i32::from(low)..=1 + i32::from(high)
            });
            self.found(at, self.nearest(world, box_of))
        }

        /// The cell of `world` with every middle that could be near looked at.
        fn right_cell(&self, world: [f32; 3]) -> Found {
            self.found(self.at(world), self.nearest(world, [ALL, ALL, ALL]))
        }

        fn found(
            &self,
            at: [f32; 3],
            [(cell, middle, _), (neighbour, other, _)]: [Middle; 2],
        ) -> Found {
            let apart: [f32; 3] = std::array::from_fn(|axis| other[axis] - middle[axis]);
            let length = dot(apart, apart).sqrt();
            let towards = apart.map(|along| along / length);
            let across: [f32; 3] = std::array::from_fn(|axis| towards[axis] / self.size[axis]);
            let to_the_plane: [f32; 3] =
                std::array::from_fn(|axis| 0.5 * (middle[axis] + other[axis]) - at[axis]);
            let edge = dot(to_the_plane, towards) / dot(across, across).sqrt();
            let outward: [f32; 3] = std::array::from_fn(|axis| {
                BED_STRIKE[axis] * across[0]
                    + BED_NORMAL[axis] * across[1]
                    + BED_DIP[axis] * across[2]
            });
            let length = dot(outward, outward).sqrt();
            let low: [i32; 3] = std::array::from_fn(|axis| cell[axis].min(neighbour[axis]));
            let high: [i32; 3] = std::array::from_fn(|axis| cell[axis].max(neighbour[axis]));
            Found {
                cell,
                edge,
                outward: outward.map(|along| along / length),
                pair: hash4(
                    [
                        low[0].wrapping_mul(31).wrapping_add(high[0]),
                        (low[1].wrapping_mul(7919).wrapping_add(low[2]))
                            .wrapping_mul(31)
                            .wrapping_add(high[1].wrapping_mul(7919))
                            .wrapping_add(high[2]),
                    ],
                    self.salt + 2,
                ),
            }
        }
    }

    /// How far the stone at `world`, seen so near that a pixel is nothing, lies inside a dark mark, in metres: over 0 it is
    /// drawn dark. `normal` is the way the face looks.
    fn dark(world: [f32; 3], normal: [f32; 3]) -> f32 {
        let block = BLOCKS.cell(world);
        let [start, more, long, share] = block.pair;
        let mut deep = 0.0;
        if share < DEEP_SHARE {
            let along = dot(world, [0.62, 0.47, 0.63]) / (DEEP_LONG * (0.5 + long)) + start;
            deep = smoothstep(0.05, 0.9, (along - along.floor() - 0.5).abs() * 2.0);
        }
        JOINT + JOINT_MORE * more * more + JOINT_DEEP * deep - on_the_face(&block, normal)
    }

    fn smoothstep(from: f32, to: f32, value: f32) -> f32 {
        let share = ((value - from) / (to - from)).clamp(0.0, 1.0);
        share * share * (3.0 - 2.0 * share)
    }

    /// The metres to a cell's edge along a face that looks along `normal`, which are more than straight through the stone.
    fn on_the_face(found: &Found, normal: [f32; 3]) -> f32 {
        let along = dot(found.outward, normal);
        found.edge / (1.0 - along * along).max(1.0e-4).sqrt()
    }

    /// Points of steep faces that look every way, 40 m along and 12 m high, a point every 15 cm, with the way each
    /// face looks.
    fn faces() -> impl Iterator<Item = ([f32; 3], [f32; 3])> {
        (0..24u16).flat_map(|face| {
            let way = f32::from(face) * std::f32::consts::TAU / 24.0;
            // (75 degrees steep, as the generator's wall)
            let (sine, cosine) = 75f32.to_radians().sin_cos();
            let normal = [way.cos() * sine, way.sin() * sine, cosine];
            let along = [-way.sin(), way.cos(), 0.0];
            let up = [-way.cos() * cosine, -way.sin() * cosine, sine];
            let start = [f32::from(face) * 37.0, f32::from(face) * -23.0, 0.0];
            (0..80u16).flat_map(move |row| {
                (0..266u16).map(move |column| {
                    let (across, high) = (f32::from(column) * 0.15, f32::from(row) * 0.15);
                    (
                        std::array::from_fn(|axis| {
                            start[axis] + along[axis] * across + up[axis] * high
                        }),
                        normal,
                    )
                })
            })
        })
    }

    /// The blocks and the slabs share their sides: the cell a point is drawn in is the one whose middle is nearest of
    /// all, and the edge it is told of is its nearest, so no piece of another block stands in a block with no edge
    /// round it (it looked like a hole in the wall).
    #[test]
    fn every_block_ends_where_its_neighbour_begins() {
        for (name, lattice) in [("slab", SLABS), ("block", BLOCKS)] {
            let (mut points, mut wrong) = (0, Vec::new());
            for (world, _) in faces() {
                points += 1;
                let (drawn, right) = (lattice.cell(world), lattice.right_cell(world));
                // (an edge farther off than its shade reaches is not seen)
                let seen = right.edge < EDGE_SEEN;
                if drawn.cell != right.cell || (seen && (drawn.edge - right.edge).abs() > 0.01) {
                    wrong.push(world);
                }
            }
            assert!(
                wrong.is_empty(),
                "{} of {points} points are drawn in the wrong {name} or with the wrong edge, as at {:?}",
                wrong.len(),
                &wrong[..wrong.len().min(3)]
            );
        }
    }

    /// How far from its edge a block is shaded by it, in metres: past it nothing tells where the edge is.
    const EDGE_SEEN: f32 = 0.2;

    /// Dark lies between the blocks and nowhere else: no dark mark runs across a block, and none is wider on the face
    /// than `WIDEST` to either side of the edge it lies along.
    #[test]
    fn the_dark_between_the_blocks_stays_between_them() {
        const WIDEST: f32 = JOINT + JOINT_MORE + JOINT_DEEP + 0.005;
        let (mut points, mut wrong) = (0, Vec::new());
        for (world, normal) in faces() {
            if dark(world, normal) <= 0.0 {
                continue;
            }
            points += 1;
            let block = BLOCKS.right_cell(world);
            if on_the_face(&block, normal) > WIDEST {
                wrong.push(world);
            }
        }
        assert!(points > 10_000, "{points} dark points");
        assert!(
            wrong.is_empty(),
            "{} of {points} dark points lie across a block, as at {:?}",
            wrong.len(),
            &wrong[..wrong.len().min(3)]
        );
    }

    /// What `water.wgsl` itself answers to each pair of `asked`, worked out on the GPU by `body`, which has the pair as
    /// `one` and `two` and sets `answer`. None without a GPU.
    fn asked_of_the_shader(asked: &[[f32; 4]], body: &str) -> Option<Vec<[f32; 4]>> {
        use wgpu::util::DeviceExt;
        if !crate::gpu::adapter_or_loud_skip() {
            return None;
        }
        let gpu = crate::gpu::Gpu::new(&wgpu::Instance::default(), None).unwrap();
        let source = format!(
            "{}\n@group(3) @binding(0) var<storage, read_write> asked: array<vec4<f32>>;\n\
             @compute @workgroup_size(1) fn ask(@builtin(global_invocation_id) id: vec3<u32>) {{\n\
             let one = asked[2u * id.x];\n\
             let two = asked[2u * id.x + 1u];\n\
             var answer = vec4<f32>(0.0);\n{body}\n\
             asked[2u * id.x] = answer;\n}}\n",
            // (the view is the body's to set, no buffer)
            crate::shaders::joined(&crate::shaders::ShaderId::Water.shader().compiled_in())
                .replace(
                    "@group(1) @binding(0) var<uniform> view: View;",
                    "var<private> view: View;"
                ),
        );
        let device = &gpu.device;
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: None,
            source: wgpu::ShaderSource::Wgsl(source.into()),
        });
        let pipeline = device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
            label: None,
            layout: None,
            module: &shader,
            entry_point: Some("ask"),
            compilation_options: Default::default(),
            cache: None,
        });
        let held = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: None,
            contents: bytemuck::cast_slice(asked),
            usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_SRC,
        });
        let read = device.create_buffer(&wgpu::BufferDescriptor {
            label: None,
            size: held.size(),
            usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: None,
            layout: &pipeline.get_bind_group_layout(3),
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: held.as_entire_binding(),
            }],
        });
        let mut encoder = device.create_command_encoder(&Default::default());
        {
            let mut pass = encoder.begin_compute_pass(&Default::default());
            pass.set_pipeline(&pipeline);
            pass.set_bind_group(3, &group, &[]);
            pass.dispatch_workgroups((asked.len() / 2) as u32, 1, 1);
        }
        encoder.copy_buffer_to_buffer(&held, 0, &read, 0, held.size());
        gpu.queue.submit([encoder.finish()]);
        read.slice(..).map_async(wgpu::MapMode::Read, |_| {});
        device.poll(wgpu::PollType::wait_indefinitely()).unwrap();
        let answered: Vec<[f32; 4]> =
            bytemuck::cast_slice(&read.slice(..).get_mapped_range().unwrap()).to_vec();
        Some(answered.into_iter().step_by(2).collect())
    }

    /// The twin is the shader's stone: the cell's edge and its numbers asked of the GPU, from `water.wgsl` itself.
    #[test]
    #[ignore = "needs a GPU"]
    fn the_stone_checked_is_the_stone_drawn() {
        let points: Vec<[f32; 3]> = faces().step_by(97).map(|(world, _)| world).collect();
        let asked: Vec<[f32; 4]> = points
            .iter()
            .flat_map(|world| [[world[0], world[1], world[2], 0.0], [0.0; 4]])
            .collect();
        let Some(answered) = asked_of_the_shader(
            &asked,
            "let slab = slate_cell(one.xyz, SLATE_SLAB, SLATE_SLAB_SPREAD, SLATE_SLAB_SALT, true);\n\
             let block = slate_cell(one.xyz, SLATE_BLOCK, SLATE_BLOCK_SPREAD, SLATE_BLOCK_SALT, true);\n\
             answer = vec4<f32>(slab.edge, slab.pair.x, block.edge, block.pair.y);",
        ) else {
            return;
        };
        let mut off = 0;
        for (world, drawn) in points.iter().zip(&answered) {
            let (slab, block) = (SLABS.cell(*world), BLOCKS.cell(*world));
            let twin = [slab.edge, slab.pair[0], block.edge, block.pair[1]];
            off += usize::from(
                twin.iter()
                    .zip(drawn)
                    .any(|(one, other)| (one - other).abs() > 0.01),
            );
        }
        // (a point as near to two middles may be taken for either's by a rounding)
        assert!(
            off * 500 < points.len(),
            "{off} of {} points differ",
            points.len()
        );
    }

    /// Seen near, a crag, whose stone is broken smaller, ends in the turf before the wall's own stone can begin: where
    /// the two met, a patch with no edge round it stood in the wall like a hole.
    #[test]
    #[ignore = "needs a GPU"]
    fn no_crag_meets_the_wall() {
        // (places over 400 m, each at every slope from the turf's to the wall's)
        let asked: Vec<[f32; 4]> = (0..2_000u16)
            .flat_map(|place| {
                let place = f32::from(place);
                (0..30u16).flat_map(move |slope| {
                    let slope = 0.4 + 0.03 * f32::from(slope);
                    [[place * 0.2, (place * 7.3) % 400.0, slope, 0.0], [0.0; 4]]
                })
            })
            .collect();
        let Some(answered) = asked_of_the_shader(
            &asked,
            "view.detail = vec4<f32>(0.25, 0.5, 0.0, 0.0);\n\
             let brow = ROCKS[SLATE_ROCK - 1].brow.x;\n\
             answer = vec4<f32>(slate_crag(one.xy, one.z) * slate_crag_off_the_wall(one.z, brow, 1.0),\n\
             rock_bare(one.z, brow, one.xy, 0.01, 0.01), 0.0, 0.0);",
        ) else {
            return;
        };
        let (crags, walls) = answered.iter().fold((0, 0), |(crags, walls), answer| {
            (
                crags + usize::from(answer[0] > 0.0),
                walls + usize::from(answer[1] > 0.0),
            )
        });
        assert!(crags > 100 && walls > 100, "{crags} crags, {walls} walls");
        let both = answered
            .iter()
            .filter(|answer| answer[0] > 0.0 && answer[1] > 0.0)
            .count();
        assert_eq!(both, 0, "a crag meets the wall in {both} places");
    }
}
