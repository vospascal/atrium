//! The triangles of the land past the map: flat tones and the way each surface faces, which the shader lights by the
//! hour's sun (`surroundings_main`), so a mesh is made once for a map and not for an hour.

/// A point of the land past the map: where it is, its colour in full light (and in its last byte whether it is grown
/// ground, which is not one tone) and the way it faces, east and north (the rest of it is up).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FarVertex {
    pub position: [f32; 3],
    pub colour: [u8; 4],
    pub facing: [f32; 2],
}

/// A corner before it is a vertex.
#[derive(Debug, Clone, Copy)]
pub struct Corner {
    pub place: [f64; 3],
    pub tone: [f64; 3],
    pub facing: [f64; 2],
    /// Whether it is grown ground, which is drawn in patches and not in one tone.
    pub mottled: bool,
}

#[derive(Debug, Default)]
pub struct Mesh {
    pub vertices: Vec<FarVertex>,
}

impl Mesh {
    pub fn triangle(&mut self, corners: [Corner; 3]) {
        self.vertices.extend(corners.map(|corner| FarVertex {
            position: corner.place.map(|part| part as f32),
            colour: {
                let [red, green, blue] = corner
                    .tone
                    .map(|part| (part.clamp(0.0, 1.0) * 255.0).round() as u8);
                [red, green, blue, if corner.mottled { 255 } else { 0 }]
            },
            facing: corner.facing.map(|part| part as f32),
        }));
    }

    /// Four corners, in the order they go round.
    pub fn quad(&mut self, [one, two, three, four]: [Corner; 4]) {
        self.triangle([one, two, three]);
        self.triangle([one, three, four]);
    }
}

/// The way a surface faces that rises by `slope` metres a metre east and north.
pub fn facing(slope: [f64; 2]) -> [f64; 2] {
    let length = (slope[0] * slope[0] + slope[1] * slope[1] + 1.0).sqrt();
    [-slope[0] / length, -slope[1] / length]
}
