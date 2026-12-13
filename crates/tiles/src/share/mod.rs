//! The share code: a map as the start it was crafted from (a size and a seed)
//! and the tiles that differ from that start, in a short text a person can
//! read out or paste, and the paths drawn on it. One file for each layer: the bits (`bits`), the
//! numbers, tiles and paths written in them (`tile_code`, `way_code`, `format`), the checksum, the text
//! (`base32`), and the comparing of two maps (`diff`). See "The share code" in
//! `README.md`.

mod base32;
mod bits;
mod checksum;
mod diff;
mod entry;
mod format;
#[cfg(test)]
mod tests;
mod tile_code;
mod way_code;
