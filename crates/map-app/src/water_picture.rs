//! Where a chunk's water is painted by the shader and in which colour, as a picture the
//! shape of the chunk's own: the generator's water alone (`Water::svg`) with what the drawing
//! draws over the water (`Water::over_svg`: the banks, the reeds, the path, the bridges and
//! the labels) taken out of it. The shader shows the picture of the chunk where this has no
//! weight, and its own water where it has: a bridge, a reed and a bank stay the drawing's, and
//! the contours, the chevrons and the sea's pattern, which the water's SVG leaves out, are
//! covered.
//!
//! The picture holds, premultiplied as every picture here does, the colour of the water (its depth
//! tint is the generator's) in its red, green and blue and the weight in its alpha. It is drawn at
//! half the pixels to the metre of the chunk's picture it goes with (`detail::water_level`): the shore of the
//! water is a line the chunk's picture draws as a casing, and a weight a little softer than that
//! line is under it, and a quarter of the memory.

use atrium_tiles::{Piece, Water};

use crate::chunks::{ground_with, transform, GUTTER};
use crate::detail;
use crate::image::Image;
use crate::rasterise;

/// The picture of `water` over `piece`, for a chunk picture of `level`, with its levels.
pub fn cover_levels(water: &Water, piece: Piece, level: u32) -> Result<Vec<Image>, String> {
    let level = detail::water_level(level);
    let side = detail::picture_pixels(level);
    let region = ground_with(piece, GUTTER);
    let pixels_per_metre = detail::pixels_per_metre(level);
    let draw = |svg: &str| -> Result<Image, String> {
        let tree = rasterise::parse(svg)?;
        rasterise::draw(
            &tree,
            transform(rasterise::size(&tree).0, piece, region, pixels_per_metre),
            side,
            side,
            None,
        )
    };
    let wet = draw(water.svg())?;
    let over = draw(water.over_svg())?;
    let mut cover = uncovered(&wet, &over);
    blend_joins(&mut cover, pixels_per_metre);
    Ok(cover.with_levels(detail::mip_levels(level)))
}

/// How far, in metres, the tint of one water goes over into the tint of another where they meet: a canal into a
/// lake, a stream into a pond. **Less than the gutter (4 m)**, so that a pixel of the chunk has its whole reach in
/// the chunk's own picture and the chunk next to it, which has the same ground in its gutter, comes to the same
/// colour: a longer reach would be cut short at the border of the chunk and show the border as a line.
pub const JOIN_REACH_METRES: f64 = 3.5;

/// The smallest change of the tint over `JOIN_STEP_METRES`, in levels of 255, that is a join of two waters. The
/// generator's depth tint changes by a level or two over that (a pond is darker in its middle), a join of kinds by
/// ten and more, over about as short a way as the drawing's anti-aliasing allows.
const JOIN_STEP_LEVELS: i32 = 6;
const JOIN_STEP_METRES: f64 = 0.5;

/// The drawing has a tint for each kind of water and a hard line where two meet. The living water paints over the
/// drawing in the drawing's tint, so the line would show in it: this goes over each such line (a step in the tint
/// between neighbouring pixels of water) with a blend. Near the line (within `JOIN_REACH_METRES`) the tint is
/// the mean tint of the water round the pixel, so one tint goes over into the
/// other over twice the reach, with no line, and everything farther than the reach from a line is as it was, the
/// depth tint of a pond with it. The weight (alpha) is not touched: what is water stays what it was.
///
/// It is made here, once for a chunk's picture, and not in the shader, because finding a step needs the pixels
/// next to each other and a pixel of a shader sees only those it asks for: a step is found by asking for them all,
/// and 24 taps found one by chance. Its reach is a constant and not a key of `water.look` for that reason: changing
/// it is making the water pictures again.
pub fn blend_joins(cover: &mut Image, pixels_per_metre: f64) {
    let reach = (JOIN_REACH_METRES * pixels_per_metre).round() as usize;
    let (width, height) = (cover.width as usize, cover.height as usize);
    if reach == 0 || width == 0 || height == 0 {
        return;
    }
    let apart = ((JOIN_STEP_METRES * pixels_per_metre).round() as usize).max(1);
    let distance = distance_to_joins(cover, width, height, apart);
    if !distance.iter().any(|near| *near < reach as f32) {
        return;
    }
    // the sums of the premultiplied colour and of the weight over every pixel's window (a summed-area table)
    let stride = width + 1;
    let mut sums = vec![[0u64; 4]; stride * (height + 1)];
    for row in 0..height {
        let mut running = [0u64; 4];
        for column in 0..width {
            let at = (row * width + column) * 4;
            for channel in 0..4 {
                running[channel] += u64::from(cover.pixels[at + channel]);
                sums[(row + 1) * stride + column + 1][channel] =
                    sums[row * stride + column + 1][channel] + running[channel];
            }
        }
    }
    let window = |row: usize, column: usize| -> [u64; 4] {
        let (top, bottom) = (row.saturating_sub(reach), (row + reach + 1).min(height));
        let (left, right) = (
            column.saturating_sub(reach),
            (column + reach + 1).min(width),
        );
        let mut total = [0u64; 4];
        for channel in 0..4 {
            total[channel] = sums[bottom * stride + right][channel]
                + sums[top * stride + left][channel]
                - sums[top * stride + right][channel]
                - sums[bottom * stride + left][channel];
        }
        total
    };
    for row in 0..height {
        for column in 0..width {
            let near = distance[row * width + column];
            if near >= reach as f32 {
                continue;
            }
            let at = (row * width + column) * 4;
            let own_weight = f32::from(cover.pixels[at + 3]);
            let total = window(row, column);
            if own_weight == 0.0 || total[3] == 0 {
                continue;
            }
            // all of the blend for most of the reach (the blend of a step is its own colour again at the reach, so
            // it needs no fading of its own), and fading over the last of it, where only a bend of the depth tint
            // would show a difference
            let amount = 1.0 - ((near / reach as f32 - 0.6) / 0.4).clamp(0.0, 1.0);
            for channel in 0..3 {
                let own = f32::from(cover.pixels[at + channel]);
                let mean_tint = total[channel] as f32 / total[3] as f32;
                let blended = mean_tint * own_weight;
                cover.pixels[at + channel] = (own + amount * (blended - own))
                    .round()
                    .clamp(0.0, own_weight) as u8;
            }
        }
    }
}

/// For each pixel, how far in pixels (a chamfer distance) to the nearest pixel of a step in the tint between it and a
/// pixel `apart` pixels to the right or below that both have water at nearly its full weight; a large number where there is none.
fn distance_to_joins(cover: &Image, width: usize, height: usize, apart: usize) -> Vec<f32> {
    let tint = |index: usize| -> Option<[i32; 3]> {
        let alpha = i32::from(cover.pixels[index * 4 + 3]);
        (alpha >= 200).then(|| {
            std::array::from_fn(|channel| {
                (i32::from(cover.pixels[index * 4 + channel]) * 255 + alpha / 2) / alpha
            })
        })
    };
    let far = f32::MAX / 4.0;
    let mut distance = vec![far; width * height];
    for row in 0..height {
        for column in 0..width {
            let index = row * width + column;
            let Some(here) = tint(index) else { continue };
            let neighbours = [
                (column + apart < width).then(|| index + apart),
                (row + apart < height).then(|| index + apart * width),
            ];
            for neighbour in neighbours.into_iter().flatten() {
                let Some(there) = tint(neighbour) else {
                    continue;
                };
                if (0..3).any(|channel| (here[channel] - there[channel]).abs() >= JOIN_STEP_LEVELS)
                {
                    distance[index] = 0.0;
                    distance[neighbour] = 0.0;
                }
            }
        }
    }
    // two passes of the 3-4 chamfer (1 for a side and 1.4 for a corner)
    let (side, corner) = (1.0, 1.4);
    for row in 0..height {
        for column in 0..width {
            let index = row * width + column;
            let mut best = distance[index];
            if column > 0 {
                best = best.min(distance[index - 1] + side);
            }
            if row > 0 {
                best = best.min(distance[index - width] + side);
                if column > 0 {
                    best = best.min(distance[index - width - 1] + corner);
                }
                if column + 1 < width {
                    best = best.min(distance[index - width + 1] + corner);
                }
            }
            distance[index] = best;
        }
    }
    for row in (0..height).rev() {
        for column in (0..width).rev() {
            let index = row * width + column;
            let mut best = distance[index];
            if column + 1 < width {
                best = best.min(distance[index + 1] + side);
            }
            if row + 1 < height {
                best = best.min(distance[index + width] + side);
                if column + 1 < width {
                    best = best.min(distance[index + width + 1] + corner);
                }
                if column > 0 {
                    best = best.min(distance[index + width - 1] + corner);
                }
            }
            distance[index] = best;
        }
    }
    distance
}

/// The water picture with the part that `over` covers taken out: each pixel is multiplied by how
/// much of it `over` leaves free. Both are premultiplied, so the colour goes with the weight.
fn uncovered(water: &Image, over: &Image) -> Image {
    assert_eq!((water.width, water.height), (over.width, over.height));
    let mut pixels = water.pixels.clone();
    for (pixel, cover) in pixels.chunks_exact_mut(4).zip(over.pixels.chunks_exact(4)) {
        let free = 255 - u32::from(cover[3]);
        if free == 255 {
            continue;
        }
        for channel in pixel.iter_mut() {
            *channel = ((u32::from(*channel) * free + 127) / 255) as u8;
        }
    }
    Image {
        width: water.width,
        height: water.height,
        pixels,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chunks::{CHUNK_PIXELS, PICTURE_PIXELS};
    use crate::fixtures::large_pieces;

    fn image(width: u32, pixels: &[[u8; 4]]) -> Image {
        Image {
            width,
            height: pixels.len() as u32 / width,
            pixels: pixels.concat(),
        }
    }

    /// A picture of `width` by `height` whose left `split` columns are tint `left` and the rest tint `right`, all
    /// water at full weight.
    fn two_tints(width: u32, height: u32, split: u32, left: [u8; 3], right: [u8; 3]) -> Image {
        let mut pixels = Vec::new();
        for _ in 0..height {
            for column in 0..width {
                let tint = if column < split { left } else { right };
                pixels.extend_from_slice(&[tint[0], tint[1], tint[2], 255]);
            }
        }
        Image {
            width,
            height,
            pixels,
        }
    }

    #[test]
    fn a_step_between_two_tints_becomes_a_ramp_over_twice_the_reach_and_nothing_else_changes() {
        // 4 pixels to the metre: the reach is 14 pixels
        let ppm = 4.0;
        let reach = (JOIN_REACH_METRES * ppm).round() as u32;
        let mut cover = two_tints(160, 8, 80, [140, 173, 171], [110, 148, 150]);
        let before = cover.clone();
        blend_joins(&mut cover, ppm);
        let red = |column: u32| i32::from(cover.pixels[(4 * 160 + column as usize) * 4]);
        // monotone from the first tint to the second, no step of more than a level or two between pixels
        let steps: Vec<i32> = (1..160)
            .map(|column| red(column) - red(column - 1))
            .collect();
        assert!(steps.iter().all(|step| *step <= 0), "{steps:?}");
        assert!(steps.iter().all(|step| step.abs() <= 2), "{steps:?}");
        // the ends are untouched, the middle is the mean, and the ramp is as wide as two reaches
        assert_eq!(red(80 - reach - 2), 140);
        assert_eq!(red(80 + reach + 2), 110);
        assert!((red(80) - 125).abs() <= 2, "{}", red(80));
        let changed: Vec<u32> = (0..160)
            .filter(|column| {
                red(*column) != i32::from(before.pixels[(4 * 160 + *column as usize) * 4])
            })
            .collect();
        assert!(changed.len() as u32 <= 2 * reach + 2, "{}", changed.len());
        // the weight is as it was
        assert!(cover.pixels.chunks_exact(4).all(|pixel| pixel[3] == 255));
    }

    #[test]
    fn a_smooth_depth_tint_and_a_bank_are_not_joins() {
        // a bowl: the tint changes by a level a pixel at most, and one side of the picture is bank (no weight)
        let mut cover = two_tints(64, 8, 64, [120, 150, 150], [0, 0, 0]);
        for pixel in cover.pixels.chunks_exact_mut(4).enumerate() {
            let column = pixel.0 % 64;
            if column < 40 {
                pixel.1[0] = 120 + (column / 2) as u8;
            } else {
                pixel.1.copy_from_slice(&[0, 0, 0, 0]);
            }
        }
        let before = cover.clone();
        blend_joins(&mut cover, 4.0);
        assert_eq!(cover, before);
    }

    #[test]
    fn what_the_drawing_draws_over_the_water_takes_its_weight_and_colour_out_together() {
        let water = image(
            2,
            &[
                [10, 20, 30, 200],
                [10, 20, 30, 200],
                [0, 0, 0, 0],
                [50, 50, 50, 255],
            ],
        );
        let over = image(
            2,
            &[[0, 0, 0, 0], [0, 0, 0, 255], [0, 0, 0, 255], [9, 9, 9, 128]],
        );
        let free = uncovered(&water, &over);
        // nothing over: as it was
        assert_eq!(free.pixels[0..4], [10, 20, 30, 200]);
        // wholly covered: nothing
        assert_eq!(free.pixels[4..8], [0, 0, 0, 0]);
        // no water: none, whatever is over it
        assert_eq!(free.pixels[8..12], [0, 0, 0, 0]);
        // half covered: half of everything, so the colour the shader divides out is the same
        assert_eq!(free.pixels[12..16], [25, 25, 25, 127]);
    }

    #[test]
    fn the_water_has_a_quarter_of_the_pixels_of_the_picture_it_goes_with() {
        assert_eq!(detail::water_level(CHUNK_PIXELS), 64);
        assert_eq!(detail::water_level(1024), 512);
        assert_eq!(detail::water_level(4096), 2048);
        // a quarter of the pixels, and so of the memory, of the picture it goes with
        for level in detail::LEVELS {
            let ratio =
                detail::bytes(detail::water_level(level)) as f64 / detail::bytes(level) as f64;
            assert!((ratio - 0.25).abs() < 0.02, "{level}: {ratio}");
        }
        // the gutter is the same 4 m of ground, so the picture's own coordinates of the chunk are the chunk's
        let side = detail::picture_pixels(detail::water_level(CHUNK_PIXELS));
        assert_eq!(f64::from(side), f64::from(PICTURE_PIXELS) / 2.0);
        assert_eq!(
            f64::from(detail::gutter_pixels(detail::water_level(CHUNK_PIXELS))) / f64::from(side),
            f64::from(crate::chunks::GUTTER) / f64::from(PICTURE_PIXELS)
        );
    }

    #[test]
    #[ignore = "lays a map out with the generator, seconds each: cargo test -p atrium-map -- --ignored"]
    fn the_water_of_a_chunk_is_painted_where_the_water_is_less_what_the_drawing_draws_over_it() {
        let pieces = large_pieces();
        // the lake and canal piece of the start map, which has bridges
        let piece = Piece::new(3, 1);
        let water = pieces.water(piece).expect("water");
        let levels = cover_levels(water, piece, detail::AT_ONCE).unwrap();
        assert_eq!(levels.len(), detail::mip_levels(256));
        let base = &levels[0];
        assert_eq!((base.width, base.height), (272, 272));
        let weights: Vec<u8> = base.pixels.chunks(4).map(|pixel| pixel[3]).collect();
        let painted = weights.iter().filter(|weight| **weight > 128).count();
        let free = weights.iter().filter(|weight| **weight == 0).count();
        assert!(painted > 400, "{painted} pixels have water");
        assert!(free > painted, "and most of the chunk has none: {free}");
        // the colour is of the water: premultiplied, so never above the weight
        assert!(base
            .pixels
            .chunks(4)
            .all(|pixel| pixel[..3].iter().all(|channel| *channel <= pixel[3])));
        // and the water's drawing alone has more weight than this, which has the banks and
        // bridges cut out of it
        let whole = rasterise::parse(water.svg()).unwrap();
        let alone = rasterise::draw(
            &whole,
            transform(
                rasterise::size(&whole).0,
                piece,
                ground_with(piece, GUTTER),
                2.0,
            ),
            272,
            272,
            None,
        )
        .unwrap();
        let before: u64 = alone
            .pixels
            .chunks(4)
            .map(|pixel| u64::from(pixel[3]))
            .sum();
        let after: u64 = weights.iter().map(|weight| u64::from(*weight)).sum();
        assert!(after < before, "{after} of {before}");
    }

    #[test]
    fn a_chunk_picture_of_a_detail_level_has_the_details_own_shape() {
        let pieces = large_pieces();
        let piece = Piece::new(3, 2);
        let water = pieces.water(piece).expect("water");
        let levels = cover_levels(water, piece, 1024).unwrap();
        assert_eq!((levels[0].width, levels[0].height), (544, 544));
        assert_eq!(levels.len(), detail::mip_levels(512));
    }
}
