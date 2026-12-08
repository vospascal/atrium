//! The binary container: a 12-byte header, a JSON chunk and a binary chunk.
//! Every chunk is a length, a type and its data, and its data is a multiple of
//! 4 bytes: the JSON is padded with spaces and the binary with zeros.

const MAGIC: u32 = 0x4654_6C67; // "glTF"
const VERSION: u32 = 2;
const JSON_CHUNK: u32 = 0x4E4F_534A; // "JSON"
const BINARY_CHUNK: u32 = 0x004E_4942; // "BIN\0"

/// One chunk, its data padded with `padding` to a multiple of 4 bytes.
fn chunk(kind: u32, data: &[u8], padding: u8, out: &mut Vec<u8>) {
    let padded = data.len().next_multiple_of(4);
    out.extend_from_slice(&(padded as u32).to_le_bytes());
    out.extend_from_slice(&kind.to_le_bytes());
    out.extend_from_slice(data);
    out.resize(out.len() + (padded - data.len()), padding);
}

/// The file: the header, the JSON chunk and, when there is data, the binary chunk.
pub(super) fn file(json: &str, binary: &[u8]) -> Vec<u8> {
    let mut body = Vec::new();
    chunk(JSON_CHUNK, json.as_bytes(), b' ', &mut body);
    if !binary.is_empty() {
        chunk(BINARY_CHUNK, binary, 0, &mut body);
    }
    let mut out = Vec::with_capacity(12 + body.len());
    out.extend_from_slice(&MAGIC.to_le_bytes());
    out.extend_from_slice(&VERSION.to_le_bytes());
    out.extend_from_slice(&((12 + body.len()) as u32).to_le_bytes());
    out.extend_from_slice(&body);
    out
}
