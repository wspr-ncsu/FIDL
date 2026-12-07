//! Semantic mutations for REAL types
//!
//! This module implements mutations for ASN.1 REAL types. REAL represents
//! floating-point values using the formula: m * b^e (mantissa * base^exponent).
//!
//! ## REAL in ASN.1
//!
//! REAL values can be encoded as:
//! - Zero (empty content)
//! - Special values: +infinity, -infinity
//! - Binary encoding: sign, base (2 or 10), exponent, mantissa
//! - Decimal encoding (character string)
//!
//! ## Mutation Purpose
//!
//! These mutations test:
//! - Handling of special values (infinity, zero)
//! - Edge cases (very small, very large values)
//! - Denormalized numbers
//! - Sign handling

use libafl_bolts::rands::Rand;
use rasn::prelude::TypeMetadata;
use rasn::Codec;
use std::num::NonZeroUsize;

use crate::encodings::asn1::strategies::RealSemanticStrategy;
use crate::encodings::asn1::structural::tlv::Tlv;
use crate::encodings::asn1::MutationError;

/// REAL tag in BER/DER encoding
const REAL_TAG: u8 = 0x09; // Universal tag 9

/// Special value: positive infinity
const PLUS_INFINITY: u8 = 0x40;

/// Special value: negative infinity
const MINUS_INFINITY: u8 = 0x41;

/// Apply semantic mutation to a REAL type
///
/// These mutations generate various floating-point edge cases and special values.
///
/// # Arguments
/// * `input_bytes` - The encoded REAL value
/// * `codec` - The codec being used
/// * `rand` - Random number generator
/// * `strategy` - The mutation strategy to apply
///
/// # Returns
/// * `Ok(Vec<u8>)` - Mutated REAL encoding
/// * `Err(MutationError)` - If operation fails
pub fn mutate<R: Rand>(
    _input_bytes: &[u8],
    _metadata: &TypeMetadata,
    _codec: Codec,
    rand: &mut R,
    strategy: RealSemanticStrategy,
) -> Result<Vec<u8>, MutationError> {
    // Apply mutation strategy
    match strategy {
        RealSemanticStrategy::PositiveInfinity => encode_positive_infinity(rand),
        RealSemanticStrategy::NegativeInfinity => encode_negative_infinity(rand),
        RealSemanticStrategy::PositiveZero => encode_zero(rand),
        RealSemanticStrategy::NegativeZero => encode_negative_zero(rand),
        RealSemanticStrategy::NotANumber => encode_nan(rand),
        RealSemanticStrategy::SmallPositive => encode_small_positive(rand),
        RealSemanticStrategy::SmallNegative => encode_small_negative(rand),
        RealSemanticStrategy::LargePositive => encode_large_positive(rand),
        RealSemanticStrategy::LargeNegative => encode_large_negative(rand),
        RealSemanticStrategy::Denormalized => encode_denormalized(rand),
    }
}

/// Encode a REAL content value with a randomized, non-minimal BER length.
fn encode_with_randomized_length<R: Rand>(
    content: &[u8],
    rand: &mut R,
) -> Result<Vec<u8>, MutationError> {
    let width = 1 + rand.below(NonZeroUsize::new(4).unwrap());
    let mut result = Vec::with_capacity(1 + width + content.len());
    result.push(REAL_TAG);
    result.extend_from_slice(&Tlv::encode_length_with_width(content.len(), width)?);
    result.extend_from_slice(content);
    Ok(result)
}

/// Encode positive infinity.
fn encode_positive_infinity<R: Rand>(rand: &mut R) -> Result<Vec<u8>, MutationError> {
    encode_with_randomized_length(&[PLUS_INFINITY], rand)
}

/// Encode negative infinity.
fn encode_negative_infinity<R: Rand>(rand: &mut R) -> Result<Vec<u8>, MutationError> {
    encode_with_randomized_length(&[MINUS_INFINITY], rand)
}

/// Encode positive zero with empty content and a randomized length form.
fn encode_zero<R: Rand>(rand: &mut R) -> Result<Vec<u8>, MutationError> {
    encode_with_randomized_length(&[], rand)
}

/// Encode a non-standard negative zero with randomized exponent and mantissa widths.
fn encode_negative_zero<R: Rand>(rand: &mut R) -> Result<Vec<u8>, MutationError> {
    let exponent_len = 1 + rand.below(NonZeroUsize::new(3).unwrap());
    let mantissa_len = 1 + rand.below(NonZeroUsize::new(4).unwrap());
    let info = 0xC0 | (exponent_len as u8 - 1);

    let mut content = Vec::with_capacity(1 + exponent_len + mantissa_len);
    content.push(info);
    content.resize(content.len() + exponent_len + mantissa_len, 0);

    let mut result = vec![REAL_TAG];
    result.extend_from_slice(&Tlv::encode_length(content.len()));
    result.extend_from_slice(&content);
    Ok(result)
}

/// Encode a randomized reserved special-value byte as a NaN-like value.
fn encode_nan<R: Rand>(rand: &mut R) -> Result<Vec<u8>, MutationError> {
    let reserved = 0x42 + rand.below(NonZeroUsize::new(0x3e).unwrap()) as u8;
    encode_with_randomized_length(&[reserved], rand)
}

/// Encode a very small positive number
fn encode_small_positive<R: Rand>(rand: &mut R) -> Result<Vec<u8>, MutationError> {
    // Binary encoding with very negative exponent
    // Info byte: 0x80 = binary, positive, base 2, 1 byte exponent
    let info = 0x80u8;

    // Very negative exponent (close to minimum)
    let exponent = 0x80u8.wrapping_add((rand.next() as u8) % 50); // -128 to -78

    // Small mantissa
    let mantissa = 1 + (rand.next() as u8 % 10);

    Ok(vec![REAL_TAG, 0x03, info, exponent, mantissa])
}

/// Encode a very small negative number
fn encode_small_negative<R: Rand>(rand: &mut R) -> Result<Vec<u8>, MutationError> {
    // Info byte: 0xC0 = binary, negative, base 2, 1 byte exponent
    let info = 0xC0u8;

    // Very negative exponent
    let exponent = 0x80u8.wrapping_add((rand.next() as u8) % 50);

    // Small mantissa
    let mantissa = 1 + (rand.next() as u8 % 10);

    Ok(vec![REAL_TAG, 0x03, info, exponent, mantissa])
}

/// Encode a very large positive number
fn encode_large_positive<R: Rand>(rand: &mut R) -> Result<Vec<u8>, MutationError> {
    // Binary encoding with very positive exponent
    // Info byte: 0x80 = binary, positive, base 2, 1 byte exponent
    let info = 0x80u8;

    // Large positive exponent
    let exponent = 50 + (rand.next() as u8 % 76); // 50 to 125

    // Large mantissa
    let mantissa_size = 2 + rand.below(NonZeroUsize::new(3).unwrap());
    let mut mantissa = Vec::with_capacity(mantissa_size);
    for _ in 0..mantissa_size {
        mantissa.push(rand.next() as u8);
    }
    // Ensure mantissa doesn't start with 0
    if mantissa[0] == 0 {
        mantissa[0] = 1;
    }

    let mut result = vec![REAL_TAG, (2 + mantissa.len()) as u8, info, exponent];
    result.extend_from_slice(&mantissa);

    Ok(result)
}

/// Encode a very large negative number
fn encode_large_negative<R: Rand>(rand: &mut R) -> Result<Vec<u8>, MutationError> {
    // Info byte: 0xC0 = binary, negative, base 2, 1 byte exponent
    let info = 0xC0u8;

    // Large positive exponent
    let exponent = 50 + (rand.next() as u8 % 76);

    // Large mantissa
    let mantissa_size = 2 + rand.below(NonZeroUsize::new(3).unwrap());
    let mut mantissa = Vec::with_capacity(mantissa_size);
    for _ in 0..mantissa_size {
        mantissa.push(rand.next() as u8);
    }
    if mantissa[0] == 0 {
        mantissa[0] = 1;
    }

    let mut result = vec![REAL_TAG, (2 + mantissa.len()) as u8, info, exponent];
    result.extend_from_slice(&mantissa);

    Ok(result)
}

/// Encode a denormalized number (subnormal)
fn encode_denormalized<R: Rand>(rand: &mut R) -> Result<Vec<u8>, MutationError> {
    // Denormalized numbers have the smallest possible exponent
    // and a mantissa with leading zeros

    // Info byte: 0x80 = binary, positive, base 2, 2 byte exponent
    let info = 0x81u8; // 2-byte exponent

    // Minimum exponent for IEEE 754 double: -1022
    // In two's complement: 0xFC02
    let exponent = [0xFC, 0x02];

    // Mantissa with leading zeros (small value)
    let mantissa = [0x00, 0x00, 0x01]; // Very small mantissa

    // Randomly flip sign
    let actual_info = if rand.next() & 1 == 0 {
        info
    } else {
        info | 0x40 // Set negative bit
    };

    let mut result = vec![
        REAL_TAG,
        (1 + exponent.len() + mantissa.len()) as u8,
        actual_info,
    ];
    result.extend_from_slice(&exponent);
    result.extend_from_slice(&mantissa);

    Ok(result)
}
