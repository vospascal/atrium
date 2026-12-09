//! The two rectangles everything else is measured in: the ground in metres
//! (east and north, the frame of the generator's drawing) and the screen in
//! physical pixels (left and down, the frame of the window).

/// A rectangle of the ground, in metres.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MetreRect {
    pub west: f64,
    pub south: f64,
    pub east: f64,
    pub north: f64,
}

impl MetreRect {
    pub fn width(&self) -> f64 {
        self.east - self.west
    }

    pub fn height(&self) -> f64 {
        self.north - self.south
    }

    pub fn centre(&self) -> (f64, f64) {
        (
            (self.west + self.east) / 2.0,
            (self.south + self.north) / 2.0,
        )
    }
}

/// A rectangle of the screen, in physical pixels from the window's top left.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PixelRect {
    pub left: f64,
    pub top: f64,
    pub width: f64,
    pub height: f64,
}

impl PixelRect {
    pub fn centre(&self) -> (f64, f64) {
        (self.left + self.width / 2.0, self.top + self.height / 2.0)
    }
}
