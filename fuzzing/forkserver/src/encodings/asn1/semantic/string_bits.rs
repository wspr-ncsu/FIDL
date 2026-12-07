//! Bit-level structural mutations for OCTET STRING and BIT STRING
//!
//! This module implements mutations that test bit-level encoding issues,
//! partial byte handling, padding validation, and length interpretation.
//!
//! These mutations are codec-agnostic and work across BER/DER/UPER/APER by
//! adapting to each codec's encoding format.

use libafl_bolts::rands::Rand;
use rasn::prelude::TypeMetadata;
use rasn::types::{BitString, OctetString};
use rasn::Codec;
use std::num::NonZeroUsize;

use super::bits::{BitVec, PaddingType};
use crate::encodings::asn1::semantic::string::{get_pattern_constraint, get_permitted_alphabet};
use crate::encodings::asn1::{decode_with_codec, encode_with_codec, get_size_range, MutationError};
use regex::Regex;

/// Parse BIT STRING using rasn's decoder
///
/// Converts rasn's BitString (bitvec) to our internal BitVec representation.
fn parse_bit_string(input: &[u8], codec: Codec) -> Result<BitVec, MutationError> {
    let bit_string: BitString = decode_with_codec(input, codec)?;

    // Convert rasn's BitString (bitvec::BitVec) to our BitVec
    // rasn's BitString is already a BitVec<u8, Msb0>, so we can extract the bytes
    let bytes = bit_string.as_raw_slice().to_vec();
    let bit_length = bit_string.len();

    Ok(BitVec::from_bytes_with_length(bytes, bit_length))
}

/// Parse OCTET STRING using rasn's decoder
///
/// Converts rasn's OctetString to our internal BitVec representation.
fn parse_octet_string(input: &[u8], codec: Codec) -> Result<BitVec, MutationError> {
    let octet_string: OctetString = decode_with_codec(input, codec)?;

    // Convert OctetString bytes to BitVec (byte-aligned)
    Ok(BitVec::from_bytes(octet_string.as_ref().to_vec()))
}

/// Re-encode BIT STRING using rasn's encoder
fn encode_bit_string(bitvec: &BitVec, codec: Codec) -> Result<Vec<u8>, MutationError> {
    // Convert our BitVec to rasn's BitString
    let bit_string = BitString::from_iter((0..bitvec.bit_length()).map(|i| bitvec.get_bit(i)));

    encode_with_codec(&bit_string, codec)
}

/// Re-encode OCTET STRING using rasn's encoder
fn encode_octet_string(bitvec: &BitVec, codec: Codec) -> Result<Vec<u8>, MutationError> {
    // Convert our BitVec to OctetString (must be byte-aligned)
    let octet_string = OctetString::from(bitvec.to_bytes());

    encode_with_codec(&octet_string, codec)
}

// ============================================================================
// Category A: Length Field Manipulation (Bit vs Byte Confusion)
// ============================================================================

/// Treat byte-count length as bit-count length
///
/// Tests whether implementations confuse byte lengths with bit lengths.
///
/// # Example (BER/DER BIT STRING)
/// ```text
/// Original: 03 04 03 AB CD E0  (3 bytes content, 3 unused bits = 21 bits)
/// Mutated:  03 02 05 AB C0     (claim 3 bits total with 5 unused = invalid)
/// ```
pub fn mutate_length_as_bits<R: Rand>(
    input: &[u8],
    codec: Codec,
    rand: &mut R,
    is_bit_string: bool,
) -> Result<Vec<u8>, MutationError> {
    let mut bitvec = if is_bit_string {
        parse_bit_string(input, codec)?
    } else {
        parse_octet_string(input, codec)?
    };

    let byte_length = bitvec.to_bytes().len();
    if byte_length == 0 {
        return Err(MutationError::InvalidValue);
    }

    // Treat a randomly selected byte count as a bit count, then perturb one
    // bit so even one-byte values have multiple possible results.
    let new_bit_length = 1 + rand.below(NonZeroUsize::new(byte_length).unwrap());
    bitvec.truncate(new_bit_length.min(bitvec.bit_length()));
    let bit = rand.below(NonZeroUsize::new(bitvec.bit_length()).unwrap());
    bitvec.set_bit(bit, !bitvec.get_bit(bit));

    if is_bit_string {
        encode_bit_string(&bitvec, codec)
    } else {
        encode_octet_string(&bitvec, codec)
    }
}

/// Add/subtract 1 from length to test byte/bit boundary confusion
///
/// # Example
/// ```text
/// Original: 24 bits (3 bytes)
/// Mutated:  25 bits (3 bytes + 1 bit) - forces partial byte
/// ```
pub fn mutate_length_off_by_one<R: Rand>(
    input: &[u8],
    codec: Codec,
    rand: &mut R,
    is_bit_string: bool,
) -> Result<Vec<u8>, MutationError> {
    let mut bitvec = if is_bit_string {
        parse_bit_string(input, codec)?
    } else {
        parse_octet_string(input, codec)?
    };

    if bitvec.bit_length() == 0 {
        return Err(MutationError::InvalidValue);
    }

    // Randomly add or subtract 1
    if rand.next() & 1 == 0 {
        bitvec.extend(bitvec.bit_length() + 1);
    } else {
        bitvec.truncate(bitvec.bit_length().saturating_sub(1));
    }

    if is_bit_string {
        encode_bit_string(&bitvec, codec)
    } else {
        encode_octet_string(&bitvec, codec)
    }
}

// ============================================================================
// Category B: Non-Byte-Aligned Lengths
// ============================================================================

/// Create a 7-bit string (1 bit short of a byte)
///
/// Tests implementations that assume whole bytes.
pub fn mutate_partial_byte_7bits<R: Rand>(
    input: &[u8],
    codec: Codec,
    rand: &mut R,
    is_bit_string: bool,
) -> Result<Vec<u8>, MutationError> {
    let mut bitvec = if is_bit_string {
        parse_bit_string(input, codec)?
    } else {
        parse_octet_string(input, codec)?
    };

    if bitvec.bit_length() < 7 {
        bitvec.extend(7);
    } else {
        bitvec.truncate(7);
    }
    for bit in 0..7 {
        bitvec.set_bit(bit, rand.next() & 1 != 0);
    }

    if is_bit_string {
        encode_bit_string(&bitvec, codec)
    } else {
        encode_octet_string(&bitvec, codec)
    }
}

/// Create a 1-bit string (minimum partial byte)
///
/// Tests edge case handling of single bits.
pub fn mutate_partial_byte_1bit<R: Rand>(
    input: &[u8],
    codec: Codec,
    rand: &mut R,
    is_bit_string: bool,
) -> Result<Vec<u8>, MutationError> {
    let mut bitvec = if is_bit_string {
        parse_bit_string(input, codec)?
    } else {
        parse_octet_string(input, codec)?
    };

    if bitvec.bit_length() < 1 {
        bitvec.extend(1);
    } else {
        bitvec.truncate(1);
    }
    bitvec.set_bit(0, rand.next() & 1 != 0);

    if is_bit_string {
        encode_bit_string(&bitvec, codec)
    } else {
        encode_octet_string(&bitvec, codec)
    }
}

/// Create a string with random non-byte-aligned bit length
///
/// Tests general partial byte handling.
pub fn mutate_partial_byte_random<R: Rand>(
    input: &[u8],
    codec: Codec,
    rand: &mut R,
    is_bit_string: bool,
) -> Result<Vec<u8>, MutationError> {
    let bitvec = if is_bit_string {
        parse_bit_string(input, codec)?
    } else {
        parse_octet_string(input, codec)?
    };

    // Pick a random bit length that's NOT a multiple of 8
    let max_bits = (bitvec.bit_length() + 100).max(100);
    let mut new_bit_length = (rand.next() as usize) % max_bits + 1;

    // Ensure it's not byte-aligned
    if new_bit_length % 8 == 0 {
        new_bit_length = new_bit_length.saturating_sub(1).max(1);
    }

    let mut new_bitvec = bitvec;
    if new_bit_length > new_bitvec.bit_length() {
        new_bitvec.extend(new_bit_length);
    } else {
        new_bitvec.truncate(new_bit_length);
    }

    if is_bit_string {
        encode_bit_string(&new_bitvec, codec)
    } else {
        encode_octet_string(&new_bitvec, codec)
    }
}

// ============================================================================
// Category C: Bit Padding Manipulation
// ============================================================================

/// Pad trailing bits with zeros
///
/// Tests whether implementations validate padding.
pub fn mutate_padding_all_zeros<R: Rand>(
    input: &[u8],
    codec: Codec,
    rand: &mut R,
    is_bit_string: bool,
) -> Result<Vec<u8>, MutationError> {
    let mut bitvec = if is_bit_string {
        parse_bit_string(input, codec)?
    } else {
        parse_octet_string(input, codec)?
    };
    prepare_random_padding_width(&mut bitvec, rand)?;
    bitvec.pad_to_byte_boundary(PaddingType::Zeros, rand);
    if is_bit_string {
        encode_bit_string(&bitvec, codec)
    } else {
        encode_octet_string(&bitvec, codec)
    }
}

/// Pad trailing bits with ones
pub fn mutate_padding_all_ones<R: Rand>(
    input: &[u8],
    codec: Codec,
    rand: &mut R,
    is_bit_string: bool,
) -> Result<Vec<u8>, MutationError> {
    let mut bitvec = if is_bit_string {
        parse_bit_string(input, codec)?
    } else {
        parse_octet_string(input, codec)?
    };
    prepare_random_padding_width(&mut bitvec, rand)?;
    bitvec.pad_to_byte_boundary(PaddingType::Ones, rand);
    if is_bit_string {
        encode_bit_string(&bitvec, codec)
    } else {
        encode_octet_string(&bitvec, codec)
    }
}

fn prepare_random_padding_width<R: Rand>(
    bitvec: &mut BitVec,
    rand: &mut R,
) -> Result<(), MutationError> {
    if bitvec.bit_length() == 0 {
        return Err(MutationError::InvalidValue);
    }
    if bitvec.bit_length() == 1 {
        bitvec.extend(8);
    }
    let max_remove = (bitvec.bit_length() - 1).min(7);
    let remove = 1 + rand.below(NonZeroUsize::new(max_remove).unwrap());
    bitvec.truncate(bitvec.bit_length() - remove);
    Ok(())
}

/// Pad trailing bits with random bits
///
/// Tests whether implementations properly validate padding.
pub fn mutate_padding_random<R: Rand>(
    input: &[u8],
    codec: Codec,
    rand: &mut R,
    is_bit_string: bool,
) -> Result<Vec<u8>, MutationError> {
    let mut bitvec = if is_bit_string {
        parse_bit_string(input, codec)?
    } else {
        parse_octet_string(input, codec)?
    };

    // Ensure we have a partial byte
    if bitvec.bit_length() % 8 == 0 && bitvec.bit_length() > 0 {
        bitvec.truncate(bitvec.bit_length() - 1);
    }

    let seed = (rand.next() & 0xFF) as u8;
    bitvec.pad_to_byte_boundary(PaddingType::Random(seed), rand);
    if is_bit_string {
        encode_bit_string(&bitvec, codec)
    } else {
        encode_octet_string(&bitvec, codec)
    }
}

/// Claim N bits but provide more bytes with wrong padding
///
/// Tests length/content mismatch detection.
pub fn mutate_padding_invalid_length<R: Rand>(
    input: &[u8],
    codec: Codec,
    rand: &mut R,
    is_bit_string: bool,
) -> Result<Vec<u8>, MutationError> {
    let mut bitvec = if is_bit_string {
        parse_bit_string(input, codec)?
    } else {
        parse_octet_string(input, codec)?
    };

    if bitvec.bit_length() < 2 {
        bitvec.extend(8);
    }
    let max_deficit = (bitvec.bit_length() - 1).min(32);
    let deficit = 1 + rand.below(NonZeroUsize::new(max_deficit).unwrap());
    bitvec.truncate(bitvec.bit_length() - deficit);

    if is_bit_string {
        encode_bit_string(&bitvec, codec)
    } else {
        encode_octet_string(&bitvec, codec)
    }
}

// ============================================================================
// Category D: Bit-Level Boundary Testing
// ============================================================================

/// Test the transition across 1-byte boundary (7, 8, 9 bits)
pub fn mutate_byte_boundary_7to9<R: Rand>(
    input: &[u8],
    codec: Codec,
    rand: &mut R,
    is_bit_string: bool,
) -> Result<Vec<u8>, MutationError> {
    let mut bitvec = if is_bit_string {
        parse_bit_string(input, codec)?
    } else {
        parse_octet_string(input, codec)?
    };

    // Pick one of 7, 8, or 9 bits
    let new_length = match rand.next() % 3 {
        0 => 7,
        1 => 8,
        2 => 9,
        _ => unreachable!(),
    };

    if new_length > bitvec.bit_length() {
        bitvec.extend(new_length);
    } else {
        bitvec.truncate(new_length);
    }

    if is_bit_string {
        encode_bit_string(&bitvec, codec)
    } else {
        encode_octet_string(&bitvec, codec)
    }
}

/// Test the transition across 2-byte boundary (15, 16, 17 bits)
pub fn mutate_byte_boundary_15to17<R: Rand>(
    input: &[u8],
    codec: Codec,
    rand: &mut R,
    is_bit_string: bool,
) -> Result<Vec<u8>, MutationError> {
    let mut bitvec = if is_bit_string {
        parse_bit_string(input, codec)?
    } else {
        parse_octet_string(input, codec)?
    };

    // Pick one of 15, 16, or 17 bits
    let new_length = match rand.next() % 3 {
        0 => 15,
        1 => 16,
        2 => 17,
        _ => unreachable!(),
    };

    if new_length > bitvec.bit_length() {
        bitvec.extend(new_length);
    } else {
        bitvec.truncate(new_length);
    }

    if is_bit_string {
        encode_bit_string(&bitvec, codec)
    } else {
        encode_octet_string(&bitvec, codec)
    }
}

/// Create large string with non-byte-aligned length
///
/// Tests large buffer handling with partial bytes.
pub fn mutate_extreme_lengths_odd_bits<R: Rand>(
    input: &[u8],
    codec: Codec,
    rand: &mut R,
    is_bit_string: bool,
) -> Result<Vec<u8>, MutationError> {
    let mut bitvec = if is_bit_string {
        parse_bit_string(input, codec)?
    } else {
        parse_octet_string(input, codec)?
    };

    // Create a large odd-bit-length (e.g., 2047 bits = 255 bytes + 7 bits)
    let sizes = [
        255 * 8 + 7,  // 2047 bits
        511 * 8 + 3,  // 4091 bits
        1023 * 8 + 5, // 8189 bits
    ];

    let new_length = sizes[(rand.next() as usize) % sizes.len()];

    if new_length > bitvec.bit_length() {
        bitvec.extend(new_length);
    } else if bitvec.bit_length() > 100 {
        bitvec.truncate(new_length.min(bitvec.bit_length()));
    }

    if is_bit_string {
        encode_bit_string(&bitvec, codec)
    } else {
        encode_octet_string(&bitvec, codec)
    }
}

// ============================================================================
// Category E: Bit Shift Mutations
// ============================================================================

/// Shift all bits left by 1-7 positions
///
/// Tests implementations that assume byte alignment.
pub fn mutate_bit_shift_left<R: Rand>(
    input: &[u8],
    codec: Codec,
    rand: &mut R,
    is_bit_string: bool,
) -> Result<Vec<u8>, MutationError> {
    let mut bitvec = if is_bit_string {
        parse_bit_string(input, codec)?
    } else {
        parse_octet_string(input, codec)?
    };

    if bitvec.bit_length() == 0 {
        return Err(MutationError::InvalidValue);
    }

    let shift = 1 + ((rand.next() as usize) % 7);
    bitvec.shift_left(shift);

    if is_bit_string {
        encode_bit_string(&bitvec, codec)
    } else {
        encode_octet_string(&bitvec, codec)
    }
}

/// Shift all bits right by 1-7 positions
///
/// Tests alignment assumption bugs.
pub fn mutate_bit_shift_right<R: Rand>(
    input: &[u8],
    codec: Codec,
    rand: &mut R,
    is_bit_string: bool,
) -> Result<Vec<u8>, MutationError> {
    let mut bitvec = if is_bit_string {
        parse_bit_string(input, codec)?
    } else {
        parse_octet_string(input, codec)?
    };

    if bitvec.bit_length() == 0 {
        return Err(MutationError::InvalidValue);
    }

    let shift = 1 + ((rand.next() as usize) % 7);
    bitvec.shift_right(shift);

    if is_bit_string {
        encode_bit_string(&bitvec, codec)
    } else {
        encode_octet_string(&bitvec, codec)
    }
}

/// Rotate bits circularly
///
/// Tests implementations sensitive to bit order.
pub fn mutate_bit_rotate<R: Rand>(
    input: &[u8],
    codec: Codec,
    rand: &mut R,
    is_bit_string: bool,
) -> Result<Vec<u8>, MutationError> {
    let mut bitvec = if is_bit_string {
        parse_bit_string(input, codec)?
    } else {
        parse_octet_string(input, codec)?
    };

    if bitvec.bit_length() == 0 {
        return Err(MutationError::InvalidValue);
    }

    let rotate = (rand.next() as usize) % bitvec.bit_length();

    if rand.next() & 1 == 0 {
        bitvec.rotate_left(rotate);
    } else {
        bitvec.rotate_right(rotate);
    }

    if is_bit_string {
        encode_bit_string(&bitvec, codec)
    } else {
        encode_octet_string(&bitvec, codec)
    }
}

// ============================================================================
// Category F: Bit Flipping at Specific Positions
// ============================================================================

/// Flip bits at byte boundaries
///
/// Tests boundary condition handling.
pub fn mutate_flip_boundary_bits<R: Rand>(
    input: &[u8],
    codec: Codec,
    rand: &mut R,
    is_bit_string: bool,
) -> Result<Vec<u8>, MutationError> {
    let mut bitvec = if is_bit_string {
        parse_bit_string(input, codec)?
    } else {
        parse_octet_string(input, codec)?
    };

    if bitvec.bit_length() < 16 {
        return Err(MutationError::InvalidValue);
    }

    // Flip bits at byte boundaries (positions 7, 8, 15, 16, etc.)
    // Skip i=0 to avoid underflow, start from i=1 (positions 7, 8, 15, 16, ...)
    let boundaries: Vec<usize> = (1..=bitvec.bit_length() / 8)
        .flat_map(|i| [i * 8 - 1, i * 8])
        .filter(|&pos| pos < bitvec.bit_length())
        .collect();

    if !boundaries.is_empty() {
        let pos = boundaries[(rand.next() as usize) % boundaries.len()];
        let current = bitvec.get_bit(pos);
        bitvec.set_bit(pos, !current);
    }

    if is_bit_string {
        encode_bit_string(&bitvec, codec)
    } else {
        encode_octet_string(&bitvec, codec)
    }
}

/// Flip random bits in padding area
///
/// Tests whether padding bits are validated.
pub fn mutate_flip_padding_bits<R: Rand>(
    input: &[u8],
    codec: Codec,
    rand: &mut R,
    is_bit_string: bool,
) -> Result<Vec<u8>, MutationError> {
    let mut bitvec = if is_bit_string {
        parse_bit_string(input, codec)?
    } else {
        parse_octet_string(input, codec)?
    };

    let unused = bitvec.unused_bits();
    if unused == 0 {
        // Create a partial byte first
        if bitvec.bit_length() > 0 {
            bitvec.truncate(bitvec.bit_length() - 1);
        }
    }

    // Pad with zeros, then flip some padding bits
    bitvec.pad_to_byte_boundary(PaddingType::Zeros, rand);

    let total_bits = bitvec.bit_length();
    let unused = bitvec.unused_bits();
    if unused > 0 {
        // Flip a bit in the padding area
        let padding_start = total_bits - unused;
        let flip_pos = padding_start + ((rand.next() as usize) % unused);
        if flip_pos < total_bits {
            let current = bitvec.get_bit(flip_pos);
            bitvec.set_bit(flip_pos, !current);
        }
    }

    if is_bit_string {
        encode_bit_string(&bitvec, codec)
    } else {
        encode_octet_string(&bitvec, codec)
    }
}

// ============================================================================
// Dispatcher Functions for StringBitsSemanticStrategy
// ============================================================================

/// Dispatcher function for BIT STRING semantic mutations
///
/// Routes the mutation strategy to the appropriate function.
pub fn mutate_bit_string<R: Rand>(
    input: &[u8],
    metadata: &TypeMetadata,
    codec: Codec,
    rand: &mut R,
    strategy: crate::encodings::asn1::strategies::StringBitsSemanticStrategy,
) -> Result<Vec<u8>, crate::encodings::asn1::MutationError> {
    use crate::encodings::asn1::strategies::StringBitsSemanticStrategy;

    match strategy {
        // Category A: Length Field Manipulation
        StringBitsSemanticStrategy::LengthAsBits => mutate_length_as_bits(input, codec, rand, true),
        StringBitsSemanticStrategy::LengthOffByOne => {
            mutate_length_off_by_one(input, codec, rand, true)
        }

        // Category B: Non-Byte-Aligned Lengths
        StringBitsSemanticStrategy::PartialByte7Bits => {
            mutate_partial_byte_7bits(input, codec, rand, true)
        }
        StringBitsSemanticStrategy::PartialByte1Bit => {
            mutate_partial_byte_1bit(input, codec, rand, true)
        }
        StringBitsSemanticStrategy::PartialByteRandom => {
            mutate_partial_byte_random(input, codec, rand, true)
        }

        // Category C: Bit Padding Manipulation
        StringBitsSemanticStrategy::PaddingAllZeros => {
            mutate_padding_all_zeros(input, codec, rand, true)
        }
        StringBitsSemanticStrategy::PaddingAllOnes => {
            mutate_padding_all_ones(input, codec, rand, true)
        }
        StringBitsSemanticStrategy::PaddingRandom => {
            mutate_padding_random(input, codec, rand, true)
        }
        StringBitsSemanticStrategy::PaddingInvalidLength => {
            mutate_padding_invalid_length(input, codec, rand, true)
        }

        // Category D: Bit-Level Boundary Testing
        StringBitsSemanticStrategy::ByteBoundary7to9 => {
            mutate_byte_boundary_7to9(input, codec, rand, true)
        }
        StringBitsSemanticStrategy::ByteBoundary15to17 => {
            mutate_byte_boundary_15to17(input, codec, rand, true)
        }
        StringBitsSemanticStrategy::ExtremeLengthsOddBits => {
            mutate_extreme_lengths_odd_bits(input, codec, rand, true)
        }

        // Category E: Bit Shift Mutations
        StringBitsSemanticStrategy::BitShiftLeft => mutate_bit_shift_left(input, codec, rand, true),
        StringBitsSemanticStrategy::BitShiftRight => {
            mutate_bit_shift_right(input, codec, rand, true)
        }
        StringBitsSemanticStrategy::BitRotate => mutate_bit_rotate(input, codec, rand, true),

        // Category F: Bit Flipping at Specific Positions
        StringBitsSemanticStrategy::FlipBoundaryBits => {
            mutate_flip_boundary_bits(input, codec, rand, true)
        }
        StringBitsSemanticStrategy::FlipPaddingBits => {
            mutate_flip_padding_bits(input, codec, rand, true)
        }
        StringBitsSemanticStrategy::SizeConstraintBoundary
        | StringBitsSemanticStrategy::AlphabetConstraintBoundary
        | StringBitsSemanticStrategy::PatternConstraintBoundary => {
            // Constraint strategies need special handling for BIT STRING (bit length vs byte length)
            return apply_constraint_strategy_bits(input, metadata, codec, rand, strategy, true);
        }
    }
}

/// Dispatcher function for OCTET STRING semantic mutations
///
/// Routes the mutation strategy to the appropriate function.
/// All mutations work on OCTET STRING types.
pub fn mutate_octet_string<R: Rand>(
    input: &[u8],
    metadata: &TypeMetadata,
    codec: Codec,
    rand: &mut R,
    strategy: crate::encodings::asn1::strategies::StringBitsSemanticStrategy,
) -> Result<Vec<u8>, crate::encodings::asn1::MutationError> {
    use crate::encodings::asn1::strategies::StringBitsSemanticStrategy;

    match strategy {
        // Category A: Length Field Manipulation
        StringBitsSemanticStrategy::LengthAsBits => {
            mutate_length_as_bits(input, codec, rand, false)
        }
        StringBitsSemanticStrategy::LengthOffByOne => {
            mutate_length_off_by_one(input, codec, rand, false)
        }

        // Category B: Non-Byte-Aligned Lengths
        StringBitsSemanticStrategy::PartialByte7Bits => {
            mutate_partial_byte_7bits(input, codec, rand, false)
        }
        StringBitsSemanticStrategy::PartialByte1Bit => {
            mutate_partial_byte_1bit(input, codec, rand, false)
        }
        StringBitsSemanticStrategy::PartialByteRandom => {
            mutate_partial_byte_random(input, codec, rand, false)
        }

        // Category C: Bit Padding Manipulation
        StringBitsSemanticStrategy::PaddingAllZeros => {
            mutate_padding_all_zeros(input, codec, rand, false)
        }
        StringBitsSemanticStrategy::PaddingAllOnes => {
            mutate_padding_all_ones(input, codec, rand, false)
        }
        StringBitsSemanticStrategy::PaddingRandom => {
            mutate_padding_random(input, codec, rand, false)
        }
        StringBitsSemanticStrategy::PaddingInvalidLength => {
            mutate_padding_invalid_length(input, codec, rand, false)
        }

        // Category D: Bit-Level Boundary Testing
        StringBitsSemanticStrategy::ByteBoundary7to9 => {
            mutate_byte_boundary_7to9(input, codec, rand, false)
        }
        StringBitsSemanticStrategy::ByteBoundary15to17 => {
            mutate_byte_boundary_15to17(input, codec, rand, false)
        }
        StringBitsSemanticStrategy::ExtremeLengthsOddBits => {
            mutate_extreme_lengths_odd_bits(input, codec, rand, false)
        }

        // Category E: Bit Shift Mutations
        StringBitsSemanticStrategy::BitShiftLeft => {
            mutate_bit_shift_left(input, codec, rand, false)
        }
        StringBitsSemanticStrategy::BitShiftRight => {
            mutate_bit_shift_right(input, codec, rand, false)
        }
        StringBitsSemanticStrategy::BitRotate => mutate_bit_rotate(input, codec, rand, false),

        // Category F: Bit Flipping at Specific Positions
        StringBitsSemanticStrategy::FlipBoundaryBits => {
            mutate_flip_boundary_bits(input, codec, rand, false)
        }
        StringBitsSemanticStrategy::FlipPaddingBits => {
            mutate_flip_padding_bits(input, codec, rand, false)
        }
        StringBitsSemanticStrategy::SizeConstraintBoundary
        | StringBitsSemanticStrategy::AlphabetConstraintBoundary
        | StringBitsSemanticStrategy::PatternConstraintBoundary => {
            // Constraint strategies for OCTET STRING (byte-aligned)
            // Note: OCTET STRING constraints are also handled via StringSemanticStrategy
            // This is for consistency with BIT STRING constraint handling
            return apply_constraint_strategy_bits(input, metadata, codec, rand, strategy, false);
        }
    }
}

// ============================================================================
// Constraint-Based Mutations for BIT STRING and OCTET STRING
// ============================================================================

/// Apply constraint-based mutation strategies to BIT STRING or OCTET STRING.
///
/// For BIT STRING: SIZE constraints apply to bit length.
/// For OCTET STRING: SIZE constraints apply to byte length.
fn apply_constraint_strategy_bits<R: Rand>(
    input: &[u8],
    metadata: &TypeMetadata,
    codec: Codec,
    rand: &mut R,
    strategy: crate::encodings::asn1::strategies::StringBitsSemanticStrategy,
    is_bit_string: bool,
) -> Result<Vec<u8>, MutationError> {
    use crate::encodings::asn1::strategies::StringBitsSemanticStrategy;

    let mut bitvec = if is_bit_string {
        parse_bit_string(input, codec)?
    } else {
        parse_octet_string(input, codec)?
    };

    match strategy {
        StringBitsSemanticStrategy::SizeConstraintBoundary => {
            let size_range = get_size_range(metadata);
            if let Some((min_opt, max_opt)) = size_range {
                if let (Some(min), Some(max)) = (min_opt, max_opt) {
                    // For BIT STRING: min/max are in bits; for OCTET STRING: in bytes
                    if is_bit_string {
                        apply_size_constraint_boundary_bits(&mut bitvec, rand, min, max);
                    } else {
                        apply_size_constraint_boundary_bytes(&mut bitvec, rand, min, max);
                    }
                } else {
                    return Err(MutationError::InvalidValue);
                }
            } else {
                return Err(MutationError::InvalidValue);
            }
        }
        StringBitsSemanticStrategy::AlphabetConstraintBoundary => {
            if let Some(alpha) = get_permitted_alphabet(metadata) {
                apply_alphabet_constraint_boundary_bits(&mut bitvec, rand, alpha, is_bit_string);
            } else {
                return Err(MutationError::InvalidValue);
            }
        }
        StringBitsSemanticStrategy::PatternConstraintBoundary => {
            if let Some(pattern) = get_pattern_constraint(metadata) {
                apply_pattern_constraint_boundary_bits(&mut bitvec, rand, pattern, is_bit_string);
            } else {
                return Err(MutationError::InvalidValue);
            }
        }
        _ => return Err(MutationError::InvalidValue),
    }

    if is_bit_string {
        encode_bit_string(&bitvec, codec)
    } else {
        encode_octet_string(&bitvec, codec)
    }
}

/// Apply SIZE constraint boundary mutations for BIT STRING (bit length).
fn apply_size_constraint_boundary_bits<R: Rand>(
    bitvec: &mut BitVec,
    rand: &mut R,
    min_bits: usize,
    max_bits: usize,
) {
    let mut candidates = Vec::new();
    candidates.push(min_bits);
    candidates.push(max_bits);
    if min_bits > 0 {
        candidates.push(min_bits.saturating_sub(1));
    }
    candidates.push(max_bits.saturating_add(1));

    let idx = rand.below(NonZeroUsize::new(candidates.len()).unwrap());
    let target_bits = candidates[idx].min(100_000); // Reasonable limit

    let current_bits = bitvec.bit_length();
    if current_bits > target_bits {
        bitvec.truncate(target_bits);
    } else {
        bitvec.extend(target_bits);
        // Fill new bits with random values
        for i in current_bits..target_bits {
            bitvec.set_bit(i, (rand.next() & 1) != 0);
        }
    }
}

/// Apply SIZE constraint boundary mutations for OCTET STRING (byte length).
fn apply_size_constraint_boundary_bytes<R: Rand>(
    bitvec: &mut BitVec,
    rand: &mut R,
    min_bytes: usize,
    max_bytes: usize,
) {
    let mut candidates = Vec::new();
    candidates.push(min_bytes);
    candidates.push(max_bytes);
    if min_bytes > 0 {
        candidates.push(min_bytes.saturating_sub(1));
    }
    candidates.push(max_bytes.saturating_add(1));

    let idx = rand.below(NonZeroUsize::new(candidates.len()).unwrap());
    let target_bytes = candidates[idx].min(10_000);
    let target_bits = target_bytes * 8; // Convert to bits (byte-aligned)

    let current_bits = bitvec.bit_length();
    if current_bits > target_bits {
        bitvec.truncate(target_bits);
    } else {
        bitvec.extend(target_bits);
        // Fill new bits with random values
        for i in current_bits..target_bits {
            bitvec.set_bit(i, (rand.next() & 1) != 0);
        }
    }
}

/// Helper: check whether a byte is allowed by a PermittedAlphabet constraint.
fn is_byte_permitted_bits(permitted: &[u32], b: u8) -> bool {
    let code = b as u32;
    permitted.binary_search(&code).is_ok()
}

/// Helper: generate a byte that is *not* in the permitted alphabet.
fn gen_disallowed_byte_bits<R: Rand>(permitted: &[u32], rand: &mut R) -> u8 {
    loop {
        let b = rand.next() as u8;
        if !is_byte_permitted_bits(permitted, b) {
            return b;
        }
    }
}

/// Apply PermittedAlphabet constraint mutations for BIT STRING or OCTET STRING.
fn apply_alphabet_constraint_boundary_bits<R: Rand>(
    bitvec: &mut BitVec,
    rand: &mut R,
    permitted: &[u32],
    is_bit_string: bool,
) {
    // For BIT STRING, we work with bytes (the underlying storage)
    // For OCTET STRING, we also work with bytes
    let bytes = bitvec.to_bytes();
    let mut mutated_bytes = bytes;

    let count = 1 + rand.below(NonZeroUsize::new(3).unwrap());
    for _ in 0..count {
        let bad = gen_disallowed_byte_bits(permitted, rand);
        let pos = rand.below(NonZeroUsize::new(mutated_bytes.len() + 1).unwrap());
        mutated_bytes.insert(pos, bad);
    }

    // Reconstruct BitVec from mutated bytes
    if is_bit_string {
        // For BIT STRING, preserve the original bit length if possible
        let original_bit_len = bitvec.bit_length();
        let new_bit_len = mutated_bytes.len() * 8;
        *bitvec = BitVec::from_bytes_with_length(mutated_bytes, original_bit_len.min(new_bit_len));
    } else {
        // For OCTET STRING, must be byte-aligned
        *bitvec = BitVec::from_bytes(mutated_bytes);
    }
}

/// Apply Pattern constraint mutations for BIT STRING or OCTET STRING.
fn apply_pattern_constraint_boundary_bits<R: Rand>(
    bitvec: &mut BitVec,
    rand: &mut R,
    pattern: &str,
    is_bit_string: bool,
) {
    if let Ok(re) = Regex::new(pattern) {
        // Try to find a byte that violates the pattern
        for _ in 0..128 {
            let candidate = (rand.next() as u8) & 0x7F;
            let s = (candidate as char).to_string();
            if !re.is_match(&s) {
                let bytes = bitvec.to_bytes();
                let mut mutated_bytes = bytes;
                let pos = rand.below(NonZeroUsize::new(mutated_bytes.len() + 1).unwrap());
                mutated_bytes.insert(pos, candidate);

                // Reconstruct BitVec
                if is_bit_string {
                    let original_bit_len = bitvec.bit_length();
                    let new_bit_len = mutated_bytes.len() * 8;
                    *bitvec = BitVec::from_bytes_with_length(
                        mutated_bytes,
                        original_bit_len.min(new_bit_len),
                    );
                } else {
                    *bitvec = BitVec::from_bytes(mutated_bytes);
                }
                return;
            }
        }
    }
}
