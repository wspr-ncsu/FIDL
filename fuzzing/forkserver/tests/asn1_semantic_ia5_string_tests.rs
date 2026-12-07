//! Integration tests for IA5String semantic mutations
//!
//! These tests verify the IA5String mutator correctly inserts non-ASCII bytes
//! to test character set validation in implementations.

use differential_harness::encodings::asn1::semantic::ia5_string::mutate;
use differential_harness::encodings::asn1::Ia5StringSemanticStrategy;
use libafl_bolts::rands::StdRand;
use rasn::types::constraints::{Bounded, Extensible, PatternConstraint, PermittedAlphabet, Size};
use rasn::types::{Constraint, Ia5String, Tag, TypeMetadata};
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

    // PermittedAlphabet constraint: A-Za-z0-9 (common subset)
    let permitted: &'static [u32] = Box::leak(Box::new(
        (b'A'..=b'Z')
            .chain(b'a'..=b'z')
            .chain(b'0'..=b'9')
            .map(|b| b as u32)
            .collect::<Vec<_>>(),
    ));
    let alphabet = PermittedAlphabet::new(permitted);
    let alphabet_extensible = Extensible::new(alphabet);
    let alphabet_constraint: &'static Constraint =
        Box::leak(Box::new(Constraint::PermittedAlphabet(alphabet_extensible)));

    // Pattern constraint: alphanumeric and spaces
    let pattern_constraint: &'static PatternConstraint = Box::leak(Box::new(PatternConstraint {
        pattern: "^[A-Za-z0-9 ]+$",
    }));
    let pattern_constraint_wrapped: &'static Constraint =
        Box::leak(Box::new(Constraint::Pattern(pattern_constraint)));

    let constraints: &'static [Constraint] = Box::leak(Box::new([
        *size_constraint,
        *alphabet_constraint,
        *pattern_constraint_wrapped,
    ]));

    Box::leak(Box::new(TypeMetadata {
        name: "TestIa5String",
        identifier: None,
        tag: Some(Tag::IA5_STRING),
        asn_type_name: "IA5String",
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

/// IA5String tag constant
const IA5STRING_TAG: u8 = 0x16;

// =============================================================================
// Tests for InsertHighBytes strategy
// =============================================================================

#[test]
fn test_insert_high_bytes_adds_non_ascii() {
    let input = rasn::der::encode(&Ia5String::from_iso646_bytes(b"hello").unwrap()).unwrap();
    let mut rand = test_rand();

    let metadata = create_test_metadata();
    let result = mutate(
        &input,
        metadata,
        Codec::Der,
        &mut rand,
        Ia5StringSemanticStrategy::InsertHighBytes,
    )
    .unwrap();

    // Should have IA5String tag
    assert_eq!(result[0], IA5STRING_TAG);

    // Extract content
    let len = result[1] as usize;
    let content = &result[2..2 + len];

    // Should contain at least one high-bit byte (0x80-0xFF)
    assert!(
        content.iter().any(|&b| b >= 0x80),
        "Should contain high-bit bytes"
    );
}

#[test]
fn test_insert_high_bytes_multiple_insertions() {
    let input = rasn::der::encode(&Ia5String::from_iso646_bytes(b"test data").unwrap()).unwrap();

    let mut has_multiple = false;
    for seed in 0..50 {
        let mut rand = test_rand_with_seed(seed);
        let metadata = create_test_metadata();
        let result = mutate(
            &input,
            metadata,
            Codec::Der,
            &mut rand,
            Ia5StringSemanticStrategy::InsertHighBytes,
        )
        .unwrap();

        let len = result[1] as usize;
        let content = &result[2..2 + len];

        let high_count = content.iter().filter(|&&b| b >= 0x80).count();
        if high_count > 1 {
            has_multiple = true;
            break;
        }
    }

    assert!(
        has_multiple,
        "Should be able to insert multiple high-bit bytes"
    );
}

#[test]
fn test_insert_high_bytes_empty_string() {
    let input = rasn::der::encode(&Ia5String::from_iso646_bytes(b"").unwrap()).unwrap();
    let mut rand = test_rand();

    let metadata = create_test_metadata();
    let result = mutate(
        &input,
        metadata,
        Codec::Der,
        &mut rand,
        Ia5StringSemanticStrategy::InsertHighBytes,
    )
    .unwrap();

    let len = result[1] as usize;
    assert!(len > 0, "Should have added content");

    let content = &result[2..2 + len];
    assert!(
        content.iter().any(|&b| b >= 0x80),
        "Should contain high-bit bytes"
    );
}

// =============================================================================
// Tests for AllHighBytes strategy
// =============================================================================

#[test]
fn test_all_high_bytes_replaces_all_content() {
    let input = rasn::der::encode(&Ia5String::from_iso646_bytes(b"hello").unwrap()).unwrap();
    let mut rand = test_rand();

    let metadata = create_test_metadata();
    let result = mutate(
        &input,
        metadata,
        Codec::Der,
        &mut rand,
        Ia5StringSemanticStrategy::AllHighBytes,
    )
    .unwrap();

    let len = result[1] as usize;
    let content = &result[2..2 + len];

    // All bytes should be high-bit
    assert!(
        content.iter().all(|&b| b >= 0x80),
        "All bytes should have high bit set"
    );
}

#[test]
fn test_all_high_bytes_preserves_length() {
    let input = rasn::der::encode(&Ia5String::from_iso646_bytes(b"12345").unwrap()).unwrap();
    let mut rand = test_rand();

    let metadata = create_test_metadata();
    let result = mutate(
        &input,
        metadata,
        Codec::Der,
        &mut rand,
        Ia5StringSemanticStrategy::AllHighBytes,
    )
    .unwrap();

    let len = result[1] as usize;
    assert_eq!(len, 5, "Should preserve original length");
}

#[test]
fn test_all_high_bytes_empty_string_generates_content() {
    let input = rasn::der::encode(&Ia5String::from_iso646_bytes(b"").unwrap()).unwrap();
    let mut rand = test_rand();

    let metadata = create_test_metadata();
    let result = mutate(
        &input,
        metadata,
        Codec::Der,
        &mut rand,
        Ia5StringSemanticStrategy::AllHighBytes,
    )
    .unwrap();

    let len = result[1] as usize;
    assert!(len >= 3, "Should generate content for empty string");

    let content = &result[2..2 + len];
    assert!(
        content.iter().all(|&b| b >= 0x80),
        "All generated bytes should be high-bit"
    );
}

// =============================================================================
// Tests for MixedValidInvalid strategy
// =============================================================================

#[test]
fn test_mixed_valid_invalid_has_both_types() {
    let input = rasn::der::encode(&Ia5String::from_iso646_bytes(b"hello world").unwrap()).unwrap();

    let mut has_both = false;
    for seed in 0..50 {
        let mut rand = test_rand_with_seed(seed);
        let metadata = create_test_metadata();
        let result = mutate(
            &input,
            metadata,
            Codec::Der,
            &mut rand,
            Ia5StringSemanticStrategy::MixedValidInvalid,
        )
        .unwrap();

        let len = result[1] as usize;
        let content = &result[2..2 + len];

        let has_valid = content.iter().any(|&b| b < 0x80);
        let has_invalid = content.iter().any(|&b| b >= 0x80);

        if has_valid && has_invalid {
            has_both = true;
            break;
        }
    }

    assert!(
        has_both,
        "Should produce mixed content with both valid and invalid bytes"
    );
}

#[test]
fn test_mixed_valid_invalid_empty_string() {
    let input = rasn::der::encode(&Ia5String::from_iso646_bytes(b"").unwrap()).unwrap();
    let mut rand = test_rand();

    let metadata = create_test_metadata();
    let result = mutate(
        &input,
        metadata,
        Codec::Der,
        &mut rand,
        Ia5StringSemanticStrategy::InsertHighBytes,
    )
    .unwrap();

    let len = result[1] as usize;
    assert!(len > 0, "Should generate content for empty string");
}

// =============================================================================
// Long form length encoding tests
// =============================================================================

#[test]
fn test_long_form_length_encoding() {
    // Create a string that will result in content > 127 bytes after mutation
    let long_input = "a".repeat(200);
    let input =
        rasn::der::encode(&Ia5String::from_iso646_bytes(long_input.as_bytes()).unwrap()).unwrap();
    let mut rand = test_rand();

    let metadata = create_test_metadata();
    let result = mutate(
        &input,
        metadata,
        Codec::Der,
        &mut rand,
        Ia5StringSemanticStrategy::AllHighBytes,
    )
    .unwrap();

    // Should use long form length encoding
    assert_eq!(result[0], IA5STRING_TAG);
    assert_eq!(result[1], 0x81, "Should use long form length indicator");
    assert_eq!(result[2] as usize, 200, "Actual length should be 200");
}

#[test]
fn test_very_long_content_two_byte_length() {
    // Create a string > 255 bytes
    let very_long = "x".repeat(300);
    let input =
        rasn::der::encode(&Ia5String::from_iso646_bytes(very_long.as_bytes()).unwrap()).unwrap();
    let mut rand = test_rand();

    let metadata = create_test_metadata();
    let result = mutate(
        &input,
        metadata,
        Codec::Der,
        &mut rand,
        Ia5StringSemanticStrategy::AllHighBytes,
    )
    .unwrap();

    // Should use 2-byte length encoding
    assert_eq!(result[0], IA5STRING_TAG);
    assert_eq!(result[1], 0x82, "Should use 2-byte length indicator");

    let len = ((result[2] as usize) << 8) | (result[3] as usize);
    assert_eq!(len, 300, "Length should be 300");
}

// =============================================================================
// BER codec tests
// =============================================================================

#[test]
fn test_ia5_string_ber_codec() {
    let input = rasn::ber::encode(&Ia5String::from_iso646_bytes(b"hello").unwrap()).unwrap();
    let mut rand = test_rand();

    let metadata = create_test_metadata();
    let result = mutate(
        &input,
        metadata,
        Codec::Ber,
        &mut rand,
        Ia5StringSemanticStrategy::InsertHighBytes,
    )
    .unwrap();

    assert_eq!(result[0], IA5STRING_TAG);
}

// =============================================================================
// All strategies iterator test
// =============================================================================

#[test]
fn test_all_ia5_string_strategies_produce_valid_output() {
    let input = rasn::der::encode(&Ia5String::from_iso646_bytes(b"hello world").unwrap()).unwrap();

    for strategy in Ia5StringSemanticStrategy::all() {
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
            bytes[0], IA5STRING_TAG,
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
    let input = rasn::der::encode(&Ia5String::from_iso646_bytes(b"test").unwrap()).unwrap();

    for seed in 0..100 {
        for strategy in Ia5StringSemanticStrategy::all() {
            let mut rand = test_rand_with_seed(seed);
            let metadata = create_test_metadata();
            let result = mutate(&input, metadata, Codec::Der, &mut rand, strategy).unwrap();

            // Verify TLV structure
            assert_eq!(result[0], IA5STRING_TAG, "Tag should be IA5String");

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
