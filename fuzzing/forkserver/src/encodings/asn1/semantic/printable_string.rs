//! Semantic mutations for PrintableString types
//!
//! This module implements mutations for PrintableString that test handling of
//! characters outside the allowed set. PrintableString has a restricted alphabet.
//!
//! ## PrintableString in ASN.1
//!
//! PrintableString allows only the following characters:
//! - Uppercase letters: A-Z
//! - Lowercase letters: a-z
//! - Digits: 0-9
//! - Space
//! - Common punctuation: ' ( ) + , - . / : = ?
//!
//! Notably EXCLUDED are: @ & * and most other special characters.
//!
//! ## Mutation Purpose
//!
//! These mutations test:
//! - Whether implementations correctly reject invalid characters
//! - Consistency in handling character set violations
//! - Error reporting for @ & * and other disallowed characters

use libafl_bolts::rands::Rand;
use rasn::prelude::TypeMetadata;
use rasn::types::PrintableString;
use rasn::Codec;
use regex::Regex;
use std::num::NonZeroUsize;

use crate::encodings::asn1::semantic::string::{get_pattern_constraint, get_permitted_alphabet};
use crate::encodings::asn1::strategies::PrintableStringSemanticStrategy;
use crate::encodings::asn1::{decode_with_codec, encode_with_codec, get_size_range, MutationError};

/// Characters that are NOT allowed in PrintableString
const INVALID_CHARS: &[u8] = &[
    0x00, 0x01, 0x02, 0x03, 0x04, 0x05, 0x06, 0x07, 0x08, 0x09, 0x0A, 0x0B, 0x0C, 0x0D, 0x0E, 0x0F,
    0x10, 0x11, 0x12, 0x13, 0x14, 0x15, 0x16, 0x17, 0x18, 0x19, 0x1A, 0x1B, 0x1C, 0x1D, 0x1E, 0x1F,
    b'!', b'"', b'#', b'$', b'%', b'&', b'*', b';', b'<', b'>', b'@', b'[', b'\\', b']', b'^',
    b'_', b'`', b'{', b'|', b'}', b'~', 0x7F,
];

/// PrintableString tag in BER/DER encoding
const PRINTABLESTRING_TAG: u8 = 0x13; // Universal tag 19

/// Apply semantic mutation to a PrintableString type
///
/// These mutations insert characters outside the allowed PrintableString alphabet
/// to test character set validation.
///
/// # Arguments
/// * `input_bytes` - The encoded PrintableString value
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
    strategy: PrintableStringSemanticStrategy,
) -> Result<Vec<u8>, MutationError> {
    // Decode as PrintableString to verify input is valid
    let current: PrintableString = decode_with_codec(input_bytes, codec)?;
    let mut bytes = current.as_bytes().to_vec();

    // Apply mutation strategy
    match strategy {
        PrintableStringSemanticStrategy::InsertInvalidChars => {
            insert_random_invalid_chars(&mut bytes, rand);
        }
        PrintableStringSemanticStrategy::AllInvalidChars => {
            replace_all_with_invalid(&mut bytes, rand);
        }
        PrintableStringSemanticStrategy::SizeConstraintBoundary => {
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
        PrintableStringSemanticStrategy::AlphabetConstraintBoundary => {
            if let Some(alpha) = get_permitted_alphabet(metadata) {
                apply_alphabet_constraint_boundary(&mut bytes, rand, alpha);
            } else {
                return Err(MutationError::InvalidValue);
            }
        }
        PrintableStringSemanticStrategy::PatternConstraintBoundary => {
            if let Some(pattern) = get_pattern_constraint(metadata) {
                apply_pattern_constraint_boundary(&mut bytes, rand, pattern);
            } else {
                return Err(MutationError::InvalidValue);
            }
        }
    }

    // Encode directly as raw bytes with PrintableString tag
    encode_printable_string_raw(&bytes, codec)
}

/// Insert random invalid characters at random positions
fn insert_random_invalid_chars<R: Rand>(bytes: &mut Vec<u8>, rand: &mut R) {
    let count = 1 + rand.below(NonZeroUsize::new(5).unwrap());

    for _ in 0..count {
        let char_idx = rand.below(NonZeroUsize::new(INVALID_CHARS.len()).unwrap());
        let invalid_char = INVALID_CHARS[char_idx];

        let pos = rand.below(NonZeroUsize::new(bytes.len() + 1).unwrap());
        bytes.insert(pos, invalid_char);
    }
}

/// Replace all characters with invalid ones
fn replace_all_with_invalid<R: Rand>(bytes: &mut Vec<u8>, rand: &mut R) {
    for byte in bytes.iter_mut() {
        let char_idx = rand.below(NonZeroUsize::new(INVALID_CHARS.len()).unwrap());
        *byte = INVALID_CHARS[char_idx];
    }
}

/// Encode raw bytes as PrintableString
pub(crate) fn encode_printable_string_raw(
    content: &[u8],
    codec: Codec,
) -> Result<Vec<u8>, MutationError> {
    // First, try to interpret the input as a fully-encoded PrintableString and
    // round-trip it through rasn using the requested codec. This path works for
    // all codecs rasn supports (including PER) when the input is already a
    // valid encoding.
    if let Ok(value) = PrintableString::from_bytes(content) {
        return encode_with_codec(&value, codec);
    }

    match codec {
        Codec::Ber | Codec::Der => {
            let mut result = Vec::with_capacity(content.len() + 4);

            // Tag
            result.push(PRINTABLESTRING_TAG);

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
            result.extend_from_slice(content);

            Ok(result)
        }
        Codec::Uper | Codec::Aper => {
            let mut result = Vec::with_capacity(content.len() + 4);

            if content.len() < 64 {
                result.push(((content.len() as u8) << 1) | 1);
            } else {
                result.push(0x00);
                let mut len = content.len();
                while len > 127 {
                    result.push(((len & 0x7F) as u8) | 0x80);
                    len >>= 7;
                }
                result.push(len as u8);
            }

            // Content bytes as-is (may contain invalidNow characters)
            result.extend_from_slice(content);
            Ok(result)
        }
        _ => Err(MutationError::UnsupportedCodec),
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
