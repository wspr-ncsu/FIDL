//! Integration tests for NumericString semantic mutations
//!
//! These tests verify the NumericString mutator correctly inserts alphabetic
//! and other non-numeric characters that are not allowed in NumericString.

use differential_harness::encodings::asn1::semantic::numeric_string::mutate;
use differential_harness::encodings::asn1::NumericStringSemanticStrategy;
use libafl_bolts::rands::StdRand;
use rasn::types::constraints::{Bounded, Extensible, PatternConstraint, PermittedAlphabet, Size};
use rasn::types::{Constraint, NumericString, Tag, TypeMetadata};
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

    // PermittedAlphabet constraint: 0-9 and space (NumericString allows digits and space)
    let permitted: &'static [u32] = Box::leak(Box::new(
        (b'0'..=b'9')
            .chain(std::iter::once(b' '))
            .map(|b| b as u32)
            .collect::<Vec<_>>(),
    ));
    let alphabet = PermittedAlphabet::new(permitted);
    let alphabet_extensible = Extensible::new(alphabet);
    let alphabet_constraint: &'static Constraint =
        Box::leak(Box::new(Constraint::PermittedAlphabet(alphabet_extensible)));

    // Pattern constraint: digits and spaces
    let pattern_constraint: &'static PatternConstraint = Box::leak(Box::new(PatternConstraint {
        pattern: "^[0-9 ]+$",
    }));
    let pattern_constraint_wrapped: &'static Constraint =
        Box::leak(Box::new(Constraint::Pattern(pattern_constraint)));

    let constraints: &'static [Constraint] = Box::leak(Box::new([
        *size_constraint,
        *alphabet_constraint,
        *pattern_constraint_wrapped,
    ]));

    Box::leak(Box::new(TypeMetadata {
        name: "TestNumericString",
        identifier: None,
        tag: Some(Tag::NUMERIC_STRING),
        asn_type_name: "NumericString",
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

/// NumericString tag constant
const NUMERICSTRING_TAG: u8 = 0x12;

// Helper to check if a byte is a letter
fn is_letter(b: u8) -> bool {
    (b'A'..=b'Z').contains(&b) || (b'a'..=b'z').contains(&b)
}

// =============================================================================
// Tests for InsertUppercase strategy
// =============================================================================

#[test]
fn test_insert_uppercase_adds_uppercase_letter() {
    let input = rasn::der::encode(&NumericString::from_bytes(b"12345").unwrap()).unwrap();
    let mut rand = test_rand();

    let metadata = create_test_metadata();
    let result = mutate(
        &input,
        metadata,
        Codec::Der,
        &mut rand,
        NumericStringSemanticStrategy::InsertUppercase,
    )
    .unwrap();

    assert_eq!(result[0], NUMERICSTRING_TAG);

    let len = result[1] as usize;
    let content = &result[2..2 + len];

    // Should contain at least one uppercase letter
    assert!(
        content.iter().any(|&b| (b'A'..=b'Z').contains(&b)),
        "Should contain at least one uppercase letter"
    );
}

#[test]
fn test_insert_uppercase_increases_length() {
    let input = rasn::der::encode(&NumericString::from_bytes(b"1234").unwrap()).unwrap();
    let mut rand = test_rand();

    let metadata = create_test_metadata();
    let result = mutate(
        &input,
        metadata,
        Codec::Der,
        &mut rand,
        NumericStringSemanticStrategy::InsertUppercase,
    )
    .unwrap();

    let len = result[1] as usize;
    assert!(len > 4, "Should have added letters");
}

#[test]
fn test_insert_uppercase_multiple_insertions() {
    let input = rasn::der::encode(&NumericString::from_bytes(b"12345").unwrap()).unwrap();

    let mut has_multiple = false;
    for seed in 0..50 {
        let mut rand = test_rand_with_seed(seed);
        let metadata = create_test_metadata();
        let result = mutate(
            &input,
            metadata,
            Codec::Der,
            &mut rand,
            NumericStringSemanticStrategy::InsertUppercase,
        )
        .unwrap();

        let len = result[1] as usize;
        let content = &result[2..2 + len];

        let upper_count = content
            .iter()
            .filter(|&&b| (b'A'..=b'Z').contains(&b))
            .count();
        if upper_count > 1 {
            has_multiple = true;
            break;
        }
    }

    assert!(
        has_multiple,
        "Should be able to insert multiple uppercase letters"
    );
}

// =============================================================================
// Tests for InsertLowercase strategy
// =============================================================================

#[test]
fn test_insert_lowercase_adds_lowercase_letter() {
    let input = rasn::der::encode(&NumericString::from_bytes(b"12345").unwrap()).unwrap();
    let mut rand = test_rand();

    let metadata = create_test_metadata();
    let result = mutate(
        &input,
        metadata,
        Codec::Der,
        &mut rand,
        NumericStringSemanticStrategy::InsertLowercase,
    )
    .unwrap();

    let len = result[1] as usize;
    let content = &result[2..2 + len];

    // Should contain at least one lowercase letter
    assert!(
        content.iter().any(|&b| (b'a'..=b'z').contains(&b)),
        "Should contain at least one lowercase letter"
    );
}

#[test]
fn test_insert_lowercase_variety() {
    let input = rasn::der::encode(&NumericString::from_bytes(b"123").unwrap()).unwrap();

    let mut found_chars: Vec<u8> = Vec::new();
    for seed in 0..100 {
        let mut rand = test_rand_with_seed(seed);
        let metadata = create_test_metadata();
        let result = mutate(
            &input,
            metadata,
            Codec::Der,
            &mut rand,
            NumericStringSemanticStrategy::InsertLowercase,
        )
        .unwrap();

        let len = result[1] as usize;
        let content = &result[2..2 + len];

        for &b in content {
            if (b'a'..=b'z').contains(&b) && !found_chars.contains(&b) {
                found_chars.push(b);
            }
        }
    }

    assert!(
        found_chars.len() > 10,
        "Should find variety of lowercase letters, got {} unique",
        found_chars.len()
    );
}

// =============================================================================
// Tests for InsertPunctuation strategy
// =============================================================================

#[test]
fn test_insert_punctuation_adds_punctuation_chars() {
    let input = rasn::der::encode(&NumericString::from_bytes(b"12345").unwrap()).unwrap();
    let mut rand = test_rand();

    let metadata = create_test_metadata();
    let result = mutate(
        &input,
        metadata,
        Codec::Der,
        &mut rand,
        NumericStringSemanticStrategy::InsertPunctuation,
    )
    .unwrap();

    let len = result[1] as usize;
    let content = &result[2..2 + len];

    let punctuation: &[u8] = b"!@#$%^&*()_+-=[]{}|;':\",./<>?";

    // Should contain at least one punctuation character
    assert!(
        content.iter().any(|b| punctuation.contains(b)),
        "Should contain at least one punctuation character"
    );
}

#[test]
fn test_insert_punctuation_variety() {
    let input = rasn::der::encode(&NumericString::from_bytes(b"123").unwrap()).unwrap();

    let punctuation: &[u8] = b"!@#$%^&*()_+-=[]{}|;':\",./<>?";
    let mut found_chars: Vec<u8> = Vec::new();

    for seed in 0..100 {
        let mut rand = test_rand_with_seed(seed);
        let metadata = create_test_metadata();
        let result = mutate(
            &input,
            metadata,
            Codec::Der,
            &mut rand,
            NumericStringSemanticStrategy::InsertPunctuation,
        )
        .unwrap();

        let len = result[1] as usize;
        let content = &result[2..2 + len];

        for &b in content {
            if punctuation.contains(&b) && !found_chars.contains(&b) {
                found_chars.push(b);
            }
        }
    }

    assert!(
        found_chars.len() > 10,
        "Should find variety of punctuation, got {} unique",
        found_chars.len()
    );
}

// =============================================================================
// Tests for AllLetters strategy
// =============================================================================

#[test]
fn test_all_letters_replaces_all_digits() {
    let input = rasn::der::encode(&NumericString::from_bytes(b"12345").unwrap()).unwrap();
    let mut rand = test_rand();

    let metadata = create_test_metadata();
    let result = mutate(
        &input,
        metadata,
        Codec::Der,
        &mut rand,
        NumericStringSemanticStrategy::AllLetters,
    )
    .unwrap();

    let len = result[1] as usize;
    let content = &result[2..2 + len];

    // All bytes should be letters
    assert!(
        content.iter().all(|&b| is_letter(b)),
        "All bytes should be letters"
    );
}

#[test]
fn test_all_letters_preserves_length() {
    let input = rasn::der::encode(&NumericString::from_bytes(b"12345").unwrap()).unwrap();
    let mut rand = test_rand();

    let metadata = create_test_metadata();
    let result = mutate(
        &input,
        metadata,
        Codec::Der,
        &mut rand,
        NumericStringSemanticStrategy::AllLetters,
    )
    .unwrap();

    let len = result[1] as usize;
    assert_eq!(len, 5, "Should preserve original length");
}

#[test]
fn test_all_letters_includes_both_cases() {
    let input = rasn::der::encode(&NumericString::from_bytes(b"12345").unwrap()).unwrap();

    let mut has_upper = false;
    let mut has_lower = false;

    for seed in 0..100 {
        let mut rand = test_rand_with_seed(seed);
        let metadata = create_test_metadata();
        let result = mutate(
            &input,
            metadata,
            Codec::Der,
            &mut rand,
            NumericStringSemanticStrategy::AllLetters,
        )
        .unwrap();

        let len = result[1] as usize;
        let content = &result[2..2 + len];

        if content.iter().any(|&b| (b'A'..=b'Z').contains(&b)) {
            has_upper = true;
        }
        if content.iter().any(|&b| (b'a'..=b'z').contains(&b)) {
            has_lower = true;
        }

        if has_upper && has_lower {
            break;
        }
    }

    assert!(has_upper, "Should produce uppercase letters");
    assert!(has_lower, "Should produce lowercase letters");
}

// =============================================================================
// Tests for MixedContent strategy
// =============================================================================

#[test]
fn test_mixed_content_has_variety() {
    let input = rasn::der::encode(&NumericString::from_bytes(b"12345 67890").unwrap()).unwrap();
    let mut rand = test_rand();

    let metadata = create_test_metadata();
    let result = mutate(
        &input,
        metadata,
        Codec::Der,
        &mut rand,
        NumericStringSemanticStrategy::MixedContent,
    )
    .unwrap();

    let len = result[1] as usize;
    let content = &result[2..2 + len];

    // Should have grown
    assert!(content.len() >= 11, "Should have at least original content");
}

#[test]
fn test_mixed_content_adds_insertions() {
    let input = rasn::der::encode(&NumericString::from_bytes(b"123").unwrap()).unwrap();

    let mut has_insertion = false;
    for seed in 0..50 {
        let mut rand = test_rand_with_seed(seed);
        let metadata = create_test_metadata();
        let result = mutate(
            &input,
            metadata,
            Codec::Der,
            &mut rand,
            NumericStringSemanticStrategy::MixedContent,
        )
        .unwrap();

        let len = result[1] as usize;
        if len > 3 {
            has_insertion = true;
            break;
        }
    }

    assert!(has_insertion, "Should sometimes insert new characters");
}

// =============================================================================
// Tests for InsertUnicode strategy
// =============================================================================

#[test]
fn test_insert_unicode() {
    let input = rasn::der::encode(&NumericString::from_bytes(b"12345").unwrap()).unwrap();
    let mut rand = test_rand();

    let metadata = create_test_metadata();
    let result = mutate(
        &input,
        metadata,
        Codec::Der,
        &mut rand,
        NumericStringSemanticStrategy::InsertUnicode,
    )
    .unwrap();

    let len = result[1] as usize;
    let content = &result[2..2 + len];

    // Convert to string to check for unicode
    // Note: NumericString usually implies it might not be valid UTF8 if strictly interpreted,
    // but our mutation injects UTF8 bytes.
    let s = std::str::from_utf8(content).unwrap_or("");

    // Should contain something other than basic ASCII digits/space
    assert!(
        content.iter().any(|&b| b > 0x7F) || s.chars().any(|c| !c.is_ascii()),
        "Should contain something other than basic ASCII digits/space"
    );
}

// =============================================================================
// Empty string handling tests
// =============================================================================

#[test]
fn test_empty_string_generates_content() {
    let input = rasn::der::encode(&NumericString::from_bytes(b"").unwrap()).unwrap();
    let mut rand = test_rand();

    let metadata = create_test_metadata();
    let result = mutate(
        &input,
        metadata,
        Codec::Der,
        &mut rand,
        NumericStringSemanticStrategy::InsertUppercase,
    )
    .unwrap();

    let len = result[1] as usize;
    assert!(len > 0, "Should generate content for empty string");
}

#[test]
fn test_empty_string_all_letters() {
    let input = rasn::der::encode(&NumericString::from_bytes(b"12345").unwrap()).unwrap();
    let mut rand = test_rand();

    let metadata = create_test_metadata();
    let result = mutate(
        &input,
        metadata,
        Codec::Der,
        &mut rand,
        NumericStringSemanticStrategy::AllLetters,
    )
    .unwrap();

    let len = result[1] as usize;
    // Should have default content "12345" replaced with letters
    assert!(len >= 5, "Should generate content for empty string");
    assert!(result != b"12345");
}

// =============================================================================
// BER codec tests
// =============================================================================

#[test]
fn test_numeric_string_ber_codec() {
    let input = rasn::ber::encode(&NumericString::from_bytes(b"12345").unwrap()).unwrap();
    let mut rand = test_rand();

    let metadata = create_test_metadata();
    let result = mutate(
        &input,
        metadata,
        Codec::Ber,
        &mut rand,
        NumericStringSemanticStrategy::InsertUppercase,
    )
    .unwrap();

    assert_eq!(result[0], NUMERICSTRING_TAG);
}

// =============================================================================
// All strategies iterator test
// =============================================================================

#[test]
fn test_all_numeric_string_strategies_produce_valid_output() {
    let input = rasn::der::encode(&NumericString::from_bytes(b"12345 67890").unwrap()).unwrap();

    for strategy in NumericStringSemanticStrategy::all() {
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
            bytes[0], NUMERICSTRING_TAG,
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
    let input = rasn::der::encode(&NumericString::from_bytes(b"123").unwrap()).unwrap();

    for seed in 0..100 {
        for strategy in NumericStringSemanticStrategy::all() {
            let mut rand = test_rand_with_seed(seed);
            let metadata = create_test_metadata();
            let result = mutate(&input, metadata, Codec::Der, &mut rand, strategy).unwrap();

            // Verify TLV structure
            assert_eq!(result[0], NUMERICSTRING_TAG, "Tag should be NumericString");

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
        }
    }
}

// =============================================================================
// Valid NumericString characters test
// =============================================================================

#[test]
fn test_valid_numeric_string_characters() {
    // NumericString only allows: 0-9 and space
    let valid: &[u8] = b"0123456789 ";

    let input = rasn::der::encode(&NumericString::from_bytes(b"123").unwrap()).unwrap();

    for strategy in NumericStringSemanticStrategy::all() {
        let mut rand = test_rand();
        let metadata = create_test_metadata();
        let result = mutate(&input, metadata, Codec::Der, &mut rand, strategy).unwrap();

        let len = result[1] as usize;
        let content = &result[2..2 + len];

        // All strategies should introduce invalid characters
        let has_invalid = content.iter().any(|b| !valid.contains(b));
        assert!(
            has_invalid,
            "Strategy {:?} should introduce invalid characters",
            strategy
        );
    }
}
