//! SHA-256 (FIPS 180-4), for the hash of a render's samples. A few lines
//! and no dependency, as `atrium::offline`'s FNV-1a is; checked against the
//! standard's own test vectors, which is all it needs.

/// The first 32 bits of the fractional parts of the cube roots of the first
/// 64 primes.
const ROUND_CONSTANTS: [u32; 64] = [
    0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4, 0xab1c5ed5,
    0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe, 0x9bdc06a7, 0xc19bf174,
    0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f, 0x4a7484aa, 0x5cb0a9dc, 0x76f988da,
    0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7, 0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967,
    0x27b70a85, 0x2e1b2138, 0x4d2c6dfc, 0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85,
    0xa2bfe8a1, 0xa81a664b, 0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070,
    0x19a4c116, 0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
    0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7, 0xc67178f2,
];

/// The first 32 bits of the fractional parts of the square roots of the
/// first eight primes.
const INITIAL_STATE: [u32; 8] = [
    0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab, 0x5be0cd19,
];

const BLOCK_BYTES: usize = 64;

/// A hash being computed from bytes given in any pieces.
pub(super) struct Sha256 {
    state: [u32; 8],
    /// Bytes taken but not yet a whole block.
    pending: [u8; BLOCK_BYTES],
    pending_length: usize,
    total_bytes: u64,
}

impl Sha256 {
    pub(super) fn new() -> Self {
        Self {
            state: INITIAL_STATE,
            pending: [0; BLOCK_BYTES],
            pending_length: 0,
            total_bytes: 0,
        }
    }

    pub(super) fn update(&mut self, mut bytes: &[u8]) {
        self.total_bytes += bytes.len() as u64;
        if self.pending_length > 0 {
            let taken = (BLOCK_BYTES - self.pending_length).min(bytes.len());
            self.pending[self.pending_length..self.pending_length + taken]
                .copy_from_slice(&bytes[..taken]);
            self.pending_length += taken;
            bytes = &bytes[taken..];
            if self.pending_length < BLOCK_BYTES {
                return;
            }
            let block = self.pending;
            self.compress(&block);
            self.pending_length = 0;
        }
        let mut blocks = bytes.chunks_exact(BLOCK_BYTES);
        for block in &mut blocks {
            self.compress(block.try_into().expect("a whole block"));
        }
        let rest = blocks.remainder();
        self.pending[..rest.len()].copy_from_slice(rest);
        self.pending_length = rest.len();
    }

    /// The hash as 64 lowercase hex digits.
    pub(super) fn finish(mut self) -> String {
        let bit_length = self.total_bytes.wrapping_mul(8);
        // One 1 bit, zeros up to 8 bytes short of a block, then the length.
        let padding_zeros = (BLOCK_BYTES + 55 - self.pending_length) % BLOCK_BYTES;
        let mut padding = vec![0x80];
        padding.resize(1 + padding_zeros, 0);
        padding.extend_from_slice(&bit_length.to_be_bytes());
        self.update(&padding);
        debug_assert_eq!(self.pending_length, 0);
        self.state
            .iter()
            .map(|word| format!("{word:08x}"))
            .collect()
    }

    fn compress(&mut self, block: &[u8; BLOCK_BYTES]) {
        let mut schedule = [0u32; 64];
        for (word, bytes) in schedule.iter_mut().zip(block.chunks_exact(4)) {
            *word = u32::from_be_bytes(bytes.try_into().expect("four bytes"));
        }
        for index in 16..64 {
            let earlier = schedule[index - 15];
            let later = schedule[index - 2];
            let small_sigma_0 = earlier.rotate_right(7) ^ earlier.rotate_right(18) ^ (earlier >> 3);
            let small_sigma_1 = later.rotate_right(17) ^ later.rotate_right(19) ^ (later >> 10);
            schedule[index] = schedule[index - 16]
                .wrapping_add(small_sigma_0)
                .wrapping_add(schedule[index - 7])
                .wrapping_add(small_sigma_1);
        }
        let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut h] = self.state;
        for index in 0..64 {
            let big_sigma_1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let choose = (e & f) ^ (!e & g);
            let first = h
                .wrapping_add(big_sigma_1)
                .wrapping_add(choose)
                .wrapping_add(ROUND_CONSTANTS[index])
                .wrapping_add(schedule[index]);
            let big_sigma_0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let majority = (a & b) ^ (a & c) ^ (b & c);
            let second = big_sigma_0.wrapping_add(majority);
            h = g;
            g = f;
            f = e;
            e = d.wrapping_add(first);
            d = c;
            c = b;
            b = a;
            a = first.wrapping_add(second);
        }
        for (word, added) in self.state.iter_mut().zip([a, b, c, d, e, f, g, h]) {
            *word = word.wrapping_add(added);
        }
    }
}

/// The SHA-256 of `samples` as 32-bit floats, little-endian, one after the
/// other: the bytes of a float WAV's data, whatever the machine's own order.
pub(super) fn hash_samples(samples: &[f32]) -> String {
    const SAMPLES_PER_CHUNK: usize = 16 * 1024;
    let mut hash = Sha256::new();
    let mut chunk = Vec::with_capacity(SAMPLES_PER_CHUNK * 4);
    for samples in samples.chunks(SAMPLES_PER_CHUNK) {
        chunk.clear();
        for sample in samples {
            chunk.extend_from_slice(&sample.to_le_bytes());
        }
        hash.update(&chunk);
    }
    hash.finish()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hex_of(bytes: &[u8]) -> String {
        let mut hash = Sha256::new();
        hash.update(bytes);
        hash.finish()
    }

    /// FIPS 180-4's own examples and the NIST test vectors.
    #[test]
    fn matches_the_published_test_vectors() {
        assert_eq!(
            hex_of(b""),
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
        );
        assert_eq!(
            hex_of(b"abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
        assert_eq!(
            hex_of(b"abcdbcdecdefdefgefghfghighijhijkijkljklmklmnlmnomnopnopq"),
            "248d6a61d20638b8e5c026930c3e6039a33ce45964ff2167f6ecedd419db06c1"
        );
        let million_a = vec![b'a'; 1_000_000];
        assert_eq!(
            hex_of(&million_a),
            "cdc76e5c9914fb9281a1c7e284d73e67f1809a48a497200e046d39ccc7112cd0"
        );
    }

    #[test]
    fn the_pieces_it_is_given_in_do_not_matter() {
        let bytes: Vec<u8> = (0..1000u32).map(|index| (index * 7 % 251) as u8).collect();
        let whole = hex_of(&bytes);
        for piece in [1, 3, 55, 56, 63, 64, 65, 200] {
            let mut hash = Sha256::new();
            for part in bytes.chunks(piece) {
                hash.update(part);
            }
            assert_eq!(hash.finish(), whole, "pieces of {piece} bytes");
        }
    }

    #[test]
    fn samples_are_hashed_as_little_endian_floats() {
        let samples = [0.5f32, -1.25, 0.0];
        let bytes: Vec<u8> = samples
            .iter()
            .flat_map(|sample| sample.to_le_bytes())
            .collect();
        assert_eq!(hash_samples(&samples), hex_of(&bytes));
        assert_ne!(hash_samples(&samples), hash_samples(&[0.5f32, -1.25]));
    }
}
