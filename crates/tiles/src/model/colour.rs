//! Colours: the `#rrggbb` the kinds and the drawing use, as the linear factors
//! a material wants.

/// The linear value of an sRGB channel in `0..=1`: the standard transfer
/// function, a straight piece near black and a power of 2.4 above it.
fn linear_channel(encoded: f64) -> f64 {
    if encoded <= 0.04045 {
        encoded / 12.92
    } else {
        ((encoded + 0.055) / 1.055).powf(2.4)
    }
}

/// The linear red, green and blue of `colour`, a `#rrggbb`. A colour that is
/// not one is black, which no kind or drawing colour is (a test checks them all).
pub(super) fn linear(colour: &str) -> [f64; 3] {
    let channel = |from: usize| {
        colour
            .get(from..from + 2)
            .and_then(|digits| u8::from_str_radix(digits, 16).ok())
            .map_or(0.0, |value| linear_channel(f64::from(value) / 255.0))
    };
    [channel(1), channel(3), channel(5)]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn black_and_white_are_themselves_and_mid_grey_is_a_fifth() {
        assert_eq!(linear("#000000"), [0.0; 3]);
        assert_eq!(linear("#ffffff"), [1.0; 3]);
        // sRGB 0x80 is 0.2158 in linear light.
        for channel in linear("#808080") {
            assert!((channel - 0.2158).abs() < 1e-4, "{channel}");
        }
    }

    #[test]
    fn the_channels_are_read_in_order_and_the_dark_end_is_a_straight_line() {
        let [red, green, blue] = linear("#ff0a00");
        assert_eq!(red, 1.0);
        assert!((green - 10.0 / 255.0 / 12.92).abs() < 1e-12);
        assert_eq!(blue, 0.0);
    }
}
