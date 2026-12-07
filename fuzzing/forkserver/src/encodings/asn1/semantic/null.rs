//! Semantic mutations for NULL types
//!
//! This module implements mutations for ASN.1 NULL types. NULL values should
//! always have zero length in valid encodings. These mutations test implementation
//! handling of malformed NULL encodings with non-zero length.
//!
//! ## ASN.1 NULL Encoding
//!
//! According to X.690, NULL is encoded as:
//! - Tag: 0x05 (Universal class, primitive, tag number 5)
//! - Length: 0x00 (always zero)
//! - Contents: empty (no bytes)
//!
//! Valid encoding: `05 00`
//!
//! ## Mutation Purpose
//!
//! These mutations test:
//! - Whether implementations reject non-zero length NULL
//! - Whether implementations correctly ignore unexpected content
//! - Buffer handling when unexpected content is present

use libafl_bolts::rands::Rand;
use rasn::prelude::TypeMetadata;
use rasn::Codec;
use std::num::NonZeroUsize;

use crate::encodings::asn1::strategies::NullSemanticStrategy;
use crate::encodings::asn1::MutationError;

/// NULL tag in BER/DER encoding
const NULL_TAG: u8 = rasn::prelude::Tag::NULL.value as u8;

/// Apply semantic mutation to a NULL type
///
/// Since NULL has no semantic content to mutate, all mutations here
/// produce malformed encodings with non-zero length.
///
/// # Arguments
/// * `input_bytes` - The encoded NULL value (should be `05 00`)
/// * `codec` - The codec being used (only BER/DER supported)
/// * `rand` - Random number generator
/// * `strategy` - The mutation strategy to apply
///
/// # Returns
/// * `Ok(Vec<u8>)` - Malformed NULL encoding with non-zero length
/// * `Err(MutationError)` - If codec is not supported
pub fn mutate<R: Rand>(
    _input_bytes: &[u8],
    _metadata: &TypeMetadata,
    _codec: Codec,
    rand: &mut R,
    strategy: NullSemanticStrategy,
) -> Result<Vec<u8>, MutationError> {
    // Apply mutation strategy
    match strategy {
        NullSemanticStrategy::NonEmptyShort => encode_non_empty_null_short(rand),
        NullSemanticStrategy::NonEmptyLong => encode_non_empty_null_long(rand),
        NullSemanticStrategy::NonEmptyRandom => encode_non_empty_null_random(rand),
        NullSemanticStrategy::MutateTag => encode_random_tag(rand),
    }
}

fn encode_random_tag<R: Rand>(rand: &mut R) -> Result<Vec<u8>, MutationError> {
    Ok(vec![rand.next() as u8, 0x01, rand.next() as u8])
}

/// Encode NULL with 1 byte payload (0x00)
///
/// # Example
/// ```text
/// Valid:   05 00
/// Mutated: 05 01 00  (length=1, content=0x00)
/// ```
fn encode_non_empty_null_short<R: Rand>(rand: &mut R) -> Result<Vec<u8>, MutationError> {
    Ok(vec![NULL_TAG, 0x01, rand.next() as u8])
}

/// Encode NULL with multiple bytes of random payload
///
/// # Example
/// ```text
/// Valid:   05 00
/// Mutated: 05 05 41 42 43 44 45  (length=5, content="ABCDE")
/// ```
fn encode_non_empty_null_long<R: Rand>(rand: &mut R) -> Result<Vec<u8>, MutationError> {
    // Generate 5-20 bytes of random content
    let len = 5 + rand.below(NonZeroUsize::new(16).unwrap());
    let mut result = vec![NULL_TAG, len as u8];

    for _ in 0..len {
        result.push(rand.next() as u8);
    }

    Ok(result)
}

/// Encode NULL with random length (1-255) and random payload
///
/// Tests edge cases with various payload sizes and content.
fn encode_non_empty_null_random<R: Rand>(rand: &mut R) -> Result<Vec<u8>, MutationError> {
    let len = 1 + rand.below(NonZeroUsize::new(255).unwrap());
    let mut result = vec![NULL_TAG, len as u8];

    for _ in 0..len {
        result.push(rand.next() as u8);
    }

    Ok(result)
}
