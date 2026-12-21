//! The Landelijk Grondgebruik Nederland (LGN, Wageningen Environmental Research, CC BY 4.0) as a lookup of the
//! class at a point: the national 5 m grid of land use, a GeoTIFF of 16-bit classes in RD New, LZW-compressed
//! in tiles of 512 x 512 pixels. The whole file is 375 MB packed and 7 GB open, so only the tiles a lookup
//! reaches are read from the file and unpacked, and kept.
//!
//! Anything else (another compression, a predictor, another sample type, BigTIFF) is refused with the tag that says
//! so, not read wrongly. The class of a point outside the grid is 0, which LGN does not use.

use std::collections::HashMap;
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::Path;

/// How much of the file's start is read as the header: the tags and the table of tiles lie in it.
const HEADER_BYTES: usize = 2 << 20;

/// The class grid of a file.
pub(super) struct Lgn {
    file: File,
    /// The RD coordinates of the north-west corner of the first pixel.
    west: f64,
    north: f64,
    /// The side of a pixel, in metres.
    pixel: f64,
    width: usize,
    height: usize,
    tile_side: usize,
    across: usize,
    offsets: Vec<u64>,
    lengths: Vec<u64>,
    unpacked: HashMap<usize, Vec<u16>>,
}

impl Lgn {
    /// The grid in the file at `path`; its header is read and no pixel.
    pub(super) fn open(path: &Path) -> Result<Lgn, String> {
        let mut file =
            File::open(path).map_err(|error| format!("cannot open {}: {error}", path.display()))?;
        let mut header = Vec::new();
        file.by_ref()
            .take(HEADER_BYTES as u64)
            .read_to_end(&mut header)
            .map_err(|error| format!("cannot read {}: {error}", path.display()))?;
        let parsed = Header::parse(&header).map_err(|why| format!("{}: {why}", path.display()))?;
        Ok(Lgn {
            file,
            west: parsed.west,
            north: parsed.north,
            pixel: parsed.pixel,
            width: parsed.width,
            height: parsed.height,
            tile_side: parsed.tile_side,
            across: parsed.width.div_ceil(parsed.tile_side),
            offsets: parsed.offsets,
            lengths: parsed.lengths,
            unpacked: HashMap::new(),
        })
    }

    /// The class of the pixel that holds the RD point, 0 outside the grid.
    pub(super) fn class_at(&mut self, east: f64, north: f64) -> Result<u16, String> {
        let column = ((east - self.west) / self.pixel).floor();
        let row = ((self.north - north) / self.pixel).floor();
        if column < 0.0 || row < 0.0 || column >= self.width as f64 || row >= self.height as f64 {
            return Ok(0);
        }
        let (column, row) = (column as usize, row as usize);
        let tile = (row / self.tile_side) * self.across + column / self.tile_side;
        if !self.unpacked.contains_key(&tile) {
            let pixels = self.unpack(tile)?;
            self.unpacked.insert(tile, pixels);
        }
        let (inside_column, inside_row) = (column % self.tile_side, row % self.tile_side);
        Ok(self.unpacked[&tile][inside_row * self.tile_side + inside_column])
    }

    fn unpack(&mut self, tile: usize) -> Result<Vec<u16>, String> {
        let (offset, length) = (self.offsets[tile], self.lengths[tile] as usize);
        let mut packed = vec![0; length];
        self.file
            .seek(SeekFrom::Start(offset))
            .and_then(|_| self.file.read_exact(&mut packed))
            .map_err(|error| format!("cannot read tile {tile}: {error}"))?;
        let bytes = unlzw(&packed, self.tile_side * self.tile_side * 2)
            .map_err(|why| format!("tile {tile}: {why}"))?;
        Ok(bytes
            .chunks_exact(2)
            .map(|pair| u16::from_le_bytes([pair[0], pair[1]]))
            .collect())
    }
}

/// What the tags of the first directory say.
struct Header {
    west: f64,
    north: f64,
    pixel: f64,
    width: usize,
    height: usize,
    tile_side: usize,
    offsets: Vec<u64>,
    lengths: Vec<u64>,
}

impl Header {
    fn parse(bytes: &[u8]) -> Result<Header, String> {
        if bytes.get(..4) != Some(&[b'I', b'I', 42, 0]) {
            return Err(
                "not a little-endian classic TIFF (BigTIFF and big-endian are not read)".into(),
            );
        }
        let take = |at: usize, size: usize| {
            bytes
                .get(at..at + size)
                .ok_or_else(|| "the file ends in the middle of its header".to_owned())
        };
        let u16_at = |at: usize| take(at, 2).map(|slice| u16::from_le_bytes([slice[0], slice[1]]));
        let u32_at = |at: usize| {
            take(at, 4).map(|slice| u32::from_le_bytes([slice[0], slice[1], slice[2], slice[3]]))
        };
        let f64_at = |at: usize| {
            take(at, 8).map(|slice| f64::from_le_bytes(slice.try_into().expect("eight bytes")))
        };
        let ifd = u32_at(4)? as usize;
        let count = u16_at(ifd)? as usize;
        let mut tags: Vec<(u16, u16, usize, usize)> = Vec::new();
        for entry in 0..count {
            let at = ifd + 2 + entry * 12;
            tags.push((
                u16_at(at)?,
                u16_at(at + 2)?,
                u32_at(at + 4)? as usize,
                at + 8,
            ));
        }
        let tag = |wanted: u16, name: &str| {
            tags.iter()
                .find(|(tag, ..)| *tag == wanted)
                .copied()
                .ok_or(format!("no tag {name} ({wanted})"))
        };
        let number = |wanted: u16, name: &str| -> Result<usize, String> {
            let (_, kind, _, at) = tag(wanted, name)?;
            match kind {
                3 => Ok(u16_at(at)? as usize),
                4 => Ok(u32_at(at)? as usize),
                _ => Err(format!("tag {name} is not a whole number")),
            }
        };
        for (wanted, name, expected, why) in [
            (259, "Compression", 5, "only LZW is read"),
            (258, "BitsPerSample", 16, "only 16-bit classes are read"),
            (339, "SampleFormat", 1, "only unsigned classes are read"),
            (277, "SamplesPerPixel", 1, "only one band is read"),
        ] {
            if number(wanted, name)? != expected {
                return Err(format!("tag {name} is not {expected}: {why}"));
            }
        }
        if let Ok((_, _, _, at)) = tag(317, "Predictor") {
            if u16_at(at)? != 1 {
                return Err("the file has a predictor: none is read".into());
            }
        }
        let (width, height) = (number(256, "ImageWidth")?, number(257, "ImageLength")?);
        let (tile_width, tile_height) = (number(322, "TileWidth")?, number(323, "TileLength")?);
        if tile_width != tile_height {
            return Err("the tiles are not square".into());
        }
        let table = |wanted: u16, name: &str| -> Result<Vec<u64>, String> {
            let (_, kind, count, at) = tag(wanted, name)?;
            let size = if kind == 3 { 2 } else { 4 };
            let start = if count * size > 4 {
                u32_at(at)? as usize
            } else {
                at
            };
            (0..count)
                .map(|index| {
                    if kind == 3 {
                        u16_at(start + index * 2).map(u64::from)
                    } else {
                        u32_at(start + index * 4).map(u64::from)
                    }
                })
                .collect()
        };
        let offsets = table(324, "TileOffsets")?;
        let lengths = table(325, "TileByteCounts")?;
        let tiles = width.div_ceil(tile_width) * height.div_ceil(tile_height);
        if offsets.len() != tiles || lengths.len() != tiles {
            return Err("the table of tiles is not the size the image needs".into());
        }
        let doubles = |wanted: u16, name: &str| -> Result<Vec<f64>, String> {
            let (_, _, count, at) = tag(wanted, name)?;
            let start = u32_at(at)? as usize;
            (0..count).map(|index| f64_at(start + index * 8)).collect()
        };
        let tie = doubles(33922, "ModelTiepoint")?;
        let scale = doubles(33550, "ModelPixelScale")?;
        if tie.len() < 6 || scale.len() < 2 || tie[0] != 0.0 || tie[1] != 0.0 {
            return Err("the tie point is not of the corner of the first pixel".into());
        }
        if (scale[0] - scale[1]).abs() > 1e-9 {
            return Err("the pixels are not square".into());
        }
        Ok(Header {
            west: tie[3],
            north: tie[4],
            pixel: scale[0],
            width,
            height,
            tile_side: tile_width,
            offsets,
            lengths,
        })
    }
}

/// TIFF's LZW (most significant bit first, codes of 9 to 12 bits, a code earlier than the table needs it:
/// 256 clears the table, 257 ends the data) unpacked to `expected` bytes.
fn unlzw(packed: &[u8], expected: usize) -> Result<Vec<u8>, String> {
    const CLEAR: usize = 256;
    const END: usize = 257;
    let mut out = Vec::with_capacity(expected);
    let mut table: Vec<Vec<u8>> = Vec::new();
    let reset = |table: &mut Vec<Vec<u8>>| {
        table.clear();
        table.extend((0..=255).map(|byte| vec![byte as u8]));
        table.push(Vec::new());
        table.push(Vec::new());
    };
    reset(&mut table);
    let (mut width, mut buffer, mut bits, mut at) = (9_u32, 0_u32, 0_u32, 0);
    let mut previous: Option<usize> = None;
    loop {
        while bits < width {
            let Some(byte) = packed.get(at) else {
                return Err("the packed data ends before its end code".into());
            };
            buffer = (buffer << 8) | u32::from(*byte);
            bits += 8;
            at += 1;
        }
        let code = ((buffer >> (bits - width)) & ((1 << width) - 1)) as usize;
        bits -= width;
        buffer &= (1 << bits) - 1;
        if code == END {
            break;
        }
        if code == CLEAR {
            reset(&mut table);
            width = 9;
            previous = None;
            continue;
        }
        let entry = if code < table.len() {
            table[code].clone()
        } else if let (true, Some(before)) = (code == table.len(), previous) {
            let mut entry = table[before].clone();
            entry.push(entry[0]);
            entry
        } else {
            return Err(format!("a code ({code}) the table does not have yet"));
        };
        out.extend_from_slice(&entry);
        if let Some(before) = previous {
            let mut added = table[before].clone();
            added.push(entry[0]);
            table.push(added);
        }
        previous = Some(code);
        width = match table.len() {
            0..=510 => 9,
            511..=1022 => 10,
            1023..=2046 => 11,
            _ => 12,
        };
    }
    if out.len() < expected {
        return Err(format!(
            "the data unpacks to {} bytes, not {expected}",
            out.len()
        ));
    }
    out.truncate(expected);
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// TIFF's LZW of `data`, for the tests: the same table the unpacking builds, a clear code first and again
    /// before the table is full.
    fn lzw(data: &[u8]) -> Vec<u8> {
        let mut out = Vec::new();
        let (mut buffer, mut bits) = (0_u32, 0_u32);
        let mut put = |code: usize, width: u32, out: &mut Vec<u8>| {
            buffer = (buffer << width) | code as u32;
            bits += width;
            while bits >= 8 {
                out.push((buffer >> (bits - 8)) as u8);
                bits -= 8;
            }
            buffer &= (1 << bits) - 1;
        };
        let fresh = || -> HashMap<Vec<u8>, usize> {
            (0..=255).map(|byte| (vec![byte as u8], byte)).collect()
        };
        let mut table = fresh();
        let mut next = 258;
        // the unpacking is one entry behind the packing: it adds an entry when it reads the next code
        let width_of = |next: usize| match next - 1 {
            0..=510 => 9,
            511..=1022 => 10,
            1023..=2046 => 11,
            _ => 12,
        };
        put(256, 9, &mut out);
        let mut run: Vec<u8> = Vec::new();
        for byte in data {
            let mut longer = run.clone();
            longer.push(*byte);
            if table.contains_key(&longer) {
                run = longer;
                continue;
            }
            put(table[&run], width_of(next), &mut out);
            table.insert(longer, next);
            next += 1;
            if next == 4094 {
                put(256, width_of(next), &mut out);
                table = fresh();
                next = 258;
            }
            run = vec![*byte];
        }
        if !run.is_empty() {
            put(table[&run], width_of(next), &mut out);
            next += 1;
        }
        put(257, width_of(next), &mut out);
        if bits > 0 {
            out.push((buffer << (8 - bits)) as u8);
        }
        out
    }

    #[test]
    fn packed_data_unpacks_to_what_it_was_across_every_width_of_code_and_a_clear() {
        // runs, a ramp and noise, long enough to pass 511, 1023 and 2047 codes and to fill the table once
        let mut data: Vec<u8> = Vec::new();
        let mut seed = 12345_u32;
        for index in 0..60_000_u32 {
            seed = seed.wrapping_mul(1_103_515_245).wrapping_add(12345);
            data.push(match index / 15_000 {
                0 => 7,
                1 => (index % 251) as u8,
                2 => (seed >> 24) as u8,
                _ => ((seed >> 28) as u8) * 3,
            });
        }
        let packed = lzw(&data);
        assert!(packed.len() < data.len());
        assert_eq!(unlzw(&packed, data.len()).unwrap(), data);
    }

    #[test]
    fn data_that_ends_early_is_an_error_and_not_a_short_tile() {
        let packed = lzw(&[1, 2, 3, 4]);
        assert!(unlzw(&packed, 8).unwrap_err().contains("not 8"));
        assert!(unlzw(&packed[..2], 4).is_err());
    }

    /// A classic little-endian TIFF of `width` x `height` 16-bit classes in tiles of `side` x `side`, LZW-packed,
    /// whose north-west corner is at RD (`west`, `north`), with `compression` in its tag.
    fn tiff(
        (width, height, side): (usize, usize, usize),
        (west, north): (f64, f64),
        class: impl Fn(usize, usize) -> u16,
        compression: u16,
    ) -> Vec<u8> {
        let (across, down) = (width.div_ceil(side), height.div_ceil(side));
        let tiles = across * down;
        let packed: Vec<Vec<u8>> = (0..tiles)
            .map(|tile| {
                let mut bytes = Vec::new();
                for row in 0..side {
                    for column in 0..side {
                        let (x, y) = (
                            (tile % across) * side + column,
                            (tile / across) * side + row,
                        );
                        let value = if x < width && y < height {
                            class(x, y)
                        } else {
                            0
                        };
                        bytes.extend(value.to_le_bytes());
                    }
                }
                lzw(&bytes)
            })
            .collect();
        let entries = 12;
        let tables = 8 + 2 + entries * 12 + 4;
        let offsets_at = tables;
        let counts_at = offsets_at + tiles * 4;
        let scale_at = counts_at + tiles * 4;
        let tie_at = scale_at + 24;
        let data_at = tie_at + 48;
        let mut bytes = b"II*\0".to_vec();
        bytes.extend(8_u32.to_le_bytes());
        bytes.extend((entries as u16).to_le_bytes());
        let mut entry = |tag: u16, kind: u16, count: usize, value: usize| {
            bytes.extend(tag.to_le_bytes());
            bytes.extend(kind.to_le_bytes());
            bytes.extend((count as u32).to_le_bytes());
            bytes.extend((value as u32).to_le_bytes());
        };
        entry(256, 3, 1, width);
        entry(257, 3, 1, height);
        entry(258, 3, 1, 16);
        entry(259, 3, 1, compression as usize);
        entry(277, 3, 1, 1);
        entry(322, 3, 1, side);
        entry(323, 3, 1, side);
        entry(324, 4, tiles, offsets_at);
        entry(325, 4, tiles, counts_at);
        entry(339, 3, 1, 1);
        entry(33550, 12, 3, scale_at);
        entry(33922, 12, 6, tie_at);
        bytes.extend(0_u32.to_le_bytes());
        let mut at = data_at;
        for tile in &packed {
            bytes.extend((at as u32).to_le_bytes());
            at += tile.len();
        }
        for tile in &packed {
            bytes.extend((tile.len() as u32).to_le_bytes());
        }
        for number in [5.0, 5.0, 0.0] {
            bytes.extend(f64::to_le_bytes(number));
        }
        for number in [0.0, 0.0, 0.0, west, north, 0.0] {
            bytes.extend(f64::to_le_bytes(number));
        }
        for tile in &packed {
            bytes.extend(tile);
        }
        bytes
    }

    fn open(bytes: &[u8], name: &str) -> Result<Lgn, String> {
        let folder = std::env::temp_dir().join(format!("atrium-lgn-{name}-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let path = folder.join("grid.tif");
        std::fs::write(&path, bytes).unwrap();
        let opened = Lgn::open(&path);
        std::fs::remove_dir_all(&folder).unwrap();
        opened
    }

    #[test]
    fn the_class_at_a_point_is_the_class_of_the_pixel_that_holds_it_and_0_outside() {
        // 5 x 3 pixels in tiles of 2: a class by position, the grid's corner at RD 1000, 2000
        let bytes = tiff(
            (5, 3, 2),
            (1000.0, 2000.0),
            |x, y| (30 + x + 10 * y) as u16,
            5,
        );
        let mut lgn = open(&bytes, "classes").unwrap();
        for (x, y) in [(0, 0), (1, 0), (2, 1), (4, 2), (3, 0), (0, 2)] {
            let east = 1000.0 + (x as f64 + 0.5) * 5.0;
            let north = 2000.0 - (y as f64 + 0.5) * 5.0;
            assert_eq!(lgn.class_at(east, north).unwrap(), (30 + x + 10 * y) as u16);
        }
        assert_eq!(lgn.class_at(999.0, 1990.0).unwrap(), 0);
        assert_eq!(lgn.class_at(1010.0, 2001.0).unwrap(), 0);
        assert_eq!(lgn.class_at(1000.0 + 25.0, 1990.0).unwrap(), 0);
        assert_eq!(lgn.class_at(1005.0, 2000.0 - 15.0).unwrap(), 0);
    }

    #[test]
    fn a_file_that_is_not_lzw_is_refused_by_its_tag() {
        let bytes = tiff((2, 2, 2), (0.0, 0.0), |_, _| 1, 1);
        let why = open(&bytes, "plain").err().unwrap();
        assert!(why.contains("Compression") && why.contains("LZW"), "{why}");
    }

    /// The classes of the legend (the file's `.sld`).
    fn in_the_legend(class: u16) -> bool {
        matches!(class, 1..=6 | 8..=12 | 16..=20 | 22..=23 | 26..=47 | 61 | 62 | 251..=253 | 321..=323 | 331..=333)
    }

    /// Runs when `ATRIUM_LGN_FILE` names the national grid (`LGN2025.tif`), and is skipped otherwise: a
    /// stretch of Vlieland unpacks to classes of the legend, and holds the sea, sand and dunes it has.
    #[test]
    fn the_national_grid_unpacks_to_classes_of_the_legend() {
        let Some(path) = std::env::var_os("ATRIUM_LGN_FILE") else {
            return;
        };
        let mut lgn = Lgn::open(Path::new(&path)).unwrap();
        let mut seen: HashMap<u16, usize> = HashMap::new();
        for step_east in 0..400 {
            for step_north in 0..400 {
                let (east, north) = (
                    120_000.0 + step_east as f64 * 25.0,
                    582_000.0 + step_north as f64 * 25.0,
                );
                *seen.entry(lgn.class_at(east, north).unwrap()).or_default() += 1;
            }
        }
        for class in seen.keys() {
            assert!(
                in_the_legend(*class),
                "class {class} is not in the legend: {seen:?}"
            );
        }
        for (class, name) in [
            (17, "salt water"),
            (31, "open coastal sand"),
            (30, "salt marsh"),
        ] {
            assert!(
                seen.contains_key(&class),
                "no {name} in a stretch of Vlieland: {seen:?}"
            );
        }
    }
}
