//! The binary chunk, and the buffer views and accessors that describe it.
//!
//! Every array is written whole into a buffer view of its own, so every view
//! starts on a multiple of 4 bytes (all the data is 4-byte floats and indices,
//! so it also ends on one) and every accessor starts at the start of its view.

use super::json::Value;

/// glTF's codes for the kinds of buffer view and component.
const ARRAY_BUFFER: i64 = 34962;
const ELEMENT_ARRAY_BUFFER: i64 = 34963;
const FLOAT: i64 = 5126;
const UNSIGNED_INT: i64 = 5125;

/// The bytes so far and the views and accessors over them.
#[derive(Debug, Default)]
pub(super) struct Binary {
    pub(super) bytes: Vec<u8>,
    pub(super) views: Vec<Value>,
    pub(super) accessors: Vec<Value>,
}

impl Binary {
    /// Writes `data` as a view of its own and returns the view's index.
    fn view(&mut self, data: &[u8], target: i64) -> usize {
        debug_assert_eq!(self.bytes.len() % 4, 0);
        debug_assert_eq!(data.len() % 4, 0);
        self.views.push(Value::object([
            ("buffer", Value::Integer(0)),
            ("byteOffset", Value::integer(self.bytes.len())),
            ("byteLength", Value::integer(data.len())),
            ("target", Value::Integer(target)),
        ]));
        self.bytes.extend_from_slice(data);
        self.views.len() - 1
    }

    /// Positions or normals. `bounds` adds the `min` and `max` the format
    /// requires of positions.
    pub(super) fn vec3(&mut self, data: &[[f32; 3]], bounds: bool) -> usize {
        let bytes: Vec<u8> = data
            .iter()
            .flatten()
            .flat_map(|part| part.to_le_bytes())
            .collect();
        let view = self.view(&bytes, ARRAY_BUFFER);
        let mut members = vec![
            ("bufferView", Value::integer(view)),
            ("componentType", Value::Integer(FLOAT)),
            ("count", Value::integer(data.len())),
            ("type", Value::text("VEC3")),
        ];
        if bounds {
            let mut low = [f32::INFINITY; 3];
            let mut high = [f32::NEG_INFINITY; 3];
            for point in data {
                for axis in 0..3 {
                    low[axis] = low[axis].min(point[axis]);
                    high[axis] = high[axis].max(point[axis]);
                }
            }
            members.push(("min", Value::singles(&low)));
            members.push(("max", Value::singles(&high)));
        }
        self.accessors.push(Value::object_from(members));
        self.accessors.len() - 1
    }

    pub(super) fn vec2(&mut self, data: &[[f32; 2]]) -> usize {
        let bytes: Vec<u8> = data
            .iter()
            .flatten()
            .flat_map(|part| part.to_le_bytes())
            .collect();
        let view = self.view(&bytes, ARRAY_BUFFER);
        self.accessors.push(Value::object([
            ("bufferView", Value::integer(view)),
            ("componentType", Value::Integer(FLOAT)),
            ("count", Value::integer(data.len())),
            ("type", Value::text("VEC2")),
        ]));
        self.accessors.len() - 1
    }

    pub(super) fn indices(&mut self, data: &[u32]) -> usize {
        let bytes: Vec<u8> = data.iter().flat_map(|index| index.to_le_bytes()).collect();
        let view = self.view(&bytes, ELEMENT_ARRAY_BUFFER);
        self.accessors.push(Value::object([
            ("bufferView", Value::integer(view)),
            ("componentType", Value::Integer(UNSIGNED_INT)),
            ("count", Value::integer(data.len())),
            ("type", Value::text("SCALAR")),
        ]));
        self.accessors.len() - 1
    }
}
