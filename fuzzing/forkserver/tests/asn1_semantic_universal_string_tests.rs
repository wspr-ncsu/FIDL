//! Integration tests for UniversalString semantic mutations
//!
//! These tests verify the UniversalString mutator correctly inserts code points
//! outside valid Unicode ranges to test decoder robustness.

use differential_harness::encodings::asn1::semantic::universal_string::mutate;
use differential_harness::encodings::asn1::MutationError;
use differential_harness::encodings::asn1::UniversalStringSemanticStrategy;
use libafl_bolts::rands::StdRand;
use rasn::types::constraints::{Bounded, Extensible, PatternConstraint, PermittedAlphabet, Size};
use rasn::types::{Constraint, Tag, TypeMetadata};
use rasn::Codec;

fn test_rand() -> StdRand {
    StdRand::with_seed(42)
}

fn test_rand_with_seed(seed: u64) -> StdRand {
    StdRand::with_seed(seed)
}

fn create_test_metadata() -> &'static TypeMetadata {
    // Create metadata with all constraint types so all strategies work
    // Size constraint: 0..1000 (wide range to not interfere with other strategies)
    let size_bounded = Bounded::Range {
        start: Some(0),
        end: Some(1000),
    };
    let size = Size::new(size_bounded);
    let size_extensible = Extensible::new(size);
    let size_constraint: &'static Constraint =
        Box::leak(Box::new(Constraint::Size(size_extensible)));

    // PermittedAlphabet constraint: Basic Latin letters (A-Z, a-z)
    let permitted: &'static [u32] = Box::leak(Box::new(
        (b'A'..=b'Z')
            .chain(b'a'..=b'z')
            .map(|b| b as u32)
            .collect::<Vec<_>>(),
    ));
    let alphabet = PermittedAlphabet::new(permitted);
    let alphabet_extensible = Extensible::new(alphabet);
    let alphabet_constraint: &'static Constraint =
        Box::leak(Box::new(Constraint::PermittedAlphabet(alphabet_extensible)));

    // Pattern constraint: alphabetic only
    let pattern_constraint: &'static PatternConstraint = Box::leak(Box::new(PatternConstraint {
        pattern: "^[A-Za-z]+$",
    }));
    let pattern_constraint_wrapped: &'static Constraint =
        Box::leak(Box::new(Constraint::Pattern(pattern_constraint)));

    let constraints: &'static [Constraint] = Box::leak(Box::new([
        *size_constraint,
        *alphabet_constraint,
        *pattern_constraint_wrapped,
    ]));

    Box::leak(Box::new(TypeMetadata {
        name: "TestUniversalString",
        identifier: None,
        tag: Some(Tag::UNIVERSAL_STRING),
        asn_type_name: "UniversalString",
        constraints,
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

/// UniversalString tag constant
const UNIVERSALSTRING_TAG: u8 = 0x1C;

/// Helper to create a valid UniversalString encoding
fn create_valid_universal_string() -> Vec<u8> {
    // Create a simple UniversalString with "AB"
    // Each character is 4 bytes in big-endian
    let code_points = vec![0x00000041u32, 0x00000042u32]; // 'A', 'B'

    let mut content = Vec::new();
    for cp in code_points {
        content.extend_from_slice(&cp.to_be_bytes());
    }

    let mut result = vec![UNIVERSALSTRING_TAG, content.len() as u8];
    result.extend_from_slice(&content);
    result
}

/// Helper to parse UniversalString content to code points
fn parse_code_points(result: &[u8]) -> Vec<u32> {
    // Skip tag
    assert_eq!(result[0], UNIVERSALSTRING_TAG);

    // Parse length
    let (len, header_size) = if result[1] < 128 {
        (result[1] as usize, 2)
    } else if result[1] == 0x81 {
        (result[2] as usize, 3)
    } else {
        (((result[2] as usize) << 8) | (result[3] as usize), 4)
    };

    let content = &result[header_size..header_size + len];

    content
        .chunks_exact(4)
        .map(|chunk| {
            ((chunk[0] as u32) << 24)
                | ((chunk[1] as u32) << 16)
                | ((chunk[2] as u32) << 8)
                | (chunk[3] as u32)
        })
        .collect()
}

// =============================================================================
// Tests for InsertBeyondUnicode strategy
// =============================================================================

#[test]
fn test_insert_beyond_unicode_adds_invalid_code_points() {
    let input = create_valid_universal_string();
    let mut rand = test_rand();

    let metadata = create_test_metadata();
    let result = mutate(
        &input,
        metadata,
        Codec::Der,
        &mut rand,
        UniversalStringSemanticStrategy::InsertBeyondUnicode,
    )
    .unwrap();

    let code_points = parse_code_points(&result);

    // Should contain at least one code point > 0x10FFFF (Unicode max)
    assert!(
        code_points.iter().any(|&cp| cp > 0x10FFFF),
        "Should contain code points beyond Unicode range"
    );
}

#[test]
fn test_insert_beyond_unicode_variety() {
    let input = create_valid_universal_string();

    let mut beyond_values: Vec<u32> = Vec::new();
    for seed in 0..50 {
        let mut rand = test_rand_with_seed(seed);
        let metadata = create_test_metadata();
        let result = mutate(
            &input,
            metadata,
            Codec::Der,
            &mut rand,
            UniversalStringSemanticStrategy::InsertBeyondUnicode,
        )
        .unwrap();

        let code_points = parse_code_points(&result);
        for cp in code_points {
            if cp > 0x10FFFF && !beyond_values.contains(&cp) {
                beyond_values.push(cp);
            }
        }
    }

    assert!(
        beyond_values.len() > 1,
        "Should produce variety of beyond-Unicode values, got {} unique",
        beyond_values.len()
    );
}

#[test]
fn test_insert_beyond_unicode_multiple() {
    let input = create_valid_universal_string();

    let mut has_multiple = false;
    for seed in 0..50 {
        let mut rand = test_rand_with_seed(seed);
        let metadata = create_test_metadata();
        let result = mutate(
            &input,
            metadata,
            Codec::Der,
            &mut rand,
            UniversalStringSemanticStrategy::InsertBeyondUnicode,
        )
        .unwrap();

        let code_points = parse_code_points(&result);
        let beyond_count = code_points.iter().filter(|&&cp| cp > 0x10FFFF).count();

        if beyond_count > 1 {
            has_multiple = true;
            break;
        }
    }

    assert!(
        has_multiple,
        "Should be able to insert multiple beyond-Unicode code points"
    );
}

// =============================================================================
// Tests for InsertSurrogates strategy
// =============================================================================

#[test]
fn test_insert_surrogates_adds_surrogate_code_points() {
    let input = create_valid_universal_string();
    let mut rand = test_rand();

    let metadata = create_test_metadata();
    let result = mutate(
        &input,
        metadata,
        Codec::Der,
        &mut rand,
        UniversalStringSemanticStrategy::InsertSurrogates,
    )
    .unwrap();

    let code_points = parse_code_points(&result);

    // Should contain at least one surrogate (0xD800-0xDFFF)
    assert!(
        code_points
            .iter()
            .any(|&cp| (0xD800..=0xDFFF).contains(&cp)),
        "Should contain surrogate code points"
    );
}

#[test]
fn test_insert_surrogates_variety() {
    let input = create_valid_universal_string();

    let mut surrogate_values: Vec<u32> = Vec::new();
    for seed in 0..100 {
        let mut rand = test_rand_with_seed(seed);
        let metadata = create_test_metadata();
        let result = mutate(
            &input,
            metadata,
            Codec::Der,
            &mut rand,
            UniversalStringSemanticStrategy::InsertSurrogates,
        )
        .unwrap();

        let code_points = parse_code_points(&result);
        for cp in code_points {
            if (0xD800..=0xDFFF).contains(&cp) && !surrogate_values.contains(&cp) {
                surrogate_values.push(cp);
            }
        }
    }

    assert!(
        surrogate_values.len() > 10,
        "Should produce variety of surrogate values, got {} unique",
        surrogate_values.len()
    );
}

#[test]
fn test_insert_surrogates_high_and_low() {
    let input = create_valid_universal_string();

    let mut has_high = false;
    let mut has_low = false;

    for seed in 0..100 {
        let mut rand = test_rand_with_seed(seed);
        let metadata = create_test_metadata();
        let result = mutate(
            &input,
            metadata,
            Codec::Der,
            &mut rand,
            UniversalStringSemanticStrategy::InsertSurrogates,
        )
        .unwrap();

        let code_points = parse_code_points(&result);
        for cp in code_points {
            if (0xD800..=0xDBFF).contains(&cp) {
                has_high = true; // High surrogate
            }
            if (0xDC00..=0xDFFF).contains(&cp) {
                has_low = true; // Low surrogate
            }
        }

        if has_high && has_low {
            break;
        }
    }

    assert!(has_high, "Should produce high surrogate code points");
    assert!(has_low, "Should produce low surrogate code points");
}

// =============================================================================
// Tests for InsertNonCharacters strategy
// =============================================================================

#[test]
fn test_insert_non_characters_adds_non_character_code_points() {
    let input = create_valid_universal_string();
    let mut rand = test_rand();

    let metadata = create_test_metadata();
    let result = mutate(
        &input,
        metadata,
        Codec::Der,
        &mut rand,
        UniversalStringSemanticStrategy::InsertNonCharacters,
    )
    .unwrap();

    let code_points = parse_code_points(&result);

    // Non-characters: U+FFFE, U+FFFF, U+FDD0-U+FDEF, and U+nFFFE/U+nFFFF for each plane
    let non_char_codes = [
        0xFFFE, 0xFFFF, 0xFDD0, 0xFDEF, 0x1FFFE, 0x1FFFF, 0x2FFFE, 0x2FFFF, 0x10FFFE, 0x10FFFF,
    ];
    let fdd_range = 0xFDD0..=0xFDEF;

    assert!(
        code_points
            .iter()
            .any(|&cp| { non_char_codes.contains(&cp) || fdd_range.contains(&cp) }),
        "Should contain non-character code points"
    );
}

// =============================================================================
// Tests for InsertUnassigned strategy
// =============================================================================

#[test]
fn test_insert_unassigned_adds_unassigned_code_points() {
    let input = create_valid_universal_string();
    let mut rand = test_rand();

    let metadata = create_test_metadata();
    let result = mutate(
        &input,
        metadata,
        Codec::Der,
        &mut rand,
        UniversalStringSemanticStrategy::InsertUnassigned,
    )
    .unwrap();

    let code_points = parse_code_points(&result);

    // Check that new code points were added (string grew)
    assert!(
        code_points.len() > 2,
        "Should have added unassigned code points"
    );
}

#[test]
fn test_insert_unassigned_includes_private_use() {
    let input = create_valid_universal_string();

    let mut has_pua = false;
    for seed in 0..50 {
        let mut rand = test_rand_with_seed(seed);
        let metadata = create_test_metadata();
        let result = mutate(
            &input,
            metadata,
            Codec::Der,
            &mut rand,
            UniversalStringSemanticStrategy::InsertUnassigned,
        )
        .unwrap();

        let code_points = parse_code_points(&result);
        for cp in code_points {
            // Check for private use areas
            if (0xF0000..=0xFFFFD).contains(&cp) || (0x100000..=0x10FFFD).contains(&cp) {
                has_pua = true;
                break;
            }
        }

        if has_pua {
            break;
        }
    }

    assert!(
        has_pua,
        "Should sometimes produce Private Use Area code points"
    );
}

// =============================================================================
// Error handling tests
// =============================================================================

#[test]
fn test_universal_string_invalid_tag() {
    let input = vec![0x02, 0x01, 0x00]; // INTEGER, not UniversalString
    let mut rand = test_rand();

    let metadata = create_test_metadata();
    let result = mutate(
        &input,
        metadata,
        Codec::Der,
        &mut rand,
        UniversalStringSemanticStrategy::InsertBeyondUnicode,
    );

    assert!(matches!(result, Err(MutationError::DecodeError)));
}

// =============================================================================
// BER codec tests
// =============================================================================

#[test]
fn test_universal_string_ber_codec() {
    let input = create_valid_universal_string();
    let mut rand = test_rand();

    let metadata = create_test_metadata();
    let result = mutate(
        &input,
        metadata,
        Codec::Ber,
        &mut rand,
        UniversalStringSemanticStrategy::InsertBeyondUnicode,
    )
    .unwrap();

    assert_eq!(result[0], UNIVERSALSTRING_TAG);
}

// =============================================================================
// All strategies iterator test
// =============================================================================

#[test]
fn test_all_universal_string_strategies_produce_valid_output() {
    let input = create_valid_universal_string();

    for strategy in UniversalStringSemanticStrategy::all() {
        let mut rand = test_rand();

        let metadata = create_test_metadata();
        let result = mutate(&input, metadata, Codec::Der, &mut rand, strategy);

        assert!(
            result.is_ok(),
            "Strategy {:?} failed to produce output",
            strategy
        );

        let bytes = result.unwrap();
        assert_eq!(
            bytes[0], UNIVERSALSTRING_TAG,
            "Strategy {:?} should preserve tag",
            strategy
        );
    }
}

// =============================================================================
// Property-based tests
// =============================================================================

#[test]
fn test_output_always_has_correct_tlv_structure() {
    let input = create_valid_universal_string();

    for seed in 0..50 {
        for strategy in UniversalStringSemanticStrategy::all() {
            let mut rand = test_rand_with_seed(seed);
            let metadata = create_test_metadata();
            let result = mutate(&input, metadata, Codec::Der, &mut rand, strategy).unwrap();

            // Verify TLV structure
            assert_eq!(
                result[0], UNIVERSALSTRING_TAG,
                "Tag should be UniversalString"
            );

            // Parse length and verify content length matches
            let (len, header_size) = if result[1] < 128 {
                (result[1] as usize, 2)
            } else if result[1] == 0x81 {
                (result[2] as usize, 3)
            } else {
                (((result[2] as usize) << 8) | (result[3] as usize), 4)
            };

            assert_eq!(
                result.len(),
                header_size + len,
                "Content length should match header"
            );

            // Content should be multiple of 4 (32-bit code points)
            assert!(len % 4 == 0, "Content length should be multiple of 4");
        }
    }
}

#[test]
fn test_code_points_are_32_bit_big_endian() {
    let input = create_valid_universal_string();
    let mut rand = test_rand();

    let metadata = create_test_metadata();
    let result = mutate(
        &input,
        metadata,
        Codec::Der,
        &mut rand,
        UniversalStringSemanticStrategy::InsertBeyondUnicode,
    )
    .unwrap();

    // Extract a code point and verify it's valid 32-bit big-endian
    let code_points = parse_code_points(&result);

    // Find a beyond-Unicode code point
    let beyond = code_points.iter().find(|&&cp| cp > 0x10FFFF);
    assert!(beyond.is_some(), "Should have a beyond-Unicode code point");

    let _cp = *beyond.unwrap();
    // Value is valid if we got here (it was successfully parsed from bytes)
}
