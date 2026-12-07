//! Semantic mutations for UniversalString types
//!
//! This module implements mutations for UniversalString that test handling of
//! characters outside valid Unicode ranges. UniversalString uses ISO 10646.
//!
//! ## UniversalString in ASN.1
//!
//! UniversalString is encoded as 32-bit (4-byte) code points in big-endian order.
//! It should support all valid Unicode code points (U+0000 to U+10FFFF).
//!
//! Invalid code points include:
//! - Surrogate code points (U+D800 to U+DFFF)
//! - Non-character code points (U+FFFE, U+FFFF, U+1FFFE, U+1FFFF, etc.)
//! - Code points beyond U+10FFFF
//!
//! ## Mutation Purpose
//!
//! These mutations test:
//! - Handling of code points beyond Unicode range
//! - Handling of surrogate code points (illegal in isolation)
//! - Handling of non-character code points
//! - Handling of unassigned/reserved code points

use libafl_bolts::rands::Rand;
use rasn::prelude::TypeMetadata;
use rasn::Codec;
use regex::Regex;
use std::num::NonZeroUsize;

use crate::encodings::asn1::semantic::string::{get_pattern_constraint, get_permitted_alphabet};
use crate::encodings::asn1::strategies::UniversalStringSemanticStrategy;
use crate::encodings::asn1::{get_size_range, MutationError};

/// UniversalString tag in BER/DER encoding
const UNIVERSALSTRING_TAG: u8 = 0x1C; // Universal tag 28

/// Apply semantic mutation to a UniversalString type
///
/// These mutations insert code points outside valid ranges to test
/// Unicode validation in implementations.
///
/// # Arguments
/// * `input_bytes` - The encoded UniversalString value
/// * `codec` - The codec being used
/// * `rand` - Random number generator
/// * `strategy` - The mutation strategy to apply
///
/// # Returns
/// * `Ok(Vec<u8>)` - Mutated encoding with invalid code points
/// * `Err(MutationError)` - If operation fails
pub fn mutate<R: Rand>(
    input_bytes: &[u8],
    metadata: &TypeMetadata,
    codec: Codec,
    rand: &mut R,
    strategy: UniversalStringSemanticStrategy,
) -> Result<Vec<u8>, MutationError> {
    // UniversalString mutations only make sense for BER/DER

    // Parse the input to extract existing content
    let content = parse_universal_string_raw(input_bytes)?;
    let mut code_points: Vec<u32> = bytes_to_code_points(&content);

    // Apply mutation strategy
    match strategy {
        UniversalStringSemanticStrategy::InsertBeyondUnicode => {
            insert_beyond_unicode(&mut code_points, rand);
        }
        UniversalStringSemanticStrategy::InsertSurrogates => {
            insert_surrogates(&mut code_points, rand);
        }
        UniversalStringSemanticStrategy::InsertNonCharacters => {
            insert_non_characters(&mut code_points, rand);
        }
        UniversalStringSemanticStrategy::InsertUnassigned => {
            insert_unassigned(&mut code_points, rand);
        }
        UniversalStringSemanticStrategy::SizeConstraintBoundary => {
            let size_range = get_size_range(metadata);
            if let Some((min_opt, max_opt)) = size_range {
                if let (Some(min), Some(max)) = (min_opt, max_opt) {
                    apply_size_constraint_boundary(&mut code_points, rand, min, max);
                } else {
                    return Err(MutationError::InvalidValue);
                }
            } else {
                return Err(MutationError::InvalidValue);
            }
        }
        UniversalStringSemanticStrategy::AlphabetConstraintBoundary => {
            if let Some(alpha) = get_permitted_alphabet(metadata) {
                apply_alphabet_constraint_boundary(&mut code_points, rand, alpha);
            } else {
                return Err(MutationError::InvalidValue);
            }
        }
        UniversalStringSemanticStrategy::PatternConstraintBoundary => {
            if let Some(pattern) = get_pattern_constraint(metadata) {
                apply_pattern_constraint_boundary(&mut code_points, rand, pattern);
            } else {
                return Err(MutationError::InvalidValue);
            }
        }
    }

    // Encode as UniversalString
    encode_universal_string_raw(&code_points, codec)
}

fn apply_size_constraint_boundary<R: Rand>(
    code_points: &mut Vec<u32>,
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

    if code_points.len() > target_len {
        code_points.truncate(target_len);
    } else {
        while code_points.len() < target_len {
            let cp = (rand.next() as u32) % 0x110000;
            code_points.push(cp);
        }
    }
}

fn is_code_point_permitted(permitted: &[u32], cp: u32) -> bool {
    permitted.binary_search(&cp).is_ok()
}

fn gen_disallowed_code_point<R: Rand>(permitted: &[u32], rand: &mut R) -> u32 {
    let invalid_candidates = [
        0x80u32,
        0xFFu32,
        0x100u32,
        0x1000u32,
        0x10000u32,
        0x10FFFFu32,
    ];

    for &candidate in &invalid_candidates {
        if !is_code_point_permitted(permitted, candidate) {
            return candidate;
        }
    }

    loop {
        let cp = (rand.next() as u32) % 0x110000;
        if !is_code_point_permitted(permitted, cp) {
            return cp;
        }
    }
}

fn apply_alphabet_constraint_boundary<R: Rand>(
    code_points: &mut Vec<u32>,
    rand: &mut R,
    permitted: &[u32],
) {
    let count = 1 + rand.below(NonZeroUsize::new(3).unwrap());
    for _ in 0..count {
        let bad = gen_disallowed_code_point(permitted, rand);
        let pos = rand.below(NonZeroUsize::new(code_points.len() + 1).unwrap());
        code_points.insert(pos, bad);
    }
}

fn apply_pattern_constraint_boundary<R: Rand>(
    code_points: &mut Vec<u32>,
    rand: &mut R,
    pattern: &str,
) {
    if let Ok(re) = Regex::new(pattern) {
        for _ in 0..256 {
            let cp = (rand.next() as u32) % 0x110000;
            if let Some(c) = char::from_u32(cp) {
                let s = c.to_string();
                if !re.is_match(&s) {
                    let pos = rand.below(NonZeroUsize::new(code_points.len() + 1).unwrap());
                    code_points.insert(pos, cp);
                    return;
                }
            }
        }
    }
}

/// Parse raw UniversalString content from BER/DER encoding
pub(crate) fn parse_universal_string_raw(input: &[u8]) -> Result<Vec<u8>, MutationError> {
    if input.len() < 2 {
        return Err(MutationError::DecodeError);
    }

    // Verify tag
    if input[0] != UNIVERSALSTRING_TAG {
        return Err(MutationError::DecodeError);
    }

    // Parse length
    let (len, header_size) = parse_length(&input[1..])?;

    // Extract content
    if input.len() < header_size + 1 + len {
        return Err(MutationError::DecodeError);
    }

    Ok(input[header_size + 1..header_size + 1 + len].to_vec())
}

/// Parse BER/DER length encoding
fn parse_length(bytes: &[u8]) -> Result<(usize, usize), MutationError> {
    if bytes.is_empty() {
        return Err(MutationError::DecodeError);
    }

    if bytes[0] < 128 {
        Ok((bytes[0] as usize, 1))
    } else if bytes[0] == 0x81 {
        if bytes.len() < 2 {
            return Err(MutationError::DecodeError);
        }
        Ok((bytes[1] as usize, 2))
    } else if bytes[0] == 0x82 {
        if bytes.len() < 3 {
            return Err(MutationError::DecodeError);
        }
        Ok((((bytes[1] as usize) << 8) | (bytes[2] as usize), 3))
    } else {
        Err(MutationError::DecodeError)
    }
}

/// Convert raw bytes to 32-bit code points (big-endian)
pub(crate) fn bytes_to_code_points(bytes: &[u8]) -> Vec<u32> {
    bytes
        .chunks_exact(4)
        .map(|chunk| {
            ((chunk[0] as u32) << 24)
                | ((chunk[1] as u32) << 16)
                | ((chunk[2] as u32) << 8)
                | (chunk[3] as u32)
        })
        .collect()
}

/// Convert code points to raw bytes (big-endian)
pub(crate) fn code_points_to_bytes(code_points: &[u32]) -> Vec<u8> {
    code_points
        .iter()
        .flat_map(|&cp| cp.to_be_bytes())
        .collect()
}

/// Insert code points beyond the Unicode maximum (> 0x10FFFF)
fn insert_beyond_unicode<R: Rand>(code_points: &mut Vec<u32>, rand: &mut R) {
    let beyond_unicode = [
        0x110000u32,   // First invalid
        0x1FFFFFu32,   // Arbitrary large
        0x7FFFFFFFu32, // Very large
        0xFFFFFFFFu32, // Maximum 32-bit
    ];

    let count = 1 + rand.below(NonZeroUsize::new(3).unwrap());

    for _ in 0..count {
        let idx = rand.below(NonZeroUsize::new(beyond_unicode.len()).unwrap());
        let invalid = beyond_unicode[idx];

        let pos = rand.below(NonZeroUsize::new(code_points.len() + 1).unwrap());
        code_points.insert(pos, invalid);
    }
}

/// Insert surrogate code points (U+D800 to U+DFFF)
fn insert_surrogates<R: Rand>(code_points: &mut Vec<u32>, rand: &mut R) {
    let count = 1 + rand.below(NonZeroUsize::new(4).unwrap());

    for _ in 0..count {
        // Generate surrogate in range 0xD800-0xDFFF
        let surrogate = 0xD800 + (rand.next() as u32 % 0x800);

        let pos = rand.below(NonZeroUsize::new(code_points.len() + 1).unwrap());
        code_points.insert(pos, surrogate);
    }
}

/// Insert non-character code points
fn insert_non_characters<R: Rand>(code_points: &mut Vec<u32>, rand: &mut R) {
    // Non-characters in Unicode:
    // - U+FFFE and U+FFFF in every plane (BMP, SMP, etc.)
    // - U+FDD0 to U+FDEF in BMP
    let non_chars: Vec<u32> = [
        0xFFFE,   // BMP
        0xFFFF,   // BMP
        0xFDD0,   // BMP reserved
        0xFDEF,   // BMP reserved
        0x1FFFE,  // SMP
        0x1FFFF,  // SMP
        0x2FFFE,  // Plane 2
        0x2FFFF,  // Plane 2
        0x10FFFE, // Last plane
        0x10FFFF, // Last valid but often problematic
    ]
    .into();

    let count = 1 + rand.below(NonZeroUsize::new(3).unwrap());

    for _ in 0..count {
        let idx = rand.below(NonZeroUsize::new(non_chars.len()).unwrap());
        let non_char = non_chars[idx];

        let pos = rand.below(NonZeroUsize::new(code_points.len() + 1).unwrap());
        code_points.insert(pos, non_char);
    }
}

/// Insert unassigned/reserved code points
fn insert_unassigned<R: Rand>(code_points: &mut Vec<u32>, rand: &mut R) {
    // Various unassigned/reserved ranges
    let unassigned = [
        0x0380u32,   // Unassigned in Greek block
        0x0530u32,   // Unassigned in Armenian block
        0x2FE0u32,   // Unassigned
        0x323B0u32,  // CJK Extension range (may be unassigned)
        0xE0080u32,  // Tags block (mostly unassigned)
        0xF0000u32,  // Private Use Area (Plane 15)
        0x100000u32, // Private Use Area (Plane 16)
    ];

    let count = 1 + rand.below(NonZeroUsize::new(3).unwrap());

    for _ in 0..count {
        let idx = rand.below(NonZeroUsize::new(unassigned.len()).unwrap());
        let cp = unassigned[idx];

        let pos = rand.below(NonZeroUsize::new(code_points.len() + 1).unwrap());
        code_points.insert(pos, cp);
    }
}

/// Encode code points as UniversalString
pub(crate) fn encode_universal_string_raw(
    code_points: &[u32],
    _codec: Codec,
) -> Result<Vec<u8>, MutationError> {
    let content = code_points_to_bytes(code_points);

    let mut result = Vec::with_capacity(content.len() + 4);

    // Tag
    result.push(UNIVERSALSTRING_TAG);

    // Length
    if content.len() < 128 {
        result.push(content.len() as u8);
    } else if content.len() < 256 {
        result.push(0x81);
        result.push(content.len() as u8);
    } else {
        result.push(0x82);
        result.push((content.len() >> 8) as u8);
        result.push(content.len() as u8);
    }

    // Content
    result.extend_from_slice(&content);

    Ok(result)
}
