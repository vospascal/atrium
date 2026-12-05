//! A Dolby Digital (AC-3) encoder, written from the standard (ATSC A/52:2018),
//! so Atrium can send surround (mono to 5.1) to a receiver or an Apple TV without
//! FFmpeg or any other licence-bound library.
//!
//! An [`Encoder`] takes 1536 frames of 48 kHz audio at a time, interleaved
//! in the [`Layout`]'s order, and gives one syncframe of a fixed size set by
//! the bit rate. Output is 256 samples late: the transform's overlap.
//!
//! ```
//! use atrium_ac3::{Encoder, Layout, FRAME_SAMPLES};
//!
//! let mut encoder = Encoder::new(Layout::FIVE_ONE, 448).unwrap();
//! let silence = vec![0.0f32; FRAME_SAMPLES * Layout::FIVE_ONE.channels()];
//! let frame = encoder.encode(&silence);
//! assert_eq!(frame.len(), encoder.frame_bytes());
//! assert_eq!(&frame[..2], &[0x0B, 0x77]);
//! ```

mod allocation;
mod bits;
mod crc;
mod encoder;
mod exponents;
mod layout;
mod mantissas;
mod rematrix;
mod tables;
mod transform;

pub use encoder::Encoder;
pub use layout::{Front, Layout, Surround, UnknownLayout};

/// The only sample rate encoded (Hz).
pub const SAMPLE_RATE: u32 = 48_000;
/// Frames of audio in one syncframe: six blocks of 256.
pub const FRAME_SAMPLES: usize = 1536;

/// Why an encoder could not be made.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum EncoderError {
    /// Not an AC-3 bit rate, or too low for the layout (kbps).
    BitRate { bit_rate: u32, layout: Layout },
    /// A layout AC-3 has no coding mode for (a lone centre with surrounds).
    Layout(Layout),
}

impl std::fmt::Display for EncoderError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            EncoderError::BitRate { bit_rate, layout } => write!(
                formatter,
                "{bit_rate} kbps is not an AC-3 bit rate this encoder offers for {layout}"
            ),
            EncoderError::Layout(layout) => {
                write!(formatter, "AC-3 has no coding mode for {layout:?}")
            }
        }
    }
}

impl std::error::Error for EncoderError {}
