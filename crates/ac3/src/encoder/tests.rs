use super::*;

fn tone_frame(layout: Layout, frame: usize) -> Vec<f32> {
    let width = layout.channels();
    (0..FRAME_SAMPLES * width)
        .map(|index| {
            let (sample, channel) = (frame * FRAME_SAMPLES + index / width, index % width);
            let frequency = 220.0 * (channel + 1) as f32;
            0.5 * (std::f32::consts::TAU * frequency * sample as f32 / 48_000.0).sin()
        })
        .collect()
}

/// The decoder's checks on every frame: syncword, the size the bit rate
/// promises, and both CRCs.
#[test]
fn every_frame_is_whole_and_checks() {
    for (layout, bit_rate) in [
        (Layout::STEREO, 192),
        (Layout::FOUR_ONE, 384),
        (Layout::FIVE_ONE, 448),
        (Layout::FIVE_ONE, 224),
    ] {
        let mut encoder = Encoder::new(layout, bit_rate).unwrap();
        for frame in 0..4 {
            let bytes = encoder.encode(&tone_frame(layout, frame));
            assert_eq!(bytes.len(), bit_rate as usize * 4, "{layout:?}");
            assert_eq!(&bytes[..2], &[0x0B, 0x77]);
            let five_eighths = crc::five_eighths_bytes(bytes.len() / 2);
            assert_eq!(crc::crc16(&bytes[2..five_eighths]), 0, "crc1");
            assert_eq!(crc::crc16(&bytes[2..]), 0, "crc2");
        }
    }
}

#[test]
fn only_the_ac3_rates_the_layout_has_room_for() {
    assert!(Encoder::new(Layout::FIVE_ONE, 448).is_ok());
    assert!(Encoder::new(Layout::FIVE_ONE, 640).is_ok());
    assert!(Encoder::new(Layout::STEREO, 96).is_ok());
    assert_eq!(
        Encoder::new(Layout::FIVE_ONE, 450).err(),
        Some(EncoderError::BitRate {
            bit_rate: 450,
            layout: Layout::FIVE_ONE
        })
    );
    assert!(Encoder::new(Layout::FIVE_ONE, 192).is_err());
    assert!(Encoder::new(Layout::STEREO, 64).is_err());
}

/// Noise moves every exponent every block, the most side information a
/// frame can carry; it still fits at the lowest rate each layout allows.
#[test]
fn noise_fits_at_the_lowest_rates() {
    let mut state = 0x2545_f491_4f6c_dd1du64;
    for layout in Layout::ALL {
        let mut encoder = Encoder::new(layout, lowest_bit_rate(layout)).unwrap();
        for _ in 0..3 {
            let noise: Vec<f32> = (0..FRAME_SAMPLES * layout.channels())
                .map(|_| {
                    state ^= state << 13;
                    state ^= state >> 7;
                    state ^= state << 17;
                    (state >> 40) as f32 / (1u64 << 23) as f32 - 1.0
                })
                .collect();
            assert_eq!(encoder.encode(&noise).len(), encoder.frame_bytes());
        }
    }
}

/// Every layout encodes whole, checked frames; a lone centre with
/// surrounds is refused.
#[test]
fn every_layout_encodes() {
    for layout in Layout::ALL {
        let bit_rate = lowest_bit_rate(layout).max(192);
        let mut encoder = Encoder::new(layout, bit_rate).unwrap();
        let bytes = encoder.encode(&tone_frame(layout, 0));
        assert_eq!(bytes.len(), encoder.frame_bytes(), "{layout}");
        assert_eq!(crc::crc16(&bytes[2..]), 0, "{layout}");
    }
    let impossible = Layout::new(crate::Front::Centre, crate::Surround::Pair, false);
    assert_eq!(
        Encoder::new(impossible, 448).err(),
        Some(EncoderError::Layout(impossible))
    );
}

#[test]
fn the_lowest_rates_follow_the_full_band_channels() {
    assert_eq!(lowest_bit_rate(Layout::STEREO), 96);
    assert_eq!(lowest_bit_rate(Layout::FOUR_ONE), 192);
    assert_eq!(lowest_bit_rate(Layout::FIVE_ONE), 224);
    assert_eq!(lowest_bit_rate(Layout::ALL[0]), 48);
}
