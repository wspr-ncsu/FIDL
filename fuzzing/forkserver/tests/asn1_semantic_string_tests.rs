//! Integration tests for generic String semantic mutations
//!
//! These tests verify the string mutator handles control characters,
//! size constraints, and various edge cases correctly.

use differential_harness::encodings::asn1::semantic::string::mutate;
use differential_harness::encodings::asn1::MutationError;
use differential_harness::encodings::asn1::StringSemanticStrategy;
use libafl_bolts::rands::StdRand;
use rasn::types::constraints::{Bounded, Extensible, PatternConstraint, PermittedAlphabet, Size};
use rasn::types::{Constraint, FieldOptionality, OctetString, TypeMetadata};
use rasn::Codec;

fn test_rand() -> StdRand {
    StdRand::with_seed(42)
}

fn test_rand_with_seed(seed: u64) -> StdRand {
    StdRand::with_seed(seed)
}

/// Helper to create metadata with size constraints
fn create_test_metadata_with_size(min: usize, max: usize) -> &'static TypeMetadata {
    let bounded = Bounded::Range {
        start: Some(min),
        end: Some(max),
    };
    let size = Size::new(bounded);
    let extensible = Extensible::new(size);
    let constraint: &'static Constraint = Box::leak(Box::new(Constraint::Size(extensible)));
    let constraints: &'static [Constraint] = Box::leak(Box::new([*constraint]));

    Box::leak(Box::new(TypeMetadata {
        name: "TestString",
        identifier: None,
        tag: None,
        asn_type_name: "OCTET STRING",
        constraints,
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

/// Create metadata with no constraints (for tests that specifically test unconstrained behavior)
fn create_unconstrained_metadata() -> &'static TypeMetadata {
    Box::leak(Box::new(TypeMetadata {
        name: "UnconstrainedString",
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

/// Create metadata with all constraint types so all strategies work
fn create_metadata_with_all_constraints() -> &'static TypeMetadata {
    // Size constraint: 0..1000 (wide range to not interfere with other strategies)
    let size_bounded = Bounded::Range {
        start: Some(0),
        end: Some(1000),
    };
    let size = Size::new(size_bounded);
    let size_extensible = Extensible::new(size);
    let size_constraint: &'static Constraint =
        Box::leak(Box::new(Constraint::Size(size_extensible)));

    // PermittedAlphabet constraint: 0-9 (digits only)
    let permitted: &'static [u32] = Box::leak(Box::new(
        (b'0'..=b'9').map(|b| b as u32).collect::<Vec<_>>(),
    ));
    let alphabet = PermittedAlphabet::new(permitted);
    let alphabet_extensible = Extensible::new(alphabet);
    let alphabet_constraint: &'static Constraint =
        Box::leak(Box::new(Constraint::PermittedAlphabet(alphabet_extensible)));

    // Pattern constraint: digits only
    let pattern_constraint: &'static PatternConstraint = Box::leak(Box::new(PatternConstraint {
        pattern: "^[0-9]+$",
    }));
    let pattern_constraint_wrapped: &'static Constraint =
        Box::leak(Box::new(Constraint::Pattern(pattern_constraint)));

    let constraints: &'static [Constraint] = Box::leak(Box::new([
        *size_constraint,
        *alphabet_constraint,
        *pattern_constraint_wrapped,
    ]));

    Box::leak(Box::new(TypeMetadata {
        name: "ConstrainedString",
        identifier: None,
        tag: None,
        asn_type_name: "OCTET STRING",
        constraints,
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

// =============================================================================
// Tests for ControlCharNull strategy
// =============================================================================

#[test]
fn test_control_char_null_inserts_null_byte() {
    let input = rasn::der::encode(&OctetString::from(b"hello".to_vec())).unwrap();
    let metadata = create_unconstrained_metadata();
    let mut rand = test_rand();

    let result = mutate(
        &input,
        metadata,
        Codec::Der,
        &mut rand,
        StringSemanticStrategy::ControlCharNull,
    )
    .unwrap();

    let decoded: OctetString = rasn::der::decode(&result).unwrap();
    assert!(decoded.as_ref().contains(&0x00), "Should contain NULL byte");
    assert!((6..=9).contains(&decoded.len()));
}

#[test]
fn test_control_char_null_empty_string() {
    let input = rasn::der::encode(&OctetString::from(vec![])).unwrap();
    let metadata = create_unconstrained_metadata();
    let mut rand = test_rand();

    let result = mutate(
        &input,
        metadata,
        Codec::Der,
        &mut rand,
        StringSemanticStrategy::ControlCharNull,
    )
    .unwrap();

    let decoded: OctetString = rasn::der::decode(&result).unwrap();
    assert!((1..=4).contains(&decoded.len()));
    assert!(decoded.as_ref().iter().all(|&byte| byte == 0));
}

// =============================================================================
// Tests for ControlCharRandom strategy
// =============================================================================

#[test]
fn test_control_char_random_inserts_control_chars() {
    let input = rasn::der::encode(&OctetString::from(b"hello".to_vec())).unwrap();
    let metadata = create_unconstrained_metadata();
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
    assert!(decoded.len() > 5, "Should have added characters");

    // Should contain at least one control character (0x01-0x1F)
    assert!(
        decoded.as_ref().iter().any(|&b| b >= 1 && b <= 31),
        "Should contain at least one control character"
    );
}

#[test]
fn test_control_char_random_multiple_insertions() {
    let input = rasn::der::encode(&OctetString::from(b"test".to_vec())).unwrap();
    let metadata = create_unconstrained_metadata();

    let mut has_multiple = false;
    for seed in 0..50 {
        let mut rand = test_rand_with_seed(seed);
        let result = mutate(
            &input,
            metadata,
            Codec::Der,
            &mut rand,
            StringSemanticStrategy::ControlCharRandom,
        )
        .unwrap();
        let decoded: OctetString = rasn::der::decode(&result).unwrap();

        // Count control characters
        let ctrl_count = decoded
            .as_ref()
            .iter()
            .filter(|&&b| b >= 1 && b <= 31)
            .count();
        if ctrl_count > 1 {
            has_multiple = true;
            break;
        }
    }

    assert!(
        has_multiple,
        "Should be able to insert multiple control characters"
    );
}

// =============================================================================
// Tests for ControlCharPrefix strategy
// =============================================================================

#[test]
fn test_control_char_prefix_adds_at_start() {
    let input = rasn::der::encode(&OctetString::from(b"hello".to_vec())).unwrap();
    let metadata = create_unconstrained_metadata();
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
    let bytes = decoded.as_ref();

    assert!(bytes.len() > 5, "Should have added prefix");
    // First bytes should be control characters
    assert!(
        bytes[0] <= 0x1F || bytes[0] == 0x7F,
        "First byte should be control character"
    );
}

// =============================================================================
// Tests for ControlCharSuffix strategy
// =============================================================================

#[test]
fn test_control_char_suffix_adds_at_end() {
    let input = rasn::der::encode(&OctetString::from(b"hello".to_vec())).unwrap();
    let metadata = create_unconstrained_metadata();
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

    assert!(bytes.len() > 5, "Should have added suffix");
    // Last byte should be control character
    let last = *bytes.last().unwrap();
    assert!(
        last <= 0x1F || last == 0x7F,
        "Last byte should be control character"
    );
}

// =============================================================================
// Tests for SizeOverflowSmall strategy
// =============================================================================

#[test]
fn test_size_overflow_small_exceeds_max_by_small_amount() {
    let metadata = create_test_metadata_with_size(1, 10);
    let input = rasn::der::encode(&OctetString::from(b"hello".to_vec())).unwrap();
    let mut rand = test_rand();

    let result = mutate(
        &input,
        metadata,
        Codec::Der,
        &mut rand,
        StringSemanticStrategy::SizeOverflowSmall,
    )
    .unwrap();

    let decoded: OctetString = rasn::der::decode(&result).unwrap();
    assert!(decoded.len() > 10, "Should exceed max size constraint");
    assert!(
        decoded.len() <= 20,
        "Should only exceed by small amount (1-10)"
    );
}

#[test]
fn test_size_overflow_small_unconstrained() {
    let metadata = create_unconstrained_metadata();
    let input = rasn::der::encode(&OctetString::from(b"hello".to_vec())).unwrap();
    let mut rand = test_rand();

    let result = mutate(
        &input,
        metadata,
        Codec::Der,
        &mut rand,
        StringSemanticStrategy::SizeOverflowSmall,
    )
    .unwrap();

    let decoded: OctetString = rasn::der::decode(&result).unwrap();
    // Without constraints, uses current length + 10 as max, then overflows
    assert!(decoded.len() >= 15, "Should add overflow bytes");
}

// =============================================================================
// Tests for SizeOverflowLarge strategy
// =============================================================================

#[test]
fn test_size_overflow_large_exceeds_max_significantly() {
    let metadata = create_test_metadata_with_size(1, 10);
    let input = rasn::der::encode(&OctetString::from(b"hello".to_vec())).unwrap();
    let mut rand = test_rand();

    let result = mutate(
        &input,
        metadata,
        Codec::Der,
        &mut rand,
        StringSemanticStrategy::SizeOverflowLarge,
    )
    .unwrap();

    let decoded: OctetString = rasn::der::decode(&result).unwrap();
    assert!(decoded.len() >= 1010, "Should exceed by at least 1000");
}

#[test]
fn test_size_overflow_large_unconstrained() {
    let metadata = create_unconstrained_metadata();
    let input = rasn::der::encode(&OctetString::from(b"hello".to_vec())).unwrap();
    let mut rand = test_rand();

    let result = mutate(
        &input,
        metadata,
        Codec::Der,
        &mut rand,
        StringSemanticStrategy::SizeOverflowLarge,
    )
    .unwrap();

    let decoded: OctetString = rasn::der::decode(&result).unwrap();
    assert!(decoded.len() >= 1000, "Should add at least 1000 bytes");
}

// =============================================================================
// Tests for SizeMinimum strategy
// =============================================================================

#[test]
fn test_size_minimum_truncates_to_min_constraint() {
    let metadata = create_test_metadata_with_size(3, 100);
    let input = rasn::der::encode(&OctetString::from(b"hello world".to_vec())).unwrap();
    let mut rand = test_rand();

    let result = mutate(
        &input,
        metadata,
        Codec::Der,
        &mut rand,
        StringSemanticStrategy::SizeMinimum,
    )
    .unwrap();

    let decoded: OctetString = rasn::der::decode(&result).unwrap();
    assert!((2..=4).contains(&decoded.len()));
}

#[test]
fn test_size_minimum_unconstrained() {
    let metadata = create_unconstrained_metadata();
    let input = rasn::der::encode(&OctetString::from(b"hello world".to_vec())).unwrap();
    let mut rand = test_rand();

    let result = mutate(
        &input,
        metadata,
        Codec::Der,
        &mut rand,
        StringSemanticStrategy::SizeMinimum,
    )
    .unwrap();

    let decoded: OctetString = rasn::der::decode(&result).unwrap();
    assert!((0..=2).contains(&decoded.len()));
}

// =============================================================================
// Tests for SizeMaximum strategy
// =============================================================================

#[test]
fn test_size_maximum_extends_to_max_constraint() {
    let metadata = create_test_metadata_with_size(1, 20);
    let input = rasn::der::encode(&OctetString::from(b"hello".to_vec())).unwrap();
    let mut rand = test_rand();

    let result = mutate(
        &input,
        metadata,
        Codec::Der,
        &mut rand,
        StringSemanticStrategy::SizeMaximum,
    )
    .unwrap();

    let decoded: OctetString = rasn::der::decode(&result).unwrap();
    assert_eq!(decoded.len(), 20, "Should extend to maximum size");
}

#[test]
fn test_size_maximum_unconstrained() {
    let metadata = create_unconstrained_metadata();
    let input = rasn::der::encode(&OctetString::from(b"hello".to_vec())).unwrap();
    let mut rand = test_rand();

    let result = mutate(
        &input,
        metadata,
        Codec::Der,
        &mut rand,
        StringSemanticStrategy::SizeMaximum,
    )
    .unwrap();

    let decoded: OctetString = rasn::der::decode(&result).unwrap();
    // Without constraints, adds 100 bytes
    assert_eq!(
        decoded.len(),
        105,
        "Should extend by 100 bytes without constraints"
    );
}

// =============================================================================
// Tests for SizeEmpty strategy
// =============================================================================

#[test]
fn test_size_empty_clears_content() {
    let metadata = create_unconstrained_metadata();
    let input = rasn::der::encode(&OctetString::from(b"hello world".to_vec())).unwrap();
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
    assert!(decoded.is_empty(), "Should be empty");
}

#[test]
fn test_size_empty_already_empty() {
    let metadata = create_unconstrained_metadata();
    let input = rasn::der::encode(&OctetString::from(vec![])).unwrap();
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
    assert!(decoded.is_empty(), "Should remain empty");
}

// =============================================================================
// Tests for SizeUnconstrainedLarge strategy
// =============================================================================

#[test]
fn test_size_unconstrained_large_produces_5000_plus_chars() {
    let metadata = create_unconstrained_metadata();
    let input = rasn::der::encode(&OctetString::from(b"hello".to_vec())).unwrap();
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
    assert!(decoded.len() >= 5000, "Should be at least 5000 bytes");
}

#[test]
fn test_size_unconstrained_large_variety_of_sizes() {
    let metadata = create_unconstrained_metadata();
    let input = rasn::der::encode(&OctetString::from(b"test".to_vec())).unwrap();

    let mut sizes: Vec<usize> = Vec::new();
    for seed in 0..20 {
        let mut rand = test_rand_with_seed(seed);
        let result = mutate(
            &input,
            metadata,
            Codec::Der,
            &mut rand,
            StringSemanticStrategy::SizeUnconstrainedLarge,
        )
        .unwrap();
        let decoded: OctetString = rasn::der::decode(&result).unwrap();
        sizes.push(decoded.len());
    }

    sizes.sort();
    sizes.dedup();

    assert!(
        sizes.len() > 5,
        "Should produce variety of sizes, got {} unique",
        sizes.len()
    );
}

// =============================================================================
// Codec tests
// =============================================================================

#[test]
fn test_string_ber_codec() {
    let metadata = create_unconstrained_metadata();
    let input = rasn::ber::encode(&OctetString::from(b"hello".to_vec())).unwrap();
    let mut rand = test_rand();

    let result = mutate(
        &input,
        metadata,
        Codec::Ber,
        &mut rand,
        StringSemanticStrategy::ControlCharNull,
    )
    .unwrap();

    let decoded: OctetString = rasn::ber::decode(&result).unwrap();
    assert!(decoded.as_ref().contains(&0x00));
}

#[test]
fn test_string_uper_codec() {
    let metadata = create_unconstrained_metadata();
    let input = rasn::uper::encode(&OctetString::from(b"hello".to_vec())).unwrap();
    let mut rand = test_rand();

    let result = mutate(
        &input,
        metadata,
        Codec::Uper,
        &mut rand,
        StringSemanticStrategy::ControlCharNull,
    )
    .unwrap();

    let decoded: OctetString = rasn::uper::decode(&result).unwrap();
    assert!(decoded.as_ref().contains(&0x00));
}

#[test]
fn test_string_aper_codec() {
    let metadata = create_unconstrained_metadata();
    let input = rasn::aper::encode(&OctetString::from(b"hello".to_vec())).unwrap();
    let mut rand = test_rand();

    let result = mutate(
        &input,
        metadata,
        Codec::Aper,
        &mut rand,
        StringSemanticStrategy::ControlCharNull,
    )
    .unwrap();

    let decoded: OctetString = rasn::aper::decode(&result).unwrap();
    assert!(decoded.as_ref().contains(&0x00));
}

// =============================================================================
// Error handling tests
// =============================================================================

#[test]
fn test_string_invalid_encoding() {
    let metadata = create_unconstrained_metadata();
    let invalid_input = vec![0xFF, 0xFF, 0xFF];
    let mut rand = test_rand();

    let result = mutate(
        &invalid_input,
        metadata,
        Codec::Der,
        &mut rand,
        StringSemanticStrategy::ControlCharNull,
    );

    assert!(matches!(result, Err(MutationError::DecodeError)));
}

#[test]
fn test_string_empty_input() {
    let metadata = create_unconstrained_metadata();
    let empty_input: Vec<u8> = vec![];
    let mut rand = test_rand();

    let result = mutate(
        &empty_input,
        metadata,
        Codec::Der,
        &mut rand,
        StringSemanticStrategy::ControlCharNull,
    );

    assert!(matches!(result, Err(MutationError::DecodeError)));
}

// =============================================================================
// All strategies iterator test
// =============================================================================

#[test]
fn test_all_string_strategies_produce_valid_output() {
    let metadata = create_metadata_with_all_constraints();
    let input = rasn::der::encode(&OctetString::from(b"hello world".to_vec())).unwrap();

    for strategy in StringSemanticStrategy::all() {
        let mut rand = test_rand();

        let result = mutate(&input, metadata, Codec::Der, &mut rand, strategy);

        assert!(
            result.is_ok(),
            "Strategy {:?} failed to produce output",
            strategy
        );

        let bytes = result.unwrap();
        let decode_result = rasn::der::decode::<OctetString>(&bytes);
        assert!(
            decode_result.is_ok(),
            "Strategy {:?} produced invalid encoding",
            strategy
        );
    }
}
