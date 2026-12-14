//! A picture in memory: 8-bit red, green, blue and alpha, the colours already
//! multiplied by the alpha, which is how resvg hands a picture over and how the
//! shaders blend it.

#[derive(Debug, Clone, PartialEq)]
pub struct Image {
    pub width: u32,
    pub height: u32,
    pub pixels: Vec<u8>,
}

impl Image {
    /// The picture and its half-size pictures, the picture first, down to one
    /// pixel or until there are `most` levels. The GPU picks the level that fits
    /// the screen, so a map shown small is not drawn with pixels skipped, which
    /// shimmers when it moves.
    pub fn with_levels(self, most: usize) -> Vec<Image> {
        let mut levels = vec![self];
        while let Some(last) = levels.last() {
            if levels.len() >= most || (last.width == 1 && last.height == 1) {
                break;
            }
            let next = last.halved();
            levels.push(next);
        }
        levels
    }

    /// Each pixel the mean of the (up to) four it covers. The mean is of
    /// premultiplied values, which is the right mean for a picture that is blended.
    fn halved(&self) -> Image {
        let width = (self.width / 2).max(1);
        let height = (self.height / 2).max(1);
        if self.width.is_multiple_of(2) && self.height.is_multiple_of(2) {
            return self.halved_evenly(width, height);
        }
        let mut pixels = Vec::with_capacity(width as usize * height as usize * 4);
        for y in 0..height {
            for x in 0..width {
                pixels.extend(self.mean_of_four(x, y));
            }
        }
        Image {
            width,
            height,
            pixels,
        }
    }

    /// `halved` for a picture of even sides, which every chunk's is down to its last
    /// levels: the same mean, a row pair at a time. A chunk's detail has 19 million
    /// pixels at the most, and this was the larger part of drawing it.
    fn halved_evenly(&self, width: u32, height: u32) -> Image {
        let stride = self.width as usize * 4;
        let mut pixels = vec![0u8; width as usize * height as usize * 4];
        for (out_row, rows) in pixels
            .chunks_exact_mut(width as usize * 4)
            .zip(self.pixels.chunks_exact(stride * 2))
        {
            let (top, bottom) = rows.split_at(stride);
            let pairs = top.chunks_exact(8).zip(bottom.chunks_exact(8));
            for (out, (above, below)) in out_row.chunks_exact_mut(4).zip(pairs) {
                for channel in 0..4 {
                    let sum = u32::from(above[channel])
                        + u32::from(above[channel + 4])
                        + u32::from(below[channel])
                        + u32::from(below[channel + 4]);
                    out[channel] = ((sum + 2) / 4) as u8;
                }
            }
        }
        Image {
            width,
            height,
            pixels,
        }
    }

    /// The pixel of the half-size picture at `x`, `y`.
    fn mean_of_four(&self, x: u32, y: u32) -> [u8; 4] {
        let mut sums = [0u32; 4];
        let mut count = 0;
        for source_y in [2 * y, (2 * y + 1).min(self.height - 1)] {
            for source_x in [2 * x, (2 * x + 1).min(self.width - 1)] {
                let at = (source_y as usize * self.width as usize + source_x as usize) * 4;
                for (sum, value) in sums.iter_mut().zip(&self.pixels[at..at + 4]) {
                    *sum += u32::from(*value);
                }
                count += 1;
            }
        }
        sums.map(|sum| ((sum + count / 2) / count) as u8)
    }

    /// The picture as the bytes of a PNG file (8-bit red, green, blue and alpha, as it is held).
    pub fn png_bytes(&self) -> Result<Vec<u8>, String> {
        let mut bytes = Vec::new();
        let mut encoder = png::Encoder::new(&mut bytes, self.width, self.height);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        let mut writer = encoder
            .write_header()
            .map_err(|why| format!("the picture does not encode: {why}"))?;
        writer
            .write_image_data(&self.pixels)
            .map_err(|why| format!("the picture does not encode: {why}"))?;
        writer
            .finish()
            .map_err(|why| format!("the picture does not encode: {why}"))?;
        Ok(bytes)
    }

    /// Writes the picture to a PNG file.
    pub fn write_png(&self, path: &std::path::Path) -> Result<(), String> {
        let bytes = self.png_bytes()?;
        std::fs::write(path, bytes)
            .map_err(|why| format!("{} does not write: {why}", path.display()))
    }

    /// Reads a PNG file of any colour type and depth the `png` crate expands to 8 bits.
    pub fn read_png(path: &std::path::Path) -> Result<Image, String> {
        let bytes = std::fs::read(path)
            .map_err(|why| format!("{} does not read: {why}", path.display()))?;
        Image::from_png(&bytes).map_err(|why| format!("{} does not read: {why}", path.display()))
    }

    /// Reads a PNG held in memory, of any colour type and depth the `png` crate expands to 8 bits.
    pub fn from_png(bytes: &[u8]) -> Result<Image, String> {
        let wrong = |why: &dyn std::fmt::Display| why.to_string();
        let mut decoder = png::Decoder::new(std::io::Cursor::new(bytes));
        decoder.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);
        let mut reader = decoder.read_info().map_err(|why| wrong(&why))?;
        let mut buffer = vec![
            0;
            reader
                .output_buffer_size()
                .ok_or_else(|| wrong(&"it is too large"))?
        ];
        let info = reader.next_frame(&mut buffer).map_err(|why| wrong(&why))?;
        buffer.truncate(info.buffer_size());
        let pixels = match info.color_type {
            png::ColorType::Rgba => buffer,
            png::ColorType::Rgb => buffer
                .chunks_exact(3)
                .flat_map(|pixel| [pixel[0], pixel[1], pixel[2], 255])
                .collect(),
            png::ColorType::Grayscale => buffer
                .iter()
                .flat_map(|grey| [*grey, *grey, *grey, 255])
                .collect(),
            png::ColorType::GrayscaleAlpha => buffer
                .chunks_exact(2)
                .flat_map(|pixel| [pixel[0], pixel[0], pixel[0], pixel[1]])
                .collect(),
            png::ColorType::Indexed => return Err(wrong(&"an indexed picture was not expanded")),
        };
        Ok(Image {
            width: info.width,
            height: info.height,
            pixels,
        })
    }

    /// The part of the picture at `left`, `top` that is `width` by `height`.
    pub fn cropped(&self, left: u32, top: u32, width: u32, height: u32) -> Image {
        let mut pixels = Vec::with_capacity(width as usize * height as usize * 4);
        for y in top..top + height {
            let start = (y as usize * self.width as usize + left as usize) * 4;
            pixels.extend_from_slice(&self.pixels[start..start + width as usize * 4]);
        }
        Image {
            width,
            height,
            pixels,
        }
    }

    /// The picture laid over an opaque `background`, which is what the window
    /// does with the transparent ground outside the generator's page: a
    /// chunk of an older, smaller page is transparent where a newer page has its
    /// background, and the two look the same.
    pub fn flattened(&self, background: [u8; 3]) -> Image {
        let mut pixels = self.pixels.clone();
        for pixel in pixels.chunks_mut(4) {
            let behind = 255 - u16::from(pixel[3]);
            for (channel, back) in pixel.iter_mut().zip(background) {
                *channel =
                    (u16::from(*channel) + (u16::from(back) * behind + 127) / 255).min(255) as u8;
            }
            pixel[3] = 255;
        }
        Image {
            width: self.width,
            height: self.height,
            pixels,
        }
    }

    /// The largest difference of any colour channel of any pixel, with the
    /// number of pixels that differ at all.
    pub fn difference(&self, other: &Image) -> (u8, u64) {
        assert_eq!((self.width, self.height), (other.width, other.height));
        self.pixels.chunks(4).zip(other.pixels.chunks(4)).fold(
            (0, 0),
            |(largest, count), (one, other)| {
                let here = one
                    .iter()
                    .zip(other)
                    .map(|(a, b)| a.abs_diff(*b))
                    .max()
                    .unwrap_or(0);
                (largest.max(here), count + u64::from(here > 0))
            },
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn flat(width: u32, height: u32, pixel: [u8; 4]) -> Image {
        Image {
            width,
            height,
            pixels: pixel.repeat(width as usize * height as usize),
        }
    }

    #[test]
    fn the_levels_halve_down_to_one_pixel() {
        let levels = flat(8, 5, [10, 20, 30, 255]).with_levels(usize::MAX);
        let sizes: Vec<(u32, u32)> = levels
            .iter()
            .map(|level| (level.width, level.height))
            .collect();
        assert_eq!(sizes, [(8, 5), (4, 2), (2, 1), (1, 1)]);
    }

    #[test]
    fn a_transparent_pixel_is_the_background_once_laid_over_it() {
        let image = flat(2, 1, [0, 0, 0, 0]);
        assert_eq!(
            image.flattened([10, 20, 30]).pixels,
            [10, 20, 30, 255].repeat(2)
        );
        // half covered by a premultiplied white: half white, half background
        let half = flat(1, 1, [100, 100, 100, 128]);
        assert_eq!(half.flattened([200, 200, 200]).pixels, [200, 200, 200, 255]);
        assert_eq!(
            flat(1, 1, [7, 8, 9, 255]).flattened([1, 1, 1]).pixels,
            [7, 8, 9, 255]
        );
    }

    #[test]
    fn the_levels_stop_at_the_most_asked_for() {
        assert_eq!(flat(64, 64, [0; 4]).with_levels(3).len(), 3);
    }

    #[test]
    fn a_flat_picture_stays_flat_at_every_level() {
        for level in flat(16, 16, [10, 20, 30, 255]).with_levels(usize::MAX) {
            assert!(level
                .pixels
                .chunks(4)
                .all(|pixel| pixel == [10, 20, 30, 255]));
        }
    }

    #[test]
    fn the_difference_is_the_largest_channel_and_how_many_pixels_differ() {
        let one = flat(4, 4, [10, 10, 10, 255]);
        let mut other = one.clone();
        other.pixels[4 * 5 + 1] = 40;
        other.pixels[4 * 6 + 2] = 11;
        assert_eq!(one.difference(&other), (30, 2));
        assert_eq!(one.difference(&one), (0, 0));
    }

    #[test]
    fn a_part_cropped_out_is_the_pixels_there() {
        let mut image = flat(6, 5, [1, 2, 3, 4]);
        for (at, byte) in image.pixels.iter_mut().enumerate() {
            *byte = (at % 251) as u8;
        }
        let part = image.cropped(2, 1, 3, 2);
        assert_eq!((part.width, part.height), (3, 2));
        assert_eq!(part.pixels[..4], image.pixels[(6 + 2) * 4..(6 + 2) * 4 + 4]);
    }

    /// The levels of a chunk's picture are the levels of the same pixels in a
    /// picture in one piece, as far down as the gutter reaches: which is what
    /// lets the GPU read across the border of two chunks as if they were one.
    #[test]
    #[ignore = "lays a map out with the generator, seconds each: cargo test -p atrium-map -- --ignored"]
    fn the_levels_of_a_picture_with_a_gutter_are_those_of_the_same_pixels_in_one_piece() {
        use crate::chunks::{CHUNK_PIXELS, GUTTER, LEVELS, PICTURE_PIXELS};
        let side = 2 * CHUNK_PIXELS + 2 * GUTTER;
        let mut seed = 12345u32;
        let pixels: Vec<u8> = (0..side as usize * side as usize * 4)
            .map(|_| {
                seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
                (seed >> 24) as u8
            })
            .collect();
        let whole = Image {
            width: side,
            height: side,
            pixels,
        };
        let whole_levels = whole.clone().with_levels(usize::MAX);
        // the second chunk across and down: its picture starts 16 before 512, and the
        // whole picture starts 16 before 0
        let first = CHUNK_PIXELS;
        let chunk = whole.cropped(first, first, PICTURE_PIXELS, PICTURE_PIXELS);
        let chunk_levels = chunk.with_levels(LEVELS);
        assert_eq!(chunk_levels.len(), LEVELS);
        for (level, picture) in chunk_levels.iter().enumerate() {
            let part = whole_levels[level].cropped(
                first >> level,
                first >> level,
                PICTURE_PIXELS >> level,
                PICTURE_PIXELS >> level,
            );
            assert_eq!(picture, &part, "level {level}");
        }
    }

    #[test]
    fn a_level_is_the_mean_of_the_pixels_it_covers() {
        let mut image = flat(2, 2, [0, 0, 0, 0]);
        image.pixels[..4].copy_from_slice(&[200, 100, 40, 255]);
        let levels = image.with_levels(usize::MAX);
        assert_eq!(levels[1].pixels, [50, 25, 10, 64]);
    }

    #[test]
    fn halving_an_even_picture_is_the_mean_of_the_four_each_covers_as_the_general_way_has_it() {
        let mut image = flat(6, 4, [0, 0, 0, 0]);
        for (at, byte) in image.pixels.iter_mut().enumerate() {
            *byte = ((at * 37 + at / 5) % 251) as u8;
        }
        let fast = image.halved_evenly(3, 2);
        for y in 0..2 {
            for x in 0..3 {
                let at = (y * 3 + x) as usize * 4;
                assert_eq!(fast.pixels[at..at + 4], image.mean_of_four(x, y), "{x},{y}");
            }
        }
    }
}
