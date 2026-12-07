//! Semantic mutations for BOOLEAN types
//!
//! This module implements mutations for ASN.1 BOOLEAN types. According to X.690:
//! - BER: FALSE is 0x00, TRUE is any non-zero value
//! - DER: FALSE is 0x00, TRUE must be 0xFF (canonical)
//!
//! These mutations test decoder handling of various TRUE encodings.
//!
//! ## ASN.1 BOOLEAN Encoding
//!
//! ```text
//! Tag: 0x01 (Universal class, primitive, tag number 1)
//! Length: 0x01 (always 1 byte)
//! Contents: 0x00 for FALSE, 0xFF for TRUE (DER), any non-zero for TRUE (BER)
//! ```
//!
//! ## Mutation Purpose
//!
//! These mutations test:
//! - Whether DER decoders reject non-canonical TRUE (not 0xFF)
//! - Whether implementations correctly treat any non-zero as TRUE
//! - Consistency across different TRUE value representations

use libafl_bolts::rands::Rand;
use rasn::prelude::TypeMetadata;
use rasn::Codec;

use crate::encodings::asn1::strategies::BooleanSemanticStrategy;
use crate::encodings::asn1::MutationError;

/// BOOLEAN tag in BER/DER encoding
const BOOLEAN_TAG: u8 = 0x01;

/// Apply semantic mutation to a BOOLEAN type
///
/// These mutations produce valid BER encodings that may be rejected by
/// strict DER decoders. They test consistency of TRUE interpretation.
///
/// # Arguments
/// * `input_bytes` - The encoded BOOLEAN value
/// * `codec` - The codec being used (only BER/DER supported)
/// * `rand` - Random number generator
/// * `strategy` - The mutation strategy to apply
///
/// # Returns
/// * `Ok(Vec<u8>)` - BOOLEAN encoding with non-canonical TRUE value
/// * `Err(MutationError)` - If input is FALSE or codec not supported
pub fn mutate<R: Rand>(
    _input_bytes: &[u8],
    _metadata: &TypeMetadata,
    _codec: Codec,
    rand: &mut R,
    strategy: BooleanSemanticStrategy,
) -> Result<Vec<u8>, MutationError> {
    // Apply mutation strategy
    match strategy {
        BooleanSemanticStrategy::TrueRandomNonZero => {
            // Generate random non-zero byte (1-255)
            let value = 1 + (rand.next() as u8 % 255);
            encode_boolean_with_value(value)
        }
        BooleanSemanticStrategy::RandomLength => {
            let length = rand.next() as u8 % 255;
            encode_boolean_with_value_with_length(length, rand)
        }
    }
}

/// Encode BOOLEAN with specified value byte
///
/// # Examples
/// ```text
/// FALSE (canonical):     01 01 00
/// TRUE (canonical DER):  01 01 FF
/// TRUE (non-canonical):  01 01 01
/// TRUE (non-canonical):  01 01 42
/// ```
fn encode_boolean_with_value(value_byte: u8) -> Result<Vec<u8>, MutationError> {
    Ok(vec![BOOLEAN_TAG, 0x01, value_byte])
}

fn encode_boolean_with_value_with_length<R: Rand>(
    length: u8,
    rand: &mut R,
) -> Result<Vec<u8>, MutationError> {
    let mut content = vec![BOOLEAN_TAG, length];
    for _ in 0..length {
        content.push(rand.next() as u8);
    }
    Ok(content)
}
