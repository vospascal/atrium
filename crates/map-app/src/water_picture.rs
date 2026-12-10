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
    Ok(uncovered(&wet, &over).with_levels(detail::mip_levels(level)))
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
        assert_eq!(detail::water_level(CHUNK_PIXELS), 256);
        assert_eq!(detail::water_level(1024), 512);
        assert_eq!(detail::water_level(4096), 2048);
        // a quarter of the pixels, and so of the memory, of the picture it goes with
        for level in [512u32, 1024, 2048, 4096] {
            let ratio =
                detail::bytes(detail::water_level(level)) as f64 / detail::bytes(level) as f64;
            assert!((ratio - 0.25).abs() < 0.02, "{level}: {ratio}");
        }
        // the gutter is the same 4 m of ground, so the picture's own coordinates of the chunk are the chunk's
        let side = detail::picture_pixels(detail::water_level(CHUNK_PIXELS));
        assert_eq!(f64::from(side), f64::from(PICTURE_PIXELS) / 2.0);
        assert_eq!(
            f64::from(detail::gutter_pixels(256)) / f64::from(side),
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
        let levels = cover_levels(water, piece, CHUNK_PIXELS).unwrap();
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
