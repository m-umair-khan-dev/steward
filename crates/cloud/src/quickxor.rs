// SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! OneDrive's quickXorHash: the checksum OneDrive reports for every file on
//! every account type, so a transfer can be checked without downloading it
//! again. A 160-bit XOR of the bytes, each shifted 11 bits further than the
//! last, with the length XORed into the last 8 bytes; base64 encoded.
//! Follows Microsoft's published reference implementation.

use base64::Engine;
use base64::engine::general_purpose::STANDARD;

const WIDTH: usize = 160;
const SHIFT: usize = 11;
const BITS_IN_LAST_CELL: usize = 32;
const CELLS: usize = (WIDTH - 1) / 64 + 1;

/// Fed in pieces with [`QuickXor::update`], read with [`QuickXor::finish`].
#[derive(Debug, Clone, Default)]
pub struct QuickXor {
    data: [u64; CELLS],
    length: u64,
    shift_so_far: usize,
}

impl QuickXor {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn update(&mut self, bytes: &[u8]) {
        let mut index = self.shift_so_far / 64;
        let mut offset = self.shift_so_far % 64;
        let iterations = bytes.len().min(WIDTH);
        for i in 0..iterations {
            let last = index == CELLS - 1;
            let bits_in_cell = if last { BITS_IN_LAST_CELL } else { 64 };
            if offset <= bits_in_cell - 8 {
                for byte in bytes.iter().skip(i).step_by(WIDTH) {
                    self.data[index] ^= u64::from(*byte) << offset;
                }
            } else {
                let next = if last { 0 } else { index + 1 };
                let low = bits_in_cell - offset;
                let mut xored = 0u8;
                for byte in bytes.iter().skip(i).step_by(WIDTH) {
                    xored ^= byte;
                }
                self.data[index] ^= u64::from(xored) << offset;
                self.data[next] ^= u64::from(xored) >> low;
            }
            offset += SHIFT;
            while offset >= bits_in_cell {
                index = if last { 0 } else { index + 1 };
                offset -= bits_in_cell;
            }
        }
        self.shift_so_far = (self.shift_so_far + SHIFT * (bytes.len() % WIDTH)) % WIDTH;
        self.length += bytes.len() as u64;
    }

    /// The 20-byte hash.
    pub fn finish_bytes(&self) -> [u8; 20] {
        let mut out = [0u8; 20];
        for (i, cell) in self.data.iter().enumerate().take(CELLS - 1) {
            out[i * 8..i * 8 + 8].copy_from_slice(&cell.to_le_bytes());
        }
        let tail = 20 - (CELLS - 1) * 8;
        out[(CELLS - 1) * 8..].copy_from_slice(&self.data[CELLS - 1].to_le_bytes()[..tail]);
        for (i, byte) in self.length.to_le_bytes().iter().enumerate() {
            out[WIDTH / 8 - 8 + i] ^= byte;
        }
        out
    }

    /// The hash as OneDrive reports it (base64).
    pub fn finish(&self) -> String {
        STANDARD.encode(self.finish_bytes())
    }
}

/// The hash of a whole buffer.
pub fn hash(bytes: &[u8]) -> String {
    let mut h = QuickXor::new();
    h.update(bytes);
    h.finish()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_input_is_all_zero() {
        assert_eq!(hash(b""), "AAAAAAAAAAAAAAAAAAAAAAAAAAA=");
    }

    #[test]
    fn the_length_lands_in_the_last_eight_bytes() {
        // One zero byte: no content bits, length 1 at byte 12.
        let mut expected = [0u8; 20];
        expected[12] = 1;
        assert_eq!(hash(&[0]), STANDARD.encode(expected));
    }

    #[test]
    fn a_single_byte_sits_at_the_start() {
        let mut h = QuickXor::new();
        h.update(&[0xAB]);
        let bytes = h.finish_bytes();
        assert_eq!(bytes[0], 0xAB);
        assert_eq!(bytes[12], 1, "length 1");
    }

    #[test]
    fn pieces_give_the_same_hash_as_the_whole() {
        let data: Vec<u8> = (0..10_000u32).map(|i| (i * 7 + i / 13) as u8).collect();
        let whole = hash(&data);
        for split in [1usize, 159, 160, 161, 333, 4096, 9_999] {
            let mut h = QuickXor::new();
            h.update(&data[..split]);
            h.update(&data[split..]);
            assert_eq!(h.finish(), whole, "split at {split}");
        }
        let mut bytewise = QuickXor::new();
        for byte in &data {
            bytewise.update(std::slice::from_ref(byte));
        }
        assert_eq!(bytewise.finish(), whole, "one byte at a time");
        assert_ne!(hash(&data[..9_999]), whole, "content matters");
    }
}
