//! Length-level structural mutations
//!
//! These mutations modify the length encoding of BER/DER structures to test
//! length parsing robustness and buffer handling.

use libafl_bolts::rands::Rand;
use rasn::Codec;

use super::tlv::Tlv;
use crate::encodings::asn1::MutationError;

/// Use incorrect length value
///
/// # Purpose
/// Tests decoder handling of length/value mismatches.
///
/// # Strategies
/// - Length too large (indicates more bytes than available)
/// - Length too small (doesn't cover all value bytes)
/// - Length = 0 for non-empty value
///
/// # Example
/// ```text
/// Original: 02 03 01 02 03
/// Too large: 02 05 01 02 03 (says 5 bytes but only 3 available)
/// Too small: 02 01 01 02 03 (says 1 byte but 3 provided)
/// ```text
pub fn use_incorrect_length<R: Rand>(
    input: &[u8],
    _codec: Codec,
    rand: &mut R,
) -> Result<Vec<u8>, MutationError> {
    let mut tlv = Tlv::parse(input)?;

    let current_length = tlv.value.len();
    if current_length == 0 {
        return Err(MutationError::InvalidValue);
    }

    let choice = rand.next() as usize % 3;
    let new_length = match choice {
        0 => current_length + 1 + (rand.next() as usize % 10), // Too large
        1 => {
            current_length.saturating_sub(1 + (rand.next() as usize % (current_length - 1).max(1)))
        } // Too small
        _ => 0,                                                // Zero length
    };

    // Re-encode length
    tlv.length = Tlv::encode_length(new_length);

    Ok(tlv.to_bytes())
}

/// Use non-minimal length encoding
///
/// # Purpose
/// Tests DER compliance - DER requires minimal length encoding.
/// Valid BER but invalid DER.
///
/// # Example
/// ```text
/// Minimal (DER): 02 7F [127 bytes]
/// Non-minimal (BER): 02 81 7F [127 bytes] (uses long form unnecessarily)
/// ```text
pub fn use_non_minimal_length<R: Rand>(
    input: &[u8],
    _codec: Codec,
    rand: &mut R,
) -> Result<Vec<u8>, MutationError> {
    let mut tlv = Tlv::parse(input)?;
    tlv.length = Tlv::encode_randomized_length(tlv.value.len(), rand)?;
    Ok(tlv.to_bytes())
}

/// Use indefinite length form
///
/// # Purpose
/// Tests decoder handling of indefinite length (0x80).
/// Valid in BER but forbidden in DER.
///
/// # Example
/// ```text
/// Definite: 30 05 02 01 0A 02 00
/// Indefinite: 30 80 02 01 0A 02 00 00 00
/// ```text
pub fn use_indefinite_length<R: Rand>(
    input: &[u8],
    _codec: Codec,
    rand: &mut R,
) -> Result<Vec<u8>, MutationError> {
    let tlv = Tlv::parse(input)?;
    let eoc_pairs = 1 + rand.below(std::num::NonZeroUsize::new(4).unwrap());

    let mut result = Vec::with_capacity(tlv.tag.len() + 1 + tlv.value.len() + eoc_pairs * 2);
    result.extend_from_slice(&tlv.tag);
    result.push(0x80);
    result.extend_from_slice(&tlv.value);
    for _ in 0..eoc_pairs {
        result.extend_from_slice(&[0x00, 0x00]);
    }
    Ok(result)
}

/// Use overly long length encoding
///
/// # Purpose
/// Tests decoder handling of unnecessarily long length fields.
/// E.g., using 4 bytes to encode a length that fits in 1 byte.
///
/// # Example
/// ```text
/// Normal: 02 05 01 02 03 04 05
/// Overly long: 02 84 00 00 00 05 01 02 03 04 05
/// ```text
pub fn use_overly_long_length_encoding<R: Rand>(
    input: &[u8],
    _codec: Codec,
    rand: &mut R,
) -> Result<Vec<u8>, MutationError> {
    let mut tlv = Tlv::parse(input)?;

    let length = tlv.value.len();

    // Use 2-4 bytes to encode the length (even if 1 byte would suffice)
    let num_bytes = 2 + (rand.next() as usize % 3);

    let length_bytes = length.to_be_bytes();
    let start_idx = 8 - num_bytes;

    let mut new_length = vec![0x80 | num_bytes as u8];
    new_length.extend_from_slice(&length_bytes[start_idx..]);

    tlv.length = new_length;

    Ok(tlv.to_bytes())
}

/// Truncate value to mismatch length
///
/// # Purpose
/// Tests decoder handling when actual value bytes don't match the length.
///
/// # Example
/// ```text
/// Original: 02 05 01 02 03 04 05
/// Truncated: 02 05 01 02 03 (length says 5 but only 3 provided)
/// ```text
pub fn truncate_value<R: Rand>(
    input: &[u8],
    _codec: Codec,
    rand: &mut R,
) -> Result<Vec<u8>, MutationError> {
    let mut tlv = Tlv::parse(input)?;

    if tlv.value.is_empty() {
        return Err(MutationError::InvalidValue);
    }

    // Truncate value by 1-50% of its length
    let remove_count = 1 + (rand.next() as usize % (tlv.value.len() / 2 + 1));
    let new_len = tlv.value.len().saturating_sub(remove_count);

    tlv.value.truncate(new_len);

    // Keep original length encoding (creates mismatch)

    Ok(tlv.to_bytes())
}

/// Extend value beyond length
///
/// # Purpose
/// Tests decoder handling when extra bytes appear after the declared length.
///
/// # Example
/// ```text
/// Original: 02 03 01 02 03
/// Extended: 02 03 01 02 03 04 05 06 (extra bytes after length)
/// ```text
pub fn extend_value_beyond_length<R: Rand>(
    input: &[u8],
    _codec: Codec,
    rand: &mut R,
) -> Result<Vec<u8>, MutationError> {
    let tlv = Tlv::parse(input)?;

    // Add 1-10 extra bytes
    let extra_count = 1 + (rand.next() as usize % 10);

    let mut result = tlv.to_bytes();
    for _ in 0..extra_count {
        result.push(rand.next() as u8);
    }

    Ok(result)
}
