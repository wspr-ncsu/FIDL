//! Semantic mutations for UTF8String types
//!
//! This module implements mutations specific to UTF8String that test handling
//! of complex Unicode characters including emojis, combining characters,
//! and recently standardized Unicode code points.
//!
//! ## UTF8String in ASN.1
//!
//! UTF8String supports the full Unicode character set encoded in UTF-8.
//! This is the most permissive ASN.1 string type for Unicode content.
//!
//! ## Mutation Purpose
//!
//! These mutations test:
//! - Emoji rendering and processing
//! - Combining character handling (diacritics, multi-codepoint graphemes)
//! - Zero-width characters that may affect display/comparison
//! - Right-to-left override (security implications)
//! - Recently standardized Unicode (parser version differences)
//! - Private use area characters

use libafl_bolts::rands::Rand;
use rasn::prelude::TypeMetadata;
use rasn::types::Utf8String;
use rasn::Codec;
use regex::Regex;
use std::num::NonZeroUsize;

use crate::encodings::asn1::semantic::string::{get_pattern_constraint, get_permitted_alphabet};
use crate::encodings::asn1::strategies::Utf8StringSemanticStrategy;
use crate::encodings::asn1::{decode_with_codec, encode_with_codec, get_size_range, MutationError};

/// Right-to-left override and control characters
const RTL_OVERRIDE_CHARS: &[char] = &[
    '\u{202A}', // Left-to-Right Embedding
    '\u{202B}', // Right-to-Left Embedding
    '\u{202C}', // Pop Directional Formatting
    '\u{202D}', // Left-to-Right Override
    '\u{202E}', // Right-to-Left Override
    '\u{2066}', // Left-to-Right Isolate
    '\u{2067}', // Right-to-Left Isolate
    '\u{2068}', // First Strong Isolate
    '\u{2069}', // Pop Directional Isolate
];

/// Apply semantic mutation to a UTF8String type
///
/// These mutations insert or modify Unicode content to test complex
/// character handling in implementations.
///
/// # Arguments
/// * `input_bytes` - The encoded UTF8String value
/// * `codec` - The codec being used
/// * `rand` - Random number generator
/// * `strategy` - The mutation strategy to apply
///
/// # Returns
/// * `Ok(Vec<u8>)` - Mutated and re-encoded UTF8String
/// * `Err(MutationError)` - If decode fails
pub fn mutate<R: Rand>(
    input_bytes: &[u8],
    metadata: &TypeMetadata,
    codec: Codec,
    rand: &mut R,
    strategy: Utf8StringSemanticStrategy,
) -> Result<Vec<u8>, MutationError> {
    // Decode as UTF8String
    let current: Utf8String = decode_with_codec(input_bytes, codec)?;
    let mut content = current.to_string();

    // Apply mutation strategy
    match strategy {
        Utf8StringSemanticStrategy::InsertInterestingUnicode => {
            insert_interesting_chars(&mut content, rand);
        }
        Utf8StringSemanticStrategy::InsertRtlOverride => {
            insert_rtl_override(&mut content, rand);
        }
        Utf8StringSemanticStrategy::InsertSurrogateEdge => {
            insert_surrogate_edge_cases(&mut content, rand);
        }
        Utf8StringSemanticStrategy::SizeConstraintBoundary => {
            let size_range = get_size_range(metadata);
            if let Some((min_opt, max_opt)) = size_range {
                if let (Some(min), Some(max)) = (min_opt, max_opt) {
                    apply_size_constraint_boundary(&mut content, rand, min, max);
                } else {
                    return Err(MutationError::InvalidValue);
                }
            } else {
                return Err(MutationError::InvalidValue);
            }
        }
        Utf8StringSemanticStrategy::AlphabetConstraintBoundary => {
            if let Some(alpha) = get_permitted_alphabet(metadata) {
                apply_alphabet_constraint_boundary(&mut content, rand, alpha);
            } else {
                return Err(MutationError::InvalidValue);
            }
        }
        Utf8StringSemanticStrategy::PatternConstraintBoundary => {
            if let Some(pattern) = get_pattern_constraint(metadata) {
                apply_pattern_constraint_boundary(&mut content, rand, pattern);
            } else {
                return Err(MutationError::InvalidValue);
            }
        }
    }

    // Re-encode as UTF8String
    let mutated = Utf8String::from(content);
    encode_with_codec(&mutated, codec)
}

fn apply_size_constraint_boundary<R: Rand>(
    content: &mut String,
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

    let current_len = content.chars().count();
    if current_len > target_len {
        let mut new_content = String::new();
        for (i, c) in content.chars().enumerate() {
            if i >= target_len {
                break;
            }
            new_content.push(c);
        }
        *content = new_content;
    } else {
        while content.chars().count() < target_len {
            let ascii = (rand.next() as u8) & 0x7F;
            if let Some(c) = char::from_u32(ascii as u32) {
                content.push(c);
            }
        }
    }
}

fn is_code_point_permitted(permitted: &[u32], cp: u32) -> bool {
    permitted.binary_search(&cp).is_ok()
}

fn gen_disallowed_code_point<R: Rand>(permitted: &[u32], rand: &mut R) -> Option<char> {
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
            return char::from_u32(candidate);
        }
    }

    for _ in 0..256 {
        let cp = (rand.next() as u32) % 0x110000;
        if !is_code_point_permitted(permitted, cp) {
            if let Some(c) = char::from_u32(cp) {
                return Some(c);
            }
        }
    }

    None
}

fn apply_alphabet_constraint_boundary<R: Rand>(
    content: &mut String,
    rand: &mut R,
    permitted: &[u32],
) {
    let count = 1 + rand.below(NonZeroUsize::new(3).unwrap());
    for _ in 0..count {
        if let Some(bad_char) = gen_disallowed_code_point(permitted, rand) {
            let char_positions: Vec<usize> = content.char_indices().map(|(i, _)| i).collect();
            let pos_idx = rand.below(NonZeroUsize::new(char_positions.len() + 1).unwrap());
            if pos_idx == char_positions.len() {
                content.push(bad_char);
            } else {
                content.insert(char_positions[pos_idx], bad_char);
            }
        }
    }
}

fn apply_pattern_constraint_boundary<R: Rand>(content: &mut String, rand: &mut R, pattern: &str) {
    if let Ok(re) = Regex::new(pattern) {
        for _ in 0..256 {
            let cp = (rand.next() as u32) % 0x110000;
            if let Some(c) = char::from_u32(cp) {
                let s = c.to_string();
                if !re.is_match(&s) {
                    let char_positions: Vec<usize> =
                        content.char_indices().map(|(i, _)| i).collect();
                    let pos_idx = rand.below(NonZeroUsize::new(char_positions.len() + 1).unwrap());
                    if pos_idx == char_positions.len() {
                        content.push(c);
                    } else {
                        content.insert(char_positions[pos_idx], c);
                    }
                    return;
                }
            }
        }
    }
}

/// Generates a random "interesting" unicode character.
///
/// Includes:
/// - Emojis
/// - Combining characters
/// - Zero width characters
/// - Private Use Area
/// - Recent Unicode
fn generate_interesting_char<R: Rand>(rand: &mut R) -> char {
    let category = rand.below(NonZeroUsize::new(6).unwrap());
    match category {
        0 => {
            // Emoticons (1F600-1F64F)
            let offset = rand.below(NonZeroUsize::new(0x4F).unwrap()) as u32;
            std::char::from_u32(0x1F600 + offset).unwrap_or('😀')
        }
        1 => {
            // Misc Symbols and Pictographs (1F300-1F5FF)
            let offset = rand.below(NonZeroUsize::new(0x2FF).unwrap()) as u32;
            std::char::from_u32(0x1F300 + offset).unwrap_or('🌀')
        }
        2 => {
            // Combining Diacritical Marks (0300-036F)
            let offset = rand.below(NonZeroUsize::new(0x6F).unwrap()) as u32;
            std::char::from_u32(0x0300 + offset).unwrap_or('\u{0300}')
        }
        3 => {
            // Zero Width / Formatting
            let chars = [
                '\u{200B}', // Zero Width Space
                '\u{200C}', // Zero Width Non-Joiner
                '\u{200D}', // Zero Width Joiner
                '\u{FEFF}', // Zero Width No-Break Space (BOM)
                '\u{2060}', // Word Joiner
                '\u{180E}', // Mongolian Vowel Separator
            ];
            chars[rand.below(NonZeroUsize::new(chars.len()).unwrap())]
        }
        4 => {
            // Private Use Area (E000-F8FF)
            let offset = rand.below(NonZeroUsize::new(0x18FF).unwrap()) as u32;
            std::char::from_u32(0xE000 + offset).unwrap_or('\u{E000}')
        }
        _ => {
            // Recent / Supplemental (1F900-1F9FF)
            let offset = rand.below(NonZeroUsize::new(0xFF).unwrap()) as u32;
            std::char::from_u32(0x1F900 + offset).unwrap_or('🦾')
        }
    }
}

/// Insert interesting characters at random positions
fn insert_interesting_chars<R: Rand>(content: &mut String, rand: &mut R) {
    let count = 1 + rand.below(NonZeroUsize::new(5).unwrap());

    for _ in 0..count {
        let c = generate_interesting_char(rand);

        if content.is_empty() {
            content.push(c);
        } else {
            // Insert at random position (respecting UTF-8 boundaries)
            let char_positions: Vec<usize> = content.char_indices().map(|(i, _)| i).collect();
            let pos_idx = rand.below(NonZeroUsize::new(char_positions.len() + 1).unwrap());

            if pos_idx == char_positions.len() {
                content.push(c);
            } else {
                content.insert(char_positions[pos_idx], c);
            }
        }
    }
}

/// Insert RTL override characters for security testing
fn insert_rtl_override<R: Rand>(content: &mut String, rand: &mut R) {
    // Insert RTL override at beginning to reverse visual appearance
    let override_idx = rand.below(NonZeroUsize::new(RTL_OVERRIDE_CHARS.len()).unwrap());
    let rtl = RTL_OVERRIDE_CHARS[override_idx];

    content.insert(0, rtl);

    // Optionally insert pop directional at end
    if rand.next() & 1 == 0 {
        content.push('\u{202C}'); // Pop Directional Formatting
    }
}

/// Insert characters at surrogate pair boundary positions
fn insert_surrogate_edge_cases<R: Rand>(content: &mut String, rand: &mut R) {
    // Characters just before and after the surrogate range (U+D800-U+DFFF)
    // and around the supplementary plane boundary
    let edge_chars = [
        '\u{D7FF}',   // Just before surrogate range
        '\u{E000}',   // Just after surrogate range (Private Use Area start)
        '\u{FFFD}',   // Replacement character
        '\u{FFFF}',   // End of BMP
        '\u{10000}',  // Start of SMP
        '\u{10FFFF}', // Maximum Unicode code point
    ];

    let count = 1 + rand.below(NonZeroUsize::new(3).unwrap());

    for _ in 0..count {
        let char_idx = rand.below(NonZeroUsize::new(edge_chars.len()).unwrap());
        let c = edge_chars[char_idx];
        content.push(c);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use libafl_bolts::rands::StdRand;
    use rasn::types::Tag;

    fn test_rand() -> StdRand {
        StdRand::with_seed(42)
    }

    fn create_test_metadata() -> &'static TypeMetadata {
        Box::leak(Box::new(TypeMetadata {
            name: "TestUtf8String",
            identifier: None,
            tag: Some(Tag::UTF8_STRING),
            asn_type_name: "UTF8String",
            constraints: &[],
            fields: None,
            optionality: rasn::types::FieldOptionality::Required,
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
    fn test_insert_interesting_unicode() {
        let input = rasn::der::encode(&Utf8String::from("hello")).unwrap();
        let mut rand = test_rand();

        let result = mutate(
            &input,
            create_test_metadata(),
            Codec::Der,
            &mut rand,
            Utf8StringSemanticStrategy::InsertInterestingUnicode,
        )
        .unwrap();

        let decoded: Utf8String = rasn::der::decode(&result).unwrap();
        let content = decoded.to_string();

        // Should contain something other than basic ASCII
        assert!(content.chars().any(|c| c > '\u{007F}'));
    }

    #[test]
    fn test_insert_rtl_override() {
        let input = rasn::der::encode(&Utf8String::from("hello")).unwrap();
        let mut rand = test_rand();

        let result = mutate(
            &input,
            create_test_metadata(),
            Codec::Der,
            &mut rand,
            Utf8StringSemanticStrategy::InsertRtlOverride,
        )
        .unwrap();

        let decoded: Utf8String = rasn::der::decode(&result).unwrap();
        let content = decoded.to_string();

        // Should contain at least one RTL control character
        assert!(content.chars().any(|c| RTL_OVERRIDE_CHARS.contains(&c)));
    }

    #[test]
    fn test_empty_string_handling() {
        let input = rasn::der::encode(&Utf8String::from("")).unwrap();
        let mut rand = test_rand();

        // Should handle empty string without panic
        let result = mutate(
            &input,
            create_test_metadata(),
            Codec::Der,
            &mut rand,
            Utf8StringSemanticStrategy::InsertInterestingUnicode,
        )
        .unwrap();

        let decoded: Utf8String = rasn::der::decode(&result).unwrap();
        assert!(!decoded.is_empty());
    }
}
