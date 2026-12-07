//! Semantic mutations for NumericString types
//!
//! This module implements mutations for NumericString that test handling of
//! non-numeric characters. NumericString only allows digits and space.
//!
//! ## NumericString in ASN.1
//!
//! NumericString allows only the following characters:
//! - Digits: 0-9
//! - Space (0x20)
//!
//! All other characters are NOT allowed, including letters, punctuation, etc.
//!
//! ## Mutation Purpose
//!
//! These mutations test:
//! - Whether implementations correctly reject alphabetic characters
//! - Consistency in handling non-numeric content
//! - Error reporting for character set violations

use libafl_bolts::rands::Rand;
use rasn::prelude::TypeMetadata;
use rasn::types::NumericString;
use rasn::Codec;
use regex::Regex;
use std::num::NonZeroUsize;

use crate::encodings::asn1::semantic::string::{get_pattern_constraint, get_permitted_alphabet};
use crate::encodings::asn1::strategies::NumericStringSemanticStrategy;
use crate::encodings::asn1::{decode_with_codec, encode_with_codec, get_size_range, MutationError};

/// NumericString tag in BER/DER encoding
/// Uppercase letters A-Z
const UPPERCASE_LETTERS: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZ";

/// Lowercase letters a-z
const LOWERCASE_LETTERS: &[u8] = b"abcdefghijklmnopqrstuvwxyz";

/// Punctuation characters
const PUNCTUATION: &[u8] = b"!@#$%^&*()_+-=[]{}|;':\",./<>?";

/// Apply semantic mutation to a NumericString type
///
/// These mutations insert alphabetic and other non-numeric characters
/// to test character set validation.
///
/// # Arguments
/// * `input_bytes` - The encoded NumericString value
/// * `codec` - The codec being used
/// * `rand` - Random number generator
/// * `strategy` - The mutation strategy to apply
///
/// # Returns
/// * `Ok(Vec<u8>)` - Mutated encoding with invalid characters
/// * `Err(MutationError)` - If decode fails
pub fn mutate<R: Rand>(
    input_bytes: &[u8],
    metadata: &TypeMetadata,
    codec: Codec,
    rand: &mut R,
    strategy: NumericStringSemanticStrategy,
) -> Result<Vec<u8>, MutationError> {
    // Decode as NumericString to verify input is valid
    let num_string: NumericString = decode_with_codec(input_bytes, codec)?;
    let mut bytes = num_string.to_vec();

    // Apply mutation strategy
    match strategy {
        NumericStringSemanticStrategy::InsertUppercase => {
            insert_from_set(&mut bytes, UPPERCASE_LETTERS, rand);
        }
        NumericStringSemanticStrategy::InsertLowercase => {
            insert_from_set(&mut bytes, LOWERCASE_LETTERS, rand);
        }
        NumericStringSemanticStrategy::InsertPunctuation => {
            insert_from_set(&mut bytes, PUNCTUATION, rand);
        }
        NumericStringSemanticStrategy::AllLetters => {
            replace_all_with_letters(&mut bytes, rand);
        }
        NumericStringSemanticStrategy::MixedContent => {
            create_mixed_content(&mut bytes, rand);
        }
        NumericStringSemanticStrategy::InsertUnicode => {
            insert_unicode(&mut bytes, rand);
        }
        NumericStringSemanticStrategy::SizeConstraintBoundary => {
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
        NumericStringSemanticStrategy::AlphabetConstraintBoundary => {
            if let Some(alpha) = get_permitted_alphabet(metadata) {
                apply_alphabet_constraint_boundary(&mut bytes, rand, alpha);
            } else {
                return Err(MutationError::InvalidValue);
            }
        }
        NumericStringSemanticStrategy::PatternConstraintBoundary => {
            if let Some(pattern) = get_pattern_constraint(metadata) {
                apply_pattern_constraint_boundary(&mut bytes, rand, pattern);
            } else {
                return Err(MutationError::InvalidValue);
            }
        }
    }

    // Encode directly as raw bytes with NumericString tag
    // We can't use rasn's NumericString::from_bytes since it validates content
    encode_numeric_string_raw(&bytes, codec)
}

/// Manually encode NumericString content as BER/DER/UPER/APER.
///
/// This manually creates the encoding since we can't use rasn's
/// NumericString type for invalid content.
pub(crate) fn encode_numeric_string_raw(
    content: &[u8],
    codec: Codec,
) -> Result<Vec<u8>, MutationError> {
    const NUMERIC_STRING_TAG: u8 = rasn::prelude::Tag::NUMERIC_STRING.value as u8;

    match codec {
        Codec::Der | Codec::Ber => {
            match NumericString::from_bytes(content) {
                Ok(num_string) => encode_with_codec(&num_string, codec),
                Err(_) => {
                    let mut result = Vec::with_capacity(content.len() + 4);

                    // Tag
                    result.push(NUMERIC_STRING_TAG);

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
            }
        }
        Codec::Uper | Codec::Aper => {
            // For UPER/APER, try to create a NumericString and encode it
            // If that fails (due to invalid content), we'll need to manually construct UPER encoding
            // For now, try the rasn encoding approach
            match NumericString::from_bytes(content) {
                Ok(num_string) => encode_with_codec(&num_string, codec),
                Err(_) => {
                    // Invalid content - manually construct UPER encoding
                    let mut result = Vec::with_capacity(content.len() + 4);

                    // Length determinant: for unconstrained, use normally-small encoding
                    if content.len() < 64 {
                        result.push((content.len() << 1) as u8 | 1);
                    } else {
                        // Use indefinite length encoding
                        result.push(0x00);
                        // Encode length as variable-length integer
                        let mut len = content.len();
                        while len > 127 {
                            result.push((len & 0x7F) as u8 | 0x80);
                            len >>= 7;
                        }
                        result.push(len as u8);
                    }

                    result.extend_from_slice(content);
                    Ok(result)
                }
            }
        }
        _ => Err(MutationError::UnsupportedCodec),
    }
}

/// Insert characters from a given set at random positions
fn insert_from_set<R: Rand>(bytes: &mut Vec<u8>, char_set: &[u8], rand: &mut R) {
    let count = 1 + rand.below(NonZeroUsize::new(5).unwrap());

    for _ in 0..count {
        let char_idx = rand.below(NonZeroUsize::new(char_set.len()).unwrap());
        let c = char_set[char_idx];

        let pos = rand.below(NonZeroUsize::new(bytes.len() + 1).unwrap());
        bytes.insert(pos, c);
    }
}

/// Replace all digits with letters
fn replace_all_with_letters<R: Rand>(bytes: &mut Vec<u8>, rand: &mut R) {
    // Combine uppercase and lowercase
    let all_letters: Vec<u8> = UPPERCASE_LETTERS
        .iter()
        .chain(LOWERCASE_LETTERS.iter())
        .copied()
        .collect();

    for byte in bytes.iter_mut() {
        let idx = rand.below(NonZeroUsize::new(all_letters.len()).unwrap());
        *byte = all_letters[idx];
    }
}

/// Create mixed content with digits, letters, and punctuation
fn create_mixed_content<R: Rand>(bytes: &mut Vec<u8>, rand: &mut R) {
    let all_chars: Vec<u8> = b"0123456789"
        .iter()
        .chain(UPPERCASE_LETTERS.iter())
        .chain(LOWERCASE_LETTERS.iter())
        .chain(PUNCTUATION.iter())
        .copied()
        .collect();

    // Partially replace with random characters
    for byte in bytes.iter_mut() {
        if rand.next() & 1 == 0 {
            let idx = rand.below(NonZeroUsize::new(all_chars.len()).unwrap());
            *byte = all_chars[idx];
        }
    }

    // Also insert some new characters
    let insert_count = 1 + rand.below(NonZeroUsize::new(3).unwrap());
    for _ in 0..insert_count {
        let idx = rand.below(NonZeroUsize::new(all_chars.len()).unwrap());
        let pos = rand.below(NonZeroUsize::new(bytes.len() + 1).unwrap());
        bytes.insert(pos, all_chars[idx]);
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

/// Insert unicode characters at random positions
fn insert_unicode<R: Rand>(bytes: &mut Vec<u8>, rand: &mut R) {
    let count = 1 + rand.below(NonZeroUsize::new(5).unwrap());

    for _ in 0..count {
        let c = generate_interesting_char(rand);
        let mut char_bytes = [0; 4];
        let char_str = c.encode_utf8(&mut char_bytes);

        // Insert at random position
        let pos = rand.below(NonZeroUsize::new(bytes.len() + 1).unwrap());

        // Insert UTF-8 bytes of the character
        bytes.splice(pos..pos, char_str.as_bytes().iter().copied());
    }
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
