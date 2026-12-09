//! Where the generator's drawing lies on the ground. Its `viewBox` is in metres
//! with north down the page, so a point `east`, `north` is at `(east, -north)`
//! in the drawing's units, and the drawing is `width` by `height` pixels at some
//! number of pixels to the metre.

use crate::geometry::MetreRect;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PageFrame {
    view_box_left: f64,
    view_box_top: f64,
    view_box_width: f64,
    view_box_height: f64,
    /// The drawing's own width in pixels.
    width_pixels: f64,
}

impl PageFrame {
    /// Reads the first tag of the SVG: `viewBox="left top width height"` and `width`, `height`.
    pub fn from_svg(svg: &str) -> Result<PageFrame, String> {
        let tag_end = svg.find('>').ok_or("the drawing has no first tag")?;
        let tag = &svg[..tag_end];
        let numbers: Vec<f64> = attribute(tag, "viewBox")?
            .split_whitespace()
            .map(|number| {
                number
                    .parse::<f64>()
                    .map_err(|why| format!("viewBox: {why}"))
            })
            .collect::<Result<_, _>>()?;
        let [left, top, width, height] = numbers[..] else {
            return Err("the viewBox does not hold four numbers".into());
        };
        let pixels = |name: &str| -> Result<f64, String> {
            attribute(tag, name)?
                .parse::<f64>()
                .map_err(|why| format!("{name}: {why}"))
        };
        Ok(PageFrame {
            view_box_left: left,
            view_box_top: top,
            view_box_width: width,
            view_box_height: height,
            width_pixels: pixels("width")?,
        })
    }

    /// The ground the drawing covers.
    pub fn metres(&self) -> MetreRect {
        MetreRect {
            west: self.view_box_left,
            south: -(self.view_box_top + self.view_box_height),
            east: self.view_box_left + self.view_box_width,
            north: -self.view_box_top,
        }
    }

    /// How many of the drawing's pixels are a metre.
    pub fn pixels_per_metre(&self) -> f64 {
        self.width_pixels / self.view_box_width
    }

    /// The transform that draws the ground in `region` (metres) into a picture
    /// whose pixels are `target_pixels_per_metre` to the metre, the picture's
    /// top left at the region's north west corner. It maps the drawing's own
    /// pixels to the picture's: scale, then shift, as `[scale, shift_x, shift_y]`.
    pub fn region_transform(&self, region: MetreRect, target_pixels_per_metre: f64) -> [f64; 3] {
        let shift_x = -(region.west - self.view_box_left) * target_pixels_per_metre;
        let shift_y = (region.north + self.view_box_top) * target_pixels_per_metre;
        [
            target_pixels_per_metre / self.pixels_per_metre(),
            shift_x,
            shift_y,
        ]
    }
}

fn attribute<'tag>(tag: &'tag str, name: &str) -> Result<&'tag str, String> {
    let marker = format!(" {name}=\"");
    let start = tag
        .find(&marker)
        .ok_or_else(|| format!("the first tag has no {name}"))?
        + marker.len();
    let length = tag[start..]
        .find('"')
        .ok_or_else(|| format!("{name} is not closed"))?;
    Ok(&tag[start..start + length])
}

#[cfg(test)]
mod tests {
    use super::*;

    const FIRST_LINE: &str = "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"-68.72 -23.00 663.52 428.43\" width=\"3981.12\" height=\"2570.58\">\n<defs>";

    #[test]
    fn the_first_tag_gives_the_ground_the_drawing_covers() {
        let frame = PageFrame::from_svg(FIRST_LINE).unwrap();
        let ground = frame.metres();
        assert_eq!((ground.west, ground.east), (-68.72, -68.72 + 663.52));
        assert_eq!((ground.north, ground.south), (23.0, -(-23.0 + 428.43)));
        assert!((frame.pixels_per_metre() - 6.0).abs() < 1e-9);
    }

    #[test]
    fn a_tag_without_a_view_box_is_an_error_that_says_so() {
        let error = PageFrame::from_svg("<svg width=\"1\" height=\"1\">").unwrap_err();
        assert!(error.contains("viewBox"), "{error}");
    }

    /// The point the picture's corner shows is the corner of the region, and
    /// a metre further east and south is `target` pixels further right and down.
    #[test]
    fn a_region_transform_puts_the_regions_north_west_corner_at_the_pictures_corner() {
        let frame = PageFrame::from_svg(FIRST_LINE).unwrap();
        let region = MetreRect {
            west: 100.0,
            south: 20.0,
            east: 160.0,
            north: 60.0,
        };
        let target = 24.0;
        let [scale, shift_x, shift_y] = frame.region_transform(region, target);
        let to_picture = |east: f64, north: f64| {
            // the drawing's own pixels of the ground point, then the transform
            let drawing_x = (east - (-68.72)) * frame.pixels_per_metre();
            let drawing_y = (-north - (-23.0)) * frame.pixels_per_metre();
            (drawing_x * scale + shift_x, drawing_y * scale + shift_y)
        };
        let corner = to_picture(100.0, 60.0);
        assert!(corner.0.abs() < 1e-9 && corner.1.abs() < 1e-9, "{corner:?}");
        let far = to_picture(160.0, 20.0);
        assert!((far.0 - 60.0 * target).abs() < 1e-9 && (far.1 - 40.0 * target).abs() < 1e-9);
    }
}
