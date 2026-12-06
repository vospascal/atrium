//! Apple's binary property lists (`bplist00`), as far as AirPlay 2's set-up
//! needs them: dictionaries, arrays, ASCII strings, integers, booleans and
//! data, written and read. Written here rather than by a crate because the
//! set-up uses six kinds of value and the format is a page long: a header,
//! the objects, a table of where each starts, and a 32-byte trailer.

/// One value of a property list.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Value {
    Boolean(bool),
    Integer(i64),
    Real(f64),
    String(String),
    Data(Vec<u8>),
    Array(Vec<Value>),
    Dictionary(Vec<(String, Value)>),
    /// A kind this reader leaves unread (a date, a UID, null): kept as a
    /// place, so one such value does not lose the rest of a reply.
    Unread,
}

impl Value {
    /// The value under `key` of a dictionary.
    pub(crate) fn get(&self, key: &str) -> Option<&Value> {
        match self {
            Value::Dictionary(entries) => entries
                .iter()
                .find(|(name, _)| name == key)
                .map(|(_, value)| value),
            _ => None,
        }
    }

    pub(crate) fn integer(&self) -> Option<i64> {
        match self {
            Value::Integer(integer) => Some(*integer),
            _ => None,
        }
    }

    pub(crate) fn array(&self) -> Option<&[Value]> {
        match self {
            Value::Array(items) => Some(items),
            _ => None,
        }
    }
}

/// A dictionary from `(key, value)` pairs, in order.
pub(crate) fn dictionary(entries: impl IntoIterator<Item = (&'static str, Value)>) -> Value {
    Value::Dictionary(
        entries
            .into_iter()
            .map(|(key, value)| (key.to_owned(), value))
            .collect(),
    )
}

/// `value` as a binary property list.
pub(crate) fn encode(value: &Value) -> Vec<u8> {
    let mut objects: Vec<Vec<u8>> = Vec::new();
    flatten(value, &mut objects);
    let mut out = b"bplist00".to_vec();
    let mut offsets = Vec::with_capacity(objects.len());
    for object in &objects {
        offsets.push(out.len() as u64);
        out.extend_from_slice(object);
    }
    let table = out.len() as u64;
    for offset in &offsets {
        out.extend_from_slice(&offset.to_be_bytes());
    }
    out.extend_from_slice(&[0; 6]);
    out.push(8); // offset size
    out.push(REFERENCE_SIZE as u8);
    out.extend_from_slice(&(objects.len() as u64).to_be_bytes());
    out.extend_from_slice(&0u64.to_be_bytes());
    out.extend_from_slice(&table.to_be_bytes());
    out
}

/// References between objects are two bytes: a set-up has tens of objects.
const REFERENCE_SIZE: usize = 2;

/// Append `value`'s object (and its children's after it); its index.
fn flatten(value: &Value, objects: &mut Vec<Vec<u8>>) -> usize {
    let index = objects.len();
    objects.push(Vec::new());
    let object = match value {
        Value::Unread => vec![0x00],
        Value::Boolean(false) => vec![0x08],
        Value::Boolean(true) => vec![0x09],
        Value::Integer(integer) => {
            let mut bytes = vec![0x13];
            bytes.extend_from_slice(&integer.to_be_bytes());
            bytes
        }
        Value::Real(real) => {
            let mut bytes = vec![0x23];
            bytes.extend_from_slice(&real.to_be_bytes());
            bytes
        }
        Value::String(text) => {
            let mut bytes = marker(0x50, text.len());
            bytes.extend_from_slice(text.as_bytes());
            bytes
        }
        Value::Data(data) => {
            let mut bytes = marker(0x40, data.len());
            bytes.extend_from_slice(data);
            bytes
        }
        Value::Array(items) => {
            let references: Vec<usize> = items.iter().map(|item| flatten(item, objects)).collect();
            let mut bytes = marker(0xA0, items.len());
            push_references(&mut bytes, &references);
            bytes
        }
        Value::Dictionary(entries) => {
            let keys: Vec<usize> = entries
                .iter()
                .map(|(key, _)| flatten(&Value::String(key.clone()), objects))
                .collect();
            let values: Vec<usize> = entries
                .iter()
                .map(|(_, value)| flatten(value, objects))
                .collect();
            let mut bytes = marker(0xD0, entries.len());
            push_references(&mut bytes, &keys);
            push_references(&mut bytes, &values);
            bytes
        }
    };
    objects[index] = object;
    index
}

/// A kind's marker byte with its length, the length as an integer object
/// after it from 15 up.
fn marker(kind: u8, length: usize) -> Vec<u8> {
    if length < 15 {
        vec![kind | length as u8]
    } else {
        let mut bytes = vec![kind | 0x0F, 0x13];
        bytes.extend_from_slice(&(length as u64).to_be_bytes());
        bytes
    }
}

fn push_references(bytes: &mut Vec<u8>, references: &[usize]) {
    for reference in references {
        bytes.extend_from_slice(&(*reference as u16).to_be_bytes());
    }
}

/// The value a binary property list holds; `None` for anything this reader
/// does not know.
pub(crate) fn decode(bytes: &[u8]) -> Option<Value> {
    if bytes.len() < 40 || &bytes[..8] != b"bplist00" {
        return None;
    }
    let trailer = &bytes[bytes.len() - 32..];
    let offset_size = usize::from(trailer[6]);
    let reference_size = usize::from(trailer[7]);
    let count = usize::try_from(u64::from_be_bytes(trailer[8..16].try_into().ok()?)).ok()?;
    let top = usize::try_from(u64::from_be_bytes(trailer[16..24].try_into().ok()?)).ok()?;
    let table = usize::try_from(u64::from_be_bytes(trailer[24..32].try_into().ok()?)).ok()?;
    let reader = Reader {
        bytes,
        offset_size,
        reference_size,
        count,
        table,
    };
    reader.object(top, 0)
}

struct Reader<'a> {
    bytes: &'a [u8],
    offset_size: usize,
    reference_size: usize,
    count: usize,
    table: usize,
}

impl Reader<'_> {
    fn unsigned(&self, at: usize, size: usize) -> Option<u64> {
        let slice = self.bytes.get(at..at.checked_add(size)?)?;
        Some(
            slice
                .iter()
                .fold(0u64, |total, byte| (total << 8) | u64::from(*byte)),
        )
    }

    /// Object `index`, nested `depth` deep (a list that refers to itself is refused).
    fn object(&self, index: usize, depth: usize) -> Option<Value> {
        if index >= self.count || depth > 32 {
            return None;
        }
        let at = usize::try_from(
            self.unsigned(self.table + index * self.offset_size, self.offset_size)?,
        )
        .ok()?;
        let marker = *self.bytes.get(at)?;
        let (kind, low) = (marker >> 4, usize::from(marker & 0x0F));
        let length = |start: usize| -> Option<(usize, usize)> {
            if low < 15 {
                return Some((low, start));
            }
            let size_marker = *self.bytes.get(start)?;
            if size_marker >> 4 != 1 {
                return None;
            }
            let size = 1usize << (size_marker & 0x0F);
            let length = usize::try_from(self.unsigned(start + 1, size)?).ok()?;
            Some((length, start + 1 + size))
        };
        match kind {
            0x0 => match marker {
                0x08 => Some(Value::Boolean(false)),
                0x09 => Some(Value::Boolean(true)),
                _ => Some(Value::Unread),
            },
            0x1 => {
                let size = 1usize << low;
                let raw = self.unsigned(at + 1, size)?;
                Some(Value::Integer(if size == 8 {
                    raw as i64
                } else {
                    i64::try_from(raw).ok()?
                }))
            }
            0x2 => match low {
                2 => Some(Value::Real(f64::from(f32::from_bits(
                    self.unsigned(at + 1, 4)? as u32,
                )))),
                3 => Some(Value::Real(f64::from_bits(self.unsigned(at + 1, 8)?))),
                _ => None,
            },
            0x4 | 0x5 => {
                let (length, start) = length(at + 1)?;
                let slice = self.bytes.get(start..start.checked_add(length)?)?;
                Some(if kind == 0x4 {
                    Value::Data(slice.to_vec())
                } else {
                    Value::String(String::from_utf8(slice.to_vec()).ok()?)
                })
            }
            0x6 => {
                let (length, start) = length(at + 1)?;
                let slice = self.bytes.get(start..start.checked_add(length * 2)?)?;
                let units: Vec<u16> = slice
                    .chunks_exact(2)
                    .map(|pair| u16::from_be_bytes([pair[0], pair[1]]))
                    .collect();
                Some(Value::String(String::from_utf16(&units).ok()?))
            }
            0xA => {
                let (length, start) = length(at + 1)?;
                let items = (0..length)
                    .map(|item| {
                        let reference = self.reference(start, item)?;
                        self.object(reference, depth + 1)
                    })
                    .collect::<Option<Vec<_>>>()?;
                Some(Value::Array(items))
            }
            0xD => {
                let (length, start) = length(at + 1)?;
                let entries = (0..length)
                    .map(|entry| {
                        let key = match self.object(self.reference(start, entry)?, depth + 1)? {
                            Value::String(key) => key,
                            _ => return None,
                        };
                        let value =
                            self.object(self.reference(start, length + entry)?, depth + 1)?;
                        Some((key, value))
                    })
                    .collect::<Option<Vec<_>>>()?;
                Some(Value::Dictionary(entries))
            }
            // A date (8 bytes) or a UID: nothing here needs them.
            0x3 | 0x8 => Some(Value::Unread),
            _ => None,
        }
    }

    fn reference(&self, start: usize, position: usize) -> Option<usize> {
        usize::try_from(self.unsigned(start + position * self.reference_size, self.reference_size)?)
            .ok()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The Denon AVR-X2800H's answer to the stream's SETUP (2026-12-05), as
    /// Python's `plistlib` writes it: one-byte references and offsets.
    const STREAM_REPLY: &[u8] = &[
        0x62, 0x70, 0x6c, 0x69, 0x73, 0x74, 0x30, 0x30, 0xd1, 0x01, 0x02, 0x57, 0x73, 0x74, 0x72,
        0x65, 0x61, 0x6d, 0x73, 0xa1, 0x03, 0xd3, 0x04, 0x05, 0x06, 0x07, 0x08, 0x09, 0x5b, 0x63,
        0x6f, 0x6e, 0x74, 0x72, 0x6f, 0x6c, 0x50, 0x6f, 0x72, 0x74, 0x58, 0x64, 0x61, 0x74, 0x61,
        0x50, 0x6f, 0x72, 0x74, 0x54, 0x74, 0x79, 0x70, 0x65, 0x11, 0x1b, 0x5f, 0x11, 0x1b, 0x5e,
        0x10, 0x60, 0x08, 0x0b, 0x13, 0x15, 0x1c, 0x28, 0x31, 0x36, 0x39, 0x3c, 0x00, 0x00, 0x00,
        0x00, 0x00, 0x00, 0x01, 0x01, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x0a, 0x00, 0x00,
        0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x3e,
    ];

    #[test]
    fn a_receivers_reply_is_read() {
        let reply = decode(STREAM_REPLY).expect("a plist");
        let stream = &reply
            .get("streams")
            .and_then(Value::array)
            .expect("streams")[0];
        assert_eq!(stream.get("type").and_then(Value::integer), Some(96));
        assert_eq!(stream.get("dataPort").and_then(Value::integer), Some(7006));
        assert_eq!(
            stream.get("controlPort").and_then(Value::integer),
            Some(7007)
        );
    }

    /// Every kind the set-up sends, long strings and data included, reads back as written.
    #[test]
    fn what_is_written_reads_back() {
        let value = dictionary([
            ("timingProtocol", Value::String("NTP".into())),
            ("timingPort", Value::Integer(50_123)),
            ("negative", Value::Integer(-5)),
            ("Start-Position-Seconds", Value::Real(12.25)),
            ("isMedia", Value::Boolean(true)),
            ("shk", Value::Data((0..32).collect())),
            (
                "streams",
                Value::Array(vec![dictionary([("type", Value::Integer(96))])]),
            ),
            ("sessionUUID", Value::String("A".repeat(36))),
        ]);
        assert_eq!(decode(&encode(&value)), Some(value));
    }

    /// A real as `plistlib` writes 0.5: marker 0x23, eight bytes.
    #[test]
    fn a_real_is_read() {
        let mut bytes = b"bplist00".to_vec();
        bytes.push(0x23);
        bytes.extend_from_slice(&0.5f64.to_be_bytes());
        bytes.push(8);
        bytes.extend_from_slice(&[0; 6]);
        bytes.extend_from_slice(&[1, 1]);
        bytes.extend_from_slice(&1u64.to_be_bytes());
        bytes.extend_from_slice(&0u64.to_be_bytes());
        bytes.extend_from_slice(&17u64.to_be_bytes());
        assert_eq!(decode(&bytes), Some(Value::Real(0.5)));
    }

    #[test]
    fn nonsense_is_refused() {
        assert_eq!(decode(b"bplist00"), None);
        assert_eq!(decode(&[0; 64]), None);
    }
}
