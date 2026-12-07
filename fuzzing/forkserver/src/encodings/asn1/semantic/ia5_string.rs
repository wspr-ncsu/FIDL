//! Semantic mutations for IA5String types
//!
//! This module implements mutations for IA5String that test handling of
//! non-ASCII bytes. IA5String should only contain ASCII characters (0x00-0x7F).
//!
//! ## IA5String in ASN.1
//!
//! IA5String (International Alphabet 5) is equivalent to ASCII. It supports
//! all characters in the range 0x00-0x7F. This includes:
//! - Control characters (0x00-0x1F)
//! - Printable ASCII (0x20-0x7E)
//! - DEL (0x7F)
//!
//! Bytes 0x80-0xFF are NOT allowed in IA5String.
//!
//! ## Mutation Purpose
//!
//! These mutations test:
//! - Whether implementations reject high-bit bytes
//! - Consistency in handling invalid IA5String content
//! - Error reporting for character set violations

use libafl_bolts::rands::Rand;
use rasn::prelude::TypeMetadata;
use rasn::types::Ia5String;
use rasn::Codec;
use regex::Regex;
use std::num::NonZeroUsize;

use crate::encodings::asn1::semantic::string::{get_pattern_constraint, get_permitted_alphabet};
use crate::encodings::asn1::strategies::Ia5StringSemanticStrategy;
use crate::encodings::asn1::{decode_with_codec, encode_with_codec, get_size_range, MutationError};

/// Apply semantic mutation to an IA5String type
///
/// These mutations insert bytes outside the valid ASCII range (0x00-0x7F)
/// to test character set validation.
///
/// # Arguments
/// * `input_bytes` - The encoded IA5String value
/// * `codec` - The codec being used
/// * `rand` - Random number generator
/// * `strategy` - The mutation strategy to apply
///
/// # Returns
/// * `Ok(Vec<u8>)` - Mutated encoding with invalid bytes
/// * `Err(MutationError)` - If decode fails
pub fn mutate<R: Rand>(
    input_bytes: &[u8],
    metadata: &TypeMetadata,
    codec: Codec,
    rand: &mut R,
    strategy: Ia5StringSemanticStrategy,
) -> Result<Vec<u8>, MutationError> {
    // Decode as IA5String to verify input is valid
    let current: Ia5String = decode_with_codec(input_bytes, codec)?;
    let mut bytes = current.as_iso646_bytes().to_vec();

    // Apply mutation strategy
    match strategy {
        Ia5StringSemanticStrategy::InsertHighBytes => {
            insert_high_bytes(&mut bytes, rand);
        }
        Ia5StringSemanticStrategy::AllHighBytes => {
            replace_all_with_high_bytes(&mut bytes, rand);
        }
        Ia5StringSemanticStrategy::MixedValidInvalid => {
            create_mixed_content(&mut bytes, rand);
        }
        Ia5StringSemanticStrategy::SizeConstraintBoundary => {
            let size_range = get_size_range(metadata);
            if let Some((min_opt, max_opt)) = size_range {
                if let (Some(min), Some(max)) = (min_opt, max_opt) {
                    apply_size_constraint_boundary(&mut bytes, rand, min, max);
                } else {
                    return Err(MutationError::InvalidValue);
                }
            } else {
                return Err(MutationError::InvalidValue);
            }
        }
        Ia5StringSemanticStrategy::AlphabetConstraintBoundary => {
            if let Some(alpha) = get_permitted_alphabet(metadata) {
                apply_alphabet_constraint_boundary(&mut bytes, rand, alpha);
            } else {
                return Err(MutationError::InvalidValue);
            }
        }
        Ia5StringSemanticStrategy::PatternConstraintBoundary => {
            if let Some(pattern) = get_pattern_constraint(metadata) {
                apply_pattern_constraint_boundary(&mut bytes, rand, pattern);
            } else {
                return Err(MutationError::InvalidValue);
            }
        }
    }

    // Encode directly as raw bytes with IA5String tag
    // We can't use rasn's Ia5String::from since it validates content
    encode_ia5_string_raw(&bytes, codec)
}

/// Insert high-bit bytes (0x80-0xFF) at random positions
fn insert_high_bytes<R: Rand>(bytes: &mut Vec<u8>, rand: &mut R) {
    let count = 1 + rand.below(NonZeroUsize::new(5).unwrap());

    for _ in 0..count {
        // Generate byte with high bit set (0x80-0xFF)
        let high_byte = 0x80 | (rand.next() as u8 & 0x7F);

        if bytes.is_empty() {
            bytes.push(high_byte);
        } else {
            let pos = rand.below(NonZeroUsize::new(bytes.len() + 1).unwrap());
            bytes.insert(pos, high_byte);
        }
    }
}

/// Replace all bytes with high-bit bytes
fn replace_all_with_high_bytes<R: Rand>(bytes: &mut Vec<u8>, rand: &mut R) {
    if bytes.is_empty() {
        // Generate some high-bit bytes if input is empty
        let count = 3 + rand.below(NonZeroUsize::new(5).unwrap());
        for _ in 0..count {
            bytes.push(0x80 | (rand.next() as u8 & 0x7F));
        }
    } else {
        for byte in bytes.iter_mut() {
            *byte = 0x80 | (rand.next() as u8 & 0x7F);
        }
    }
}

/// Create mixed content with both valid and invalid bytes
fn create_mixed_content<R: Rand>(bytes: &mut Vec<u8>, rand: &mut R) {
    // Replace approximately half with high-bit bytes
    for byte in bytes.iter_mut() {
        if rand.next() & 1 == 0 {
            *byte = 0x80 | (rand.next() as u8 & 0x7F);
        }
    }
}

/// Encode raw bytes as IA5String
pub(crate) fn encode_ia5_string_raw(
    content: &[u8],
    codec: Codec,
) -> Result<Vec<u8>, MutationError> {
    if let Ok(value) = Ia5String::from_iso646_bytes(content) {
        return encode_with_codec(&value, codec);
    }

    const IA5STRING_TAG: u8 = rasn::prelude::Tag::IA5_STRING.value as u8;

    let mut result = Vec::with_capacity(content.len() + 4);

    // Tag
    result.push(IA5STRING_TAG);

    // Length (using short or long form as appropriate)
    if content.len() < 128 {
        result.push(content.len() as u8);
    } else if content.len() < 256 {
        result.push(0x81); // Long form, 1 byte length
        result.push(content.len() as u8);
    } else {
        result.push(0x82); // Long form, 2 byte length
        result.push((content.len() >> 8) as u8);
        result.push(content.len() as u8);
    }

    // Content
    result.extend_from_slice(content);

    Ok(result)
}

fn apply_size_constraint_boundary<R: Rand>(
    bytes: &mut Vec<u8>,
    rand: &mut R,
    min: usize,
    max: usize,
) {
    let mut candidates = Vec::new();
    candidates.push(min);
    candidates.push(max);
    if min > 0 {
        candidates.push(min.saturating_sub(1));
    }
    candidates.push(max.saturating_add(1));

    let idx = rand.below(NonZeroUsize::new(candidates.len()).unwrap());
    let target_len = candidates[idx].min(10_000);

    if bytes.len() > target_len {
        bytes.truncate(target_len);
    } else {
        while bytes.len() < target_len {
            let ascii = (rand.next() as u8) & 0x7F;
            bytes.push(ascii);
        }
    }
}

fn is_byte_permitted(permitted: &[u32], b: u8) -> bool {
    let code = b as u32;
    permitted.binary_search(&code).is_ok()
}

fn gen_disallowed_byte<R: Rand>(permitted: &[u32], rand: &mut R) -> u8 {
    loop {
        let b = rand.next() as u8;
        if !is_byte_permitted(permitted, b) {
            return b;
        }
    }
}

fn apply_alphabet_constraint_boundary<R: Rand>(
    bytes: &mut Vec<u8>,
    rand: &mut R,
    permitted: &[u32],
) {
    let count = 1 + rand.below(NonZeroUsize::new(3).unwrap());
    for _ in 0..count {
        let bad = gen_disallowed_byte(permitted, rand);
        let pos = rand.below(NonZeroUsize::new(bytes.len() + 1).unwrap());
        bytes.insert(pos, bad);
    }
}

fn apply_pattern_constraint_boundary<R: Rand>(bytes: &mut Vec<u8>, rand: &mut R, pattern: &str) {
    if let Ok(re) = Regex::new(pattern) {
        for _ in 0..128 {
            let candidate = (rand.next() as u8) & 0x7F;
            let s = (candidate as char).to_string();
            if !re.is_match(&s) {
                let pos = rand.below(NonZeroUsize::new(bytes.len() + 1).unwrap());
                bytes.insert(pos, candidate);
                return;
            }
        }
    }
}
