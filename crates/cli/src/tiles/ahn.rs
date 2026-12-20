//! A sheet of the AHN ground model (Dutch lidar, CC0) as a grid of heights: the one form it is
//! fetched in, an uncompressed tiled float32 GeoTIFF in RD New (EPSG:28992). No TIFF crate reads it:
//! the file is a header, a table of where each 256 x 256 tile of pixels lies, and the tiles.
//!
//! Anything else (compressed, striped, another sample type, a predictor, BigTIFF) is refused with the
//! tag that says so, not read wrongly. A pixel with no data (open water, buildings cut out) is NaN.

use std::path::Path;

/// The value a pixel holds where there is no data is far above any height; this is the bound.
const NO_DATA_FROM: f32 = 3.0e38;

/// One sheet: its heights row by row from the north-west corner, in metres, NaN where there is no data.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Sheet {
    /// The RD coordinates of the north-west corner of the first pixel.
    pub(crate) west: f64,
    pub(crate) north: f64,
    /// The side of a pixel, in metres.
    pub(crate) pixel: f64,
    pub(crate) width: usize,
    pub(crate) height: usize,
    pub(crate) heights: Vec<f32>,
}

impl Sheet {
    /// The sheet in the file at `path`.
    pub(crate) fn read(path: &Path) -> Result<Sheet, String> {
        let bytes = std::fs::read(path)
            .map_err(|error| format!("cannot read {}: {error}", path.display()))?;
        Sheet::parse(&bytes).map_err(|why| format!("{}: {why}", path.display()))
    }

    /// The sheet a TIFF file's bytes hold.
    pub(crate) fn parse(bytes: &[u8]) -> Result<Sheet, String> {
        let tiff = Tiff { bytes };
        if bytes.get(..4) != Some(&[b'I', b'I', 42, 0]) {
            return Err(
                "not a little-endian classic TIFF (BigTIFF and big-endian are not read)".into(),
            );
        }
        let mut tags: Vec<(u16, u16, usize, usize)> = Vec::new();
        let ifd = tiff.u32(4)? as usize;
        let count = tiff.u16(ifd)? as usize;
        for entry in 0..count {
            let at = ifd + 2 + entry * 12;
            tags.push((
                tiff.u16(at)?,
                tiff.u16(at + 2)?,
                tiff.u32(at + 4)? as usize,
                at + 8,
            ));
        }
        let tag = |wanted: u16| tags.iter().find(|(tag, ..)| *tag == wanted).copied();
        let first_number = |wanted: u16, name: &str| -> Result<usize, String> {
            let (_, kind, _, at) = tag(wanted).ok_or(format!("no tag {name} ({wanted})"))?;
            match kind {
                3 => Ok(tiff.u16(at)? as usize),
                4 => Ok(tiff.u32(at)? as usize),
                _ => Err(format!("tag {name} is not a whole number")),
            }
        };
        let width = first_number(256, "ImageWidth")?;
        let height = first_number(257, "ImageLength")?;
        let tile_width = first_number(322, "TileWidth")?;
        let tile_height = first_number(323, "TileLength")?;
        for (wanted, name, expected) in [
            (259, "Compression", 1),
            (339, "SampleFormat", 3),
            (258, "BitsPerSample", 32),
        ] {
            if first_number(wanted, name)? != expected {
                return Err(format!(
                    "tag {name} is not {expected}: only an uncompressed float32 sheet is read"
                ));
            }
        }
        if let Some(predictor) = tag(317) {
            if tiff.u16(predictor.3)? != 1 {
                return Err(
                    "the sheet has a predictor: only an uncompressed float32 sheet is read".into(),
                );
            }
        }
        // A tag whose values do not fit its entry holds the place of them.
        let values = |wanted: u16, name: &str| -> Result<Vec<usize>, String> {
            let (_, kind, count, at) = tag(wanted).ok_or(format!("no tag {name} ({wanted})"))?;
            let size = if kind == 3 { 2 } else { 4 };
            let start = if count * size > 4 {
                tiff.u32(at)? as usize
            } else {
                at
            };
            (0..count)
                .map(|index| {
                    if kind == 3 {
                        tiff.u16(start + index * 2).map(|value| value as usize)
                    } else {
                        tiff.u32(start + index * 4).map(|value| value as usize)
                    }
                })
                .collect()
        };
        let offsets = values(324, "TileOffsets")?;
        let lengths = values(325, "TileByteCounts")?;
        let doubles = |wanted: u16, name: &str| -> Result<Vec<f64>, String> {
            let (_, _, count, at) = tag(wanted).ok_or(format!("no tag {name} ({wanted})"))?;
            let start = tiff.u32(at)? as usize;
            (0..count)
                .map(|index| tiff.f64(start + index * 8))
                .collect()
        };
        let tie = doubles(33922, "ModelTiepoint")?;
        let scale = doubles(33550, "ModelPixelScale")?;
        if tie.len() < 6 || scale.len() < 2 || tie[0] != 0.0 || tie[1] != 0.0 {
            return Err("the tie point is not of the corner of the first pixel".into());
        }
        if (scale[0] - scale[1]).abs() > 1e-9 {
            return Err("the pixels are not square".into());
        }
        let across = width.div_ceil(tile_width);
        let down = height.div_ceil(tile_height);
        if offsets.len() != across * down || lengths.len() != offsets.len() {
            return Err("the table of tiles is not the size the image needs".into());
        }
        let mut heights = vec![f32::NAN; width * height];
        for (index, (offset, length)) in offsets.iter().zip(&lengths).enumerate() {
            if *length != tile_width * tile_height * 4 {
                return Err(
                    "a tile is not a whole 4-byte-sample tile: only an uncompressed sheet is read"
                        .into(),
                );
            }
            let tile = bytes
                .get(*offset..*offset + *length)
                .ok_or("a tile lies past the end of the file")?;
            let (tile_row, tile_column) = (index / across, index % across);
            for row in 0..tile_height {
                let y = tile_row * tile_height + row;
                if y >= height {
                    break;
                }
                for column in 0..tile_width {
                    let x = tile_column * tile_width + column;
                    if x >= width {
                        break;
                    }
                    let at = (row * tile_width + column) * 4;
                    let value =
                        f32::from_le_bytes([tile[at], tile[at + 1], tile[at + 2], tile[at + 3]]);
                    heights[y * width + x] = if value < NO_DATA_FROM {
                        value
                    } else {
                        f32::NAN
                    };
                }
            }
        }
        Ok(Sheet {
            west: tie[3],
            north: tie[4],
            pixel: scale[0],
            width,
            height,
            heights,
        })
    }

    /// Every pixel with data: its centre's RD x and y and its height.
    pub(crate) fn each_valid(&self, mut visit: impl FnMut(f64, f64, f32)) {
        for row in 0..self.height {
            let y = self.north - (row as f64 + 0.5) * self.pixel;
            for column in 0..self.width {
                let height = self.heights[row * self.width + column];
                if !height.is_nan() {
                    visit(self.west + (column as f64 + 0.5) * self.pixel, y, height);
                }
            }
        }
    }
}

/// The sheets `M5_*.TIF` of a folder.
pub(crate) fn read_folder(folder: &Path) -> Result<Vec<Sheet>, String> {
    let mut paths: Vec<_> = std::fs::read_dir(folder)
        .map_err(|error| format!("cannot read the folder {}: {error}", folder.display()))?
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .filter(|path| {
            path.extension()
                .is_some_and(|extension| extension.eq_ignore_ascii_case("tif"))
        })
        .collect();
    paths.sort();
    if paths.is_empty() {
        return Err(format!("no .TIF sheet in {}", folder.display()));
    }
    paths.iter().map(|path| Sheet::read(path)).collect()
}

/// Reads numbers out of a file's bytes, refusing a place past its end.
struct Tiff<'bytes> {
    bytes: &'bytes [u8],
}

impl Tiff<'_> {
    fn take<const SIZE: usize>(&self, at: usize) -> Result<[u8; SIZE], String> {
        self.bytes
            .get(at..at + SIZE)
            .and_then(|slice| slice.try_into().ok())
            .ok_or_else(|| "the file ends in the middle of its header".to_owned())
    }

    fn u16(&self, at: usize) -> Result<u16, String> {
        self.take(at).map(u16::from_le_bytes)
    }

    fn u32(&self, at: usize) -> Result<u32, String> {
        self.take(at).map(u32::from_le_bytes)
    }

    fn f64(&self, at: usize) -> Result<f64, String> {
        self.take(at).map(f64::from_le_bytes)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A classic little-endian TIFF of `width` x `height` float32 pixels in tiles of 2 x 2, the way a sheet is
    /// (the tie point and the pixel size in the double tags), with `compression` in its tag.
    fn tiff(
        width: usize,
        height: usize,
        pixel: impl Fn(usize, usize) -> f32,
        compression: u16,
    ) -> Vec<u8> {
        let (across, down) = (width.div_ceil(2), height.div_ceil(2));
        let tiles = across * down;
        // entries: 256 257 258 259 322 323 324 325 339 33550 33922, then the arrays they point to
        let entries = 11;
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
        entry(258, 3, 1, 32);
        entry(259, 3, 1, compression as usize);
        entry(322, 3, 1, 2);
        entry(323, 3, 1, 2);
        entry(324, 4, tiles, offsets_at);
        entry(325, 4, tiles, counts_at);
        entry(339, 3, 1, 3);
        entry(33550, 12, 3, scale_at);
        entry(33922, 12, 6, tie_at);
        bytes.extend(0_u32.to_le_bytes());
        for tile in 0..tiles {
            bytes.extend(((data_at + tile * 16) as u32).to_le_bytes());
        }
        for _ in 0..tiles {
            bytes.extend(16_u32.to_le_bytes());
        }
        for value in [5.0_f64, 5.0, 0.0] {
            bytes.extend(value.to_le_bytes());
        }
        for value in [0.0_f64, 0.0, 0.0, 115_000.0, 562_500.0, 0.0] {
            bytes.extend(value.to_le_bytes());
        }
        for tile in 0..tiles {
            let (tile_row, tile_column) = (tile / across, tile % across);
            for row in 0..2 {
                for column in 0..2 {
                    let (y, x) = (tile_row * 2 + row, tile_column * 2 + column);
                    // the padding past the image holds anything: a sheet's does
                    let value = if y < height && x < width {
                        pixel(y, x)
                    } else {
                        -9.0
                    };
                    bytes.extend(value.to_le_bytes());
                }
            }
        }
        bytes
    }

    #[test]
    fn a_tiled_float_sheet_is_read_pixel_by_pixel_with_its_corner_and_no_data_as_nan() {
        // 3 x 3 pixels in 2 x 2 tiles: the edge tiles are padded
        let bytes = tiff(
            3,
            3,
            |row, column| {
                if row == 1 && column == 2 {
                    3.4e38
                } else {
                    (row * 10 + column) as f32
                }
            },
            1,
        );
        let sheet = Sheet::parse(&bytes).unwrap();
        assert_eq!(
            (sheet.west, sheet.north, sheet.pixel),
            (115_000.0, 562_500.0, 5.0)
        );
        assert_eq!((sheet.width, sheet.height), (3, 3));
        for row in 0..3 {
            for column in 0..3 {
                let read = sheet.heights[row * 3 + column];
                if (row, column) == (1, 2) {
                    assert!(read.is_nan());
                } else {
                    assert_eq!(read, (row * 10 + column) as f32);
                }
            }
        }
        let mut valid = Vec::new();
        sheet.each_valid(|x, y, height| valid.push((x, y, height)));
        assert_eq!(valid.len(), 8);
        assert_eq!(valid[0], (115_002.5, 562_497.5, 0.0));
    }

    #[test]
    fn a_compressed_or_truncated_or_other_file_is_refused_with_what_is_wrong() {
        let compressed = Sheet::parse(&tiff(3, 3, |_, _| 1.0, 8)).unwrap_err();
        assert!(compressed.contains("Compression"), "{compressed}");
        let whole = tiff(3, 3, |_, _| 1.0, 1);
        let truncated = Sheet::parse(&whole[..whole.len() - 8]).unwrap_err();
        assert!(truncated.contains("past the end"), "{truncated}");
        assert!(Sheet::parse(b"MM\0*")
            .unwrap_err()
            .contains("little-endian"));
        assert!(Sheet::parse(b"II").is_err());
    }
}
