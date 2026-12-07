//! INTEGER representation mutations - Non-minimal encodings
//!
//! This module implements padding mutations for INTEGER types that preserve
//! semantic value but use non-canonical encodings.

use libafl_bolts::rands::Rand;
use num_bigint::{BigInt, Sign};
use rasn::{types::Integer, Codec};
use std::num::NonZeroUsize;

use crate::encodings::asn1::{decode_with_codec, MutationError};

/// Add leading zero bytes to INTEGER encoding (non-minimal encoding)
///
/// # Purpose
/// Tests decoder robustness to non-minimal INTEGER encodings. According to X.690:
/// - BER: Allows non-minimal encoding (leading zeros for positive, 0xFF for negative)
/// - DER: REQUIRES minimal encoding (violations should be rejected)
///
/// # Examples
///
/// ## Positive Integer
/// ```text
/// Value: 127 (0x7F)
/// Minimal DER:  02 01 7F        (tag=02, len=1, value=7F)
/// Padded (1):   02 02 00 7F     (tag=02, len=2, value=00 7F)
/// Padded (2):   02 03 00 00 7F  (tag=02, len=3, value=00 00 7F)
/// ```text
///
/// ## Negative Integer
/// ```text
/// Value: -128 (0x80)
/// Minimal DER:  02 01 80        (tag=02, len=1, value=80)
/// Padded:       02 02 FF 80     (tag=02, len=2, value=FF 80)
/// ```text
///
/// # What This Tests
/// - Does the decoder accept non-minimal encodings? (BER: yes, DER: no)
/// - Does the decoder correctly strip leading zeros/ones?
/// - Are there any integer overflow issues when parsing padded values?
/// - Do different implementations handle padding consistently?
///
/// # Differential Testing Value
/// This mutation is particularly effective for finding disagreements between:
/// - Strict DER decoders vs. lenient BER decoders
/// - Hand-written parsers vs. library-based parsers
/// - Different interpretations of "minimal encoding"
pub fn add_leading_zeros<R: Rand>(
    input: &[u8],
    codec: Codec,
    rand: &mut R,
) -> Result<Vec<u8>, MutationError> {
    // Only applicable to BER/DER (PER doesn't use TLV encoding)
    if !matches!(codec, Codec::Ber | Codec::Der) {
        return Err(MutationError::UnsupportedCodec);
    }

    // Step 1: Decode the input to extract the integer value
    let value: Integer = decode_with_codec(input, codec)?;

    // Step 2: Convert to BigInt for byte manipulation
    let bigint: BigInt = BigInt::from(value);
    let sign = bigint.sign();

    // Step 3: Get the current byte representation (two's complement for negatives)
    let mut value_bytes = bigint.to_signed_bytes_be();

    // If empty (zero), use [0]
    if value_bytes.is_empty() {
        value_bytes = vec![0];
    }

    // Step 4: Determine padding byte based on sign
    // For positive: add 0x00 (doesn't change value)
    // For negative: add 0xFF (maintains two's complement)
    let padding_byte = match sign {
        Sign::Minus => 0xFF,
        _ => 0x00, // Plus or NoSign (zero)
    };

    // Step 5: Decide how many padding bytes to add (1-4)
    let num_padding_bytes = 1 + rand.below(NonZeroUsize::new(4).unwrap());

    // Step 6: Create padded value bytes
    let mut padded_value = vec![padding_byte; num_padding_bytes];
    padded_value.extend_from_slice(&value_bytes);

    // Step 7: Manually construct BER/DER encoding
    // We can't use rasn::encode here because it will produce minimal encoding
    // We need to manually build the TLV structure

    encode_ber_integer_with_value_bytes(&padded_value)
}

/// Add leading 0xFF bytes for negative integers (non-minimal encoding)
///
/// This is the complement to add_leading_zeros for negative numbers.
/// While add_leading_zeros can handle both positive and negative,
/// this function specifically targets negative values with explicit 0xFF padding.
pub fn add_leading_ones<R: Rand>(
    input: &[u8],
    codec: Codec,
    rand: &mut R,
) -> Result<Vec<u8>, MutationError> {
    if !matches!(codec, Codec::Ber | Codec::Der) {
        return Err(MutationError::UnsupportedCodec);
    }

    let value: Integer = decode_with_codec(input, codec)?;
    let bigint: BigInt = BigInt::from(value);

    // Only apply to negative numbers
    if bigint.sign() != Sign::Minus {
        return Err(MutationError::InvalidValue);
    }

    let value_bytes = bigint.to_signed_bytes_be();

    // Add 1-4 leading 0xFF bytes
    let num_padding_bytes = 1 + rand.below(NonZeroUsize::new(4).unwrap());
    let mut padded_value = vec![0xFF; num_padding_bytes];
    padded_value.extend_from_slice(&value_bytes);

    encode_ber_integer_with_value_bytes(&padded_value)
}

/// Use the longest possible encoding for the integer value
///
/// This tests the extreme case: maximum padding while still being technically valid BER.
/// Useful for finding buffer overflow issues or performance problems with very long encodings.
pub fn use_longest_encoding<R: Rand>(
    input: &[u8],
    codec: Codec,
    rand: &mut R,
) -> Result<Vec<u8>, MutationError> {
    if !matches!(codec, Codec::Ber | Codec::Der) {
        return Err(MutationError::UnsupportedCodec);
    }

    let value: Integer = decode_with_codec(input, codec)?;
    let bigint: BigInt = BigInt::from(value);
    let sign = bigint.sign();
    let value_bytes = bigint.to_signed_bytes_be();
    let padding_byte = if sign == Sign::Minus { 0xFF } else { 0x00 };

    // Stay well beyond the short-form boundary while varying allocation and
    // length-of-length behavior.
    let num_padding_bytes = 128 + rand.below(NonZeroUsize::new(385).unwrap());
    let mut padded_value = vec![padding_byte; num_padding_bytes];
    padded_value.extend_from_slice(&value_bytes);

    encode_ber_integer_with_value_bytes(&padded_value)
}

/// Manually encode BER/DER INTEGER with given value bytes
///
/// This function builds the TLV structure by hand to avoid rasn's automatic
/// minimal encoding. Structure:
///
/// ```text
/// [Tag: 1 byte] [Length: 1+ bytes] [Value: N bytes]
/// ```text
///
/// # Tag Byte (0x02)
/// - Class: Universal (00)
/// - Constructed: No (0)
/// - Tag number: 2 (00010)
/// - Result: 0000 0010 = 0x02
///
/// # Length Encoding
/// - Short form (< 128): length byte directly
/// - Long form (>= 128): 0x80 | num_octets, then length bytes (big-endian)
///
/// # Examples
/// ```text
/// Value: [0x7F] (1 byte)
/// Encoding: 02 01 7F
///
/// Value: [0x00, 0x7F] (2 bytes)
/// Encoding: 02 02 00 7F
///
/// Value: [0x01, 0x02, ...] (200 bytes)
/// Encoding: 02 81 C8 01 02 ...
///            ^  ^  ^
///            |  |  +-- Length value (200 = 0xC8)
///            |  +-- Number of length octets (1)
///            +-- Tag
/// ```text
pub fn encode_ber_integer_with_value_bytes(value_bytes: &[u8]) -> Result<Vec<u8>, MutationError> {
    let mut result = Vec::new();

    // Tag: INTEGER (universal class, primitive, tag number 2)
    const INTEGER_TAG: u8 = 0x02;
    result.push(INTEGER_TAG);

    // Length encoding
    let content_length = value_bytes.len();

    if content_length < 128 {
        // Short form: length fits in 7 bits
        result.push(content_length as u8);
    } else {
        // Long form: need multiple bytes for length
        // First, encode length as big-endian bytes (skip leading zeros)
        let length_bytes = content_length.to_be_bytes();
        let first_nonzero = length_bytes
            .iter()
            .position(|&b| b != 0)
            .unwrap_or(length_bytes.len() - 1);
        let length_bytes = &length_bytes[first_nonzero..];

        // Length-of-length byte: 0x80 | number_of_octets
        result.push(0x80 | length_bytes.len() as u8);

        // Length bytes
        result.extend_from_slice(length_bytes);
    }

    // Value bytes
    result.extend_from_slice(value_bytes);

    Ok(result)
}
