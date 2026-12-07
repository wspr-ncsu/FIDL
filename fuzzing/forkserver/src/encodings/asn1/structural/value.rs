//! Value-level structural mutations
//!
//! These mutations modify the value bytes directly without regard to
//! the semantic meaning, testing raw byte handling.

use libafl_bolts::rands::Rand;
use rasn::Codec;

use super::tlv::Tlv;
use crate::encodings::asn1::MutationError;

/// Flip random bits in value
///
/// # Purpose
/// Classic bit-flipping mutation at the value level.
///
/// # Example
/// ```text
/// Original: 02 03 01 02 03
/// Mutated:  02 03 01 06 03 (flipped bit in second value byte)
/// ```
pub fn flip_random_bits<R: Rand>(
    input: &[u8],
    _codec: Codec,
    rand: &mut R,
) -> Result<Vec<u8>, MutationError> {
    let mut tlv = Tlv::parse(input)?;

    if tlv.value.is_empty() {
        return Err(MutationError::InvalidValue);
    }

    // Flip 1-3 random bits
    let num_flips = 1 + (rand.next() as usize % 3);

    for _ in 0..num_flips {
        let byte_idx = rand.next() as usize % tlv.value.len();
        let bit_idx = rand.next() as usize % 8;
        tlv.value[byte_idx] ^= 1 << bit_idx;
    }

    Ok(tlv.to_bytes())
}

/// Replace value with random bytes
///
/// # Purpose
/// Tests decoder handling of completely invalid value content.
///
/// # Example
/// ```text
/// Original: 02 03 01 02 03
/// Mutated:  02 03 7F 3A C5 (random bytes)
/// ```
pub fn replace_with_random_bytes<R: Rand>(
    input: &[u8],
    _codec: Codec,
    rand: &mut R,
) -> Result<Vec<u8>, MutationError> {
    let mut tlv = Tlv::parse(input)?;

    if tlv.value.is_empty() {
        return Err(MutationError::InvalidValue);
    }

    // Replace all value bytes with random
    for byte in &mut tlv.value {
        *byte = rand.next() as u8;
    }

    Ok(tlv.to_bytes())
}

/// Insert random bytes into value
///
/// # Purpose
/// Tests decoder handling of extra bytes in value field.
/// Length is updated to match.
///
/// # Example
/// ```text
/// Original: 02 03 01 02 03
/// Mutated:  02 05 01 7F 02 8A 03 (inserted 2 random bytes)
/// ```
pub fn insert_random_bytes<R: Rand>(
    input: &[u8],
    _codec: Codec,
    rand: &mut R,
) -> Result<Vec<u8>, MutationError> {
    let mut tlv = Tlv::parse(input)?;

    // Insert 1-5 random bytes at random position
    let num_insert = 1 + (rand.next() as usize % 5);
    let insert_pos = if tlv.value.is_empty() {
        0
    } else {
        rand.next() as usize % (tlv.value.len() + 1)
    };

    let mut new_value = Vec::new();
    new_value.extend_from_slice(&tlv.value[..insert_pos]);
    for _ in 0..num_insert {
        new_value.push(rand.next() as u8);
    }
    new_value.extend_from_slice(&tlv.value[insert_pos..]);

    tlv.value = new_value;

    // Update length to match new value
    tlv.length = Tlv::encode_length(tlv.value.len());

    Ok(tlv.to_bytes())
}

/// Delete random bytes from value
///
/// # Purpose
/// Tests decoder handling of incomplete value content.
/// Length is updated to match.
///
/// # Example
/// ```text
/// Original: 02 05 01 02 03 04 05
/// Mutated:  02 03 01 03 05 (deleted bytes at indices 1 and 3)
/// ```
pub fn delete_random_bytes<R: Rand>(
    input: &[u8],
    _codec: Codec,
    rand: &mut R,
) -> Result<Vec<u8>, MutationError> {
    let mut tlv = Tlv::parse(input)?;

    if tlv.value.len() < 2 {
        return Err(MutationError::InvalidValue);
    }

    // Delete 1 to 50% of bytes
    let max_delete = (tlv.value.len() / 2).max(1);
    let num_delete = 1 + (rand.next() as usize % max_delete);

    for _ in 0..num_delete {
        if tlv.value.is_empty() {
            break;
        }
        let idx = rand.next() as usize % tlv.value.len();
        tlv.value.remove(idx);
    }

    // Update length
    tlv.length = Tlv::encode_length(tlv.value.len());

    Ok(tlv.to_bytes())
}

/// Set all value bytes to zero
///
/// # Purpose
/// Tests decoder handling of all-zero value.
///
/// # Example
/// ```text
/// Original: 02 03 01 02 03
/// Mutated:  02 03 00 00 00
/// ```
pub fn set_value_to_zeros<R: Rand>(
    input: &[u8],
    _codec: Codec,
    rand: &mut R,
) -> Result<Vec<u8>, MutationError> {
    let mut tlv = Tlv::parse(input)?;
    if tlv.value.is_empty() {
        return Err(MutationError::InvalidValue);
    }
    tlv.value.fill(0x00);
    tlv.length = Tlv::encode_randomized_length(tlv.value.len(), rand)?;
    Ok(tlv.to_bytes())
}

/// Set all value bytes to 0xFF
///
/// # Purpose
/// Tests decoder handling of all-ones value.
///
/// # Example
/// ```text
/// Original: 02 03 01 02 03
/// Mutated:  02 03 FF FF FF
/// ```
pub fn set_value_to_ones<R: Rand>(
    input: &[u8],
    _codec: Codec,
    rand: &mut R,
) -> Result<Vec<u8>, MutationError> {
    let mut tlv = Tlv::parse(input)?;
    if tlv.value.is_empty() {
        return Err(MutationError::InvalidValue);
    }
    tlv.value.fill(0xFF);
    tlv.length = Tlv::encode_randomized_length(tlv.value.len(), rand)?;
    Ok(tlv.to_bytes())
}

/// Duplicate part of value
///
/// # Purpose
/// Tests decoder handling of repeated patterns in value.
/// Length is updated to match.
///
/// # Example
/// ```text
/// Original: 02 03 01 02 03
/// Mutated:  02 05 01 02 01 02 03 (duplicated first 2 bytes)
/// ```
pub fn duplicate_value_bytes<R: Rand>(
    input: &[u8],
    _codec: Codec,
    rand: &mut R,
) -> Result<Vec<u8>, MutationError> {
    let mut tlv = Tlv::parse(input)?;

    if tlv.value.len() < 2 {
        return Err(MutationError::InvalidValue);
    }

    // Pick a random range to duplicate
    let start = rand.next() as usize % tlv.value.len();
    let max_len = (tlv.value.len() - start).min(10);
    let length = 1 + (rand.next() as usize % max_len);

    let duplicate = tlv.value[start..start + length].to_vec();

    // Insert duplicate at random position
    let insert_pos = rand.next() as usize % (tlv.value.len() + 1);

    let mut new_value = Vec::new();
    new_value.extend_from_slice(&tlv.value[..insert_pos]);
    new_value.extend_from_slice(&duplicate);
    new_value.extend_from_slice(&tlv.value[insert_pos..]);

    tlv.value = new_value;
    tlv.length = Tlv::encode_length(tlv.value.len());

    Ok(tlv.to_bytes())
}
