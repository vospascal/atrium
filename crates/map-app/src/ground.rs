//! The height of the ground of a chunk, a sample every metre, as the map's drawing code holds it.
//! The generator's `Heights` read into it (`Ground::of`), and a scene made without the generator
//! (`bench/faked.rs`) writes its own: both reach the mesh, the pointer and the trees the same way.
//! With the heights, which samples are bare dry sand, for the ripples the wind makes there (`sand.rs`):
//! the mesh carries it to the shader in its vertices' colour, which the ground has no other use for. And how
//! much of each sample is grown over with grass where the drawing has sand (round the lighthouse's foot,
//! `landmarks`), which the shader greens the drawn ground by. And how far a crop's tramline is, whose wheel
//! tracks the shader paints bare soil. And which samples are a bulb field, where the shader paints the leaves under
//! its tulips and the grass of the paths between its beds.

use crate::dike::DikeSample;
use atrium_tiles::{Grounds, Heights, Piece};

/// What a sample near a dike holds in place of a rock's number and face height: no rock (its low two bits are 0)
/// and a face height that means nothing without one. The shader tells such ground by it (`DIKE_MARK` in
/// `water.wgsl`). The mesh takes it flat, from a triangle's first corner, so it reaches past where the dike's share
/// is 0.
pub const DIKE_MARK: u8 = 4;

/// The number of a ground that is a flower meadow where a rock's number is (`Ground::rock`): no rock to the shader,
/// which reads the rock as the number's low two bits.
pub const MEADOW_MARK: u8 = 8;

/// What a sample on a heath or beside one holds in place of a rock's number: no rock (a multiple of 4: its low bits
/// are a rock's number), the shader tells such ground by it (`HEATH_MARK` in `water.wgsl`). The mesh takes it flat, from
/// a triangle's first corner, so it reaches past the heath's own samples, to where the drawing's colour says which of
/// its ground is heath.
pub const HEATH_MARK: u8 = 12;

/// Metres above the water of each sample of a chunk's ground, row by row from the north side,
/// with the generator's grid (`Heights::ACROSS` a side): NaN where there is no height.
#[derive(Debug, Clone, PartialEq)]
pub struct Ground {
    samples: Vec<f32>,
    /// Whether each sample is bare dry sand, in the same order.
    bare_sand: Vec<bool>,
    sand: Vec<bool>,
    /// Whether each sample is a raised bog's carpet of sphagnum.
    moss: Vec<bool>,
    /// Whether each sample is a wood's floor, which the shader paints with the bog's moss texture in the floor's
    /// own colours (Pascal 2026-12-16: "what you made is good for forest floor").
    floor: Vec<bool>,
    /// How much of each sample is a groyne's stones, 0 to 1 (`Grounds::groyne_stones`), which the shader paints
    /// where the tide uncovers them.
    stones: Vec<f32>,
    /// How far into a bulb field the ground round each sample is, 0 to 1: the mean over the sample and its eight
    /// neighbours of what each is (`BulbGround::level`: none for other ground, a third for the field's bank of
    /// grass, two thirds for its headland of bare soil, all for a planted bed). The shader paints the grass where
    /// this is over a sixth, the soil over a half and the beds over five sixths, which across a straight edge
    /// between two of them is a straight line midway between the last sample of the one and the first of the
    /// other; a yes or no at each sample, mixed over the mesh's triangles, smeared the beds' colours a metre out
    /// past the tulips in a zigzag (Pascal 2026-12-17: "this looks bit off", "at the lines").
    bulbs: Vec<f32>,
    /// Which way across the beds of the bulb field at or next to each sample lie (`Grounds::bed_across`); 0
    /// where there is none near. A crop's sample holds `CROP_SAMPLE` and its field's drill rows' way instead
    /// (`with_crop`).
    bed_direction: Vec<u16>,
    /// How much of each sample is grown over with grass the drawing does not have, 0 to 1.
    grass: Vec<f32>,
    /// How much of each sample is a landmark's concrete footing, 0 to 1.
    footing: Vec<f32>,
    /// Which samples hooves and wheels have trodden by a gate, where water stands (`puddles.wgsl`).
    trodden: Vec<bool>,
    /// How far each sample is from a crop's nearest tramline, signed, as a share of `Grounds::TRAMLINE_TOLD`
    /// either way taken from -1 to 1 to 0 to 1: 1 for far, or no crop.
    tramline: Vec<f32>,
    /// What each sample's rock is, as the mesh carries it to the shader (`rock.rs`): the rock's number (0 for none)
    /// and its face's height (`rock::rock_byte`), 255 if it is the foot of a cliff, and the ground's slope east and
    /// north (`rock::gradient_byte`). The slope is kept as the bytes the shader is given, so what the plants take for
    /// bare is what the shader paints bare.
    rock: Vec<[u8; 4]>,
    /// How much of each sample is a strand of shale, shingle and weed, 0 to 1 (`Grounds::strand`), which the shader
    /// paints over a wood's floor and under the water.
    strand: Vec<f32>,
    /// How much of the sea's bed at each sample is mud and not sand, 0 to 1 (`Grounds::sea_mud`), which the water's
    /// shader paints where the tide uncovers it.
    sea_mud: Vec<f32>,
    /// Whether each sample is plain pasture, whose worn and lush patches the shader paints (`pasture_tint`).
    pasture: Vec<bool>,
    /// Whether each sample is a cut hay meadow, whose stubble and windrows the shader paints (`hay_ground`).
    hay: Vec<bool>,
    /// How much of each sample is an alder carr's (`carr::share`), whose wet floor the shader paints (`carr_ground`).
    carr: Vec<f32>,
    /// Whether each sample is damp grassland, whose paler and darker patches the shader paints (`damp_tint`).
    damp: Vec<bool>,
    /// Whether each sample is a path trodden through grass, whose earth and ragged edge the shader paints.
    earth_path: Vec<f32>,
    /// How far into a reed marsh each sample is, whose whole ground the shader paints (`marsh_ground`): 0 for other
    /// ground, and from there to 1 the share of the ground round it that is marsh or water.
    reed_marsh: Vec<f32>,
    /// Each sample of an orchard's ground, which the shader paints (`orchard_ground`): 0 for any other ground,
    /// else `ORCHARD_LEAST` and up with how close the nearest apple tree's trunk is (`plants::trunk_closeness`).
    orchard: Vec<f32>,
}

/// The least of `Ground::orchard` an orchard's sample has, a long way from every trunk: the shader takes what
/// is between it and 0 as the orchard's soft edge.
pub const ORCHARD_LEAST: f32 = 0.25;

/// Added to a sample's `bed_direction` where it is a crop's, and where that crop's field is harvested
/// (`Ground::with_crop`); the field's drill rows' way is in the bits under them. `water_shader.rs` gives both to
/// the shader.
pub const CROP_SAMPLE: u16 = 0x8000;
pub const CROP_HARVESTED: u16 = 0x4000;

/// What a sample of a bulb field's ground is (Pascal 2026-12-18, his sketch of a bulb field: the beds, a strip
/// of bare soil, the grass of the bank, the ditch).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BulbGround {
    /// The bank: bulbs' ground in no planted field, along water, a path or a dike, or a corner too small to
    /// plant. Grass.
    Bank,
    /// The headland of a field whose beds lie this way across (`Grounds::bed_across`): bare soil.
    Headland(u16),
    /// A planted bed of such a field.
    Bed(u16),
}

impl BulbGround {
    /// How far into the field it is, in thirds.
    fn level(self) -> f32 {
        match self {
            BulbGround::Bank => 1.0 / 3.0,
            BulbGround::Headland(_) => 2.0 / 3.0,
            BulbGround::Bed(_) => 1.0,
        }
    }

    fn direction(self) -> Option<u16> {
        match self {
            BulbGround::Bank => None,
            BulbGround::Headland(direction) | BulbGround::Bed(direction) => Some(direction),
        }
    }
}

impl Ground {
    /// The generator's heights, as they are.
    pub fn of(heights: &Heights) -> Ground {
        Ground::from_fn(|column, row| heights.at(column, row).unwrap_or(f32::NAN))
    }

    /// A ground whose sample at (`column`, `row`) is `height(column, row)`: a height of NaN is no height.
    pub fn from_fn(height: impl Fn(usize, usize) -> f32) -> Ground {
        let mut samples = Vec::with_capacity(Heights::ACROSS * Heights::ACROSS);
        for row in 0..Heights::ACROSS {
            for column in 0..Heights::ACROSS {
                samples.push(height(column, row));
            }
        }
        let bare_sand = vec![false; samples.len()];
        let sand = vec![false; samples.len()];
        let moss = vec![false; samples.len()];
        let floor = vec![false; samples.len()];
        let stones = vec![0.0; samples.len()];
        let bulbs = vec![0.0; samples.len()];
        let bed_direction = vec![0; samples.len()];
        let grass = vec![0.0; samples.len()];
        let footing = vec![0.0; samples.len()];
        let trodden = vec![false; samples.len()];
        let tramline = vec![1.0; samples.len()];
        let level = crate::rock::gradient_byte(0.0);
        let rock = vec![[0, 0, level, level]; samples.len()];
        let strand = vec![0.0; samples.len()];
        let sea_mud = vec![0.0; samples.len()];
        let pasture = vec![false; samples.len()];
        let damp = vec![false; samples.len()];
        let earth_path = vec![0.0; samples.len()];
        let reed_marsh = vec![0.0; samples.len()];
        let hay = vec![false; samples.len()];
        let carr = vec![0.0; samples.len()];
        let orchard = vec![0.0; samples.len()];
        Ground {
            samples,
            bare_sand,
            sand,
            moss,
            floor,
            stones,
            bulbs,
            bed_direction,
            grass,
            footing,
            trodden,
            tramline,
            rock,
            strand,
            sea_mud,
            pasture,
            damp,
            earth_path,
            reed_marsh,
            hay,
            carr,
            orchard,
        }
    }

    /// The ground with the samples where `bare(column, row)` is bare rock whatever their slope: a rib, an islet or
    /// a gully's floor at a hard-rock cliff's foot (`Grounds::foot_rock`), flat ones too. After `with_rock`, which
    /// gives them their rock's number.
    pub fn with_bare_rock(mut self, bare: impl Fn(usize, usize) -> bool) -> Ground {
        for row in 0..Heights::ACROSS {
            for column in 0..Heights::ACROSS {
                let sample = &mut self.rock[row * Heights::ACROSS + column];
                if sample[0] != 0 && bare(column, row) {
                    sample[0] |= crate::rock::FOOT_ROCK_STEPS << 2;
                }
            }
        }
        self
    }

    /// The ground with every cell between the sea and a rock made bare rock whole, whatever its slope: a cell with the
    /// sea's ground at a corner (`sea(column, row)`) and bare rock at another (`rock(column, row, slope)` says its
    /// number). A triangle is one rock, its cell's north-west corner's, and what the shader paints of the ground's own
    /// colour on a wall (the turf in its pockets, the wall not yet steep enough) is the drawing's sea there, which
    /// stood in the rock as holes and wedges. After `with_bare_rock`.
    pub fn with_rock_to_the_sea(
        mut self,
        sea: impl Fn(usize, usize) -> bool,
        rock: impl Fn(usize, usize, f64) -> Option<u8>,
    ) -> Ground {
        let mut marked = Vec::new();
        for row in 0..Heights::ACROSS - 1 {
            for column in 0..Heights::ACROSS - 1 {
                let corners = [(0, 0), (1, 0), (0, 1), (1, 1)]
                    .map(|(across, down)| (column + across, row + down));
                if !corners.iter().any(|&(column, row)| sea(column, row)) {
                    continue;
                }
                let number = corners
                    .iter()
                    .find_map(|&(column, row)| rock(column, row, self.slope(column, row)));
                marked.extend(number.map(|number| (row * Heights::ACROSS + column, number)));
            }
        }
        for (sample, number) in marked {
            self.rock[sample][0] = number | crate::rock::FOOT_ROCK_STEPS << 2;
        }
        self
    }

    /// The ground with its slope at every sample (by central differences, from the samples either side each way;
    /// `beyond(column, row)` is the height of a sample past the chunk's side, from the chunk's north-west corner, so
    /// a sample two chunks share has the same slope in both), with the number of its rock (`rock::rock_of`) where
    /// `rock(column, row)` says and the height of the face it is on (`rock::rock_byte`), and the foot of a cliff where
    /// `foot(rock, column, row, height)` says.
    pub fn with_rock(
        mut self,
        rock: impl Fn(usize, usize) -> u8,
        beyond: impl Fn(isize, isize) -> Option<f32>,
        foot: impl Fn(u8, usize, usize, f32) -> bool,
    ) -> Ground {
        let across = Heights::ACROSS as isize;
        let height = |column: isize, row: isize| {
            if (0..across).contains(&column) && (0..across).contains(&row) {
                Some(self.samples[(row * across + column) as usize])
                    .filter(|height| !height.is_nan())
            } else {
                beyond(column, row).filter(|height| !height.is_nan())
            }
        };
        let along = |before: Option<f32>, here: f32, after: Option<f32>| match (before, after) {
            (Some(before), Some(after)) => f64::from(after - before) / 2.0,
            (None, Some(after)) => f64::from(after - here),
            (Some(before), None) => f64::from(here - before),
            (None, None) => 0.0,
        };
        let gradient = |column: isize, row: isize| {
            let here = height(column, row)?;
            Some((
                along(height(column - 1, row), here, height(column + 1, row)) / Heights::STEP,
                -along(height(column, row - 1), here, height(column, row + 1)) / Heights::STEP,
            ))
        };
        // the height of the face a sample is on, from its foot to its brow: the ground walked up its fall line until
        // it is no longer the face, and down it the same, a metre a step to the nearest sample
        let face_height = |column: isize, row: isize, (east, north): (f64, f64)| {
            let slope = east.hypot(north);
            if slope < crate::rock::FACE_SLOPE {
                return 0.0;
            }
            let (east, north) = (east / slope, north / slope);
            let end = |way: f64| {
                let mut last = height(column, row);
                for step in 1..=crate::rock::FACE_REACH {
                    let metres = way * step as f64 / Heights::STEP;
                    // rows run south
                    let at = (
                        column + (east * metres).round() as isize,
                        row - (north * metres).round() as isize,
                    );
                    let Some((at_east, at_north)) = gradient(at.0, at.1) else {
                        break;
                    };
                    last = height(at.0, at.1);
                    if at_east.hypot(at_north) < crate::rock::FACE_SLOPE {
                        break;
                    }
                }
                last
            };
            match (end(1.0), end(-1.0)) {
                (Some(top), Some(bottom)) => f64::from(top - bottom).max(0.0),
                _ => 0.0,
            }
        };
        // the slopes of the samples and of a margin round them, for the way a face looks (`FACE_WAY_REACH`)
        let reach = crate::rock::FACE_WAY_REACH as isize;
        let side = across + 2 * reach;
        let slopes: Vec<Option<(f64, f64)>> = (0..side * side)
            .map(|index| gradient(index % side - reach, index / side - reach))
            .collect();
        let slope_at =
            |column: isize, row: isize| slopes[((row + reach) * side + column + reach) as usize];
        // the way a face looks, from the slopes round the sample: a face that runs at a slant to the samples is a
        // staircase of them, each turned to one of their ways, which the light would draw as strips down the face
        let face_way = |column: isize, row: isize, (east, north): (f64, f64)| {
            let (mut sum_east, mut sum_north) = (0.0, 0.0);
            for up in -reach..=reach {
                for across in -reach..=reach {
                    if let Some((east, north)) = slope_at(column + across, row + up) {
                        sum_east += east;
                        sum_north += north;
                    }
                }
            }
            let (slope, summed) = (east.hypot(north), sum_east.hypot(sum_north));
            if summed <= 0.0 {
                return (east, north);
            }
            (sum_east / summed * slope, sum_north / summed * slope)
        };
        let mut cliff = Vec::with_capacity(self.rock.len());
        for row in 0..across {
            for column in 0..across {
                let Some(here) = height(column, row) else {
                    cliff.push(self.rock[(row * across + column) as usize]);
                    continue;
                };
                let local = slope_at(column, row).unwrap_or((0.0, 0.0));
                let number = rock(column as usize, row as usize);
                // the toe of a wall that stands in the water with no foot is the wall: its lowest samples and the
                // sea's beside them take the steepest slope beside them, the wall's, so the wall is bare down into
                // the water and its edge is the water's, not the samples' own slopes from triangle to triangle
                let toe = number > 0
                    && !crate::rock::ROCKS[usize::from(number) - 1].foot
                    && here < crate::rock::FOOT_UNDER;
                let local = if toe {
                    let reach = crate::rock::FOOT_SHORE_REACH as isize;
                    (-reach..=reach)
                        .flat_map(|up| (-reach..=reach).map(move |across| (across, up)))
                        .filter_map(|(across, up)| slope_at(column + across, row + up))
                        .fold(local, |steepest, slope| {
                            if slope.0.hypot(slope.1) > steepest.0.hypot(steepest.1) {
                                slope
                            } else {
                                steepest
                            }
                        })
                } else {
                    local
                };
                // a rock's slope keeps its steepness and takes the way its face looks
                let (east, north, face) = if number > 0 {
                    let (east, north) = face_way(column, row, local);
                    (east, north, face_height(column, row, (east, north)))
                } else {
                    (local.0, local.1, 0.0)
                };
                let (east, north) = (
                    crate::rock::gradient_byte(east),
                    crate::rock::gradient_byte(north),
                );
                let (column, row) = (column as usize, row as usize);
                let foot = number > 0 && foot(number, column, row, here);
                cliff.push([
                    crate::rock::rock_byte(number, face),
                    if foot { 255 } else { 0 },
                    east,
                    north,
                ]);
            }
        }
        self.rock = cliff;
        self
    }

    /// The ground with the samples round a flower meadow marked as such (`MEADOW_MARK`), with their share of it
    /// where a cliff's foot is told, for the shader's meadow ground; after `with_rock`, and a sample of a rock keeps
    /// its rock. `meadow(column, row)` is asked past the chunk's sides too, so a meadow runs on across them. A
    /// triangle is one mark, its first corner's, so every sample within a step of one with a share is marked, and
    /// the edge the shader draws is the smooth share's and not the triangles'.
    pub fn with_meadow(mut self, meadow: impl Fn(isize, isize) -> bool) -> Ground {
        for row in 0..Heights::ACROSS {
            for column in 0..Heights::ACROSS {
                let rock = &mut self.rock[row * Heights::ACROSS + column];
                // a rock, a dike or a salt marsh's floor is there already
                if rock[0] != 0 || rock[1] != 0 {
                    continue;
                }
                let (column, row) = (column as isize, row as isize);
                let share = |column: isize, row: isize| {
                    let within = (-1..=1)
                        .flat_map(|down| (-1..=1).map(move |along| (column + along, row + down)))
                        .filter(|(column, row)| meadow(*column, *row))
                        .count();
                    within as f64 / 9.0
                };
                let near =
                    (-2..=2).any(|down| (-2..=2).any(|along| meadow(column + along, row + down)));
                if near {
                    rock[0] = MEADOW_MARK;
                    rock[1] = (share(column, row) * 255.0).round() as u8;
                }
            }
        }
        self
    }

    /// The bytes of the sample at (`column`, `row`) the mesh carries of its rock (`Ground::rock`).
    pub fn rock(&self, column: usize, row: usize) -> [u8; 4] {
        let level = crate::rock::gradient_byte(0.0);
        if column < Heights::ACROSS && row < Heights::ACROSS {
            self.rock[row * Heights::ACROSS + column]
        } else {
            [0, 0, level, level]
        }
    }

    /// The ground with the holes in a face of rock closed: a sample of sand (`sand(column, row)`) that is not steep
    /// enough for the face (under `FACE_FROM`) with face on two opposite sides of it takes the rock and the slope of
    /// the steeper one, or it stood in the face as a tongue of sand; after `with_rock`. Samples on the chunk's sides,
    /// which have no neighbour on one side here, are left as they are.
    pub fn with_closed_face(mut self, number: u8, sand: impl Fn(usize, usize) -> bool) -> Ground {
        let level = |rock: [u8; 4]| crate::rock::slope_of_bytes(rock[2], rock[3]);
        let face = |rock: [u8; 4]| rock[0] & 3 == number && level(rock) >= crate::rock::FACE_FROM;
        // (again until nothing changes, as a wider tongue is narrower after each pass; a pass only adds face, so it ends)
        let mut closing = true;
        while closing {
            closing = false;
            let before = self.rock.clone();
            let at = |column: usize, row: usize| before[row * Heights::ACROSS + column];
            for row in 1..Heights::ACROSS - 1 {
                for column in 1..Heights::ACROSS - 1 {
                    if face(at(column, row)) || !sand(column, row) {
                        continue;
                    }
                    let steeper = [
                        ((column - 1, row), (column + 1, row)),
                        ((column, row - 1), (column, row + 1)),
                        ((column - 1, row - 1), (column + 1, row + 1)),
                        ((column - 1, row + 1), (column + 1, row - 1)),
                    ]
                    .into_iter()
                    .map(|(one, other)| (at(one.0, one.1), at(other.0, other.1)))
                    .find(|&(one, other)| face(one) && face(other))
                    .map(|(one, other)| {
                        if level(one) >= level(other) {
                            one
                        } else {
                            other
                        }
                    });
                    if let Some(rock) = steeper {
                        self.rock[row * Heights::ACROSS + column] = rock;
                        closing = true;
                    }
                }
            }
        }
        self
    }

    /// The ground with the samples near a dike (`dike::near`) marked as such (`DIKE_MARK`), their share of the
    /// dike's look where a cliff's foot is told and their smoothed slope in place of their own, for the shader's
    /// grass tones; after `with_rock`, and a sample of a rock keeps its rock.
    pub fn with_dike(mut self, dike: impl Fn(usize, usize) -> Option<DikeSample>) -> Ground {
        for row in 0..Heights::ACROSS {
            for column in 0..Heights::ACROSS {
                let rock = &mut self.rock[row * Heights::ACROSS + column];
                if rock[0] != 0 {
                    continue;
                }
                if let Some(sample) = dike(column, row) {
                    *rock = [
                        DIKE_MARK,
                        (sample.share * 255.0).round() as u8,
                        crate::rock::gradient_byte(sample.slope.0),
                        crate::rock::gradient_byte(sample.slope.1),
                    ];
                }
            }
        }
        // the shader takes a triangle's mark from its first corner and the share between its corners, and a share with
        // no mark is a salt marsh's floor (`with_salt_marsh`): what is beside a dike's sample is marked too, with no
        // share of it
        let bare = |rock: [u8; 4]| rock[0] == 0 && rock[1] == 0;
        let beside: Vec<usize> = (0..self.rock.len())
            .filter(|index| bare(self.rock[*index]))
            .filter(|index| {
                let (column, row) = (index % Heights::ACROSS, index / Heights::ACROSS);
                (row.saturating_sub(1)..=(row + 1).min(Heights::ACROSS - 1)).any(|row| {
                    (column.saturating_sub(1)..=(column + 1).min(Heights::ACROSS - 1)).any(
                        |column| {
                            let rock = self.rock[row * Heights::ACROSS + column];
                            rock[0] == DIKE_MARK && rock[1] > 0
                        },
                    )
                })
            })
            .collect();
        for index in beside {
            self.rock[index][0] = DIKE_MARK;
        }
        self
    }

    /// How steep the ground is at the sample (`column`, `row`), rise over run, as the shader is given it
    /// (`with_rock`); 0 before the slope is worked out.
    pub fn slope(&self, column: usize, row: usize) -> f64 {
        let [_, _, east, north] = self.rock(column, row);
        crate::rock::slope_of_bytes(east, north)
    }

    /// Whether the sample at (`column`, `row`) is the foot of a cliff (`with_rock`).
    pub fn cliff_foot(&self, column: usize, row: usize) -> bool {
        let [number, foot, ..] = self.rock(column, row);
        number & 3 != 0 && foot > 0
    }

    /// The ground with the samples where `heath(column, row)` marked as a heath's (`HEATH_MARK`); after `with_rock`, and
    /// a sample of a rock or beside one keeps what it has, so no triangle of a cliff takes the heath's mark for its
    /// rock. Only the rock's number is written: the other bytes are what they were.
    pub fn with_heath(mut self, heath: impl Fn(usize, usize) -> bool) -> Ground {
        let across = Heights::ACROSS;
        let rocky: Vec<bool> = self.rock.iter().map(|rock| rock[0] & 3 != 0).collect();
        for row in 0..across {
            for column in 0..across {
                let beside_a_rock =
                    (row.saturating_sub(1)..=(row + 1).min(across - 1)).any(|row| {
                        (column.saturating_sub(1)..=(column + 1).min(across - 1))
                            .any(|column| rocky[row * across + column])
                    });
                // a dike, a meadow and a salt marsh's floor keep what they have a share of, and not the samples
                // beside them their marks reach
                let free = self.rock[row * across + column][1] == 0;
                if !beside_a_rock && free && heath(column, row) {
                    self.rock[row * across + column][0] = HEATH_MARK;
                }
            }
        }
        self
    }

    /// The ground with the samples where `bare(column, row)` is true as bare dry sand.
    pub fn with_bare_sand(mut self, bare: impl Fn(usize, usize) -> bool) -> Ground {
        for row in 0..Heights::ACROSS {
            for column in 0..Heights::ACROSS {
                self.bare_sand[row * Heights::ACROSS + column] = bare(column, row);
            }
        }
        self
    }

    /// The ground with the samples where `sand(column, row)` is true as dry sand, grown on or bare.
    pub fn with_sand(mut self, sand: impl Fn(usize, usize) -> bool) -> Ground {
        for row in 0..Heights::ACROSS {
            for column in 0..Heights::ACROSS {
                self.sand[row * Heights::ACROSS + column] = sand(column, row);
            }
        }
        self
    }

    /// Marks sphagnum samples for the shader and raises the same ground mesh into shallow, irregular folds, by
    /// `inland(column, row)` of them (0 at the bog's edge to 1 inside it), so the mat meets the ground round it level.
    /// The folds' formula is `moss_folds` in `water.wgsl` too, which lights them from its own smooth slope.
    pub fn with_moss(
        mut self,
        piece: Piece,
        moss: impl Fn(usize, usize) -> bool,
        inland: impl Fn(usize, usize) -> f64,
    ) -> Ground {
        let (west, north) = piece.corner();
        for row in 0..Heights::ACROSS {
            for column in 0..Heights::ACROSS {
                if moss(column, row) {
                    let index = row * Heights::ACROSS + column;
                    self.moss[index] = true;
                    let east = west + column as f64 * Heights::STEP;
                    let north = north - row as f64 * Heights::STEP;
                    // Offset the crossings slowly so the peaks join irregularly and span several mesh cells.
                    let drift = (0.29 * east + 0.18 * north).sin();
                    let fold = (0.82 * east + 0.41 * north + 1.2 * drift).sin();
                    let cross = (0.53 * east - 1.08 * north - 0.8 * drift).sin();
                    let rise = 0.5 + 0.26 * fold + 0.15 * cross + 0.09 * drift;
                    self.samples[index] +=
                        ((0.02 + 0.53 * rise * rise) * inland(column, row)) as f32;
                }
            }
        }
        self
    }

    /// The ground with `grass(column, row)` of each sample grown over with grass the drawing does not have.
    pub fn with_grass(mut self, grass: impl Fn(usize, usize) -> f32) -> Ground {
        for row in 0..Heights::ACROSS {
            for column in 0..Heights::ACROSS {
                self.grass[row * Heights::ACROSS + column] = grass(column, row).clamp(0.0, 1.0);
            }
        }
        self
    }

    /// The ground with `footing(column, row)` of each sample a landmark's concrete footing.
    pub fn with_footing(mut self, footing: impl Fn(usize, usize) -> f32) -> Ground {
        for row in 0..Heights::ACROSS {
            for column in 0..Heights::ACROSS {
                self.footing[row * Heights::ACROSS + column] = footing(column, row).clamp(0.0, 1.0);
            }
        }
        self
    }

    /// The ground with the samples `trodden(column, row)` trodden by a gate.
    pub fn with_trodden(mut self, trodden: impl Fn(usize, usize) -> bool) -> Ground {
        for row in 0..Heights::ACROSS {
            for column in 0..Heights::ACROSS {
                self.trodden[row * Heights::ACROSS + column] = trodden(column, row);
            }
        }
        self
    }

    /// Whether the sample at (`column`, `row`) is trodden by a gate.
    pub fn trodden(&self, column: usize, row: usize) -> bool {
        column < Heights::ACROSS
            && row < Heights::ACROSS
            && self.trodden[row * Heights::ACROSS + column]
    }

    /// The ground with the samples `metres(column, row)` from a crop's nearest tramline, signed
    /// (`Grounds::tramline`; `None`: far, or no crop).
    pub fn with_tramlines(mut self, metres: impl Fn(usize, usize) -> Option<f64>) -> Ground {
        for row in 0..Heights::ACROSS {
            for column in 0..Heights::ACROSS {
                self.tramline[row * Heights::ACROSS + column] = metres(column, row)
                    .map_or(1.0, |metres| {
                        (0.5 + 0.5 * metres / Grounds::TRAMLINE_TOLD).clamp(0.0, 1.0) as f32
                    });
            }
        }
        self
    }

    /// How far the sample at (`column`, `row`) is from a crop's nearest tramline, signed, taken to 0 to 1
    /// (`with_tramlines`): 1 for far.
    pub fn tramline(&self, column: usize, row: usize) -> f32 {
        if column < Heights::ACROSS && row < Heights::ACROSS {
            self.tramline[row * Heights::ACROSS + column]
        } else {
            1.0
        }
    }

    /// How much of the sample at (`column`, `row`) is a landmark's concrete footing.
    pub fn footing(&self, column: usize, row: usize) -> f32 {
        if column < Heights::ACROSS && row < Heights::ACROSS {
            self.footing[row * Heights::ACROSS + column]
        } else {
            0.0
        }
    }

    /// How much of the sample at (`column`, `row`) is grown over with grass the drawing does not have.
    pub fn grass(&self, column: usize, row: usize) -> f32 {
        if column < Heights::ACROSS && row < Heights::ACROSS {
            self.grass[row * Heights::ACROSS + column]
        } else {
            0.0
        }
    }

    /// The ground with as much of each sample a strand as `strand(column, row)` says, and as much of the sea's bed
    /// there mud as `sea_mud(column, row)` says (`Ground::strand`, `Ground::sea_mud`).
    pub fn with_shore(
        mut self,
        strand: impl Fn(usize, usize) -> f32,
        sea_mud: impl Fn(usize, usize) -> f32,
    ) -> Ground {
        for row in 0..Heights::ACROSS {
            for column in 0..Heights::ACROSS {
                self.strand[row * Heights::ACROSS + column] = strand(column, row);
                self.sea_mud[row * Heights::ACROSS + column] = sea_mud(column, row);
            }
        }
        self
    }

    /// The ground with the samples where `pasture(column, row)` is true plain pasture (`Ground::pasture`).
    pub fn with_pasture(mut self, pasture: impl Fn(usize, usize) -> bool) -> Ground {
        for row in 0..Heights::ACROSS {
            for column in 0..Heights::ACROSS {
                self.pasture[row * Heights::ACROSS + column] = pasture(column, row);
            }
        }
        self
    }

    /// Whether the sample at (`column`, `row`) is plain pasture.
    pub fn pasture(&self, column: usize, row: usize) -> bool {
        column < Heights::ACROSS
            && row < Heights::ACROSS
            && self.pasture[row * Heights::ACROSS + column]
    }

    /// The ground with the samples where `salt(column, row)` is true a salt marsh's floor, for the clumps and mud
    /// the shader paints there. It is told in the place of a cliff's foot, which only ground of a rock has, so it
    /// takes no vertex attribute of its own: after `with_rock`.
    pub fn with_salt_marsh(mut self, salt: impl Fn(usize, usize) -> bool) -> Ground {
        for row in 0..Heights::ACROSS {
            for column in 0..Heights::ACROSS {
                let index = row * Heights::ACROSS + column;
                if self.rock[index][0] == 0 && salt(column, row) {
                    self.rock[index][1] = u8::MAX;
                }
            }
        }
        self
    }

    /// The ground with `reed_marsh(column, row)` of each sample (`Ground::reed_marsh`).
    pub fn with_reed_marsh(mut self, reed_marsh: impl Fn(usize, usize) -> f32) -> Ground {
        for row in 0..Heights::ACROSS {
            for column in 0..Heights::ACROSS {
                self.reed_marsh[row * Heights::ACROSS + column] =
                    reed_marsh(column, row).clamp(0.0, 1.0);
            }
        }
        self
    }

    /// How far into a reed marsh the sample at (`column`, `row`) is; 0 for other ground.
    pub fn reed_marsh(&self, column: usize, row: usize) -> f32 {
        if column < Heights::ACROSS && row < Heights::ACROSS {
            self.reed_marsh[row * Heights::ACROSS + column]
        } else {
            0.0
        }
    }

    /// The ground with the samples where `hay(column, row)` is true a cut hay meadow (`Ground::hay`).
    pub fn with_hay(mut self, hay: impl Fn(usize, usize) -> bool) -> Ground {
        for row in 0..Heights::ACROSS {
            for column in 0..Heights::ACROSS {
                self.hay[row * Heights::ACROSS + column] = hay(column, row);
            }
        }
        self
    }

    /// Whether the sample at (`column`, `row`) is a cut hay meadow.
    pub fn hay(&self, column: usize, row: usize) -> bool {
        column < Heights::ACROSS
            && row < Heights::ACROSS
            && self.hay[row * Heights::ACROSS + column]
    }

    /// The ground with as much of each sample an alder carr's as `carr(column, row)` says (`Ground::carr`).
    pub fn with_carr(mut self, carr: impl Fn(usize, usize) -> f32) -> Ground {
        for row in 0..Heights::ACROSS {
            for column in 0..Heights::ACROSS {
                self.carr[row * Heights::ACROSS + column] = carr(column, row);
            }
        }
        self
    }

    /// How much of the sample at (`column`, `row`) is an alder carr's, 0 to 1.
    pub fn carr(&self, column: usize, row: usize) -> f32 {
        if column < Heights::ACROSS && row < Heights::ACROSS {
            self.carr[row * Heights::ACROSS + column]
        } else {
            0.0
        }
    }

    /// The ground with the samples where `orchard(column, row)` is how close a trunk is an orchard's
    /// (`Ground::orchard`), and `None` other ground.
    pub fn with_orchard(mut self, orchard: impl Fn(usize, usize) -> Option<f32>) -> Ground {
        for row in 0..Heights::ACROSS {
            for column in 0..Heights::ACROSS {
                self.orchard[row * Heights::ACROSS + column] = orchard(column, row)
                    .map_or(0.0, |closeness| {
                        ORCHARD_LEAST + (1.0 - ORCHARD_LEAST) * closeness.clamp(0.0, 1.0)
                    });
            }
        }
        self
    }

    /// What the sample at (`column`, `row`) is of an orchard (`Ground::orchard`).
    pub fn orchard(&self, column: usize, row: usize) -> f32 {
        if column < Heights::ACROSS && row < Heights::ACROSS {
            self.orchard[row * Heights::ACROSS + column]
        } else {
            0.0
        }
    }

    /// The ground with the samples where `damp(column, row)` is true damp grassland (`Ground::damp`).
    pub fn with_damp(mut self, damp: impl Fn(usize, usize) -> bool) -> Ground {
        for row in 0..Heights::ACROSS {
            for column in 0..Heights::ACROSS {
                self.damp[row * Heights::ACROSS + column] = damp(column, row);
            }
        }
        self
    }

    /// Whether the sample at (`column`, `row`) is damp grassland.
    pub fn damp(&self, column: usize, row: usize) -> bool {
        column < Heights::ACROSS
            && row < Heights::ACROSS
            && self.damp[row * Heights::ACROSS + column]
    }

    /// The ground with `earth_path(column, row)` of each sample a path of earth (`Ground::earth_path`).
    pub fn with_earth_path(mut self, earth_path: impl Fn(usize, usize) -> f32) -> Ground {
        for row in 0..Heights::ACROSS {
            for column in 0..Heights::ACROSS {
                self.earth_path[row * Heights::ACROSS + column] = earth_path(column, row);
            }
        }
        self
    }

    /// Whether the sample at (`column`, `row`) is a path of earth through grass.
    pub fn earth_path(&self, column: usize, row: usize) -> f32 {
        if column < Heights::ACROSS && row < Heights::ACROSS {
            self.earth_path[row * Heights::ACROSS + column]
        } else {
            0.0
        }
    }

    /// How much of the sample at (`column`, `row`) is a strand of shale, shingle and weed, 0 to 1.
    pub fn strand(&self, column: usize, row: usize) -> f32 {
        if column < Heights::ACROSS && row < Heights::ACROSS {
            self.strand[row * Heights::ACROSS + column]
        } else {
            0.0
        }
    }

    /// How much of the sea's bed at the sample at (`column`, `row`) is mud, 0 to 1.
    pub fn sea_mud(&self, column: usize, row: usize) -> f32 {
        if column < Heights::ACROSS && row < Heights::ACROSS {
            self.sea_mud[row * Heights::ACROSS + column]
        } else {
            0.0
        }
    }

    /// The ground with as much of each sample a groyne's stones as `stones(column, row)` says (`Ground::stones`).
    pub fn with_stones(mut self, stones: impl Fn(usize, usize) -> f32) -> Ground {
        for row in 0..Heights::ACROSS {
            for column in 0..Heights::ACROSS {
                self.stones[row * Heights::ACROSS + column] = stones(column, row);
            }
        }
        self
    }

    /// How much of the sample at (`column`, `row`) is a groyne's stones, 0 to 1.
    pub fn stones(&self, column: usize, row: usize) -> f32 {
        if column < Heights::ACROSS && row < Heights::ACROSS {
            self.stones[row * Heights::ACROSS + column]
        } else {
            0.0
        }
    }

    /// The ground with the samples where `floor(column, row)` is true a wood's floor (`Ground::floor`).
    pub fn with_forest_floor(mut self, floor: impl Fn(usize, usize) -> bool) -> Ground {
        for row in 0..Heights::ACROSS {
            for column in 0..Heights::ACROSS {
                self.floor[row * Heights::ACROSS + column] = floor(column, row);
            }
        }
        self
    }

    /// The ground with the samples that `crop(column, row)` says are of a crop field marked as such, with which
    /// way the field's drill rows run (`Grounds::crop_rows`) and whether it is harvested. A crop sample is in no
    /// bulb field, so the mark is told in `Ground::bed_direction`, above every bed's direction (`CROP_SAMPLE`):
    /// the shader paints such a sample's own colour and rows and not the drawing's.
    pub fn with_crop(mut self, crop: impl Fn(usize, usize) -> Option<(u8, bool)>) -> Ground {
        for row in 0..Heights::ACROSS {
            for column in 0..Heights::ACROSS {
                if let Some((way, harvested)) = crop(column, row) {
                    let harvested = if harvested { CROP_HARVESTED } else { 0 };
                    self.bed_direction[row * Heights::ACROSS + column] =
                        CROP_SAMPLE | harvested | u16::from(way);
                }
            }
        }
        self
    }

    /// The ground with the samples that `bulbs(column, row)` says are of a bulb field what it says
    /// (`Ground::bulbs`, `Ground::bed_direction`). A sample at the chunk's side has fewer neighbours, and its
    /// mean is of those it has. The beds' way is carried two samples out of each field, so every corner of a
    /// triangle of the mesh that a bed is painted on has it.
    pub fn with_bulbs(mut self, bulbs: impl Fn(usize, usize) -> Option<BulbGround>) -> Ground {
        let across = Heights::ACROSS;
        let mut field = vec![None; across * across];
        for row in 0..across {
            for column in 0..across {
                field[row * across + column] = bulbs(column, row);
            }
        }
        let around = |column: usize, row: usize| {
            (row.saturating_sub(1)..=(row + 1).min(across - 1)).flat_map(move |near_row| {
                (column.saturating_sub(1)..=(column + 1).min(across - 1))
                    .map(move |near_column| near_row * across + near_column)
            })
        };
        for row in 0..across {
            for column in 0..across {
                let (mut count, mut level) = (0u32, 0.0f32);
                for near in around(column, row) {
                    count += 1;
                    level += field[near].map_or(0.0, BulbGround::level);
                }
                self.bulbs[row * across + column] = level / count as f32;
            }
        }
        let mut directions: Vec<Option<u16>> = field
            .iter()
            .map(|sample| sample.and_then(BulbGround::direction))
            .collect();
        for _ in 0..2 {
            let before = directions.clone();
            for row in 0..across {
                for column in 0..across {
                    if before[row * across + column].is_none() {
                        directions[row * across + column] =
                            around(column, row).find_map(|near| before[near]);
                    }
                }
            }
        }
        self.bed_direction = directions
            .into_iter()
            .map(|direction| direction.unwrap_or(0))
            .collect();
        self
    }

    /// How far into a bulb field the ground round the sample at (`column`, `row`) is (`with_bulbs`).
    pub fn bulbs(&self, column: usize, row: usize) -> f32 {
        if column < Heights::ACROSS && row < Heights::ACROSS {
            self.bulbs[row * Heights::ACROSS + column]
        } else {
            0.0
        }
    }

    /// Which way across the beds of the bulb field at or next to the sample at (`column`, `row`) lie.
    pub fn bed_direction(&self, column: usize, row: usize) -> u16 {
        if column < Heights::ACROSS && row < Heights::ACROSS {
            self.bed_direction[row * Heights::ACROSS + column]
        } else {
            0
        }
    }

    /// Whether the sample at (`column`, `row`) is a wood's floor.
    pub fn floor(&self, column: usize, row: usize) -> bool {
        column < Heights::ACROSS
            && row < Heights::ACROSS
            && self.floor[row * Heights::ACROSS + column]
    }

    /// Whether the sample at (`column`, `row`) is a bog's sphagnum.
    pub fn moss(&self, column: usize, row: usize) -> bool {
        column < Heights::ACROSS
            && row < Heights::ACROSS
            && self.moss[row * Heights::ACROSS + column]
    }

    /// Whether the sample at (`column`, `row`) is bare dry sand.
    pub fn bare_sand(&self, column: usize, row: usize) -> bool {
        column < Heights::ACROSS
            && row < Heights::ACROSS
            && self.bare_sand[row * Heights::ACROSS + column]
    }

    /// Whether the sample at (`column`, `row`) is dry sand (`with_sand`).
    pub fn sand(&self, column: usize, row: usize) -> bool {
        column < Heights::ACROSS
            && row < Heights::ACROSS
            && self.sand[row * Heights::ACROSS + column]
    }

    /// The height at the sample `column` from the west side and `row` from the north side, in
    /// metres, or `None` where there is none.
    pub fn at(&self, column: usize, row: usize) -> Option<f32> {
        if column >= Heights::ACROSS || row >= Heights::ACROSS {
            return None;
        }
        let height = self.samples[row * Heights::ACROSS + column];
        (!height.is_nan()).then_some(height)
    }

    /// Whether the cell with its north-west corner at this sample has a height at each corner, and so is ground.
    pub fn has_cell(&self, column: usize, row: usize) -> bool {
        [(0, 0), (1, 0), (0, 1), (1, 1)]
            .into_iter()
            .all(|(across, down)| self.at(column + across, row + down).is_some())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_bulb_fields_bank_headland_and_beds_meet_midway_between_their_samples_and_carry_the_beds_way(
    ) {
        // from the west: other ground, the bank's grass, the headland's soil, the beds
        let ground = Ground::from_fn(|_, _| 1.0).with_bulbs(|column, _| match column {
            0..20 => None,
            20..30 => Some(BulbGround::Bank),
            30..40 => Some(BulbGround::Headland(700)),
            _ => Some(BulbGround::Bed(700)),
        });
        for row in 5..60 {
            for (column, level) in [(10, 0.0), (25, 1.0 / 3.0), (35, 2.0 / 3.0), (60, 1.0)] {
                assert!((ground.bulbs(column, row) - level).abs() < 1e-6);
            }
            // midway between the last sample of one and the first of the next the mean is midway between the
            // two, which are the shader's sixth, half and five sixths
            for (first, between) in [(20, 1.0 / 6.0), (30, 0.5), (40, 5.0 / 6.0)] {
                let (before, after) = (ground.bulbs(first - 1, row), ground.bulbs(first, row));
                assert!(((before + after) / 2.0 - between).abs() < 1e-6, "{first}");
                assert!(before < between && between < after);
            }
            // the beds' way is the field's, and two samples out of it too; further there is none
            for column in [28, 29, 30, 45, 100] {
                assert_eq!(ground.bed_direction(column, row), 700, "{column}");
            }
            assert_eq!(ground.bed_direction(27, row), 0);
        }
        // at the chunk's side the mean is of the neighbours there are
        assert_eq!(ground.bulbs(0, 0), 0.0);
        assert_eq!(ground.bulbs(Heights::ACROSS - 1, Heights::ACROSS - 1), 1.0);
    }

    #[test]
    fn moss_relief_matches_across_a_chunk_edge_and_leaves_bare_ground_alone() {
        let west = Piece::at(1.0, -1.0);
        let east = Piece::at(1.0 + Piece::SIDE, -1.0);
        let left = Ground::from_fn(|_, _| 1.0).with_moss(west, |_, row| row % 2 == 0, |_, _| 1.0);
        let right = Ground::from_fn(|_, _| 1.0).with_moss(east, |_, row| row % 2 == 0, |_, _| 1.0);
        for row in 0..Heights::ACROSS {
            let height = left.at(Heights::ACROSS - 1, row).unwrap();
            assert_eq!(height, right.at(0, row).unwrap());
            if row % 2 == 0 {
                assert!((1.02..=1.55).contains(&height));
            } else {
                assert_eq!(height, 1.0);
            }
        }
    }

    #[test]
    #[ignore = "lays a map out with the generator, seconds each: cargo test -p atrium-map -- --ignored"]
    fn the_generators_heights_read_into_a_ground_sample_for_sample() {
        let pieces = crate::fixtures::started_pieces();
        let (piece, _) = pieces.fingerprints().next().expect("a piece");
        let heights = pieces.heights(piece).expect("it has heights");
        let ground = Ground::of(heights);
        for row in 0..Heights::ACROSS {
            for column in 0..Heights::ACROSS {
                assert_eq!(ground.at(column, row), heights.at(column, row));
            }
        }
        assert_eq!(ground.at(Heights::ACROSS, 0), None);
    }

    #[test]
    fn a_dikes_sample_is_marked_in_the_rocks_place_and_is_no_cliffs_foot() {
        let sample = DikeSample {
            share: 0.5,
            slope: (0.0, 0.0),
        };
        let ground = Ground::from_fn(|_, _| 0.0)
            .with_rock(
                |column, _| u8::from(column == 1),
                |_, _| None,
                |_, _, _, _| false,
            )
            .with_dike(|_, row| (row == 0).then_some(sample));
        assert_eq!(ground.rock(0, 0)[..2], [DIKE_MARK, 128]);
        assert!(!ground.cliff_foot(0, 0));
        assert_eq!(ground.rock(1, 0)[0] & 3, 1);
        // what is beside it has its mark and no share, or a salt marsh would show in the triangles between
        assert_eq!(ground.rock(0, 1)[..2], [DIKE_MARK, 0]);
        assert_eq!(ground.rock(0, 2)[0], 0);
        assert_eq!(DIKE_MARK & 3, 0, "no rock to the shader");
    }

    #[test]
    fn a_meadow_is_marked_round_its_edge_with_its_share_and_is_no_rock() {
        let ground = Ground::from_fn(|_, _| 0.0)
            .with_rock(|_, _| 0, |_, _| None, |_, _, _, _| false)
            .with_meadow(|column, _| column < 5);
        assert_eq!(ground.rock(2, 3)[..2], [MEADOW_MARK, 255]);
        assert_eq!(ground.rock(5, 3)[..2], [MEADOW_MARK, 85]);
        // a step further out than the share reaches is marked, so no triangle's edge is the meadow's
        assert_eq!(ground.rock(6, 3)[..2], [MEADOW_MARK, 0]);
        assert_eq!(ground.rock(7, 3)[0], 0);
        assert!(!ground.cliff_foot(2, 3));
        assert_eq!(MEADOW_MARK & 3, 0);
    }

    #[test]
    fn a_heaths_mark_is_no_rock_and_stays_off_a_rock_and_what_is_beside_one() {
        let ground = Ground::from_fn(|_, _| 0.0)
            .with_rock(
                |column, row| u8::from(column == 1 && row == 0),
                |_, _| None,
                |_, _, _, _| false,
            )
            .with_heath(|_, _| true);
        assert_eq!(ground.rock(5, 5)[..2], [HEATH_MARK, 0]);
        assert_eq!(HEATH_MARK % 4, 0, "no rock to the shader");
        assert_eq!(ground.rock(1, 0)[0] & 3, 1, "the rock keeps its number");
        assert_eq!(ground.rock(2, 1)[0], 0, "a sample beside a rock is left");
    }

    #[test]
    fn a_ground_made_from_a_function_has_it_and_nan_is_no_height() {
        let ground = Ground::from_fn(|column, row| {
            if column == 3 {
                f32::NAN
            } else {
                (column + 10 * row) as f32
            }
        });
        assert_eq!(ground.at(2, 5), Some(52.0));
        assert_eq!(ground.at(3, 5), None);
    }
}
