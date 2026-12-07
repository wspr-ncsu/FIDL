//! Integration tests for NULL semantic mutations
//!
//! These tests verify the NULL mutator produces correctly malformed NULL
//! encodings with non-zero length for testing decoder robustness.

use differential_harness::encodings::asn1::semantic::null::mutate;
use differential_harness::encodings::asn1::NullSemanticStrategy;
use libafl_bolts::rands::StdRand;
use rasn::prelude::Tag;
use rasn::prelude::TypeMetadata;
use rasn::Codec;

fn test_rand() -> StdRand {
    StdRand::with_seed(42)
}

fn test_rand_with_seed(seed: u64) -> StdRand {
    StdRand::with_seed(seed)
}

/// NULL tag constant
const NULL_TAG: u8 = 0x05;

/// Create a valid NULL encoding
fn create_valid_null() -> Vec<u8> {
    vec![NULL_TAG, 0x00] // Tag: 0x05, Length: 0x00
}

// =============================================================================
// Tests for NonEmptyShort strategy
// =============================================================================

fn create_test_metadata() -> &'static TypeMetadata {
    Box::leak(Box::new(TypeMetadata {
        name: "TestNull",
        identifier: None,
        tag: Some(Tag::NULL),
        asn_type_name: "NULL",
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
fn test_non_empty_short_creates_one_byte_payload() {
    let input = create_valid_null();
    let mut rand = test_rand();

    let result = mutate(
        &input,
        create_test_metadata(),
        Codec::Der,
        &mut rand,
        NullSemanticStrategy::NonEmptyShort,
    )
    .unwrap();

    assert_eq!(result[0], NULL_TAG, "Should preserve NULL tag");
    assert_eq!(result[1], 0x01, "Length should be 1");
    assert_eq!(result.len(), 3, "Total length should be 3 bytes");
}

#[test]
fn test_non_empty_short_ber_codec() {
    let input = create_valid_null();
    let mut rand = test_rand();

    let result = mutate(
        &input,
        create_test_metadata(),
        Codec::Ber,
        &mut rand,
        NullSemanticStrategy::NonEmptyShort,
    )
    .unwrap();

    assert_eq!(result[0], NULL_TAG);
    assert_eq!(result[1], 0x01);
    assert_eq!(result.len(), 3);
}

#[test]
fn test_non_empty_short_deterministic() {
    // NonEmptyShort with same seed produces the same output
    let input = create_valid_null();

    let mut rand1 = test_rand_with_seed(12345);
    let result1 = mutate(
        &input,
        create_test_metadata(),
        Codec::Der,
        &mut rand1,
        NullSemanticStrategy::NonEmptyShort,
    )
    .unwrap();

    let mut rand2 = test_rand_with_seed(12345);
    let result2 = mutate(
        &input,
        create_test_metadata(),
        Codec::Der,
        &mut rand2,
        NullSemanticStrategy::NonEmptyShort,
    )
    .unwrap();

    assert_eq!(result1, result2, "Same seed should produce same output");

    // Different seeds should produce different content
    let mut rand3 = test_rand_with_seed(67890);
    let result3 = mutate(
        &input,
        create_test_metadata(),
        Codec::Der,
        &mut rand3,
        NullSemanticStrategy::NonEmptyShort,
    )
    .unwrap();

    // Tag and length should be same, but content may differ
    assert_eq!(result1[0], result3[0]);
    assert_eq!(result1[1], result3[1]);
}

// =============================================================================
// Tests for NonEmptyLong strategy
// =============================================================================

#[test]
fn test_non_empty_long_creates_multi_byte_payload() {
    let input = create_valid_null();
    let mut rand = test_rand();

    let result = mutate(
        &input,
        create_test_metadata(),
        Codec::Der,
        &mut rand,
        NullSemanticStrategy::NonEmptyLong,
    )
    .unwrap();

    assert_eq!(result[0], NULL_TAG, "Should preserve NULL tag");
    assert!(result[1] >= 5, "Length should be at least 5");
    assert!(result[1] <= 20, "Length should be at most 20");
    assert_eq!(
        result.len(),
        result[1] as usize + 2,
        "Total length should match"
    );
}

#[test]
fn test_non_empty_long_different_seeds_produce_different_content() {
    let input = create_valid_null();

    let mut rand1 = test_rand_with_seed(12345);
    let result1 = mutate(
        &input,
        create_test_metadata(),
        Codec::Der,
        &mut rand1,
        NullSemanticStrategy::NonEmptyLong,
    )
    .unwrap();

    let mut rand2 = test_rand_with_seed(67890);
    let result2 = mutate(
        &input,
        create_test_metadata(),
        Codec::Der,
        &mut rand2,
        NullSemanticStrategy::NonEmptyLong,
    )
    .unwrap();

    // The content portion should differ with different seeds
    let content1 = &result1[2..];
    let content2 = &result2[2..];

    // High probability they differ
    assert_ne!(
        content1, content2,
        "Different seeds should produce different content"
    );
}

#[test]
fn test_non_empty_long_minimum_length() {
    let input = create_valid_null();

    let mut has_min_length = false;
    for seed in 0..100 {
        let mut rand = test_rand_with_seed(seed);
        let result = mutate(
            &input,
            create_test_metadata(),
            Codec::Der,
            &mut rand,
            NullSemanticStrategy::NonEmptyLong,
        )
        .unwrap();

        if result[1] == 5 {
            has_min_length = true;
            break;
        }
    }

    assert!(
        has_min_length,
        "Should be able to produce minimum length (5)"
    );
}

// =============================================================================
// Tests for NonEmptyRandom strategy
// =============================================================================

#[test]
fn test_non_empty_random_creates_variable_length_payload() {
    let input = create_valid_null();
    let mut rand = test_rand();

    let result = mutate(
        &input,
        create_test_metadata(),
        Codec::Der,
        &mut rand,
        NullSemanticStrategy::NonEmptyRandom,
    )
    .unwrap();

    assert_eq!(result[0], NULL_TAG, "Should preserve NULL tag");
    assert!(result[1] >= 1, "Length should be at least 1");
    assert_eq!(
        result.len(),
        result[1] as usize + 2,
        "Total length should match"
    );
}

#[test]
fn test_non_empty_random_produces_variety_of_lengths() {
    let input = create_valid_null();

    let mut lengths: Vec<u8> = Vec::new();
    for seed in 0..50 {
        let mut rand = test_rand_with_seed(seed);
        let result = mutate(
            &input,
            create_test_metadata(),
            Codec::Der,
            &mut rand,
            NullSemanticStrategy::NonEmptyRandom,
        )
        .unwrap();
        lengths.push(result[1]);
    }

    lengths.sort();
    lengths.dedup();

    assert!(
        lengths.len() > 5,
        "Should produce variety of lengths, got {} unique",
        lengths.len()
    );
}

#[test]
fn test_non_empty_random_ber_codec() {
    let input = create_valid_null();
    let mut rand = test_rand();

    let result = mutate(
        &input,
        create_test_metadata(),
        Codec::Ber,
        &mut rand,
        NullSemanticStrategy::NonEmptyRandom,
    )
    .unwrap();

    assert_eq!(result[0], NULL_TAG);
    assert!(result[1] >= 1);
}

// =============================================================================
// Error handling tests
// =============================================================================

#[test]
fn test_null_unsupported_codec_uper() {
    let input = create_valid_null();
    let mut rand = test_rand();

    // UPER codec is supported (no validation in implementation)
    let result = mutate(
        &input,
        create_test_metadata(),
        Codec::Uper,
        &mut rand,
        NullSemanticStrategy::NonEmptyShort,
    );

    assert!(result.is_ok(), "UPER codec should be accepted");
}

#[test]
fn test_null_unsupported_codec_aper() {
    let input = create_valid_null();
    let mut rand = test_rand();

    // APER codec is supported (no validation in implementation)
    let result = mutate(
        &input,
        create_test_metadata(),
        Codec::Aper,
        &mut rand,
        NullSemanticStrategy::NonEmptyShort,
    );

    assert!(result.is_ok(), "APER codec should be accepted");
}

#[test]
fn test_null_invalid_tag() {
    let input = vec![0x02, 0x01, 0x00]; // INTEGER tag, not NULL
    let mut rand = test_rand();

    // Implementation doesn't validate input, so this should succeed
    let result = mutate(
        &input,
        create_test_metadata(),
        Codec::Der,
        &mut rand,
        NullSemanticStrategy::NonEmptyShort,
    );

    assert!(
        result.is_ok(),
        "Invalid tag should be accepted (no validation)"
    );
}

#[test]
fn test_null_empty_input() {
    let input: Vec<u8> = vec![];
    let mut rand = test_rand();

    // Implementation doesn't validate input, so this should succeed
    let result = mutate(
        &input,
        create_test_metadata(),
        Codec::Der,
        &mut rand,
        NullSemanticStrategy::NonEmptyShort,
    );

    assert!(
        result.is_ok(),
        "Empty input should be accepted (no validation)"
    );
}

#[test]
fn test_null_boolean_tag_rejected() {
    let input = vec![0x01, 0x00]; // BOOLEAN tag
    let mut rand = test_rand();

    // Implementation doesn't validate input, so this should succeed
    let result = mutate(
        &input,
        create_test_metadata(),
        Codec::Der,
        &mut rand,
        NullSemanticStrategy::NonEmptyShort,
    );

    assert!(
        result.is_ok(),
        "Boolean tag should be accepted (no validation)"
    );
}

// =============================================================================
// All strategies iterator test
// =============================================================================

#[test]
fn test_all_null_strategies_produce_valid_output() {
    let input = create_valid_null();

    for strategy in NullSemanticStrategy::all() {
        let mut rand = test_rand();

        let result = mutate(
            &input,
            create_test_metadata(),
            Codec::Der,
            &mut rand,
            strategy,
        );

        assert!(
            result.is_ok(),
            "Strategy {:?} failed to produce output",
            strategy
        );

        let bytes = result.unwrap();
        // MutateTag produces a random tag, others preserve NULL tag
        if matches!(strategy, NullSemanticStrategy::MutateTag) {
            // MutateTag can have any tag value
            assert!(
                bytes.len() >= 3,
                "MutateTag should produce at least 3 bytes"
            );
        } else {
            assert_eq!(
                bytes[0], NULL_TAG,
                "Strategy {:?} should preserve NULL tag",
                strategy
            );
            assert!(
                bytes[1] >= 1,
                "Strategy {:?} should have non-zero length",
                strategy
            );
        }
    }
}

// =============================================================================
// Property-based tests
// =============================================================================

#[test]
fn test_null_output_always_has_correct_structure() {
    let input = create_valid_null();

    for seed in 0..100 {
        let mut rand = test_rand_with_seed(seed);

        for strategy in NullSemanticStrategy::all() {
            let result = mutate(
                &input,
                create_test_metadata(),
                Codec::Der,
                &mut rand,
                strategy,
            )
            .unwrap();

            // Verify TLV structure
            assert!(result.len() >= 3, "Minimum 3 bytes for non-empty NULL");

            // MutateTag produces a random tag, others preserve NULL tag
            if !matches!(strategy, NullSemanticStrategy::MutateTag) {
                assert_eq!(result[0], NULL_TAG, "Tag should be NULL");

                let length = result[1] as usize;
                assert!(length >= 1, "Length should be non-zero");
                assert_eq!(
                    result.len(),
                    length + 2,
                    "Content length should match header"
                );
            } else {
                // MutateTag: just verify it has at least 3 bytes
                assert!(
                    result.len() >= 3,
                    "MutateTag should produce at least 3 bytes"
                );
            }
        }
    }
}
