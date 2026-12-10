//! resvg, the only place that touches it: an SVG text becomes a parsed tree, a
//! tree becomes a picture.

use std::sync::LazyLock;

use resvg::{tiny_skia, usvg};

use crate::image::Image;

/// The system's fonts, read once: it took 2.6 s on this machine, and the height
/// numbers on the pieces and the palette's labels are text, so every thread that
/// parses a drawing shares the one database. A thread that needs it before it is
/// read waits for the thread that is reading it.
static FONTS: LazyLock<usvg::FontdbResolver> = LazyLock::new(usvg::FontdbResolver::system);

/// Reads the system's fonts now, so that the first drawing does not pay for it
/// while it could be laying the map out: the resolver reads them when text first
/// needs a font, and a drawing of one letter is how to make it need one. Returns
/// how long that took (little, if another thread had done it already).
pub fn load_fonts() -> std::time::Duration {
    let started = std::time::Instant::now();
    let _ = parse(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"1\" height=\"1\"><text font-family=\"sans-serif\">0</text></svg>",
    );
    started.elapsed()
}

pub type Tree = usvg::Tree;

pub fn parse(svg: &str) -> Result<Tree, String> {
    let options = usvg::Options::default();
    let resolvers = usvg::Resolvers {
        font: &*FONTS,
        ..usvg::Resolvers::default()
    };
    usvg::Tree::from_data(svg.as_bytes(), &options, &resolvers)
        .map_err(|why| format!("the drawing does not read: {why}"))
}

/// The tree's own size in pixels.
pub fn size(tree: &Tree) -> (f64, f64) {
    (
        f64::from(tree.size().width()),
        f64::from(tree.size().height()),
    )
}

/// Draws the tree into a picture of `width` by `height` pixels, laid over
/// `background` if there is one and otherwise transparent. `transform` is
/// `[scale, shift_x, shift_y]`: the tree's pixels are scaled, then shifted.
pub fn draw(
    tree: &Tree,
    transform: [f64; 3],
    width: u32,
    height: u32,
    background: Option<[u8; 3]>,
) -> Result<Image, String> {
    let mut pixmap = tiny_skia::Pixmap::new(width, height)
        .ok_or_else(|| format!("no picture of {width} by {height} pixels"))?;
    if let Some([red, green, blue]) = background {
        pixmap.fill(tiny_skia::Color::from_rgba8(red, green, blue, 255));
    }
    let [scale, shift_x, shift_y] = transform.map(|number| number as f32);
    resvg::render(
        tree,
        tiny_skia::Transform::from_row(scale, 0.0, 0.0, scale, shift_x, shift_y),
        &mut pixmap.as_mut(),
    );
    Ok(Image {
        width,
        height,
        pixels: pixmap.take(),
    })
}

/// An SVG of our own (the palette) as a picture at `scale` times its size.
pub fn draw_svg(svg: &str, scale: f64) -> Result<Image, String> {
    let tree = parse(svg)?;
    let (width, height) = size(&tree);
    draw(
        &tree,
        [scale, 0.0, 0.0],
        (width * scale).ceil() as u32,
        (height * scale).ceil() as u32,
        None,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    const WITH_TEXT: &str = "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"40\" height=\"20\"><text x=\"2\" y=\"15\" font-family=\"sans-serif\" font-size=\"14\">12</text></svg>";

    /// The height numbers of the pieces are text: reading them needs the fonts, which
    /// are read once and shared by every thread that reads a piece.
    #[test]
    #[ignore = "lays a map out with the generator, seconds each: cargo test -p atrium-map -- --ignored"]
    fn text_is_read_and_drawn_with_the_shared_fonts() {
        load_fonts();
        let handles: Vec<_> = (0..3)
            .map(|_| std::thread::spawn(|| draw_svg(WITH_TEXT, 1.0).unwrap()))
            .collect();
        let pictures: Vec<Image> = handles
            .into_iter()
            .map(|handle| handle.join().unwrap())
            .collect();
        assert!(
            pictures[0].pixels.chunks(4).any(|pixel| pixel[3] > 0),
            "the digits have ink"
        );
        assert!(pictures.iter().all(|picture| picture == &pictures[0]));
    }
}
