//! Integration tests for REAL semantic mutations
//!
//! These tests verify the REAL mutator correctly produces various floating-point
//! edge cases and special values.

use differential_harness::encodings::asn1::semantic::real::mutate;
use differential_harness::encodings::asn1::structural::tlv::Tlv;
use differential_harness::encodings::asn1::RealSemanticStrategy;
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
        name: "TestReal",
        identifier: None,
        tag: Some(Tag::REAL),
        asn_type_name: "REAL",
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

/// REAL tag constant
const REAL_TAG: u8 = 0x09;

/// Special value: positive infinity
const PLUS_INFINITY: u8 = 0x40;

/// Special value: negative infinity
const MINUS_INFINITY: u8 = 0x41;

/// Helper to create a valid REAL encoding for 1.0
fn create_valid_real() -> Vec<u8> {
    // Simple REAL encoding for 1.0
    // Info: 0x80 (binary, positive, base 2, 1-byte exponent)
    // Exponent: 0
    // Mantissa: 1
    vec![REAL_TAG, 0x03, 0x80, 0x00, 0x01]
}

// =============================================================================
// Tests for PositiveInfinity strategy
// =============================================================================

#[test]
fn test_positive_infinity() {
    let input = create_valid_real();
    let mut rand = test_rand();

    let metadata = create_test_metadata();
    let result = mutate(
        &input,
        metadata,
        Codec::Der,
        &mut rand,
        RealSemanticStrategy::PositiveInfinity,
    )
    .unwrap();

    assert_eq!(Tlv::parse(&result).unwrap().value, vec![PLUS_INFINITY]);
}

#[test]
fn test_positive_infinity_deterministic() {
    let input = create_valid_real();

    let metadata = create_test_metadata();
    let mut rand1 = test_rand_with_seed(12345);
    let result1 = mutate(
        &input,
        metadata,
        Codec::Der,
        &mut rand1,
        RealSemanticStrategy::PositiveInfinity,
    )
    .unwrap();

    let mut rand2 = test_rand_with_seed(12345);
    let result2 = mutate(
        &input,
        metadata,
        Codec::Der,
        &mut rand2,
        RealSemanticStrategy::PositiveInfinity,
    )
    .unwrap();

    assert_eq!(result1, result2, "A fixed seed should be reproducible");
}

// =============================================================================
// Tests for NegativeInfinity strategy
// =============================================================================

#[test]
fn test_negative_infinity() {
    let input = create_valid_real();
    let mut rand = test_rand();

    let metadata = create_test_metadata();
    let result = mutate(
        &input,
        metadata,
        Codec::Der,
        &mut rand,
        RealSemanticStrategy::NegativeInfinity,
    )
    .unwrap();

    assert_eq!(Tlv::parse(&result).unwrap().value, vec![MINUS_INFINITY]);
}

// =============================================================================
// Tests for PositiveZero strategy
// =============================================================================

#[test]
fn test_positive_zero() {
    let input = create_valid_real();
    let mut rand = test_rand();

    let metadata = create_test_metadata();
    let result = mutate(
        &input,
        metadata,
        Codec::Der,
        &mut rand,
        RealSemanticStrategy::PositiveZero,
    )
    .unwrap();

    // Zero retains empty content while its length representation varies.
    assert!(Tlv::parse(&result).unwrap().value.is_empty());
}

// =============================================================================
// Tests for NegativeZero strategy
// =============================================================================

#[test]
fn test_negative_zero() {
    let input = create_valid_real();
    let mut rand = test_rand();

    let metadata = create_test_metadata();
    let result = mutate(
        &input,
        metadata,
        Codec::Der,
        &mut rand,
        RealSemanticStrategy::NegativeZero,
    )
    .unwrap();

    let tlv = Tlv::parse(&result).unwrap();
    assert!(!tlv.value.is_empty(), "Should have content");
    assert_eq!(tlv.value[0] & 0x40, 0x40, "Should have negative sign bit");
}

// =============================================================================
// Tests for NotANumber strategy
// =============================================================================

#[test]
fn test_not_a_number() {
    let input = create_valid_real();
    let mut rand = test_rand();

    let metadata = create_test_metadata();
    let result = mutate(
        &input,
        metadata,
        Codec::Der,
        &mut rand,
        RealSemanticStrategy::NotANumber,
    )
    .unwrap();

    let tlv = Tlv::parse(&result).unwrap();
    assert_eq!(tlv.value.len(), 1, "Should have 1-byte content");
    assert_ne!(tlv.value[0], PLUS_INFINITY);
    assert_ne!(tlv.value[0], MINUS_INFINITY);
}

// =============================================================================
// Tests for SmallPositive strategy
// =============================================================================

#[test]
fn test_small_positive() {
    let input = create_valid_real();
    let mut rand = test_rand();

    let metadata = create_test_metadata();
    let result = mutate(
        &input,
        metadata,
        Codec::Der,
        &mut rand,
        RealSemanticStrategy::SmallPositive,
    )
    .unwrap();

    assert_eq!(result[0], REAL_TAG);

    // Info byte should be positive (bit 6 not set)
    assert_eq!(result[2] & 0x40, 0x00, "Should be positive");
}

#[test]
fn test_small_positive_has_negative_exponent() {
    let input = create_valid_real();
    let mut rand = test_rand();

    let metadata = create_test_metadata();
    let result = mutate(
        &input,
        metadata,
        Codec::Der,
        &mut rand,
        RealSemanticStrategy::SmallPositive,
    )
    .unwrap();

    // Exponent should be negative (high bit set in signed byte interpretation)
    // Exponent is byte 3 (0-indexed)
    assert!(result[3] >= 0x80, "Exponent should be negative");
}

// =============================================================================
// Tests for SmallNegative strategy
// =============================================================================

#[test]
fn test_small_negative() {
    let input = create_valid_real();
    let mut rand = test_rand();

    let metadata = create_test_metadata();
    let result = mutate(
        &input,
        metadata,
        Codec::Der,
        &mut rand,
        RealSemanticStrategy::SmallNegative,
    )
    .unwrap();

    assert_eq!(result[0], REAL_TAG);

    // Info byte should be negative (bit 6 set)
    assert_eq!(result[2] & 0x40, 0x40, "Should be negative");
}

// =============================================================================
// Tests for LargePositive strategy
// =============================================================================

#[test]
fn test_large_positive() {
    let input = create_valid_real();
    let mut rand = test_rand();

    let metadata = create_test_metadata();
    let result = mutate(
        &input,
        metadata,
        Codec::Der,
        &mut rand,
        RealSemanticStrategy::LargePositive,
    )
    .unwrap();

    assert_eq!(result[0], REAL_TAG);

    // Should have larger content (info + exponent + mantissa)
    assert!(result.len() >= 5, "Should have substantial content");

    // Info byte should be positive
    assert_eq!(result[2] & 0x40, 0x00, "Should be positive");
}

#[test]
fn test_large_positive_has_positive_exponent() {
    let input = create_valid_real();
    let mut rand = test_rand();

    let metadata = create_test_metadata();
    let result = mutate(
        &input,
        metadata,
        Codec::Der,
        &mut rand,
        RealSemanticStrategy::LargePositive,
    )
    .unwrap();

    // Exponent should be positive (in range 50-125)
    let exponent = result[3] as i8;
    assert!(exponent >= 50, "Exponent should be large positive");
}

// =============================================================================
// Tests for LargeNegative strategy
// =============================================================================

#[test]
fn test_large_negative() {
    let input = create_valid_real();
    let mut rand = test_rand();

    let metadata = create_test_metadata();
    let result = mutate(
        &input,
        metadata,
        Codec::Der,
        &mut rand,
        RealSemanticStrategy::LargeNegative,
    )
    .unwrap();

    assert_eq!(result[0], REAL_TAG);
    assert!(result.len() >= 5, "Should have substantial content");

    // Info byte should be negative
    assert_eq!(result[2] & 0x40, 0x40, "Should be negative");
}

// =============================================================================
// Tests for Denormalized strategy
// =============================================================================

#[test]
fn test_denormalized() {
    let input = create_valid_real();
    let mut rand = test_rand();

    let metadata = create_test_metadata();
    let result = mutate(
        &input,
        metadata,
        Codec::Der,
        &mut rand,
        RealSemanticStrategy::Denormalized,
    )
    .unwrap();

    assert_eq!(result[0], REAL_TAG);

    // Info byte should indicate 2-byte exponent (bits 0-1 = 01)
    assert_eq!(result[2] & 0x03, 0x01, "Should use 2-byte exponent");
}

#[test]
fn test_denormalized_can_be_either_sign() {
    let input = create_valid_real();

    let mut has_positive = false;
    let mut has_negative = false;

    for seed in 0..50 {
        let mut rand = test_rand_with_seed(seed);
        let metadata = create_test_metadata();
        let result = mutate(
            &input,
            metadata,
            Codec::Der,
            &mut rand,
            RealSemanticStrategy::Denormalized,
        )
        .unwrap();

        if result[2] & 0x40 == 0 {
            has_positive = true;
        } else {
            has_negative = true;
        }

        if has_positive && has_negative {
            break;
        }
    }

    assert!(has_positive, "Should produce positive denormalized values");
    assert!(has_negative, "Should produce negative denormalized values");
}

// =============================================================================
// Error handling tests
// =============================================================================

#[test]
fn test_real_empty_input() {
    let input: Vec<u8> = vec![];
    let mut rand = test_rand();

    let metadata = create_test_metadata();
    let result = mutate(
        &input,
        metadata,
        Codec::Der,
        &mut rand,
        RealSemanticStrategy::PositiveInfinity,
    )
    .unwrap();

    assert_eq!(Tlv::parse(&result).unwrap().value, vec![PLUS_INFINITY]);
}

// =============================================================================
// BER codec tests
// =============================================================================

#[test]
fn test_real_ber_codec() {
    let input = create_valid_real();
    let mut rand = test_rand();

    let metadata = create_test_metadata();
    let result = mutate(
        &input,
        metadata,
        Codec::Ber,
        &mut rand,
        RealSemanticStrategy::PositiveInfinity,
    )
    .unwrap();

    assert_eq!(Tlv::parse(&result).unwrap().value, vec![PLUS_INFINITY]);
}

// =============================================================================
// All strategies iterator test
// =============================================================================

#[test]
fn test_all_real_strategies_produce_valid_output() {
    let input = create_valid_real();

    for strategy in RealSemanticStrategy::all() {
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
            bytes[0], REAL_TAG,
            "Strategy {:?} should preserve REAL tag",
            strategy
        );
    }
}

// =============================================================================
// Property-based tests
// =============================================================================

#[test]
fn test_output_always_has_correct_tlv_structure() {
    let input = create_valid_real();

    for seed in 0..50 {
        for strategy in RealSemanticStrategy::all() {
            let mut rand = test_rand_with_seed(seed);
            let metadata = create_test_metadata();
            let result = mutate(&input, metadata, Codec::Der, &mut rand, strategy).unwrap();

            let tlv = Tlv::parse(&result).unwrap();
            assert_eq!(tlv.tag, vec![REAL_TAG], "Tag should be REAL");
            assert!(tlv.is_valid(), "Content length should match header");
        }
    }
}

// =============================================================================
// Sign bit tests
// =============================================================================

#[test]
fn test_positive_strategies_have_no_sign_bit() {
    let input = create_valid_real();
    let mut rand = test_rand();

    // PositiveZero is special (empty content)
    // SmallPositive and LargePositive should have info byte without sign bit

    let metadata = create_test_metadata();
    let result = mutate(
        &input,
        metadata,
        Codec::Der,
        &mut rand,
        RealSemanticStrategy::SmallPositive,
    )
    .unwrap();
    if result.len() > 2 {
        assert_eq!(
            result[2] & 0x40,
            0x00,
            "SmallPositive should not have sign bit"
        );
    }

    let metadata = create_test_metadata();
    let result = mutate(
        &input,
        metadata,
        Codec::Der,
        &mut rand,
        RealSemanticStrategy::LargePositive,
    )
    .unwrap();
    if result.len() > 2 {
        assert_eq!(
            result[2] & 0x40,
            0x00,
            "LargePositive should not have sign bit"
        );
    }
}

#[test]
fn test_negative_strategies_have_sign_bit() {
    let input = create_valid_real();
    let mut rand = test_rand();

    let metadata = create_test_metadata();
    let result = mutate(
        &input,
        metadata,
        Codec::Der,
        &mut rand,
        RealSemanticStrategy::SmallNegative,
    )
    .unwrap();
    if result.len() > 2 {
        assert_eq!(result[2] & 0x40, 0x40, "SmallNegative should have sign bit");
    }

    let metadata = create_test_metadata();
    let result = mutate(
        &input,
        metadata,
        Codec::Der,
        &mut rand,
        RealSemanticStrategy::LargeNegative,
    )
    .unwrap();
    if result.len() > 2 {
        assert_eq!(result[2] & 0x40, 0x40, "LargeNegative should have sign bit");
    }

    let metadata = create_test_metadata();
    let result = mutate(
        &input,
        metadata,
        Codec::Der,
        &mut rand,
        RealSemanticStrategy::NegativeZero,
    )
    .unwrap();
    if result.len() > 2 {
        assert_eq!(result[2] & 0x40, 0x40, "NegativeZero should have sign bit");
    }
}

// =============================================================================
// Special values tests
// =============================================================================

#[test]
fn test_infinity_values_are_single_byte() {
    let input = create_valid_real();
    let mut rand = test_rand();

    let metadata = create_test_metadata();
    let pos_inf = mutate(
        &input,
        metadata,
        Codec::Der,
        &mut rand,
        RealSemanticStrategy::PositiveInfinity,
    )
    .unwrap();
    assert_eq!(
        Tlv::parse(&pos_inf).unwrap().value.len(),
        1,
        "Positive infinity should have 1-byte content"
    );

    let neg_inf = mutate(
        &input,
        metadata,
        Codec::Der,
        &mut rand,
        RealSemanticStrategy::NegativeInfinity,
    )
    .unwrap();
    assert_eq!(
        Tlv::parse(&neg_inf).unwrap().value.len(),
        1,
        "Negative infinity should have 1-byte content"
    );
}

#[test]
fn test_zero_has_empty_content() {
    let input = create_valid_real();
    let mut rand = test_rand();

    let metadata = create_test_metadata();
    let result = mutate(
        &input,
        metadata,
        Codec::Der,
        &mut rand,
        RealSemanticStrategy::PositiveZero,
    )
    .unwrap();

    let tlv = Tlv::parse(&result).unwrap();
    assert!(tlv.value.is_empty(), "Zero should have empty content");
}
