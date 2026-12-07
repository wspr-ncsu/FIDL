//! Semantic mutations for any string type
//!
//! This module implements mutations that apply to all ASN.1 string types.
//! These mutations test common parsing, display, and constraint handling issues.
//!
//! ## Supported String Types
//!
//! - OCTET STRING
//! - UTF8String
//! - IA5String
//! - PrintableString
//! - NumericString
//! - VisibleString
//! - BMPString
//! - UniversalString
//! - And others...
//!
//! ## Mutation Categories
//!
//! 1. Control Characters: Test handling of \0, escape sequences, etc.
//! 2. Size Constraints: Test boundary conditions and overflow
//! 3. Empty/Large: Test edge cases

use libafl_bolts::rands::Rand;
use rasn::types::{Constraint, OctetString, TypeMetadata};
use rasn::Codec;
use std::num::NonZeroUsize;

use crate::encodings::asn1::strategies::StringSemanticStrategy;
use crate::encodings::asn1::structural::tlv::Tlv;
use crate::encodings::asn1::{decode_with_codec, encode_with_codec, get_size_range, MutationError};
use regex::Regex;

/// Apply semantic mutation to any string type
///
/// These mutations modify string content to test control character handling,
/// size constraint enforcement, and parsing robustness.
///
/// # Arguments
/// * `input_bytes` - The encoded string value
/// * `metadata` - Type metadata containing size constraints
/// * `codec` - The codec being used
/// * `rand` - Random number generator
/// * `strategy` - The mutation strategy to apply
///
/// # Returns
/// * `Ok(Vec<u8>)` - Mutated and re-encoded string
/// * `Err(MutationError)` - If decode fails or operation not applicable
pub fn mutate<R: Rand>(
    input_bytes: &[u8],
    metadata: &TypeMetadata,
    codec: Codec,
    rand: &mut R,
    strategy: StringSemanticStrategy,
) -> Result<Vec<u8>, MutationError> {
    // For string mutations, we use OctetString as the common representation
    // since all string types can be treated as byte sequences for mutation
    let current: OctetString = decode_with_codec(input_bytes, codec)?;
    let mut bytes = current.as_ref().to_vec();

    // Extract size constraints from metadata
    let size_range = get_size_range(metadata);

    // Apply mutation strategy
    match strategy {
        StringSemanticStrategy::ControlCharNull => {
            mutate_insert_null(&mut bytes, rand);
        }
        StringSemanticStrategy::ControlCharRandom => {
            mutate_insert_control_chars(&mut bytes, rand);
        }
        StringSemanticStrategy::ControlCharPrefix => {
            mutate_control_prefix(&mut bytes, rand);
        }
        StringSemanticStrategy::ControlCharSuffix => {
            mutate_control_suffix(&mut bytes, rand);
        }
        StringSemanticStrategy::SizeOverflowSmall => {
            mutate_size_overflow_small(&mut bytes, size_range, rand);
        }
        StringSemanticStrategy::SizeOverflowLarge => {
            mutate_size_overflow_large(&mut bytes, size_range, rand);
        }
        StringSemanticStrategy::SizeMinimum => {
            mutate_size_minimum(&mut bytes, size_range, rand);
        }
        StringSemanticStrategy::SizeMaximum => {
            mutate_size_maximum(&mut bytes, size_range, rand);
        }
        StringSemanticStrategy::SizeEmpty => {
            return encode_randomized_empty(codec, rand);
        }
        StringSemanticStrategy::SizeUnconstrainedLarge => {
            mutate_size_unconstrained_large(&mut bytes, rand);
        }
        StringSemanticStrategy::SizeConstraintBoundary
        | StringSemanticStrategy::AlphabetConstraintBoundary
        | StringSemanticStrategy::PatternConstraintBoundary => {
            // Constraint strategies need type-specific handling
            return apply_constraint_strategy(input_bytes, metadata, codec, rand, strategy);
        }
    }

    // Re-encode as OctetString
    let mutated = OctetString::from(bytes);
    encode_with_codec(&mutated, codec)
}

/// Insert a random-length run of null bytes at a random position.
fn mutate_insert_null<R: Rand>(bytes: &mut Vec<u8>, rand: &mut R) {
    let count = 1 + rand.below(NonZeroUsize::new(4).unwrap());
    let pos = rand.below(NonZeroUsize::new(bytes.len() + 1).unwrap());
    bytes.splice(pos..pos, std::iter::repeat_n(0x00, count));
}

/// Insert random control characters (0x01-0x1F) at random positions
fn mutate_insert_control_chars<R: Rand>(bytes: &mut Vec<u8>, rand: &mut R) {
    // Insert 1-5 control characters
    let count = 1 + rand.below(NonZeroUsize::new(5).unwrap());

    for _ in 0..count {
        // Generate control character (0x01-0x1F, excluding 0x00)
        let control_char = 1 + (rand.next() as u8 % 31);

        if bytes.is_empty() {
            bytes.push(control_char);
        } else {
            let pos = rand.below(NonZeroUsize::new(bytes.len() + 1).unwrap());
            bytes.insert(pos, control_char);
        }
    }
}

/// Add control characters at beginning
fn mutate_control_prefix<R: Rand>(bytes: &mut Vec<u8>, rand: &mut R) {
    // Common control characters to insert
    let control_chars = [
        0x00, // NUL
        0x07, // BEL
        0x08, // BS
        0x09, // TAB
        0x0A, // LF
        0x0D, // CR
        0x1B, // ESC
        0x7F, // DEL
    ];

    // Insert 1-3 control characters at the beginning
    let count = 1 + rand.below(NonZeroUsize::new(3).unwrap());

    for i in 0..count {
        let idx = rand.below(NonZeroUsize::new(control_chars.len()).unwrap());
        bytes.insert(i, control_chars[idx]);
    }
}

/// Add control characters at end
fn mutate_control_suffix<R: Rand>(bytes: &mut Vec<u8>, rand: &mut R) {
    let control_chars = [0x00, 0x07, 0x08, 0x09, 0x0A, 0x0D, 0x1B, 0x7F];

    // Append 1-3 control characters
    let count = 1 + rand.below(NonZeroUsize::new(3).unwrap());

    for _ in 0..count {
        let idx = rand.below(NonZeroUsize::new(control_chars.len()).unwrap());
        bytes.push(control_chars[idx]);
    }
}

/// Exceed size constraint by small amount (1-10 chars)
fn mutate_size_overflow_small<R: Rand>(
    bytes: &mut Vec<u8>,
    size_range: Option<(Option<usize>, Option<usize>)>,
    rand: &mut R,
) {
    let max_size = size_range
        .and_then(|(_, max)| max)
        .unwrap_or(bytes.len() + 10);

    let overflow = 1 + rand.below(NonZeroUsize::new(10).unwrap());
    let target_size = max_size + overflow;

    // Extend with random bytes
    while bytes.len() < target_size {
        bytes.push(rand.next() as u8);
    }
}

/// Exceed size constraint by large amount (1000+ chars)
fn mutate_size_overflow_large<R: Rand>(
    bytes: &mut Vec<u8>,
    size_range: Option<(Option<usize>, Option<usize>)>,
    rand: &mut R,
) {
    let max_size = size_range.and_then(|(_, max)| max).unwrap_or(bytes.len());

    let overflow = 1000 + rand.below(NonZeroUsize::new(1000).unwrap());
    let target_size = max_size + overflow;

    // Extend with random bytes
    while bytes.len() < target_size {
        bytes.push(rand.next() as u8);
    }
}

/// Move to a randomized lower-bound size and randomize the retained content.
fn mutate_size_minimum<R: Rand>(
    bytes: &mut Vec<u8>,
    size_range: Option<(Option<usize>, Option<usize>)>,
    rand: &mut R,
) {
    let minimum = size_range.and_then(|(min, _)| min).unwrap_or(1);
    let mut candidates = vec![minimum, minimum.saturating_add(1)];
    if minimum > 0 {
        candidates.push(minimum - 1);
    }
    let target = candidates[rand.below(NonZeroUsize::new(candidates.len()).unwrap())];

    if bytes.len() > target {
        let max_start = bytes.len() - target;
        let start = if max_start == 0 {
            0
        } else {
            rand.below(NonZeroUsize::new(max_start + 1).unwrap())
        };
        *bytes = bytes[start..start + target].to_vec();
    } else {
        while bytes.len() < target {
            bytes.push(rand.next() as u8);
        }
        if !bytes.is_empty() {
            let idx = rand.below(NonZeroUsize::new(bytes.len()).unwrap());
            bytes[idx] ^= 1 + rand.below(NonZeroUsize::new(255).unwrap()) as u8;
        }
    }
}

/// Encode an empty string with an RNG-dependent wire representation.
fn encode_randomized_empty<R: Rand>(codec: Codec, rand: &mut R) -> Result<Vec<u8>, MutationError> {
    let empty = OctetString::from(Vec::<u8>::new());
    let encoded = encode_with_codec(&empty, codec)?;

    if matches!(codec, Codec::Ber | Codec::Der) {
        let mut tlv = Tlv::parse(&encoded)?;
        let width = 1 + rand.below(NonZeroUsize::new(4).unwrap());
        tlv.length = Tlv::encode_length_with_width(0, width)?;
        return Ok(tlv.to_bytes());
    }

    // PER has no alternate value bytes for an empty string. Preserve the
    // encoded empty value and add randomized trailing bits for parser testing.
    let mut result = encoded;
    result.push((rand.next() as u8) | 1);
    Ok(result)
}

/// Extend to maximum size
fn mutate_size_maximum<R: Rand>(
    bytes: &mut Vec<u8>,
    size_range: Option<(Option<usize>, Option<usize>)>,
    rand: &mut R,
) {
    if let Some((_, Some(max))) = size_range {
        while bytes.len() < max {
            bytes.push(rand.next() as u8);
        }
    } else {
        // No max constraint - extend by 100 bytes
        for _ in 0..100 {
            bytes.push(rand.next() as u8);
        }
    }
}

/// Generate very long string when no constraint (5000+ chars)
fn mutate_size_unconstrained_large<R: Rand>(bytes: &mut Vec<u8>, rand: &mut R) {
    let target = 5000 + rand.below(NonZeroUsize::new(1000).unwrap());

    while bytes.len() < target {
        bytes.push(rand.next() as u8);
    }
}

/// Helper to extract permitted alphabet constraint from metadata
#[allow(dead_code)]
pub fn get_permitted_alphabet(metadata: &TypeMetadata) -> Option<&'static [u32]> {
    for constraint in metadata.constraints {
        if let Constraint::PermittedAlphabet(p) = constraint {
            return Some(p.constraint.as_inner());
        }
    }
    None
}

/// Helper to extract pattern constraint from metadata
pub fn get_pattern_constraint(metadata: &TypeMetadata) -> Option<&'static str> {
    for constraint in metadata.constraints {
        if let Constraint::Pattern(p) = constraint {
            return Some(p.pattern);
        }
    }
    None
}

/// Apply constraint-based mutation strategies to OCTET STRING.
///
/// This function handles constraint mutations for OCTET STRING types.
/// Note: Specific string types (IA5String, UTF8String, etc.) have their own
/// mutators that handle constraint strategies. BIT STRING constraints are
/// handled via StringBitsSemanticStrategy in string_bits.rs.
fn apply_constraint_strategy<R: Rand>(
    input_bytes: &[u8],
    metadata: &TypeMetadata,
    codec: Codec,
    rand: &mut R,
    strategy: StringSemanticStrategy,
) -> Result<Vec<u8>, MutationError> {
    // Handle OCTET STRING constraints only
    // Specific string types (IA5String, UTF8String, etc.) route to their own mutators
    // BIT STRING routes to string_bits.rs via StringBitsSemanticStrategy
    apply_constraint_to_bytes(input_bytes, metadata, codec, rand, strategy)
}

/// Apply constraint mutations to generic byte-based strings (OCTET STRING, etc.)
fn apply_constraint_to_bytes<R: Rand>(
    input_bytes: &[u8],
    metadata: &TypeMetadata,
    codec: Codec,
    rand: &mut R,
    strategy: StringSemanticStrategy,
) -> Result<Vec<u8>, MutationError> {
    let current: OctetString = decode_with_codec(input_bytes, codec)?;
    let mut bytes = current.as_ref().to_vec();
    apply_constraint_mutations(&mut bytes, metadata, rand, strategy)?;

    let mutated = OctetString::from(bytes);
    encode_with_codec(&mutated, codec)
}

/// Common constraint mutation logic for byte-based strings.
///
/// Applies the constraint mutation strategy to the byte vector.
fn apply_constraint_mutations<R: Rand>(
    bytes: &mut Vec<u8>,
    metadata: &TypeMetadata,
    rand: &mut R,
    strategy: StringSemanticStrategy,
) -> Result<(), MutationError> {
    match strategy {
        StringSemanticStrategy::SizeConstraintBoundary => {
            let size_range = get_size_range(metadata);
            if let Some((min_opt, max_opt)) = size_range {
                if let (Some(min), Some(max)) = (min_opt, max_opt) {
                    apply_size_constraint_boundary_bytes(bytes, rand, min, max);
                } else {
                    return Err(MutationError::InvalidValue);
                }
            } else {
                return Err(MutationError::InvalidValue);
            }
        }
        StringSemanticStrategy::AlphabetConstraintBoundary => {
            if let Some(alpha) = get_permitted_alphabet(metadata) {
                apply_alphabet_constraint_boundary_bytes(bytes, rand, alpha);
            } else {
                return Err(MutationError::InvalidValue);
            }
        }
        StringSemanticStrategy::PatternConstraintBoundary => {
            if let Some(pattern) = get_pattern_constraint(metadata) {
                apply_pattern_constraint_boundary_bytes(bytes, rand, pattern);
            } else {
                return Err(MutationError::InvalidValue);
            }
        }
        _ => return Err(MutationError::InvalidValue),
    }
    Ok(())
}

// ============================================================================
// Byte-based constraint mutations (IA5String, PrintableString, NumericString, OCTET STRING)
// ============================================================================

fn apply_size_constraint_boundary_bytes<R: Rand>(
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

fn apply_alphabet_constraint_boundary_bytes<R: Rand>(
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

fn apply_pattern_constraint_boundary_bytes<R: Rand>(
    bytes: &mut Vec<u8>,
    rand: &mut R,
    pattern: &str,
) {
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

// ============================================================================
// Byte-based constraint mutations for OCTET STRING
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;
    use libafl_bolts::rands::StdRand;
    use rasn::types::FieldOptionality;

    fn test_rand() -> StdRand {
        StdRand::with_seed(42)
    }

    fn create_test_metadata_no_constraints() -> &'static TypeMetadata {
        Box::leak(Box::new(TypeMetadata {
            name: "TestString",
            identifier: None,
            tag: None,
            asn_type_name: "OCTET STRING",
            constraints: &[],
            fields: None,
            optionality: FieldOptionality::Required,
            is_recursive: false,
            is_extensible: false,
            is_extension: false,
            enumerated_identifiers: None,
            enumerated_discriminants: None,
            decode_fn: None,
            encode_fn: None,
            clone_fn: None,
            get_field_fn: None,
            set_field_fn: None,
            choice_variant_index_fn: None,
        }))
    }

    #[test]
    fn test_insert_null() {
        let input = rasn::der::encode(&OctetString::from(b"hello".to_vec())).unwrap();
        let metadata = create_test_metadata_no_constraints();
        let mut rand = test_rand();

        let result = mutate(
            &input,
            metadata,
            Codec::Der,
            &mut rand,
            StringSemanticStrategy::ControlCharNull,
        )
        .unwrap();

        // Decode and verify null byte was inserted
        let decoded: OctetString = rasn::der::decode(&result).unwrap();
        assert!(decoded.as_ref().contains(&0x00));
        assert_eq!(decoded.len(), 6); // 5 + 1 null byte
    }

    #[test]
    fn test_insert_control_chars() {
        let input = rasn::der::encode(&OctetString::from(b"hello".to_vec())).unwrap();
        let metadata = create_test_metadata_no_constraints();
        let mut rand = test_rand();

        let result = mutate(
            &input,
            metadata,
            Codec::Der,
            &mut rand,
            StringSemanticStrategy::ControlCharRandom,
        )
        .unwrap();

        let decoded: OctetString = rasn::der::decode(&result).unwrap();
        // Should have more bytes than original
        assert!(decoded.len() > 5);
        // Should contain at least one control character
        assert!(decoded.as_ref().iter().any(|&b| b >= 1 && b <= 31));
    }

    #[test]
    fn test_control_prefix() {
        let input = rasn::der::encode(&OctetString::from(b"hello".to_vec())).unwrap();
        let metadata = create_test_metadata_no_constraints();
        let mut rand = test_rand();

        let result = mutate(
            &input,
            metadata,
            Codec::Der,
            &mut rand,
            StringSemanticStrategy::ControlCharPrefix,
        )
        .unwrap();

        let decoded: OctetString = rasn::der::decode(&result).unwrap();
        // First byte(s) should be control characters
        let bytes = decoded.as_ref();
        assert!(bytes.len() > 5);
        // Control chars are 0x00-0x1F or 0x7F
        assert!(bytes[0] <= 0x1F || bytes[0] == 0x7F);
    }

    #[test]
    fn test_control_suffix() {
        let input = rasn::der::encode(&OctetString::from(b"hello".to_vec())).unwrap();
        let metadata = create_test_metadata_no_constraints();
        let mut rand = test_rand();

        let result = mutate(
            &input,
            metadata,
            Codec::Der,
            &mut rand,
            StringSemanticStrategy::ControlCharSuffix,
        )
        .unwrap();

        let decoded: OctetString = rasn::der::decode(&result).unwrap();
        let bytes = decoded.as_ref();
        assert!(bytes.len() > 5);
        // Last byte should be control character
        let last = *bytes.last().unwrap();
        assert!(last <= 0x1F || last == 0x7F);
    }

    #[test]
    fn test_size_empty() {
        let input = rasn::der::encode(&OctetString::from(b"hello".to_vec())).unwrap();
        let metadata = create_test_metadata_no_constraints();
        let mut rand = test_rand();

        let result = mutate(
            &input,
            metadata,
            Codec::Der,
            &mut rand,
            StringSemanticStrategy::SizeEmpty,
        )
        .unwrap();

        let decoded: OctetString = rasn::der::decode(&result).unwrap();
        assert!(decoded.is_empty());
    }

    #[test]
    fn test_size_unconstrained_large() {
        let input = rasn::der::encode(&OctetString::from(b"hello".to_vec())).unwrap();
        let metadata = create_test_metadata_no_constraints();
        let mut rand = test_rand();

        let result = mutate(
            &input,
            metadata,
            Codec::Der,
            &mut rand,
            StringSemanticStrategy::SizeUnconstrainedLarge,
        )
        .unwrap();

        let decoded: OctetString = rasn::der::decode(&result).unwrap();
        assert!(decoded.len() >= 5000);
    }
}
