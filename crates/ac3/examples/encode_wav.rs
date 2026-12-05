//! Encode a 48 kHz WAV file (16-bit or 32-bit float, in WAV order) to a
//! raw AC-3 file, to check by ear or with another decoder. The layout is
//! the usual one for the file's channel count (1.0, 2.0, 3.0, 4.0, 4.1,
//! 5.1) unless named:
//!
//! ```sh
//! cargo run --release -p atrium-ac3 --example encode_wav -- in.wav out.ac3 [layout] [kbps]
//! ```

use atrium_ac3::{Encoder, Layout, FRAME_SAMPLES};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let [input, output, rest @ ..] = &arguments[..] else {
        return Err("usage: encode_wav in.wav out.ac3 [layout] [kbps]".into());
    };
    let bytes = std::fs::read(input)?;
    let (mut channels, mut format, mut bits, mut rate, mut data) = (0, 0, 0, 0, &[][..]);
    let mut at = 12;
    while at + 8 <= bytes.len() {
        let length = u32::from_le_bytes(bytes[at + 4..at + 8].try_into()?) as usize;
        let body = &bytes[at + 8..(at + 8 + length).min(bytes.len())];
        match &bytes[at..at + 4] {
            b"fmt " => {
                format = u16::from_le_bytes([body[0], body[1]]);
                channels = usize::from(u16::from_le_bytes([body[2], body[3]]));
                rate = u32::from_le_bytes(body[4..8].try_into()?);
                bits = u16::from_le_bytes([body[14], body[15]]);
                if format == 0xFFFE {
                    format = u16::from_le_bytes([body[24], body[25]]);
                }
            }
            b"data" => data = body,
            _ => {}
        }
        at += 8 + length + length % 2;
    }
    if rate != 48_000 {
        return Err(format!("{rate} Hz: only 48 kHz is encoded").into());
    }
    let samples: Vec<f32> = match (format, bits) {
        (1, 16) => data
            .chunks_exact(2)
            .map(|pair| f32::from(i16::from_le_bytes([pair[0], pair[1]])) / 32768.0)
            .collect(),
        (3, 32) => data
            .chunks_exact(4)
            .map(|four| f32::from_le_bytes(four.try_into().unwrap()))
            .collect(),
        _ => {
            return Err(format!("format {format} at {bits} bits: 16-bit or float WAV only").into())
        }
    };
    let (named, rest) = match rest.first().map(|text| text.parse::<Layout>()) {
        Some(Ok(layout)) => (Some(layout), &rest[1..]),
        _ => (None, rest),
    };
    let usual = match channels {
        1 => "1.0",
        2 => "2.0",
        3 => "3.0",
        4 => "4.0",
        5 => "4.1",
        6 => "5.1",
        _ => return Err(format!("{channels} channels: AC-3 carries 1 to 6").into()),
    };
    let layout = named.unwrap_or(usual.parse()?);
    if layout.channels() != channels {
        return Err(format!(
            "{layout} has {} channels; the file has {channels}",
            layout.channels()
        )
        .into());
    }
    // 80 kbps a channel, at an AC-3 rate, 640 at most.
    let default_rate = [96, 192, 256, 320, 384, 448][channels - 1];
    let bit_rate = rest
        .first()
        .map(|rate| rate.parse())
        .transpose()?
        .unwrap_or(default_rate);
    let mut encoder = Encoder::new(layout, bit_rate)?;
    let mut encoded = Vec::new();
    for frame in samples.chunks(FRAME_SAMPLES * channels) {
        let mut frame = frame.to_vec();
        frame.resize(FRAME_SAMPLES * channels, 0.0);
        encoded.extend(encoder.encode(&frame));
    }
    std::fs::write(output, encoded)?;
    println!("{output}: {layout:?} at {bit_rate} kbps");
    Ok(())
}
