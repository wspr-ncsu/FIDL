//! BOOLEAN representation mutations - Non-canonical encodings
//!
//! This module implements mutations for BOOLEAN types that preserve semantic
//! value but use different encoding representations.

use libafl_bolts::rands::Rand;
use rasn::Codec;
use std::num::NonZeroUsize;

use crate::encodings::asn1::{decode_with_codec, MutationError};

/// Use non-canonical TRUE encoding
///
/// # Purpose
/// Tests decoder handling of non-canonical BOOLEAN encodings. According to X.690:
/// - BER: Any non-zero value means TRUE
/// - DER: TRUE must be encoded as 0xFF (canonical)
///
/// # Examples
///
/// ## TRUE
/// ```text
/// Canonical DER: 01 01 FF    (tag=01, len=1, value=FF)
/// Non-canonical: 01 01 01    (tag=01, len=1, value=01) - valid BER
/// Non-canonical: 01 01 7F    (tag=01, len=1, value=7F) - valid BER
/// Non-canonical: 01 01 42    (tag=01, len=1, value=42) - valid BER
/// ```
///
/// ## FALSE
/// ```text
/// Only valid:    01 01 00    (tag=01, len=1, value=00)
/// ```
///
/// # What This Tests
/// - Does the decoder accept non-canonical TRUE encodings? (BER: yes, DER: no)
/// - Does the decoder interpret any non-zero as TRUE?
/// - Are there any issues with specific TRUE values?
/// - Do different implementations handle non-canonical booleans consistently?
///
/// # Differential Testing Value
/// This mutation finds disagreements between:
/// - Strict DER decoders vs. lenient BER decoders
/// - Implementations that check for exact 0xFF vs. any non-zero
/// - Parsers with different TRUE value interpretation
pub fn use_non_canonical_true<R: Rand>(
    input: &[u8],
    codec: Codec,
    rand: &mut R,
) -> Result<Vec<u8>, MutationError> {
    if !matches!(codec, Codec::Ber | Codec::Der) {
        return Err(MutationError::UnsupportedCodec);
    }

    let value: bool = decode_with_codec(input, codec)?;
    if !value {
        return Err(MutationError::InvalidValue);
    }

    const EDGE_VALUES: [u8; 8] = [0x01, 0x02, 0x7e, 0x7f, 0x80, 0x81, 0xfd, 0xfe];
    let idx = rand.below(NonZeroUsize::new(EDGE_VALUES.len()).unwrap());
    encode_ber_boolean_with_value_byte(EDGE_VALUES[idx])
}

/// Use arbitrary non-zero value for TRUE
///
/// # Purpose
/// Tests decoder robustness to various TRUE encodings beyond the common 0x01.
/// This can reveal implementations that:
/// - Only check for specific values (0xFF, 0x01)
/// - Have issues with certain byte values
/// - Incorrectly handle edge cases
///
/// # Examples
/// ```text
/// Canonical:  01 01 FF
/// Arbitrary:  01 01 2A  (any random non-zero)
/// Arbitrary:  01 01 80  (high bit set)
/// Arbitrary:  01 01 7F  (max positive signed byte)
/// ```
pub fn use_arbitrary_value<R: Rand>(
    input: &[u8],
    codec: Codec,
    rand: &mut R,
) -> Result<Vec<u8>, MutationError> {
    if !matches!(codec, Codec::Ber | Codec::Der) {
        return Err(MutationError::UnsupportedCodec);
    }

    // Decode to verify it's a boolean and get the value
    let value: bool = decode_with_codec(input, codec)?;

    // Only mutate TRUE values
    if !value {
        return Err(MutationError::InvalidValue);
    }

    // Generate random non-zero byte
    let mut byte = rand.next() as u8;
    // Ensure it's non-zero (if we got 0, use 1 instead)
    if byte == 0 {
        byte = 1;
    }

    encode_ber_boolean_with_value_byte(byte)
}

/// Manually encode BER/DER BOOLEAN with given value byte
///
/// Structure:
/// ```text
/// [Tag: 1 byte] [Length: 1 byte] [Value: 1 byte]
/// ```
///
/// # Tag Byte (0x01)
/// - Class: Universal (00)
/// - Constructed: No (0)
/// - Tag number: 1 (00001)
/// - Result: 0000 0001 = 0x01
///
/// # Length
/// - Always 0x01 (1 byte)
///
/// # Value
/// - FALSE: 0x00
/// - TRUE (canonical DER): 0xFF
/// - TRUE (valid BER): Any non-zero byte
///
/// # Examples
/// ```text
/// FALSE:           01 01 00
/// TRUE (DER):      01 01 FF
/// TRUE (BER):      01 01 01
/// TRUE (BER):      01 01 42
/// ```
fn encode_ber_boolean_with_value_byte(value_byte: u8) -> Result<Vec<u8>, MutationError> {
    const BOOLEAN_TAG: u8 = 0x01;
    const LENGTH: u8 = 0x01;

    Ok(vec![BOOLEAN_TAG, LENGTH, value_byte])
}
