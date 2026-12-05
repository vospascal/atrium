//! One syncframe at a time (A/52 §5): transform each channel's six blocks,
//! choose and code exponents, find the largest SNR offset whose mantissas
//! still fit the frame, quantize, pack, and seal with the two CRCs.
//!
//! The choices are the standard's basic encoder (§8.2): long blocks only,
//! no coupling, fixed bit allocation parameters, dither on; stereo is
//! rematrixed per band where that saves bits.

use crate::allocation::{self, Masking};
use crate::bits::BitWriter;
use crate::exponents::{self, Coded, Strategy, BLOCKS};
use crate::mantissas;
use crate::transform::{Transform, BLOCK_SAMPLES};
use crate::{crc, rematrix, EncoderError, Layout, FRAME_SAMPLES};

/// The AC-3 bit rates (kbps, Table 5.18); `frmsizecod` is twice the index.
const BIT_RATES: [u32; 19] = [
    32, 40, 48, 56, 64, 80, 96, 112, 128, 160, 192, 224, 256, 320, 384, 448, 512, 576, 640,
];
/// Bins the LFE carries: up to 656 Hz.
const LFE_END: usize = 7;
/// Bits after the last block: `auxdatae`, `crcrsv`, `crc2`.
const TAIL_BITS: usize = 18;
/// The largest SNR offset value: coarse 63, fine 15.
const MAX_SNR: u32 = 1023;

/// Below this rate a frame of new exponents in every block could leave
/// no room for mantissas: 48 kbps a full-band channel, at the AC-3 rate at
/// or under it (5.1 holds at 224).
fn lowest_bit_rate(layout: Layout) -> u32 {
    let full_band = (layout.channels() - usize::from(layout.lfe)) as u32;
    BIT_RATES
        .iter()
        .rev()
        .copied()
        .find(|&rate| rate <= 48 * full_band)
        .unwrap_or(BIT_RATES[0])
}

/// `chbwcod` for the bits each full-band channel gets: the channel ends at
/// bin 37 + 3 · (code + 12), bins of 93.75 Hz.
fn bandwidth_code(kbps_per_channel: u32) -> u32 {
    match kbps_per_channel {
        80.. => 46, // 19.8 kHz
        64.. => 39, // 17.8 kHz
        _ => 29,    // 15.0 kHz
    }
}

/// One coded channel's frame.
struct Channel {
    end: usize,
    coefficients: [[f32; BLOCK_SAMPLES]; BLOCKS],
    strategies: [Strategy; BLOCKS],
    /// The exponents sent, in the blocks that send them.
    sent: [Option<Coded>; BLOCKS],
    /// The decoder's exponents in every block.
    exponents: [[u8; BLOCK_SAMPLES]; BLOCKS],
    masking: [Option<Masking>; BLOCKS],
}

impl Channel {
    fn new(coefficients: [[f32; BLOCK_SAMPLES]; BLOCKS], end: usize, lfe: bool) -> Self {
        let mut raw = [[24u8; BLOCK_SAMPLES]; BLOCKS];
        for (block, raw) in raw.iter_mut().enumerate() {
            for bin in 0..end {
                raw[bin] = exponents::exponent_of(coefficients[block][bin]);
            }
        }
        let strategies = exponents::plan(&raw, end, lfe);
        let mut sent: [Option<Coded>; BLOCKS] = Default::default();
        let mut decoded = [[0u8; BLOCK_SAMPLES]; BLOCKS];
        let mut masking: [Option<Masking>; BLOCKS] = Default::default();
        for start in 0..BLOCKS {
            if strategies[start] == Strategy::Reuse {
                continue;
            }
            let length = strategies[start + 1..]
                .iter()
                .take_while(|&&strategy| strategy == Strategy::Reuse)
                .count()
                + 1;
            let coded = exponents::code(&raw[start..start + length], end, strategies[start]);
            for exponents in &mut decoded[start..start + length] {
                *exponents = coded.exponents;
            }
            masking[start] = Some(Masking::new(&coded.exponents, end));
            sent[start] = Some(coded);
        }
        Self {
            end,
            coefficients,
            strategies,
            sent,
            exponents: decoded,
            masking,
        }
    }

    /// Each block's baps at SNR `value` (coarse · 16 + fine; 0 is no bits):
    /// worked out where exponents are sent, kept where they are reused.
    fn allocate(&self, value: u32) -> [[u8; BLOCK_SAMPLES]; BLOCKS] {
        let offset = (value != 0).then(|| allocation::snr_offset(value >> 4, value & 15));
        let mut baps = [[0u8; BLOCK_SAMPLES]; BLOCKS];
        for block in 0..BLOCKS {
            match &self.masking[block] {
                Some(masking) => masking.allocate(offset, &mut baps[block]),
                None => baps[block] = baps[block - 1],
            }
        }
        baps
    }
}

/// An AC-3 encoder for one layout and bit rate, keeping each channel's
/// last block for the next frame's overlap.
pub struct Encoder {
    layout: Layout,
    coding_mode: u32,
    full_band: Vec<usize>,
    lfe: Option<usize>,
    frame_size_code: u32,
    frame_words: usize,
    bandwidth_code: u32,
    end: usize,
    transform: Transform,
    previous: Vec<[f32; BLOCK_SAMPLES]>,
}

impl Encoder {
    /// An encoder for `layout` at `bit_rate` kbps, at the AC-3 rates up to
    /// 640 from 48 a full-band channel (96 for stereo, 192 for 4.1, 224
    /// for 5.1).
    pub fn new(layout: Layout, bit_rate: u32) -> Result<Self, EncoderError> {
        if !layout.is_coded() {
            return Err(EncoderError::Layout(layout));
        }
        let index = BIT_RATES
            .iter()
            .position(|&rate| rate == bit_rate)
            .filter(|_| bit_rate >= lowest_bit_rate(layout))
            .ok_or(EncoderError::BitRate { bit_rate, layout })?;
        let (coding_mode, full_band, lfe) = layout.arrangement();
        let bandwidth_code = bandwidth_code(bit_rate / full_band.len() as u32);
        let channels = full_band.len() + usize::from(lfe.is_some());
        Ok(Self {
            layout,
            coding_mode,
            full_band,
            lfe,
            frame_size_code: 2 * index as u32,
            // 1536 samples at 48 kHz last 32 ms: kbps · 32 bits, in words.
            frame_words: bit_rate as usize * 2,
            bandwidth_code,
            end: 37 + 3 * (bandwidth_code as usize + 12),
            transform: Transform::new(),
            previous: vec![[0.0; BLOCK_SAMPLES]; channels],
        })
    }

    /// The layout this encoder takes.
    pub fn layout(&self) -> Layout {
        self.layout
    }

    /// Bytes in every syncframe.
    pub fn frame_bytes(&self) -> usize {
        self.frame_words * 2
    }

    /// One syncframe from [`FRAME_SAMPLES`](crate::FRAME_SAMPLES) frames
    /// interleaved in the layout's order, samples in −1..1.
    ///
    /// # Panics
    ///
    /// If `samples` is not exactly 1536 frames of the layout's channels.
    pub fn encode(&mut self, samples: &[f32]) -> Vec<u8> {
        let width = self.layout.channels();
        assert_eq!(
            samples.len(),
            FRAME_SAMPLES * width,
            "one frame of {}",
            self.layout
        );
        let inputs: Vec<usize> = self.full_band.iter().copied().chain(self.lfe).collect();
        let mut coefficients: Vec<[[f32; BLOCK_SAMPLES]; BLOCKS]> = inputs
            .iter()
            .enumerate()
            .map(|(index, &input)| {
                let mut coefficients = [[0.0f32; BLOCK_SAMPLES]; BLOCKS];
                for (block, coefficients) in coefficients.iter_mut().enumerate() {
                    let mut window = [0.0f32; 2 * BLOCK_SAMPLES];
                    window[..BLOCK_SAMPLES].copy_from_slice(&self.previous[index]);
                    for (offset, sample) in window[BLOCK_SAMPLES..].iter_mut().enumerate() {
                        *sample = samples[(block * BLOCK_SAMPLES + offset) * width + input];
                    }
                    self.previous[index].copy_from_slice(&window[BLOCK_SAMPLES..]);
                    self.transform.forward(&window, coefficients);
                }
                coefficients
            })
            .collect();
        let rematrix = if self.coding_mode == 2 {
            let (left, right) = coefficients.split_at_mut(1);
            rematrix::apply(&mut left[0], &mut right[0], self.end)
        } else {
            [false; rematrix::BANDS]
        };
        let channels: Vec<Channel> = coefficients
            .into_iter()
            .enumerate()
            .map(|(index, coefficients)| {
                let lfe = index >= self.full_band.len();
                Channel::new(coefficients, if lfe { LFE_END } else { self.end }, lfe)
            })
            .collect();

        // Header and side information do not depend on the SNR offset's value.
        let mut writer = BitWriter::default();
        self.write_header(&mut writer);
        let header_bits = writer.len();
        let mut side_bits = [0usize; BLOCKS];
        for (block, bits) in side_bits.iter_mut().enumerate() {
            let before = writer.len();
            self.write_side_information(&mut writer, &channels, block, 0, rematrix);
            *bits = writer.len() - before;
        }
        let frame_bits = self.frame_words * 16;
        let five_eighths_bits = crc::five_eighths_bytes(self.frame_words) * 8;
        let fits =
            |value: u32| {
                let baps: Vec<_> = channels
                    .iter()
                    .map(|channel| channel.allocate(value))
                    .collect();
                let mantissa_bits: Vec<usize> =
                    (0..BLOCKS)
                        .map(|block| {
                            mantissas::block_bits(channels.iter().zip(&baps).flat_map(
                                |(channel, baps)| baps[block][..channel.end].iter().copied(),
                            ))
                        })
                        .collect();
                let block_bits = |block: usize| side_bits[block] + mantissa_bits[block];
                header_bits + (0..BLOCKS).map(block_bits).sum::<usize>() + TAIL_BITS <= frame_bits
                    && header_bits + block_bits(0) + block_bits(1) <= five_eighths_bits
            };
        assert!(fits(0), "the side information alone overfills the frame");
        let (mut fitting, mut over) = (0, MAX_SNR + 1);
        while over - fitting > 1 {
            let middle = (fitting + over) / 2;
            if fits(middle) {
                fitting = middle;
            } else {
                over = middle;
            }
        }

        let mut writer = BitWriter::with_capacity(self.frame_bytes());
        self.write_header(&mut writer);
        let baps: Vec<_> = channels
            .iter()
            .map(|channel| channel.allocate(fitting))
            .collect();
        let mut codes = Vec::with_capacity(BLOCK_SAMPLES * channels.len());
        for block in 0..BLOCKS {
            self.write_side_information(&mut writer, &channels, block, fitting, rematrix);
            codes.clear();
            for (channel, baps) in channels.iter().zip(&baps) {
                let bins = baps[block]
                    .iter()
                    .zip(&channel.exponents[block])
                    .zip(&channel.coefficients[block])
                    .take(channel.end);
                for ((&bap, &exponent), &coefficient) in bins {
                    if bap != 0 {
                        let mantissa = coefficient * (1u32 << exponent) as f32;
                        codes.push((bap, mantissas::quantize(mantissa, bap)));
                    }
                }
            }
            mantissas::write_block(&codes, &mut writer);
        }
        writer.pad_to(frame_bits - TAIL_BITS);
        // auxdatae, crcrsv, then crc2's place.
        writer.write(0, 2);
        writer.write(0, 16);
        let mut frame = writer.into_bytes();
        crc::seal(&mut frame);
        frame
    }

    /// syncinfo and bsi (§5.3.1–5.3.2).
    fn write_header(&self, writer: &mut BitWriter) {
        writer.write(0x0B77, 16);
        writer.write(0, 16); // crc1, filled in when sealed
        writer.write(0, 2); // fscod: 48 kHz
        writer.write(self.frame_size_code, 6);
        writer.write(8, 5); // bsid
        writer.write(0, 3); // bsmod: complete main service
        writer.write(self.coding_mode, 3);
        if self.coding_mode & 1 != 0 && self.coding_mode != 1 {
            writer.write(0, 2); // cmixlev: centre at −3 dB in a downmix
        }
        if self.coding_mode & 4 != 0 {
            writer.write(0, 2); // surmixlev: surrounds at −3 dB in a downmix
        }
        if self.coding_mode == 2 {
            writer.write(0, 2); // dsurmod: not indicated
        }
        writer.flag(self.lfe.is_some());
        writer.write(31, 5); // dialnorm: −31 dB, so no level change
        writer.flag(false); // compre
        writer.flag(false); // langcode
        writer.flag(false); // audprodie
        writer.flag(false); // copyrightb
        writer.flag(true); // origbs
        writer.flag(false); // timecod1e
        writer.flag(false); // timecod2e
        writer.flag(false); // addbsie
    }

    /// One audblk up to its mantissas (§5.3.3), at SNR `value`.
    fn write_side_information(
        &self,
        writer: &mut BitWriter,
        channels: &[Channel],
        block: usize,
        value: u32,
        rematrix: [bool; rematrix::BANDS],
    ) {
        let first = block == 0;
        let (full_band, lfe) = channels.split_at(self.full_band.len());
        for _ in full_band {
            writer.flag(false); // blksw: long blocks
        }
        for _ in full_band {
            writer.flag(true); // dithflag
        }
        writer.flag(false); // dynrnge
        writer.flag(first); // cplstre: said once, in block 0 …
        if first {
            writer.flag(false); // … cplinu: no coupling
        }
        if self.coding_mode == 2 {
            writer.flag(first); // rematstr: said once, for the frame
            if first {
                for flag in rematrix {
                    writer.flag(flag);
                }
            }
        }
        for channel in full_band {
            writer.write(channel.strategies[block].code(), 2);
        }
        for channel in lfe {
            writer.write(channel.strategies[block].code(), 1);
        }
        for channel in full_band {
            if channel.strategies[block] != Strategy::Reuse {
                writer.write(self.bandwidth_code, 6);
            }
        }
        for channel in full_band {
            if let Some(coded) = &channel.sent[block] {
                writer.write(u32::from(coded.first), 4);
                for &group in &coded.groups {
                    writer.write(u32::from(group), 7);
                }
                writer.write(0, 2); // gainrng
            }
        }
        for channel in lfe {
            if let Some(coded) = &channel.sent[block] {
                writer.write(u32::from(coded.first), 4);
                for &group in &coded.groups {
                    writer.write(u32::from(group), 7);
                }
            }
        }
        writer.flag(first); // baie
        if first {
            writer.write(allocation::SLOW_DECAY_CODE, 2);
            writer.write(allocation::FAST_DECAY_CODE, 2);
            writer.write(allocation::SLOW_GAIN_CODE, 2);
            writer.write(allocation::DB_PER_BIT_CODE, 2);
            writer.write(allocation::FLOOR_CODE, 3);
        }
        writer.flag(first); // snroffste
        if first {
            writer.write(value >> 4, 6);
            for _ in channels {
                writer.write(value & 15, 4);
                writer.write(allocation::FAST_GAIN_CODE, 3);
            }
        }
        writer.flag(false); // deltbaie
        writer.flag(false); // skiple
    }
}

#[cfg(test)]
mod tests;
