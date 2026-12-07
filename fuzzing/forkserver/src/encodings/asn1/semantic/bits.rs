//! Bit-level manipulation utilities for structural mutations
//!
//! This module provides codec-agnostic utilities for working with bits
//! across byte boundaries. Used by both OCTET STRING and BIT STRING mutations.

use libafl_bolts::rands::Rand;

/// Bit vector with explicit bit length
///
/// Allows manipulation of bit sequences that may not align to byte boundaries.
/// The underlying storage is always byte-aligned, but operations respect the
/// logical bit length.
#[derive(Debug, Clone, PartialEq)]
pub struct BitVec {
    /// Underlying byte storage
    bytes: Vec<u8>,
    /// Logical bit length (may be less than bytes.len() * 8)
    bit_length: usize,
}

/// Padding type for aligning bits to byte boundaries
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum PaddingType {
    /// Pad with zero bits
    Zeros,
    /// Pad with one bits
    Ones,
    /// Pad with random bits (includes random seed)
    Random(u8),
}

impl BitVec {
    /// Create a BitVec from bytes with explicit bit length
    ///
    /// # Arguments
    /// * `bytes` - The byte buffer (may contain padding beyond bit_length)
    /// * `bit_length` - The logical number of bits
    ///
    /// # Panics
    /// Panics if bit_length exceeds bytes.len() * 8
    pub fn from_bytes_with_length(bytes: Vec<u8>, bit_length: usize) -> Self {
        assert!(
            bit_length <= bytes.len() * 8,
            "bit_length {} exceeds byte capacity {}",
            bit_length,
            bytes.len() * 8
        );
        Self { bytes, bit_length }
    }

    /// Create a BitVec from bytes, assuming all bits are used
    pub fn from_bytes(bytes: Vec<u8>) -> Self {
        let bit_length = bytes.len() * 8;
        Self { bytes, bit_length }
    }

    /// Create an empty BitVec
    pub fn new() -> Self {
        Self {
            bytes: Vec::new(),
            bit_length: 0,
        }
    }

    /// Get the logical bit length
    pub fn bit_length(&self) -> usize {
        self.bit_length
    }

    /// Get the byte length (including partial bytes)
    pub fn byte_length(&self) -> usize {
        self.bytes.len()
    }

    /// Get the minimum number of bytes needed to store bit_length bits
    pub fn required_bytes(&self) -> usize {
        (self.bit_length + 7) / 8
    }

    /// Get bit at position (0-indexed from MSB of first byte)
    ///
    /// # Panics
    /// Panics if index >= bit_length
    pub fn get_bit(&self, index: usize) -> bool {
        assert!(index < self.bit_length, "bit index out of bounds");
        let byte_idx = index / 8;
        let bit_idx = 7 - (index % 8); // MSB first
        (self.bytes[byte_idx] & (1 << bit_idx)) != 0
    }

    /// Set bit at position
    ///
    /// # Panics
    /// Panics if index >= bit_length
    pub fn set_bit(&mut self, index: usize, value: bool) {
        assert!(index < self.bit_length, "bit index out of bounds");
        let byte_idx = index / 8;
        let bit_idx = 7 - (index % 8); // MSB first

        if value {
            self.bytes[byte_idx] |= 1 << bit_idx;
        } else {
            self.bytes[byte_idx] &= !(1 << bit_idx);
        }
    }

    /// Truncate to N bits
    ///
    /// # Arguments
    /// * `new_bit_length` - New bit length (must be <= current bit_length)
    pub fn truncate(&mut self, new_bit_length: usize) {
        assert!(
            new_bit_length <= self.bit_length,
            "cannot truncate to larger size"
        );
        self.bit_length = new_bit_length;

        // Trim excess bytes
        let required_bytes = self.required_bytes();
        self.bytes.truncate(required_bytes);

        // Zero out unused bits in last byte
        if self.bit_length % 8 != 0 {
            let last_byte_idx = self.bytes.len() - 1;
            let used_bits = self.bit_length % 8;
            let mask = 0xFF << (8 - used_bits);
            self.bytes[last_byte_idx] &= mask;
        }
    }

    /// Extend to N bits (adds zero bits)
    ///
    /// # Arguments
    /// * `new_bit_length` - New bit length (must be >= current bit_length)
    pub fn extend(&mut self, new_bit_length: usize) {
        assert!(
            new_bit_length >= self.bit_length,
            "cannot extend to smaller size"
        );

        let new_required_bytes = (new_bit_length + 7) / 8;
        self.bytes.resize(new_required_bytes, 0);
        self.bit_length = new_bit_length;
    }

    /// Shift all bits left by N positions (MSB direction)
    ///
    /// New bits on the right are filled with zeros.
    /// Bits shifted off the left are lost.
    pub fn shift_left(&mut self, positions: usize) {
        if positions == 0 || self.bit_length == 0 {
            return;
        }

        if positions >= self.bit_length {
            // Shift everything out
            for byte in &mut self.bytes {
                *byte = 0;
            }
            return;
        }

        // Bit-by-bit shift (could be optimized)
        for i in 0..self.bit_length - positions {
            let bit = self.get_bit(i + positions);
            self.set_bit(i, bit);
        }

        // Zero out the shifted-in bits
        for i in self.bit_length - positions..self.bit_length {
            self.set_bit(i, false);
        }
    }

    /// Shift all bits right by N positions (LSB direction)
    ///
    /// New bits on the left are filled with zeros.
    /// Bits shifted off the right are lost.
    pub fn shift_right(&mut self, positions: usize) {
        if positions == 0 || self.bit_length == 0 {
            return;
        }

        if positions >= self.bit_length {
            // Shift everything out
            for byte in &mut self.bytes {
                *byte = 0;
            }
            return;
        }

        // Bit-by-bit shift (could be optimized)
        for i in (positions..self.bit_length).rev() {
            let bit = self.get_bit(i - positions);
            self.set_bit(i, bit);
        }

        // Zero out the shifted-in bits
        for i in 0..positions {
            self.set_bit(i, false);
        }
    }

    /// Rotate all bits left by N positions (circular shift)
    pub fn rotate_left(&mut self, positions: usize) {
        if positions == 0 || self.bit_length == 0 {
            return;
        }

        let positions = positions % self.bit_length;
        if positions == 0 {
            return;
        }

        // Extract the bits that will wrap around
        let mut wrapped_bits = Vec::new();
        for i in 0..positions {
            wrapped_bits.push(self.get_bit(i));
        }

        // Shift everything left
        for i in 0..self.bit_length - positions {
            let bit = self.get_bit(i + positions);
            self.set_bit(i, bit);
        }

        // Restore wrapped bits at the end
        for (i, bit) in wrapped_bits.iter().enumerate() {
            self.set_bit(self.bit_length - positions + i, *bit);
        }
    }

    /// Rotate all bits right by N positions (circular shift)
    pub fn rotate_right(&mut self, positions: usize) {
        if positions == 0 || self.bit_length == 0 {
            return;
        }

        let positions = positions % self.bit_length;
        if positions == 0 {
            return;
        }

        // Rotate right = rotate left by (length - positions)
        self.rotate_left(self.bit_length - positions);
    }

    /// Pad to the next byte boundary with specified padding
    ///
    /// If already byte-aligned, does nothing.
    pub fn pad_to_byte_boundary<R: Rand>(&mut self, padding: PaddingType, rand: &mut R) {
        let remainder = self.bit_length % 8;
        if remainder == 0 {
            return; // Already aligned
        }

        let padding_bits = 8 - remainder;
        let old_bit_length = self.bit_length;
        self.extend(old_bit_length + padding_bits);

        // Set the padding bits
        for i in old_bit_length..old_bit_length + padding_bits {
            let bit = match padding {
                PaddingType::Zeros => false,
                PaddingType::Ones => true,
                PaddingType::Random(_) => (rand.next() & 1) != 0,
            };
            self.set_bit(i, bit);
        }
    }

    /// Convert to byte vector
    ///
    /// Returns only the bytes needed to hold bit_length bits.
    /// Partial bytes are included with their padding.
    pub fn to_bytes(&self) -> Vec<u8> {
        self.bytes[..self.required_bytes()].to_vec()
    }

    /// Convert to byte vector with explicit padding to byte boundary
    pub fn to_bytes_with_padding<R: Rand>(
        &mut self,
        padding: PaddingType,
        rand: &mut R,
    ) -> Vec<u8> {
        self.pad_to_byte_boundary(padding, rand);
        self.to_bytes()
    }

    /// Get the number of unused bits in the last byte
    ///
    /// Returns 0 if byte-aligned, otherwise 1-7.
    pub fn unused_bits(&self) -> usize {
        let remainder = self.bit_length % 8;
        if remainder == 0 {
            0
        } else {
            8 - remainder
        }
    }

    /// Flip a random bit
    pub fn flip_random_bit<R: Rand>(&mut self, rand: &mut R) {
        if self.bit_length == 0 {
            return;
        }

        let bit_idx = (rand.next() as usize) % self.bit_length;
        let current = self.get_bit(bit_idx);
        self.set_bit(bit_idx, !current);
    }

    /// Flip N random bits
    pub fn flip_random_bits<R: Rand>(&mut self, count: usize, rand: &mut R) {
        for _ in 0..count {
            self.flip_random_bit(rand);
        }
    }

    /// Set a random bit range to a value
    pub fn set_bit_range(&mut self, start: usize, end: usize, value: bool) {
        assert!(start <= end && end <= self.bit_length);
        for i in start..end {
            self.set_bit(i, value);
        }
    }

    /// Extract a slice of bits as a new BitVec
    pub fn slice(&self, start: usize, end: usize) -> Self {
        assert!(start <= end && end <= self.bit_length);
        let mut result = BitVec::new();
        result.extend(end - start);

        for i in start..end {
            result.set_bit(i - start, self.get_bit(i));
        }

        result
    }
}

impl Default for BitVec {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use libafl_bolts::rands::StdRand;

    #[test]
    fn test_bitvec_basic() {
        let bitvec = BitVec::from_bytes_with_length(vec![0b10101010], 8);
        assert_eq!(bitvec.bit_length(), 8);
        assert_eq!(bitvec.get_bit(0), true); // MSB first
        assert_eq!(bitvec.get_bit(1), false);
        assert_eq!(bitvec.get_bit(7), false);
    }

    #[test]
    fn test_bitvec_partial_byte() {
        let bitvec = BitVec::from_bytes_with_length(vec![0b10101010], 5);
        assert_eq!(bitvec.bit_length(), 5);
        assert_eq!(bitvec.unused_bits(), 3);
    }

    #[test]
    fn test_truncate() {
        let mut bitvec = BitVec::from_bytes(vec![0b11111111]);
        bitvec.truncate(5);
        assert_eq!(bitvec.bit_length(), 5);
        assert_eq!(bitvec.to_bytes(), vec![0b11111000]);
    }

    #[test]
    fn test_shift_left() {
        let mut bitvec = BitVec::from_bytes_with_length(vec![0b10101010], 8);
        bitvec.shift_left(1);
        assert_eq!(bitvec.to_bytes()[0], 0b01010100);
    }

    #[test]
    fn test_shift_right() {
        let mut bitvec = BitVec::from_bytes_with_length(vec![0b10101010], 8);
        bitvec.shift_right(1);
        assert_eq!(bitvec.to_bytes()[0], 0b01010101);
    }

    #[test]
    fn test_rotate_left() {
        let mut bitvec = BitVec::from_bytes_with_length(vec![0b10101010], 8);
        bitvec.rotate_left(1);
        assert_eq!(bitvec.to_bytes()[0], 0b01010101);
    }

    #[test]
    fn test_pad_to_boundary() {
        let mut bitvec = BitVec::from_bytes_with_length(vec![0b10100000], 3);
        let mut rand = StdRand::with_seed(0);
        bitvec.pad_to_byte_boundary(PaddingType::Zeros, &mut rand);
        assert_eq!(bitvec.bit_length(), 8);
        assert_eq!(bitvec.to_bytes()[0], 0b10100000);
    }

    #[test]
    fn test_flip_bit() {
        let mut bitvec = BitVec::from_bytes(vec![0b10101010]);
        let mut rand = StdRand::with_seed(0);
        bitvec.flip_random_bit(&mut rand);
        // At least one bit should differ
        assert_ne!(bitvec.to_bytes()[0], 0b10101010);
    }
}
