//! Apple Lossless frames in their uncompressed form: a stereo element whose
//! "not compressed" bit is set, the samples as they are, then the end tag.
//! Every AirPlay receiver decodes ALAC; the Denon AVR-X2800H accepted plain
//! PCM in SETUP and then played only ticks (2026-12-05). Not compressing
//! costs bandwidth (1.4 Mbit/s), not quality, and needs no encoder.
//!
//! From Apple's open-source ALAC decoder's frame layout: element tag (3
//! bits, 1 = a channel pair), instance (4), 12 unused bits, "has size" (1),
//! uncompressed-bytes shift (2), "not compressed" (1), then each frame's
//! left and right as 16-bit samples, then the end tag (3 bits, 7).

/// Bytes in a frame of `frames` stereo 16-bit frames.
pub(crate) fn frame_length(frames: usize) -> usize {
    (23 + frames * 32 + 3).div_ceil(8)
}

/// Append `interleaved` stereo (each clamped to ±1) as one uncompressed
/// frame. The frame count is the stream's own (SETUP's `spf`), so its size
/// is not written.
pub(crate) fn uncompressed_frame(interleaved: &[f32], out: &mut Vec<u8>) {
    let mut bits = BitWriter {
        out,
        pending: 0,
        count: 0,
    };
    bits.put(1, 3); // a channel pair
    bits.put(0, 4);
    bits.put(0, 12);
    bits.put(0, 1); // the size is the stream's
    bits.put(0, 2);
    bits.put(1, 1); // not compressed
    for sample in interleaved {
        let clamped = if sample.is_finite() {
            sample.clamp(-1.0, 1.0)
        } else {
            0.0
        };
        bits.put(u32::from((clamped * 32_767.0).round() as i16 as u16), 16);
    }
    bits.put(7, 3); // the end
    bits.flush();
}

struct BitWriter<'a> {
    out: &'a mut Vec<u8>,
    pending: u32,
    count: u32,
}

impl BitWriter<'_> {
    /// The low `width` bits of `value`, highest first.
    fn put(&mut self, value: u32, width: u32) {
        for bit in (0..width).rev() {
            self.pending = (self.pending << 1) | ((value >> bit) & 1);
            self.count += 1;
            if self.count == 8 {
                self.out.push(self.pending as u8);
                self.pending = 0;
                self.count = 0;
            }
        }
    }

    fn flush(&mut self) {
        if self.count > 0 {
            self.out.push((self.pending << (8 - self.count)) as u8);
            self.pending = 0;
            self.count = 0;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The header's 23 bits, the samples straight after them, the end tag
    /// last; 352 frames make 1412 bytes, as the probe the Denon played sent.
    #[test]
    fn a_frame_is_its_header_samples_and_end() {
        let mut frame = Vec::new();
        uncompressed_frame(&[1.0, -1.0], &mut frame);
        let bits: String = frame.iter().map(|byte| format!("{byte:08b}")).collect();
        let header = "001".to_owned() + "0000" + "000000000000" + "0" + "00" + "1";
        let left = "0111111111111111"; // 32 767
        let right = "1000000000000001"; // −32 767
        assert_eq!(
            bits,
            header + left + right + "111" + "000000",
            "padded to a byte"
        );
        assert_eq!(frame.len(), frame_length(1));

        let mut long = Vec::new();
        uncompressed_frame(&[0.25; 704], &mut long);
        assert_eq!(long.len(), 1412);
        assert_eq!(frame_length(352), 1412);
    }

    #[test]
    fn past_full_scale_is_held_and_nan_is_silence() {
        let mut loud = Vec::new();
        uncompressed_frame(&[4.0, f32::NAN], &mut loud);
        let mut held = Vec::new();
        uncompressed_frame(&[1.0, 0.0], &mut held);
        assert_eq!(loud, held);
    }
}
