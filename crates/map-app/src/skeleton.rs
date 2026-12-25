//! A model with a skeleton, read from a `.glb` file: which joints each point follows, the joints and
//! their rest pose, and the clips of animation. A pose is posed at a time of a clip and the model's
//! points are moved by it on the processor (linear blend skinning, as the glTF 2.0 specification
//! writes it). Only what a bird needs is read, and what is not understood is refused instead of
//! guessed: scales other than 1, interpolation other than linear, a point that follows more than two
//! joints. Pure: a function of the file's bytes.

use serde_json::Value;

use crate::model::{File, Model, ModelPoint};

/// A model with a skeleton: the model, which joints each of its points follows, the joints, and the clips.
pub struct Rigged {
    pub model: Model,
    /// Per point of the model, the joints it follows.
    follows: Vec<Follow>,
    /// The joints, a parent before its children.
    joints: Vec<Joint>,
    clips: Vec<Clip>,
    /// What follows each joint as flat plates, as the model was made.
    plates: Vec<(usize, Plate)>,
}

/// A flat piece: its middle, and from there to its sides, the thinnest up.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Plate {
    pub middle: [f32; 3],
    pub half: [[f32; 3]; 3],
}

/// The two joints a point follows and how much of each. The weights sum to 1; a point that follows
/// one joint has its second weight 0.
#[derive(Debug, Clone, Copy)]
struct Follow {
    joints: [usize; 2],
    weights: [f32; 2],
}

struct Joint {
    #[cfg(test)]
    name: String,
    /// The joint it hangs from, always an earlier one.
    parent: Option<usize>,
    /// Takes a point of the model, as it was made, to where it is in this joint's own axes.
    inverse_bind: Matrix,
    rest: Placed,
}

/// A joint against its parent: where it is and how it is turned.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Placed {
    place: [f32; 3],
    /// A unit quaternion, `[x, y, z, w]`.
    turn: [f32; 4],
}

/// Where every joint is, each against its parent: a place and a turn (a unit quaternion).
#[derive(Debug, Clone, PartialEq)]
pub struct Pose {
    joints: Vec<Placed>,
}

/// A piece of animation: its name, how long it is and, per joint, its sampled turns and places.
pub struct Clip {
    name: String,
    seconds: f64,
    /// One per joint, in the joints' order.
    tracks: Vec<Track>,
}

/// What a clip samples of one joint. What it does not sample stays as at rest.
#[derive(Default)]
struct Track {
    places: Option<Samples<[f32; 3]>>,
    turns: Option<Samples<[f32; 4]>>,
}

/// Values at times that go up, between which a value is mixed linearly.
struct Samples<Sample> {
    times: Vec<f64>,
    values: Vec<Sample>,
}

/// A 4 by 4 matrix by columns: `matrix[column][row]`, as glTF writes them.
type Matrix = [[f32; 4]; 4];

const IDENTITY: Matrix = [
    [1.0, 0.0, 0.0, 0.0],
    [0.0, 1.0, 0.0, 0.0],
    [0.0, 0.0, 1.0, 0.0],
    [0.0, 0.0, 0.0, 1.0],
];

/// How far from 1 a scale may be and still count as none.
const SCALE_ERROR: f32 = 1e-4;

/// How far from nothing a node's transform may be and still count as none.
const NO_TRANSFORM_ERROR: f32 = 1e-6;

impl Clip {
    /// How long once through it is, in seconds.
    pub fn seconds(&self) -> f64 {
        self.seconds
    }
}

impl Rigged {
    /// The rigged model in a `.glb` file's bytes.
    pub fn read(bytes: &[u8]) -> Result<Rigged, String> {
        let file = File::read(bytes)?;
        let nodes = file.json["nodes"].as_array().map_or(&[][..], Vec::as_slice);
        let skin_index = nodes
            .iter()
            .find_map(|node| {
                (node["mesh"].as_u64() == Some(0))
                    .then(|| node["skin"].as_u64())
                    .flatten()
            })
            .ok_or("it has no skeleton")?;
        let skin = &file.json["skins"][skin_index as usize];
        let model = Model::from_file(&file)?;

        let skeleton = Skeleton::read(nodes, skin)?;
        let inverse_binds = match skin["inverseBindMatrices"].as_u64() {
            Some(accessor) => {
                let matrices = file.floats(accessor, 16)?;
                if matrices.len() != skeleton.slot_count {
                    return Err(
                        "its skin has not as many inverse bind matrices as joints".to_owned()
                    );
                }
                matrices
                    .iter()
                    .map(|numbers| {
                        let mut matrix = IDENTITY;
                        for (column, values) in matrix.iter_mut().zip(numbers.chunks_exact(4)) {
                            column.copy_from_slice(values);
                        }
                        matrix
                    })
                    .collect()
            }
            None => vec![IDENTITY; skeleton.slot_count],
        };
        let joints = skeleton
            .order
            .iter()
            .map(|&node_index| {
                let node = &nodes[node_index];
                Ok(Joint {
                    #[cfg(test)]
                    name: node["name"].as_str().unwrap_or_default().to_owned(),
                    parent: skeleton.parent_joint[node_index],
                    inverse_bind: inverse_binds[skeleton.slot_of_node[node_index]],
                    rest: read_rest(node)?,
                })
            })
            .collect::<Result<Vec<_>, String>>()?;

        let primitive = &file.json["meshes"][0]["primitives"][0];
        let attribute = |name: &str| {
            primitive["attributes"][name]
                .as_u64()
                .ok_or(format!("it has no {name}"))
        };
        let slots = file.unsigned(attribute("JOINTS_0")?, 4)?;
        let weights = file.floats(attribute("WEIGHTS_0")?, 4)?;
        if slots.len() != model.points.len() || weights.len() != model.points.len() {
            return Err("its joints and weights are not as many as its points".to_owned());
        }
        let follows = slots
            .iter()
            .zip(&weights)
            .map(|(slots, weights)| follow(slots, weights, &skeleton))
            .collect::<Result<Vec<_>, String>>()?;

        let clips = file.json["animations"]
            .as_array()
            .map_or(&[][..], Vec::as_slice)
            .iter()
            .enumerate()
            .map(|(index, animation)| read_clip(&file, animation, index, &skeleton))
            .collect::<Result<Vec<_>, String>>()?;
        Ok(Rigged {
            plates: plates(&model, &follows, joints.len()),
            model,
            follows,
            joints,
            clips,
        })
    }

    /// The clip of a name.
    pub fn clip(&self, name: &str) -> Option<&Clip> {
        self.clips.iter().find(|clip| clip.name == name)
    }

    /// The pose the model was made in.
    #[cfg(test)]
    fn rest(&self) -> Pose {
        Pose {
            joints: self.joints.iter().map(|joint| joint.rest).collect(),
        }
    }

    /// The pose `seconds` into a clip, which goes round: a time past its end starts again, and a time
    /// before nothing counts back from its end.
    pub fn pose(&self, clip: &Clip, seconds: f64) -> Pose {
        let time = if clip.seconds > 0.0 {
            seconds.rem_euclid(clip.seconds)
        } else {
            0.0
        };
        Pose {
            joints: self
                .joints
                .iter()
                .zip(&clip.tracks)
                .map(|(joint, track)| Placed {
                    place: track.places.as_ref().map_or(joint.rest.place, |samples| {
                        let (before, after, share) = samples.between(time);
                        mix_places(before, after, share)
                    }),
                    turn: track.turns.as_ref().map_or(joint.rest.turn, |samples| {
                        let (before, after, share) = samples.between(time);
                        mix_turns(before, after, share)
                    }),
                })
                .collect(),
        }
    }

    /// A pose with `share` of a clip mixed in, `seconds` into it, that moves only some of the joints: the others stay
    /// as they are.
    pub fn overlaid(&self, mut pose: Pose, clip: &Clip, seconds: f64, share: f32) -> Pose {
        let over = self.pose(clip, seconds);
        for ((joint, over), track) in pose.joints.iter_mut().zip(&over.joints).zip(&clip.tracks) {
            if track.places.is_some() {
                joint.place = mix_places(&joint.place, &over.place, share);
            }
            if track.turns.is_some() {
                joint.turn = mix_turns(&joint.turn, &over.turn, share);
            }
        }
        pose
    }

    /// Where a pose puts each joint, in the model's own axes.
    fn worlds(&self, pose: &Pose) -> Vec<Matrix> {
        let mut worlds: Vec<Matrix> = Vec::with_capacity(self.joints.len());
        for (joint, placed) in self.joints.iter().zip(&pose.joints) {
            let local = matrix_of(placed);
            worlds.push(match joint.parent {
                Some(parent) => multiply(&worlds[parent], &local),
                None => local,
            });
        }
        worlds
    }

    /// Every joint's name, its parent's, and the way its bone points in a pose: along its own y, as Blender writes
    /// bones.
    #[cfg(test)]
    pub fn bones(&self, pose: &Pose) -> Vec<(&str, Option<&str>, [f32; 3])> {
        self.worlds(pose)
            .iter()
            .zip(&self.joints)
            .map(|(world, joint)| {
                let parent = joint.parent.map(|parent| self.joints[parent].name.as_str());
                let [x, y, z, _] = world[1];
                (joint.name.as_str(), parent, [x, y, z])
            })
            .collect()
    }

    /// The name of the joint each point follows most.
    #[cfg(test)]
    pub fn followed(&self) -> Vec<&str> {
        self.follows
            .iter()
            .map(|follow| {
                let most = usize::from(follow.weights[1] > follow.weights[0]);
                self.joints[follow.joints[most]].name.as_str()
            })
            .collect()
    }

    /// The plates as a pose moves them.
    pub fn plates(&self, pose: &Pose) -> Vec<Plate> {
        let worlds = self.worlds(pose);
        self.plates
            .iter()
            .map(|(joint, plate)| {
                let matrix = multiply(&worlds[*joint], &self.joints[*joint].inverse_bind);
                let turned = |way: [f32; 3]| {
                    [0, 1, 2].map(|row| (0..3).map(|axis| matrix[axis][row] * way[axis]).sum())
                };
                let middle: [f32; 3] = turned(plate.middle);
                Plate {
                    middle: [0, 1, 2].map(|row| middle[row] + matrix[3][row]),
                    half: plate.half.map(turned),
                }
            })
            .collect()
    }

    /// The model's points as a pose moves them: places and unit normals, in the model's own axes, in the
    /// order of `model.points`.
    pub fn skinned(&self, pose: &Pose) -> Vec<ModelPoint> {
        let skin_matrices: Vec<Matrix> = self
            .worlds(pose)
            .iter()
            .zip(&self.joints)
            .map(|(world, joint)| multiply(world, &joint.inverse_bind))
            .collect();

        self.model
            .points
            .iter()
            .zip(&self.follows)
            .map(|(point, follow)| {
                let mut position = [0.0; 3];
                let mut normal = [0.0; 3];
                for (joint, weight) in follow.joints.iter().zip(follow.weights) {
                    if weight == 0.0 {
                        continue;
                    }
                    let matrix = &skin_matrices[*joint];
                    for row in 0..3 {
                        let mut moved_position = matrix[3][row];
                        let mut moved_normal = 0.0;
                        for (column, axis) in matrix.iter().take(3).zip(0..3) {
                            moved_position += column[row] * point.position[axis];
                            moved_normal += column[row] * point.normal[axis];
                        }
                        position[row] += weight * moved_position;
                        normal[row] += weight * moved_normal;
                    }
                }
                let length = normal.iter().map(|part| part * part).sum::<f32>().sqrt();
                ModelPoint {
                    position,
                    normal: if length > 1e-12 {
                        normal.map(|part| part / length)
                    } else {
                        point.normal
                    },
                    uv: point.uv,
                }
            })
            .collect()
    }
}

/// What follows each joint as flat plates, seen from above: the model is made lying flat, y up. Each is cut along
/// its length in pieces about half as long as it is wide, so that a wing's taper and a neck are there.
fn plates(model: &Model, follows: &[Follow], joints: usize) -> Vec<(usize, Plate)> {
    let leads = |point: u32| {
        let follow = &follows[point as usize];
        follow.joints[usize::from(follow.weights[1] > follow.weights[0])]
    };
    let mut led: Vec<Vec<[[f32; 3]; 3]>> = vec![Vec::new(); joints];
    for triangle in &model.triangles {
        let [a, b, c] = triangle.map(leads);
        led[if b == c { b } else { a }]
            .push(triangle.map(|point| model.points[point as usize].position));
    }
    let mut found = Vec::new();
    for (joint, triangles) in led.iter().enumerate() {
        let Some(whole) = plate(triangles) else {
            continue;
        };
        let [long, second] = [0, 1].map(|side| length(whole.half[side]));
        let pieces = (2.0 * long / second.max(1e-3))
            .round()
            .clamp(1.0, MOST_PIECES);
        let along = whole.half[0].map(|part| part / long);
        let mut cut: Vec<Vec<[[f32; 3]; 3]>> = vec![Vec::new(); pieces as usize];
        for part in triangles.iter().flat_map(|triangle| quartered(*triangle)) {
            let off: f32 = (0..3)
                .map(|axis| {
                    (part.iter().map(|corner| corner[axis]).sum::<f32>() / 3.0 - whole.middle[axis])
                        * along[axis]
                })
                .sum();
            let piece = (0.5 * (off / long + 1.0) * pieces).clamp(0.0, pieces - 1.0);
            cut[piece as usize].push(part);
        }
        found.extend(cut.iter().filter_map(|part| Some((joint, plate(part)?))));
    }
    found
}

/// The most pieces a part is cut in.
const MOST_PIECES: f32 = 8.0;

fn length(way: [f32; 3]) -> f32 {
    way.iter().map(|part| part * part).sum::<f32>().sqrt()
}

/// A triangle in sixteen, by the middles of its sides twice over.
fn quartered(triangle: [[f32; 3]; 3]) -> impl Iterator<Item = [[f32; 3]; 3]> {
    let four = |[a, b, c]: [[f32; 3]; 3]| {
        let middle =
            |from: [f32; 3], to: [f32; 3]| [0, 1, 2].map(|axis| 0.5 * (from[axis] + to[axis]));
        let (ab, bc, ca) = (middle(a, b), middle(b, c), middle(c, a));
        [[a, ab, ca], [ab, b, bc], [ca, bc, c], [ab, bc, ca]]
    };
    four(triangle).into_iter().flat_map(four)
}

/// The rectangle that has the middle and the spread of the area of triangles seen from above, none if they have none.
fn plate(triangles: &[[[f32; 3]; 3]]) -> Option<Plate> {
    // the middles of a triangle's sides, a third of its area each, have its middle and its spread
    let spots: Vec<([f32; 3], f32)> = triangles
        .iter()
        .flat_map(|[a, b, c]| {
            let area = ((b[0] - a[0]) * (c[2] - a[2]) - (b[2] - a[2]) * (c[0] - a[0])).abs();
            [(a, b), (b, c), (c, a)]
                .map(|(from, to)| ([0, 1, 2].map(|axis| 0.5 * (from[axis] + to[axis])), area))
        })
        .collect();
    let all: f32 = spots.iter().map(|(_, area)| area).sum();
    if all <= 0.0 {
        return None;
    }
    let mean = |of: &dyn Fn([f32; 3]) -> f32| {
        spots.iter().map(|(at, area)| of(*at) * area).sum::<f32>() / all
    };
    let middle = [0, 1, 2].map(|axis| mean(&|at| at[axis]));
    let spread = |one: usize, other: usize| {
        mean(&|at| (at[one] - middle[one]) * (at[other] - middle[other]))
    };
    let (across, along, both) = (spread(0, 0), spread(2, 2), spread(0, 2));
    let (sin, cos) = (0.5 * (2.0 * both).atan2(across - along)).sin_cos();
    let (half, apart) = (0.5 * (across + along), (0.5 * (across - along)).hypot(both));
    // (a rectangle's spread is a third of its half side squared)
    let long = |spread: f32| (3.0 * spread.max(0.0)).sqrt();
    let (longest, second) = (long(half + apart), long(half - apart));
    Some(Plate {
        middle,
        half: [
            [cos * longest, 0.0, sin * longest],
            [-sin * second, 0.0, cos * second],
            [0.0, long(spread(1, 1)), 0.0],
        ],
    })
}

impl Pose {
    /// This pose with `share` of another mixed in: 0 is this one, 1 the other.
    pub fn mixed(&self, other: &Pose, share: f32) -> Pose {
        debug_assert_eq!(self.joints.len(), other.joints.len());
        Pose {
            joints: self
                .joints
                .iter()
                .zip(&other.joints)
                .map(|(from, to)| Placed {
                    place: mix_places(&from.place, &to.place, share),
                    turn: mix_turns(&from.turn, &to.turn, share),
                })
                .collect(),
        }
    }
}

impl<Sample> Samples<Sample> {
    /// The two samples a time lies between and how far from the first to the second it is. Before the
    /// first sample or after the last, that sample twice.
    fn between(&self, seconds: f64) -> (&Sample, &Sample, f32) {
        let after = self.times.partition_point(|time| *time <= seconds);
        if after == 0 {
            return (&self.values[0], &self.values[0], 0.0);
        }
        if after == self.times.len() {
            let last = &self.values[after - 1];
            return (last, last, 0.0);
        }
        let before = after - 1;
        let span = self.times[after] - self.times[before];
        (
            &self.values[before],
            &self.values[after],
            ((seconds - self.times[before]) / span) as f32,
        )
    }
}

/// Where the skin's joints are among the nodes, and the order they are posed in.
struct Skeleton {
    /// The node of each joint, a parent before its children.
    order: Vec<usize>,
    /// How many joints the skin lists, which is how many inverse bind matrices it has.
    slot_count: usize,
    /// Per node, its place in the skin's own list of joints (what `JOINTS_0` counts by).
    slot_of_node: Vec<usize>,
    /// Per node, its place in `order`, if it is a joint.
    joint_of_node: Vec<Option<usize>>,
    /// Per node, the joint above it, if its parent is a joint.
    parent_joint: Vec<Option<usize>>,
    /// Per place in the skin's list of joints, its place in `order`.
    joint_of_slot: Vec<usize>,
}

impl Skeleton {
    fn read(nodes: &[Value], skin: &Value) -> Result<Skeleton, String> {
        let skin_nodes = skin["joints"]
            .as_array()
            .ok_or("its skin has no joints")?
            .iter()
            .map(|node| {
                node.as_u64()
                    .map(|node| node as usize)
                    .filter(|node| *node < nodes.len())
                    .ok_or("its skin names a joint that is not a node")
            })
            .collect::<Result<Vec<_>, _>>()?;
        if skin_nodes.is_empty() {
            return Err("its skin has no joints".to_owned());
        }
        let mut slot_of_node = vec![0; nodes.len()];
        let mut is_joint = vec![false; nodes.len()];
        for (slot, node) in skin_nodes.iter().enumerate() {
            if is_joint[*node] {
                return Err("its skin names a joint twice".to_owned());
            }
            is_joint[*node] = true;
            slot_of_node[*node] = slot;
        }

        let mut parent_node = vec![None; nodes.len()];
        for (parent, node) in nodes.iter().enumerate() {
            for child in node["children"].as_array().map_or(&[][..], Vec::as_slice) {
                let child = child
                    .as_u64()
                    .map(|child| child as usize)
                    .filter(|child| *child < nodes.len())
                    .ok_or("a node has a child that is not a node")?;
                parent_node[child] = Some(parent);
            }
        }

        // a parent before its children, otherwise in the order the skin lists them
        let mut order = Vec::with_capacity(skin_nodes.len());
        let mut placed = vec![false; nodes.len()];
        for &start in &skin_nodes {
            let mut chain = Vec::new();
            let mut at = Some(start);
            while let Some(node) = at {
                if placed[node] || !is_joint[node] {
                    break;
                }
                chain.push(node);
                if chain.len() > nodes.len() {
                    return Err("its nodes go round in a circle".to_owned());
                }
                at = parent_node[node];
            }
            for node in chain.into_iter().rev() {
                placed[node] = true;
                order.push(node);
            }
        }

        let mut joint_of_node = vec![None; nodes.len()];
        for (joint, node) in order.iter().enumerate() {
            joint_of_node[*node] = Some(joint);
        }
        let parent_joint = parent_node
            .iter()
            .map(|parent| parent.and_then(|parent| joint_of_node[parent]))
            .collect::<Vec<_>>();

        // where the joints hang from the world: what is above a root joint must not move it
        for &node in &order {
            if parent_joint[node].is_some() {
                continue;
            }
            let mut above = parent_node[node];
            while let Some(ancestor) = above {
                if is_joint[ancestor] {
                    return Err(
                        "a joint hangs from another joint through a node that is not a joint"
                            .to_owned(),
                    );
                }
                if has_transform(&nodes[ancestor])? {
                    return Err("its skeleton hangs from a node with a transform".to_owned());
                }
                above = parent_node[ancestor];
            }
        }

        let joint_of_slot = skin_nodes
            .iter()
            .map(|node| joint_of_node[*node].expect("every joint of the skin is placed"))
            .collect();
        Ok(Skeleton {
            order,
            slot_count: skin_nodes.len(),
            slot_of_node,
            joint_of_node,
            parent_joint,
            joint_of_slot,
        })
    }
}

/// The joints a point follows, from its four joints and weights in the file.
fn follow(slots: &[u32], weights: &[f32], skeleton: &Skeleton) -> Result<Follow, String> {
    let mut followed = Vec::with_capacity(2);
    for (slot, weight) in slots.iter().zip(weights) {
        if !weight.is_finite() || *weight < 0.0 {
            return Err("a point has a weight that is not a number of 0 or more".to_owned());
        }
        if *weight > 0.0 {
            let joint = *skeleton
                .joint_of_slot
                .get(*slot as usize)
                .ok_or("a point follows a joint the skin does not have")?;
            followed.push((joint, *weight));
        }
    }
    let total = followed.iter().map(|(_, weight)| weight).sum::<f32>();
    match followed[..] {
        [] => Err("a point follows no joint".to_owned()),
        [(joint, _)] => Ok(Follow {
            joints: [joint, joint],
            weights: [1.0, 0.0],
        }),
        [(first, first_weight), (second, second_weight)] => Ok(Follow {
            joints: [first, second],
            weights: [first_weight / total, second_weight / total],
        }),
        _ => Err("a point follows more than two joints".to_owned()),
    }
}

/// Where a joint's node puts it against its parent at rest.
fn read_rest(node: &Value) -> Result<Placed, String> {
    if node.get("matrix").is_some() {
        return Err("a joint has a matrix, not a translation, a rotation and a scale".to_owned());
    }
    let scale = numbers(node, "scale", [1.0; 3])?;
    if scale.iter().any(|part| (part - 1.0).abs() > SCALE_ERROR) {
        return Err("a joint has a scale other than 1".to_owned());
    }
    Ok(Placed {
        place: numbers(node, "translation", [0.0; 3])?,
        turn: unit(numbers(node, "rotation", [0.0, 0.0, 0.0, 1.0])?)
            .ok_or("a joint has a rotation of no length")?,
    })
}

/// Whether a node moves what hangs from it at all.
fn has_transform(node: &Value) -> Result<bool, String> {
    if let Some(matrix) = node.get("matrix") {
        let matrix = matrix
            .as_array()
            .filter(|matrix| matrix.len() == 16)
            .ok_or("a node's matrix is not 16 numbers")?;
        return Ok(matrix
            .iter()
            .zip(IDENTITY.as_flattened())
            .any(|(part, none)| {
                part.as_f64()
                    .is_none_or(|part| (part as f32 - none).abs() > NO_TRANSFORM_ERROR)
            }));
    }
    let translation = numbers(node, "translation", [0.0; 3])?;
    let rotation = numbers(node, "rotation", [0.0, 0.0, 0.0, 1.0])?;
    let scale = numbers(node, "scale", [1.0; 3])?;
    Ok(translation
        .iter()
        .any(|part| part.abs() > NO_TRANSFORM_ERROR)
        || rotation[..3]
            .iter()
            .any(|part| part.abs() > NO_TRANSFORM_ERROR)
        || (rotation[3].abs() - 1.0).abs() > NO_TRANSFORM_ERROR
        || scale
            .iter()
            .any(|part| (part - 1.0).abs() > NO_TRANSFORM_ERROR))
}

/// A node's list of numbers of a name, `none` when it has none.
fn numbers<const COUNT: usize>(
    node: &Value,
    key: &str,
    none: [f32; COUNT],
) -> Result<[f32; COUNT], String> {
    let Some(value) = node.get(key) else {
        return Ok(none);
    };
    let list = value
        .as_array()
        .filter(|list| list.len() == COUNT)
        .ok_or(format!("a node's {key} is not {COUNT} numbers"))?;
    let mut numbers = [0.0; COUNT];
    for (slot, item) in numbers.iter_mut().zip(list) {
        *slot = item
            .as_f64()
            .ok_or(format!("a node's {key} is not {COUNT} numbers"))? as f32;
    }
    Ok(numbers)
}

/// One animation of the file as a clip.
fn read_clip(
    file: &File,
    animation: &Value,
    index: usize,
    skeleton: &Skeleton,
) -> Result<Clip, String> {
    let name = animation["name"]
        .as_str()
        .map_or_else(|| format!("animation {index}"), str::to_owned);
    let samplers = animation["samplers"]
        .as_array()
        .ok_or(format!("the animation {name} has no samplers"))?;
    for sampler in samplers {
        if sampler["interpolation"].as_str().unwrap_or("LINEAR") != "LINEAR" {
            return Err(format!("the animation {name} is not interpolated linearly"));
        }
    }
    let mut tracks: Vec<Track> = (0..skeleton.order.len())
        .map(|_| Track::default())
        .collect();
    let mut seconds = 0.0_f64;
    for channel in animation["channels"]
        .as_array()
        .map_or(&[][..], Vec::as_slice)
    {
        let node = channel["target"]["node"]
            .as_u64()
            .ok_or(format!("a channel of the animation {name} has no node"))?
            as usize;
        let joint = skeleton
            .joint_of_node
            .get(node)
            .copied()
            .flatten()
            .ok_or(format!(
                "a channel of the animation {name} is aimed at a node that is not a joint"
            ))?;
        let path = channel["target"]["path"].as_str().unwrap_or("");
        let sampler = channel["sampler"]
            .as_u64()
            .and_then(|sampler| samplers.get(sampler as usize))
            .ok_or(format!("a channel of the animation {name} has no sampler"))?;
        let input = sampler["input"]
            .as_u64()
            .ok_or(format!("a sampler of the animation {name} has no input"))?;
        let output = sampler["output"]
            .as_u64()
            .ok_or(format!("a sampler of the animation {name} has no output"))?;
        let times = file
            .floats(input, 1)?
            .iter()
            .map(|time| f64::from(time[0]))
            .collect::<Vec<_>>();
        if times.is_empty() || times.windows(2).any(|pair| pair[0] >= pair[1]) {
            return Err(format!("the times of the animation {name} do not go up"));
        }
        let not_as_many = || format!("the animation {name} has not as many values as times");
        let track = &mut tracks[joint];
        let double = || format!("the animation {name} animates a joint's {path} twice");
        match path {
            "translation" => {
                let values = file
                    .floats(output, 3)?
                    .iter()
                    .map(|value| [value[0], value[1], value[2]])
                    .collect::<Vec<_>>();
                if values.len() != times.len() {
                    return Err(not_as_many());
                }
                if track.places.is_some() {
                    return Err(double());
                }
                track.places = Some(Samples {
                    times: times.clone(),
                    values,
                });
            }
            "rotation" => {
                let values = file
                    .floats(output, 4)?
                    .iter()
                    .map(|value| {
                        unit([value[0], value[1], value[2], value[3]])
                            .ok_or(format!("the animation {name} has a rotation of no length"))
                    })
                    .collect::<Result<Vec<_>, _>>()?;
                if values.len() != times.len() {
                    return Err(not_as_many());
                }
                if track.turns.is_some() {
                    return Err(double());
                }
                track.turns = Some(Samples {
                    times: times.clone(),
                    values,
                });
            }
            "scale" => {
                let values = file.floats(output, 3)?;
                if values.len() != times.len() {
                    return Err(not_as_many());
                }
                if values
                    .iter()
                    .flatten()
                    .any(|part| (part - 1.0).abs() > SCALE_ERROR)
                {
                    return Err(format!("the animation {name} scales a joint"));
                }
            }
            _ => {
                return Err(format!(
                    "the animation {name} animates a joint's {path}, which is not read"
                ))
            }
        }
        seconds = seconds.max(times[times.len() - 1]);
    }
    Ok(Clip {
        name,
        seconds,
        tracks,
    })
}

/// A quaternion made unit length, or nothing if it has no length.
fn unit(quaternion: [f32; 4]) -> Option<[f32; 4]> {
    let length = quaternion
        .iter()
        .map(|part| part * part)
        .sum::<f32>()
        .sqrt();
    (length > 1e-12 && length.is_finite()).then(|| quaternion.map(|part| part / length))
}

/// A place between two, `share` of the way from the first to the second.
fn mix_places(from: &[f32; 3], to: &[f32; 3], share: f32) -> [f32; 3] {
    [
        from[0] + (to[0] - from[0]) * share,
        from[1] + (to[1] - from[1]) * share,
        from[2] + (to[2] - from[2]) * share,
    ]
}

/// A turn between two, the shorter way round: one of them has its sign flipped if they lie on
/// opposite sides, and they are mixed linearly and made unit length.
fn mix_turns(from: &[f32; 4], to: &[f32; 4], share: f32) -> [f32; 4] {
    let dot: f32 = from
        .iter()
        .zip(to)
        .map(|(first, second)| first * second)
        .sum();
    let sign = if dot < 0.0 { -1.0 } else { 1.0 };
    let mixed = [
        from[0] + (sign * to[0] - from[0]) * share,
        from[1] + (sign * to[1] - from[1]) * share,
        from[2] + (sign * to[2] - from[2]) * share,
        from[3] + (sign * to[3] - from[3]) * share,
    ];
    unit(mixed).unwrap_or(*from)
}

/// The matrix of a place and a turn.
fn matrix_of(placed: &Placed) -> Matrix {
    let [x, y, z, w] = placed.turn;
    let [place_x, place_y, place_z] = placed.place;
    [
        [
            1.0 - 2.0 * (y * y + z * z),
            2.0 * (x * y + z * w),
            2.0 * (x * z - y * w),
            0.0,
        ],
        [
            2.0 * (x * y - z * w),
            1.0 - 2.0 * (x * x + z * z),
            2.0 * (y * z + x * w),
            0.0,
        ],
        [
            2.0 * (x * z + y * w),
            2.0 * (y * z - x * w),
            1.0 - 2.0 * (x * x + y * y),
            0.0,
        ],
        [place_x, place_y, place_z, 1.0],
    ]
}

/// The matrix that does `right` first and then `left`.
fn multiply(left: &Matrix, right: &Matrix) -> Matrix {
    let mut product = [[0.0; 4]; 4];
    for column in 0..4 {
        for row in 0..4 {
            product[column][row] = (0..4)
                .map(|part| left[part][row] * right[column][part])
                .sum();
        }
    }
    product
}

#[cfg(test)]
mod tests {
    use super::*;

    const GULL: &[u8] = include_bytes!("../../../art/map/birds/zeemeeuw-overhead.glb");

    fn gull() -> Rigged {
        Rigged::read(GULL).expect("the gull reads")
    }

    /// The farthest any point of one list is from the same point of the other.
    fn farthest(first: &[ModelPoint], second: &[ModelPoint]) -> f32 {
        assert_eq!(first.len(), second.len());
        first
            .iter()
            .zip(second)
            .map(|(first, second)| {
                (0..3)
                    .map(|axis| (first.position[axis] - second.position[axis]).powi(2))
                    .sum::<f32>()
                    .sqrt()
            })
            .fold(0.0, f32::max)
    }

    /// Twelve evenly spaced times in a clip.
    fn twelve_times(clip: &Clip) -> impl Iterator<Item = f64> + '_ {
        (0..12).map(|step| clip.seconds * f64::from(step) / 12.0)
    }

    #[test]
    fn the_gull_reads_whole() {
        let gull = gull();
        // the body, and a shoulder and a wrist to each wing: the body first, hanging from nothing
        assert_eq!(gull.joints.len(), 5);
        assert!(gull.joints[0].parent.is_none());
        assert!(gull.joints[1..].iter().all(|joint| joint.parent.is_some()));
        let glide = gull.clip("Glide").expect("a Glide");
        let flap = gull.clip("Flap").expect("a Flap");
        assert!((glide.seconds - 4.0).abs() < 1e-3, "{}", glide.seconds);
        assert!((flap.seconds - 0.4).abs() < 1e-3, "{}", flap.seconds);
        assert_eq!(glide.name, "Glide");
        assert_eq!(gull.follows.len(), gull.model.points.len());
        for follow in &gull.follows {
            let total = follow.weights[0] + follow.weights[1];
            assert!((total - 1.0).abs() < 1e-5, "{follow:?}");
        }
        assert!(gull.clip("Soar").is_none());
    }

    #[test]
    fn the_rest_pose_leaves_every_point_where_the_model_has_it() {
        let gull = gull();
        let skinned = gull.skinned(&gull.rest());
        assert!(farthest(&skinned, &gull.model.points) < 1e-5);
        for (moved, made) in skinned.iter().zip(&gull.model.points) {
            for axis in 0..3 {
                assert!((moved.normal[axis] - made.normal[axis]).abs() < 1e-4);
            }
            assert_eq!(moved.uv, made.uv);
        }
    }

    #[test]
    fn each_clip_is_a_loop() {
        let gull = gull();
        for name in ["Glide", "Flap"] {
            let clip = gull.clip(name).unwrap();
            let start = gull.skinned(&gull.pose(clip, 0.0));
            let end = gull.skinned(&gull.pose(clip, clip.seconds));
            assert!(farthest(&start, &end) < 1e-4, "{name}");
            let after = gull.skinned(&gull.pose(clip, clip.seconds + 0.1));
            let early = gull.skinned(&gull.pose(clip, 0.1));
            assert!(farthest(&after, &early) < 1e-4, "{name}");
            let before = gull.skinned(&gull.pose(clip, -0.1));
            let late = gull.skinned(&gull.pose(clip, clip.seconds - 0.1));
            assert!(farthest(&before, &late) < 1e-4, "{name}");
        }
    }

    #[test]
    fn in_the_flap_the_wing_tips_go_up_and_down_and_the_body_does_not() {
        let gull = gull();
        let flap = gull.clip("Flap").unwrap();
        let points = &gull.model.points;
        let tip = (0..points.len())
            .min_by(|first, second| {
                points[*first].position[0].total_cmp(&points[*second].position[0])
            })
            .unwrap();
        let middle: Vec<usize> = (0..points.len())
            .filter(|point| points[*point].position[0].abs() < 0.03)
            .collect();
        assert!(!middle.is_empty());
        let (mut lowest, mut highest) = (f32::MAX, f32::MIN);
        let mut body_moved = 0.0_f32;
        for seconds in twelve_times(flap) {
            let skinned = gull.skinned(&gull.pose(flap, seconds));
            lowest = lowest.min(skinned[tip].position[1]);
            highest = highest.max(skinned[tip].position[1]);
            for point in &middle {
                let moved = (0..3)
                    .map(|axis| {
                        (skinned[*point].position[axis] - points[*point].position[axis]).powi(2)
                    })
                    .sum::<f32>()
                    .sqrt();
                body_moved = body_moved.max(moved);
            }
        }
        assert!(
            highest - lowest > 0.25,
            "the tip ranges {}",
            highest - lowest
        );
        assert!(body_moved < 0.03, "the body moves {body_moved}");
    }

    #[test]
    fn the_wings_mirror_each_other() {
        let gull = gull();
        let flap = gull.clip("Flap").unwrap();
        let points = &gull.model.points;
        for seconds in twelve_times(flap) {
            let skinned = gull.skinned(&gull.pose(flap, seconds));
            let heights = |on_the_left: bool| {
                let (mut lowest, mut highest) = (f32::MAX, f32::MIN);
                for (point, moved) in points.iter().zip(&skinned) {
                    let x = point.position[0];
                    if (on_the_left && x < -0.3) || (!on_the_left && x > 0.3) {
                        lowest = lowest.min(moved.position[1]);
                        highest = highest.max(moved.position[1]);
                    }
                }
                (lowest, highest)
            };
            let (left, right) = (heights(true), heights(false));
            assert!(
                (left.0 - right.0).abs() < 0.01 && (left.1 - right.1).abs() < 0.01,
                "at {seconds}: {left:?} {right:?}"
            );
        }
    }

    #[test]
    fn a_pose_mixed_with_itself_is_itself_and_the_ends_of_a_mix_are_its_two_poses() {
        let gull = gull();
        let flap = gull.clip("Flap").unwrap();
        let pose = gull.pose(flap, 0.1);
        let other = gull.pose(flap, 0.25);
        let rest = gull.rest();
        let same = |first: &Pose, second: &Pose| {
            farthest(&gull.skinned(first), &gull.skinned(second)) < 1e-5
        };
        assert!(same(&pose.mixed(&pose, 0.5), &pose));
        assert!(same(&rest.mixed(&rest, 0.5), &rest));
        assert!(same(&pose.mixed(&other, 0.0), &pose));
        assert!(same(&pose.mixed(&other, 1.0), &other));
        assert!(!same(&pose.mixed(&other, 0.5), &pose));
    }

    #[test]
    fn a_file_that_is_not_a_rigged_model_is_refused() {
        assert!(Rigged::read(b"not a model").is_err());
        let post = include_bytes!("../../../art/map/models/strandpaal.glb");
        let why = Rigged::read(post).err().expect("a post has no skeleton");
        assert!(why.contains("no skeleton"), "{why}");
    }
}
