//! Integration tests for BOOLEAN semantic mutations
//!
//! These tests verify the BOOLEAN mutator strategies:
//! - TrueRandomNonZero: Produces correctly encoded TRUE values with non-canonical representations
//! - RandomLength: Produces BOOLEAN tags with random lengths and content

use differential_harness::encodings::asn1::semantic::boolean::mutate;
use differential_harness::encodings::asn1::BooleanSemanticStrategy;
use libafl_bolts::rands::StdRand;
use rasn::types::Tag;
use rasn::types::TypeMetadata;
use rasn::Codec;

fn test_rand() -> StdRand {
    StdRand::with_seed(42)
}

fn test_rand_with_seed(seed: u64) -> StdRand {
    StdRand::with_seed(seed)
}

fn create_test_metadata() -> &'static TypeMetadata {
    Box::leak(Box::new(TypeMetadata {
        name: "TestBoolean",
        identifier: None,
        tag: Some(Tag::BOOL),
        asn_type_name: "BOOLEAN",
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

/// BOOLEAN tag constant
const BOOLEAN_TAG: u8 = 0x01;

// =============================================================================
// Tests for TrueRandomNonZero strategy
// =============================================================================

#[test]
fn test_true_random_non_zero_produces_non_zero_byte() {
    let input = rasn::der::encode(&true).unwrap();
    let mut rand = test_rand();
    let metadata = create_test_metadata();

    let result = mutate(
        &input,
        metadata,
        Codec::Der,
        &mut rand,
        BooleanSemanticStrategy::TrueRandomNonZero,
    )
    .unwrap();

    assert_eq!(result[0], BOOLEAN_TAG);
    assert_eq!(result[1], 0x01);
    assert_ne!(result[2], 0x00, "Value should never be 0x00 (FALSE)");

    // Should decode as TRUE in BER
    let decoded: bool = rasn::ber::decode(&result).unwrap();
    assert!(decoded);
}

#[test]
fn test_true_random_non_zero_produces_variety() {
    let input = rasn::der::encode(&true).unwrap();
    let metadata = create_test_metadata();

    let mut values: Vec<u8> = Vec::new();
    for seed in 0..100 {
        let mut rand = test_rand_with_seed(seed);
        let result = mutate(
            &input,
            metadata,
            Codec::Der,
            &mut rand,
            BooleanSemanticStrategy::TrueRandomNonZero,
        )
        .unwrap();
        values.push(result[2]);
    }

    values.sort();
    values.dedup();

    assert!(
        values.len() > 10,
        "Should produce variety of values, got {} unique",
        values.len()
    );
    assert!(!values.contains(&0x00), "Should never contain 0x00");
}

#[test]
fn test_true_random_non_zero_all_decode_as_true() {
    let input = rasn::der::encode(&true).unwrap();
    let metadata = create_test_metadata();

    for seed in 0..50 {
        let mut rand = test_rand_with_seed(seed);
        let result = mutate(
            &input,
            metadata,
            Codec::Der,
            &mut rand,
            BooleanSemanticStrategy::TrueRandomNonZero,
        )
        .unwrap();

        let decoded: bool = rasn::ber::decode(&result).unwrap();
        assert!(decoded, "All non-zero values should decode as TRUE");
    }
}

// =============================================================================
// Tests for RandomLength strategy
// =============================================================================

#[test]
fn test_random_length_structure() {
    let input = rasn::der::encode(&true).unwrap();
    let mut rand = test_rand();
    let metadata = create_test_metadata();

    let result = mutate(
        &input,
        metadata,
        Codec::Der,
        &mut rand,
        BooleanSemanticStrategy::RandomLength,
    )
    .unwrap();

    assert_eq!(result[0], BOOLEAN_TAG, "Should start with BOOLEAN tag");
    let length = result[1] as usize;
    assert_eq!(
        result.len(),
        2 + length,
        "Total length should be 2 (Tag+Len) + length bytes"
    );
}

#[test]
fn test_random_length_produces_variety() {
    let input = rasn::der::encode(&true).unwrap();
    let metadata = create_test_metadata();

    let mut lengths: Vec<u8> = Vec::new();
    for seed in 0..100 {
        let mut rand = test_rand_with_seed(seed);
        let result = mutate(
            &input,
            metadata,
            Codec::Der,
            &mut rand,
            BooleanSemanticStrategy::RandomLength,
        )
        .unwrap();
        lengths.push(result[1]);
    }

    lengths.sort();
    lengths.dedup();

    assert!(lengths.len() > 5, "Should produce variety of lengths");
    // Verify we get some non-standard lengths (standard is 1)
    assert!(
        lengths.iter().any(|&l| l != 1),
        "Should produce lengths other than 1"
    );
}

#[test]
fn test_random_length_zero() {
    // Try to find a seed that produces length 0, or just force it if we could (we can't easily force rand, so we fuzz it)
    let input = rasn::der::encode(&true).unwrap();
    let metadata = create_test_metadata();

    let mut found_zero = false;
    for seed in 0..500 {
        let mut rand = test_rand_with_seed(seed);
        let result = mutate(
            &input,
            metadata,
            Codec::Der,
            &mut rand,
            BooleanSemanticStrategy::RandomLength,
        )
        .unwrap();
        if result[1] == 0 {
            found_zero = true;
            assert_eq!(result, vec![BOOLEAN_TAG, 0x00]);
            break;
        }
    }
    if found_zero {
        println!("Successfully generated zero-length BOOLEAN");
    }
}

// =============================================================================
// All strategies iterator test
// =============================================================================

#[test]
fn test_all_boolean_strategies_produce_output() {
    let input = rasn::der::encode(&true).unwrap();
    let metadata = create_test_metadata();

    for strategy in BooleanSemanticStrategy::all() {
        let mut rand = test_rand();

        let result = mutate(&input, metadata, Codec::Der, &mut rand, strategy);

        assert!(
            result.is_ok(),
            "Strategy {:?} failed to produce output",
            strategy
        );
        let bytes = result.unwrap();
        assert_eq!(
            bytes[0], BOOLEAN_TAG,
            "Strategy {:?} should preserve BOOLEAN tag",
            strategy
        );
    }
}

// =============================================================================
// Cross-codec consistency tests
// =============================================================================

#[test]
fn test_ber_encoded_true_mutated_decodes_in_ber() {
    let input = rasn::ber::encode(&true).unwrap();
    let mut rand = test_rand();
    let metadata = create_test_metadata();

    // Using TrueRandomNonZero as it should produce valid BER
    let result = mutate(
        &input,
        metadata,
        Codec::Ber,
        &mut rand,
        BooleanSemanticStrategy::TrueRandomNonZero,
    )
    .unwrap();

    // BER output with non-zero value should also decode in BER
    let decoded: bool = rasn::ber::decode(&result).unwrap();
    assert!(decoded);
}

#[test]
fn test_different_seeds_produce_different_random_values() {
    let input = rasn::der::encode(&true).unwrap();
    let metadata = create_test_metadata();

    let mut rand1 = test_rand_with_seed(12345);
    let result1 = mutate(
        &input,
        metadata,
        Codec::Der,
        &mut rand1,
        BooleanSemanticStrategy::TrueRandomNonZero,
    )
    .unwrap();

    let mut rand2 = test_rand_with_seed(67890);
    let result2 = mutate(
        &input,
        metadata,
        Codec::Der,
        &mut rand2,
        BooleanSemanticStrategy::TrueRandomNonZero,
    )
    .unwrap();

    assert_ne!(result1, result2);
}
