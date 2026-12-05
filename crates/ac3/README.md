# atrium-ac3

A Dolby Digital (AC-3) encoder written from the standard, ATSC A/52:2018, so
Atrium can send surround (any layout AC-3 carries, mono to 5.1) to a receiver
or an Apple TV. It takes 1536
frames of 48 kHz audio at a time and gives one syncframe; there are no
dependencies.

```rust
let mut encoder = atrium_ac3::Encoder::new(atrium_ac3::Layout::FIVE_ONE, 448)?;
let frame: Vec<u8> = encoder.encode(&samples); // 1536 × 6 interleaved, L R C LFE Ls Rs
```

`cargo run --release -p atrium-ac3 --example encode_wav -- in.wav out.ac3 [layout] [kbps]`
encodes a 48 kHz WAV (1 to 6 channels, the usual layout for its count unless
named) to a file any player can open.

## What it is

The standard's basic encoder (§8.2): long blocks only, no coupling, fixed
bit allocation parameters, dither on, and the SNR offset searched per frame
to fill it. Stereo is rematrixed per band where that saves bits.

A `Layout` is one, two or three fronts (`Front`), none, one or two
surrounds (`Surround`), and an LFE or not: AC-3's seven coding modes, each
with or without the LFE, fourteen in all (`Layout::ALL`). Each has a name
that reads back (`"5.1".parse()`):

| Name | `acmod` | Input order | Lowest rate (kbps) |
|------|---------|-------------|--------------------|
| 1.0, 1.1 | 1/0 | C (LFE) | 48 |
| 2.0, 2.1 | 2/0 | L R (LFE) | 96 |
| 3.0, 3.1 | 3/0 | L R C (LFE) | 128 |
| 2/1, 2/1.1 | 2/1 | L R (LFE) S | 128 |
| 3/1, 3/1.1 | 3/1 | L R C (LFE) S | 192 |
| 4.0, 4.1 | 2/2 | L R (LFE) Ls Rs | 192 |
| 5.0, 5.1 | 3/2 | L R C (LFE) Ls Rs | 224 |

Rates go up to 640. Input order is WAV's and the engine's; the encoder
reorders to AC-3's own (L C R, the surrounds, then LFE). The LFE carries 7
bins, up to 656 Hz.

## How it is checked

- Each module against the standard: tables spot-checked against the
  printed ones, the transform run back through the decoder's own inverse
  (§7.9.4, step by step) to within 1e-4, coded exponents through the
  decoder's ungrouping, CRCs zero at the 5/8 point and the end.
- `tests/apple_decoder.rs`: Apple's decoder (`afconvert`, macOS) decodes
  what we encode; a tone in each channel comes out in that channel, within
  1 % of its level, more than 60 dB above everything else, with no other
  tone in it.
- Against FFmpeg's AC-3 encoder, decoded by the same Apple decoder
  (2026-12-05; FFmpeg only as a yardstick, nothing of it is used):

  | Signal                              | Rate | Ours    | FFmpeg  |
  |-------------------------------------|------|---------|---------|
  | 5.1, 60 random tones per channel    | 448  | 14.1 dB | 15.1 dB |
  | Calm clip, stereo (right channel)   | 192  | 46.3 dB | 47.4 dB |
  | Bird recording, mono in both sides  | 192  | 37.1 dB | 36.0 dB |

  Waveform SNR: a coder aiming at what is heard is not trying to maximise
  it, but a gap of more than a dB or two means bits are being wasted.
- About 11× faster than real time for 5.1 on one core (M-series, release).

## Decisions that look wrong and are right

- **Written from the standard instead of using FFmpeg.** FFmpeg's encoder
  is LGPL, and Atrium takes no GPL-family code. The AC-3 patents have
  expired; A/52 is free from ATSC. `generate_tables.py` reads the tables out
  of the standard's text, so no table was typed by hand.
- **The transform is a 256 × 512 matrix, not an FFT.** It is the standard's
  definition with the window folded in, and the test checks it against the
  decoder's inverse. It costs about 9 % of a core at 5.1; an FFT is a
  speed-up to make only if that ever matters.
- **The window is computed, not read from Table 7.33.** The table prints
  five places; the window is the Kaiser–Bessel-derived window with α = 5,
  computed in full and tested against the table.
- **`calc_lowcomp` does not do what the standard prints.** §7.2.2.4 has a
  stray `;` after `if ((b0 + 256) == b1)`, which would make `a = 384`
  unconditional; the `else` that follows shows it is a misprint. Every
  decoder follows the intent.
- **crc1 is solved for, not computed.** The decoder checks that the
  register is zero after the first 5/8 of the frame *including crc1*; so
  crc1 is the CRC of the rest multiplied by x^−(bits + 16) modulo the
  generator (x^−1 exists because the generator has an x^0 term).
- **Exponents are only ever lowered.** A shared exponent (over blocks, or
  over the 2 or 4 bins of D25/D45) takes the smallest of those it stands
  for, and steps of more than ±2 are fixed by lowering. A lower exponent
  leaves a mantissa with leading zeros; a higher one would overflow it.
- **Rematrixing is decided once per frame.** Exponents can be shared
  across blocks only if those blocks carry the same kind of signal (L or
  L+R). Without rematrixing the bird recording came out at 25.8 dB against
  FFmpeg's 36.0, the same in every band, with every frame full: the bits
  went to coding the same signal twice. With it, 37.1 dB.
- **"2/1" and "3/1", not "3.0" and "4.0", for one surround.** The usual
  names are taken by L C R and by two fronts with two surrounds; Dolby's
  front/surround form is the one name that cannot be misread.
- **Apple's decoder checks eight layouts discretely, FFmpeg the rest.**
  Apple gives 1.0, 2.0, 2.1, 3.0, 4.0, 3/1, 5.0 and 5.1 out channel for
  channel; the others (1.1, 3.1, 2/1, 2/1.1, 4.1, 3/1.1) it downmixes as it
  chooses. FFmpeg, used as a yardstick only, decodes those channel for
  channel (checked by hand, 2026-12-05).
- **4.1 is checked through Apple's downmix.** Apple's decoder will not give
  2/2 out discretely, whatever output layout is asked for: it writes a Pro
  Logic stereo downmix into outputs 0 and 2. The test checks the downmix's
  ratios (each surround at 0.707 of a front), which shows every channel was
  decoded at its own level. A receiver decodes 2/2 as four speakers.

## Known gaps

- **HEOS decodes it to stereo.** Sent to the Denon over HEOS (its own
  network input) a 5.1 stream plays as "Multi Ch Stereo"; only HDMI (the
  Apple TV) passes the channels on. The stream crate sends it that way.
- **No block switching.** A sharp transient spreads its quantization noise
  over 512 samples (about 11 ms) as pre-echo. The standard's detector
  (§8.2.2) and the short transform are what it would take.
- **No coupling.** It matters below about 384 kbps for 5.1; the rates
  Atrium sends are above that.
- **The last-3/8 constraint is not checked** (§5.5: block 5's mantissas,
  the auxiliary data and the CRC fit in the last 3/8). A quiet frame pads
  with auxiliary bits there; decoders reading frames whole do not mind.
- **Dense spectra run about 1 dB behind FFmpeg** (the 60-tone signal
  above), most likely its finer exponent strategy choice.
- **The LFE is cut, not filtered,** at 7 bins: LFE input above 656 Hz is
  dropped at the transform. The engine's LFE is already low-passed (LR4 at
  120 Hz, `src/pipeline/stages/lfe_crossover.rs`), so nothing is there.

## Layout

A small crate with one job, so it opts out of the `api.rs`/`state.rs`
layout: `lib.rs` is the facade (`Encoder`, `Layout`, `EncoderError`),
`layout` holds the fourteen layouts, and every step of the standard is a
private module of its own: `transform`,
`exponents`, `allocation`, `mantissas`, `rematrix`, `crc`, `bits`,
`tables`, and `encoder`, which puts a frame together.
