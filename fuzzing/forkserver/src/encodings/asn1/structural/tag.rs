//! Tag-level structural mutations
//!
//! These mutations modify the tag bytes of BER/DER encodings to test
//! tag parsing robustness and error handling.

use libafl_bolts::rands::Rand;
use rasn::Codec;
use std::num::NonZeroUsize;

use super::tlv::Tlv;
use crate::encodings::asn1::MutationError;

/// Flip the constructed/primitive bit
///
/// # Purpose
/// Tests whether decoders properly validate the constructed bit.
/// For example, INTEGER must be primitive, SEQUENCE must be constructed.
///
/// # Example
/// ```text
/// INTEGER (primitive): 02 01 7F
/// Mutated (constructed): 22 01 7F (invalid - INTEGER cannot be constructed)
///
/// SEQUENCE (constructed): 30 03 ...
/// Mutated (primitive): 10 03 ... (invalid - SEQUENCE must be constructed)
/// ```text
pub fn flip_constructed_bit<R: Rand>(
    input: &[u8],
    _codec: Codec,
    rand: &mut R,
) -> Result<Vec<u8>, MutationError> {
    let mut tlv = Tlv::parse(input)?;
    tlv.tag[0] ^= 0x20;
    tlv.length = Tlv::encode_randomized_length(tlv.value.len(), rand)?;
    Ok(tlv.to_bytes())
}

/// Change tag class
///
/// # Purpose
/// Tests decoder handling of wrong tag classes.
/// Universal (00) → Application (01) → Context (10) → Private (11)
///
/// # Example
/// ```text
/// INTEGER (Universal): 02 01 7F
/// Mutated (Application): 42 01 7F
/// Mutated (Context): 82 01 7F
/// Mutated (Private): C2 01 7F
/// ```text
pub fn change_tag_class<R: Rand>(
    input: &[u8],
    _codec: Codec,
    rand: &mut R,
) -> Result<Vec<u8>, MutationError> {
    let mut tlv = Tlv::parse(input)?;

    // Get current class (bits 7-6)
    let current_class = (tlv.tag[0] >> 6) & 0x03;

    // Pick a different class
    let mut new_class = rand.next() as u8 & 0x03;
    while new_class == current_class {
        new_class = rand.next() as u8 & 0x03;
    }

    // Replace class bits
    tlv.tag[0] = (tlv.tag[0] & 0x3F) | (new_class << 6);

    Ok(tlv.to_bytes())
}

/// Corrupt tag number
///
/// # Purpose
/// Tests decoder handling of invalid or unexpected tag numbers.
///
/// # Strategies
/// - Increment/decrement tag number
/// - Use reserved tag numbers
/// - Use very large tag numbers
///
/// # Example
/// ```text
/// INTEGER (tag=2): 02 01 7F
/// Mutated (tag=3): 03 01 7F (becomes BIT STRING - type mismatch)
/// Mutated (tag=30): 1E 01 7F (reserved)
/// ```text
pub fn corrupt_tag_number<R: Rand>(
    input: &[u8],
    _codec: Codec,
    rand: &mut R,
) -> Result<Vec<u8>, MutationError> {
    let mut tlv = Tlv::parse(input)?;

    let current_tag = tlv.tag[0] & 0x1F;

    if current_tag < 31 {
        // Low-tag-number form
        let choice = rand.next() as usize % 4;
        let new_tag = match choice {
            0 => (current_tag + 1) & 0x1F,             // Increment
            1 => current_tag.saturating_sub(1) & 0x1F, // Decrement
            2 => 15,                                   // Reserved tag
            _ => rand.next() as u8 & 0x1F,             // Random
        };

        tlv.tag[0] = (tlv.tag[0] & 0xE0) | new_tag;
    } else {
        // High-tag-number form: corrupt one random byte and bit.
        let byte_idx = 1 + rand.below(NonZeroUsize::new(tlv.tag.len() - 1).unwrap());
        let bit_idx = rand.below(NonZeroUsize::new(8).unwrap());
        tlv.tag[byte_idx] ^= 1 << bit_idx;
    }

    Ok(tlv.to_bytes())
}

/// Use invalid tag encoding
///
/// # Purpose
/// Tests decoder handling of malformed tag structures.
///
/// # Strategies
/// - Incomplete high-tag-number form
/// - Invalid continuation bytes
/// - Reserved patterns
///
/// # Example
/// ```text
/// Normal: 02 01 7F
/// Mutated: 9F 84 ... (high-tag-number form but missing terminator)
/// ```text
pub fn use_invalid_tag_encoding<R: Rand>(
    input: &[u8],
    _codec: Codec,
    rand: &mut R,
) -> Result<Vec<u8>, MutationError> {
    let mut tlv = Tlv::parse(input)?;

    // Convert to high-tag-number form with invalid encoding
    let tag_class = (tlv.tag[0] >> 6) & 0x03;
    let constructed = tlv.tag[0] & 0x20;

    // Create invalid high-tag-number form
    let first_byte = (tag_class << 6) | constructed | 0x1F;

    let choice = rand.next() as usize % 2;
    match choice {
        0 => {
            // Missing terminator - all continuation bytes have high bit set
            tlv.tag = vec![first_byte, 0x84, 0x85];
        }
        _ => {
            // Invalid sequence - mix of continuation bits
            tlv.tag = vec![first_byte, 0x42, 0x00];
        }
    }

    Ok(tlv.to_bytes())
}

/// Add extra tag bytes
///
/// # Purpose
/// Tests decoder handling of unexpectedly long tags.
///
/// # Example
/// ```text
/// Normal: 02 01 7F
/// Mutated: 02 02 01 7F (extra byte before length)
/// ```text
pub fn add_extra_tag_bytes<R: Rand>(
    input: &[u8],
    _codec: Codec,
    rand: &mut R,
) -> Result<Vec<u8>, MutationError> {
    let tlv = Tlv::parse(input)?;

    // Insert random bytes after tag
    let mut result = Vec::new();
    result.extend_from_slice(&tlv.tag);

    // Add 1-3 random bytes
    let num_extra = 1 + (rand.next() as usize % 3);
    for _ in 0..num_extra {
        result.push(rand.next() as u8);
    }

    result.extend_from_slice(&tlv.length);
    result.extend_from_slice(&tlv.value);

    Ok(result)
}
