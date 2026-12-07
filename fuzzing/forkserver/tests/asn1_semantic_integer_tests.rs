use differential_harness::encodings::asn1::semantic::integer::mutate;
use differential_harness::encodings::asn1::IntegerSemanticStrategy;
use differential_harness::encodings::asn1::MutationError;
use libafl_bolts::rands::{Rand, StdRand};
use num_bigint::BigInt;
use rasn::types::TypeMetadata;
use rasn::types::{Integer, Tag};
use rasn::Codec;

fn test_rand() -> StdRand {
    StdRand::with_seed(42)
}

fn test_rand_with_seed(seed: u64) -> StdRand {
    StdRand::with_seed(seed)
}

// Helper to randomly select a codec for testing
fn random_codec<R: Rand>(rand: &mut R) -> Codec {
    match rand.next() % 4 {
        0 => Codec::Der,
        1 => Codec::Ber,
        2 => Codec::Uper,
        _ => Codec::Aper,
    }
}

// Helper to create metadata with integer constraints
// Note: In production, metadata comes from inventory. For tests, we create
// metadata that's sufficient for testing mutation logic.
fn create_test_metadata(min: i128, max: i128) -> &'static TypeMetadata {
    use rasn::types::constraints::{Bounded, Extensible, Value};
    use rasn::types::Constraint;

    // Create constraint with value range
    let bounded = Bounded::Range {
        start: Some(min),
        end: Some(max),
    };
    let value = Value::new(bounded);
    let extensible = Extensible::new(value);
    let constraint: &'static Constraint = Box::leak(Box::new(Constraint::Value(extensible)));

    let constraints: &'static [Constraint] = Box::leak(Box::new([*constraint]));

    Box::leak(Box::new(TypeMetadata {
        name: "TestInteger",
        identifier: None,
        tag: Some(Tag::INTEGER),
        asn_type_name: "INTEGER",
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

fn create_unconstrained_metadata() -> &'static TypeMetadata {
    Box::leak(Box::new(TypeMetadata {
        name: "UnconstrainedInteger",
        identifier: None,
        tag: Some(Tag::INTEGER),
        asn_type_name: "INTEGER",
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

// Helper to decode an Integer from bytes using specified codec
fn decode_integer_with_codec(bytes: &[u8], codec: Codec) -> Integer {
    match codec {
        Codec::Der => rasn::der::decode(bytes).expect("Failed to decode integer"),
        Codec::Ber => rasn::ber::decode(bytes).expect("Failed to decode integer"),
        Codec::Uper => rasn::uper::decode(bytes).expect("Failed to decode integer"),
        Codec::Aper => rasn::aper::decode(bytes).expect("Failed to decode integer"),
        _ => panic!("Unsupported codec"),
    }
}

// Helper to encode an Integer to bytes using specified codec
fn encode_integer_with_codec(value: i64, codec: Codec) -> Vec<u8> {
    match codec {
        Codec::Der => rasn::der::encode(&Integer::from(value)).expect("Failed to encode integer"),
        Codec::Ber => rasn::ber::encode(&Integer::from(value)).expect("Failed to encode integer"),
        Codec::Uper => rasn::uper::encode(&Integer::from(value)).expect("Failed to encode integer"),
        Codec::Aper => rasn::aper::encode(&Integer::from(value)).expect("Failed to encode integer"),
        _ => panic!("Unsupported codec"),
    }
}

fn encode_big_integer_with_codec(value: BigInt, codec: Codec) -> Vec<u8> {
    match codec {
        Codec::Der => rasn::der::encode(&Integer::from(value)).expect("Failed to encode integer"),
        Codec::Ber => rasn::ber::encode(&Integer::from(value)).expect("Failed to encode integer"),
        Codec::Uper => rasn::uper::encode(&Integer::from(value)).expect("Failed to encode integer"),
        Codec::Aper => rasn::aper::encode(&Integer::from(value)).expect("Failed to encode integer"),
        _ => panic!("Unsupported codec"),
    }
}

// Helper to convert Integer to BigInt for comparison
fn integer_to_bigint(i: &Integer) -> BigInt {
    i.clone().into()
}

// =============================================================================
// Tests for Min strategy
// =============================================================================

#[test]
fn test_integer_min_moves_toward_minimum() {
    let metadata = create_test_metadata(0, 100);
    let mut rand = test_rand();
    let codec = random_codec(&mut rand);
    let input = encode_integer_with_codec(50, codec);

    let result = mutate(
        &input,
        metadata,
        codec,
        &mut rand,
        IntegerSemanticStrategy::Min,
    )
    .unwrap();

    let decoded = decode_integer_with_codec(&result, codec);
    let value = integer_to_bigint(&decoded);

    // Should move toward minimum (0), so value should be <= 50
    assert!(value <= BigInt::from(50));
}

#[test]
fn test_integer_min_at_boundary_goes_below() {
    let metadata = create_test_metadata(0, 100);
    let mut rand = test_rand();
    let codec = random_codec(&mut rand);
    let input = encode_integer_with_codec(0, codec);

    let result = mutate(
        &input,
        metadata,
        codec,
        &mut rand,
        IntegerSemanticStrategy::Min,
    )
    .unwrap();

    let decoded = decode_integer_with_codec(&result, codec);
    let value = integer_to_bigint(&decoded);

    // When at or below minimum, should subtract random amount (go negative)
    assert!(value <= BigInt::from(0));
}

#[test]
fn test_integer_min_with_negative_bounds() {
    let metadata = create_test_metadata(-100, -10);
    let mut rand = test_rand();
    let codec = random_codec(&mut rand);
    let input = encode_integer_with_codec(-50, codec);

    let result = mutate(
        &input,
        metadata,
        codec,
        &mut rand,
        IntegerSemanticStrategy::Min,
    )
    .unwrap();

    let decoded = decode_integer_with_codec(&result, codec);
    let value = integer_to_bigint(&decoded);

    // Should move toward -100
    assert!(value <= BigInt::from(-50));
}

// =============================================================================
// Tests for Max strategy
// =============================================================================

#[test]
fn test_integer_max_moves_toward_maximum() {
    let metadata = create_test_metadata(0, 100);
    let mut rand = test_rand();
    let codec = random_codec(&mut rand);
    let input = encode_integer_with_codec(50, codec);

    let result = mutate(
        &input,
        metadata,
        codec,
        &mut rand,
        IntegerSemanticStrategy::Max,
    )
    .unwrap();

    let decoded = decode_integer_with_codec(&result, codec);
    let value = integer_to_bigint(&decoded);

    // Should move toward maximum (100), so value should be >= 50
    assert!(value >= BigInt::from(50));
}

#[test]
fn test_integer_max_at_boundary_goes_above() {
    let metadata = create_test_metadata(0, 100);
    let mut rand = test_rand();
    let codec = random_codec(&mut rand);
    let input = encode_integer_with_codec(100, codec);

    let result = mutate(
        &input,
        metadata,
        codec,
        &mut rand,
        IntegerSemanticStrategy::Max,
    )
    .unwrap();

    let decoded = decode_integer_with_codec(&result, codec);
    let value = integer_to_bigint(&decoded);

    // When at or above maximum, should add random amount
    assert!(value >= BigInt::from(100));
}

#[test]
fn test_integer_max_with_large_range() {
    let metadata = create_test_metadata(i128::MIN, i128::MAX);
    let mut rand = test_rand();
    let codec = random_codec(&mut rand);
    let input = encode_integer_with_codec(0, codec);

    let result = mutate(
        &input,
        metadata,
        codec,
        &mut rand,
        IntegerSemanticStrategy::Max,
    )
    .unwrap();

    let decoded = decode_integer_with_codec(&result, codec);
    let value = integer_to_bigint(&decoded);

    // Should move toward maximum
    assert!(value >= BigInt::from(0));
}

// =============================================================================
// Tests for Max64 strategy
// =============================================================================

#[test]
fn test_integer_max64_moves_toward_i64_max() {
    let metadata = create_test_metadata(i128::MIN, i128::MAX);
    let mut rand = test_rand();
    let codec = random_codec(&mut rand);
    let input = encode_integer_with_codec(0, codec);

    let result = mutate(
        &input,
        metadata,
        codec,
        &mut rand,
        IntegerSemanticStrategy::Max64,
    )
    .unwrap();

    let decoded = decode_integer_with_codec(&result, codec);
    let value = integer_to_bigint(&decoded);

    // Should move toward i64::MAX, so value should be >= 0
    assert!(value >= BigInt::from(0));
}

#[test]
fn test_integer_max64_at_boundary_goes_above() {
    let metadata = create_test_metadata(i128::MIN, i128::MAX);
    let mut rand = test_rand();
    let codec = random_codec(&mut rand);
    let input = encode_integer_with_codec(i64::MAX, codec);

    let result = mutate(
        &input,
        metadata,
        codec,
        &mut rand,
        IntegerSemanticStrategy::Max64,
    )
    .unwrap();

    let decoded = decode_integer_with_codec(&result, codec);
    let value = integer_to_bigint(&decoded);

    // When at or above i64::MAX, should add random amount
    assert!(value >= BigInt::from(i64::MAX));
}

#[test]
fn test_integer_max64_from_negative() {
    let metadata = create_test_metadata(i128::MIN, i128::MAX);
    let mut rand = test_rand();
    let codec = random_codec(&mut rand);
    let input = encode_integer_with_codec(-1000, codec);

    let result = mutate(
        &input,
        metadata,
        codec,
        &mut rand,
        IntegerSemanticStrategy::Max64,
    )
    .unwrap();

    let decoded = decode_integer_with_codec(&result, codec);
    let value = integer_to_bigint(&decoded);

    // Should move toward i64::MAX from -1000
    assert!(value >= BigInt::from(-1000));
}

// =============================================================================
// Tests for Min64 strategy
// =============================================================================

#[test]
fn test_integer_min64_moves_toward_i64_min() {
    let metadata = create_test_metadata(i128::MIN, i128::MAX);
    let mut rand = test_rand();
    let codec = random_codec(&mut rand);
    let input = encode_integer_with_codec(0, codec);

    let result = mutate(
        &input,
        metadata,
        codec,
        &mut rand,
        IntegerSemanticStrategy::Min64,
    )
    .unwrap();

    let decoded = decode_integer_with_codec(&result, codec);
    let value = integer_to_bigint(&decoded);

    // Should move toward i64::MIN, so value should be <= 0
    assert!(value <= BigInt::from(0));
}

#[test]
fn test_integer_min64_at_boundary_goes_below() {
    let metadata = create_test_metadata(i128::MIN, i128::MAX);
    let mut rand = test_rand();
    let codec = random_codec(&mut rand);
    let input = encode_integer_with_codec(i64::MIN, codec);

    let result = mutate(
        &input,
        metadata,
        codec,
        &mut rand,
        IntegerSemanticStrategy::Min64,
    )
    .unwrap();

    let decoded = decode_integer_with_codec(&result, codec);
    let value = integer_to_bigint(&decoded);

    // When at or below i64::MIN, should subtract random amount
    assert!(value <= BigInt::from(i64::MIN));
}

#[test]
fn test_integer_min64_from_positive() {
    let metadata = create_test_metadata(i128::MIN, i128::MAX);
    let mut rand = test_rand();
    let codec = random_codec(&mut rand);
    let input = encode_integer_with_codec(1000, codec);

    let result = mutate(
        &input,
        metadata,
        codec,
        &mut rand,
        IntegerSemanticStrategy::Min64,
    )
    .unwrap();

    let decoded = decode_integer_with_codec(&result, codec);
    let value = integer_to_bigint(&decoded);

    // Should move toward i64::MIN from 1000
    assert!(value <= BigInt::from(1000));
}

// =============================================================================
// Tests for RandomSigned strategy
// =============================================================================

#[test]
fn test_integer_random_signed_within_constraints() {
    let metadata = create_test_metadata(10, 100);
    let mut rand = test_rand();
    let codec = random_codec(&mut rand);
    let input = encode_integer_with_codec(50, codec);

    let result = mutate(
        &input,
        metadata,
        codec,
        &mut rand,
        IntegerSemanticStrategy::RandomSigned,
    )
    .unwrap();

    let decoded = decode_integer_with_codec(&result, codec);
    let value: i128 = decoded.try_into().unwrap();

    // Should be within constraints
    assert!((10..=100).contains(&value));
}

#[test]
fn test_integer_random_signed_with_negative_range() {
    let metadata = create_test_metadata(-100, -10);
    let mut rand = test_rand();
    let codec = random_codec(&mut rand);
    let input = encode_integer_with_codec(-50, codec);

    let result = mutate(
        &input,
        metadata,
        codec,
        &mut rand,
        IntegerSemanticStrategy::RandomSigned,
    )
    .unwrap();

    let decoded = decode_integer_with_codec(&result, codec);
    let value: i128 = decoded.try_into().unwrap();

    // Should be within negative constraints
    assert!((-100..=-10).contains(&value));
}

#[test]
fn test_integer_random_signed_spanning_zero() {
    let metadata = create_test_metadata(-50, 50);
    let mut rand = test_rand();
    let codec = random_codec(&mut rand);
    let input = encode_integer_with_codec(0, codec);

    let result = mutate(
        &input,
        metadata,
        codec,
        &mut rand,
        IntegerSemanticStrategy::RandomSigned,
    )
    .unwrap();

    let decoded = decode_integer_with_codec(&result, codec);
    let value: i128 = decoded.try_into().unwrap();

    // Should be within constraints spanning zero
    assert!((-50..=50).contains(&value));
}

#[test]
fn test_integer_random_signed_single_value_constraint() {
    let metadata = create_test_metadata(42, 42);
    let mut rand = test_rand();
    let codec = random_codec(&mut rand);
    let input = encode_integer_with_codec(42, codec);

    let result = mutate(
        &input,
        metadata,
        codec,
        &mut rand,
        IntegerSemanticStrategy::RandomSigned,
    );

    assert!(matches!(result, Err(MutationError::InvalidValue)));
}

#[test]
fn test_integer_random_signed_unconstrained() {
    let metadata = create_unconstrained_metadata();
    let mut rand = test_rand();
    let codec = random_codec(&mut rand);
    let input = encode_integer_with_codec(0, codec);

    let result = mutate(
        &input,
        metadata,
        codec,
        &mut rand,
        IntegerSemanticStrategy::RandomSigned,
    )
    .unwrap();

    // Should successfully decode (value is random)
    let _decoded = decode_integer_with_codec(&result, codec);
}

// =============================================================================
// Tests for RandomUnsigned strategy
// =============================================================================

#[test]
fn test_integer_random_unsigned_within_constraints() {
    let metadata = create_test_metadata(10, 100);
    let mut rand = test_rand();
    let codec = random_codec(&mut rand);
    let input = encode_integer_with_codec(50, codec);

    let result = mutate(
        &input,
        metadata,
        codec,
        &mut rand,
        IntegerSemanticStrategy::RandomUnsigned,
    )
    .unwrap();

    let decoded = decode_integer_with_codec(&result, codec);
    let value: i128 = decoded.try_into().unwrap();

    // Should be within constraints and non-negative
    assert!((10..=100).contains(&value));
}

#[test]
fn test_integer_random_unsigned_clamps_negative_min() {
    // When min is negative, RandomUnsigned should use 0 as effective min
    let metadata = create_test_metadata(-100, 100);
    let mut rand = test_rand();
    let codec = random_codec(&mut rand);
    let input = encode_integer_with_codec(50, codec);

    let result = mutate(
        &input,
        metadata,
        codec,
        &mut rand,
        IntegerSemanticStrategy::RandomUnsigned,
    )
    .unwrap();

    let decoded = decode_integer_with_codec(&result, codec);
    let value: i128 = decoded.try_into().unwrap();

    // Should be non-negative (effective min is 0)
    assert!((0..=100).contains(&value));
}

#[test]
fn test_integer_random_unsigned_all_negative_range() {
    // When entire range is negative, effective range becomes [0, 0]
    let metadata = create_test_metadata(-100, -10);
    let mut rand = test_rand();
    let codec = random_codec(&mut rand);
    let input = encode_integer_with_codec(-50, codec);

    let result = mutate(
        &input,
        metadata,
        codec,
        &mut rand,
        IntegerSemanticStrategy::RandomUnsigned,
    );

    assert!(matches!(result, Err(MutationError::InvalidValue)));
}

// =============================================================================
// Tests for RandomArbitraryLength strategy
// =============================================================================

#[test]
fn test_integer_arbitrary_length_produces_valid_integer() {
    let metadata = create_test_metadata(i128::MIN, i128::MAX);
    let mut rand = test_rand();
    let codec = random_codec(&mut rand);
    let input = encode_integer_with_codec(0, codec);

    let result = mutate(
        &input,
        metadata,
        codec,
        &mut rand,
        IntegerSemanticStrategy::RandomArbitraryLength,
    )
    .unwrap();

    // Should successfully decode
    let _decoded = decode_integer_with_codec(&result, codec);
}

#[test]
fn test_integer_arbitrary_length_can_be_negative() {
    // Run multiple times to check both positive and negative
    let metadata = create_test_metadata(i128::MIN, i128::MAX);

    let mut has_negative = false;
    let mut has_positive = false;

    for seed in 0..100 {
        let mut rand = test_rand_with_seed(seed);
        let codec = random_codec(&mut rand);
        let input = encode_integer_with_codec(0, codec);

        let result = mutate(
            &input,
            metadata,
            codec,
            &mut rand,
            IntegerSemanticStrategy::RandomArbitraryLength,
        )
        .unwrap();

        let decoded = decode_integer_with_codec(&result, codec);
        let value = integer_to_bigint(&decoded);

        if value < BigInt::from(0) {
            has_negative = true;
        }
        if value > BigInt::from(0) {
            has_positive = true;
        }

        if has_negative && has_positive {
            break;
        }
    }

    assert!(has_negative, "Should produce negative values");
    assert!(has_positive, "Should produce positive values");
}

#[test]
fn test_integer_arbitrary_length_produces_large_values() {
    let metadata = create_test_metadata(i128::MIN, i128::MAX);

    let mut has_large_value = false;

    for seed in 0..50 {
        let mut rand = test_rand_with_seed(seed);
        let codec = random_codec(&mut rand);
        let input = encode_integer_with_codec(0, codec);

        let result = mutate(
            &input,
            metadata,
            codec,
            &mut rand,
            IntegerSemanticStrategy::RandomArbitraryLength,
        )
        .unwrap();

        let decoded = decode_integer_with_codec(&result, codec);
        let value = integer_to_bigint(&decoded);

        // Check if absolute value exceeds i128::MAX
        let abs_value = if value < BigInt::from(0) {
            -value
        } else {
            value
        };
        if abs_value > BigInt::from(i128::MAX) {
            has_large_value = true;
            break;
        }
    }

    assert!(
        has_large_value,
        "Should be able to produce values larger than i128::MAX"
    );
}

// =============================================================================
// Tests for AddSmallDelta strategy
// =============================================================================

#[test]
fn test_integer_add_small_delta() {
    let metadata = create_test_metadata(i128::MIN, i128::MAX);
    let mut rand = test_rand();
    let codec = random_codec(&mut rand);
    let input = encode_integer_with_codec(1000, codec);

    let result = mutate(
        &input,
        metadata,
        codec,
        &mut rand,
        IntegerSemanticStrategy::AddSmallDelta,
    )
    .unwrap();

    let decoded = decode_integer_with_codec(&result, codec);
    let value = integer_to_bigint(&decoded);
    let original = BigInt::from(1000);
    let diff = if value >= original {
        &value - &original
    } else {
        &original - &value
    };

    // Delta should be in range [-256, 255]
    assert!(diff <= BigInt::from(256));
}

#[test]
fn test_integer_add_small_delta_from_zero() {
    let metadata = create_test_metadata(i128::MIN, i128::MAX);
    let mut rand = test_rand();
    let codec = random_codec(&mut rand);
    let input = encode_integer_with_codec(0, codec);

    let result = mutate(
        &input,
        metadata,
        codec,
        &mut rand,
        IntegerSemanticStrategy::AddSmallDelta,
    )
    .unwrap();

    let decoded = decode_integer_with_codec(&result, codec);
    let value = integer_to_bigint(&decoded);

    // Should be within small delta range of 0
    assert!(value >= BigInt::from(-256) && value <= BigInt::from(255));
}

#[test]
fn test_integer_add_small_delta_multiple_times() {
    let metadata = create_test_metadata(i128::MIN, i128::MAX);

    let mut has_positive_delta = false;
    let mut has_negative_delta = false;

    for seed in 0..50 {
        let mut rand = test_rand_with_seed(seed);
        let codec = random_codec(&mut rand);
        let input = encode_integer_with_codec(0, codec);

        let result = mutate(
            &input,
            metadata,
            codec,
            &mut rand,
            IntegerSemanticStrategy::AddSmallDelta,
        )
        .unwrap();

        let decoded = decode_integer_with_codec(&result, codec);
        let value = integer_to_bigint(&decoded);

        if value > BigInt::from(0) {
            has_positive_delta = true;
        }
        if value < BigInt::from(0) {
            has_negative_delta = true;
        }

        if has_positive_delta && has_negative_delta {
            break;
        }
    }

    assert!(
        has_positive_delta,
        "Should produce positive deltas over multiple runs"
    );
    assert!(
        has_negative_delta,
        "Should produce negative deltas over multiple runs"
    );
}

// =============================================================================
// Tests for AddLargeDelta strategy
// =============================================================================

#[test]
fn test_integer_add_large_delta() {
    let metadata = create_test_metadata(i128::MIN, i128::MAX);
    let mut rand = test_rand();
    let codec = random_codec(&mut rand);
    let input = encode_integer_with_codec(0, codec);

    let result = mutate(
        &input,
        metadata,
        codec,
        &mut rand,
        IntegerSemanticStrategy::AddLargeDelta,
    )
    .unwrap();

    // Should successfully decode
    let _decoded = decode_integer_with_codec(&result, codec);
}

#[test]
fn test_integer_add_large_delta_can_be_significant() {
    let metadata = create_test_metadata(i128::MIN, i128::MAX);

    let mut has_large_delta = false;

    for seed in 0..50 {
        let mut rand = test_rand_with_seed(seed);
        let codec = random_codec(&mut rand);
        let input = encode_integer_with_codec(0, codec);

        let result = mutate(
            &input,
            metadata,
            codec,
            &mut rand,
            IntegerSemanticStrategy::AddLargeDelta,
        )
        .unwrap();

        let decoded = decode_integer_with_codec(&result, codec);
        let value = integer_to_bigint(&decoded);
        let abs_value = if value < BigInt::from(0) {
            -value
        } else {
            value
        };

        // Check if delta exceeds small delta range significantly
        if abs_value > BigInt::from(1000000) {
            has_large_delta = true;
            break;
        }
    }

    assert!(
        has_large_delta,
        "Should produce large deltas over multiple runs"
    );
}

#[test]
fn test_integer_add_large_delta_both_signs() {
    let metadata = create_test_metadata(i128::MIN, i128::MAX);

    let mut has_positive = false;
    let mut has_negative = false;

    for seed in 0..100 {
        let mut rand = test_rand_with_seed(seed);
        let codec = random_codec(&mut rand);
        let input = encode_integer_with_codec(0, codec);

        let result = mutate(
            &input,
            metadata,
            codec,
            &mut rand,
            IntegerSemanticStrategy::AddLargeDelta,
        )
        .unwrap();

        let decoded = decode_integer_with_codec(&result, codec);
        let value = integer_to_bigint(&decoded);

        if value > BigInt::from(0) {
            has_positive = true;
        }
        if value < BigInt::from(0) {
            has_negative = true;
        }

        if has_positive && has_negative {
            break;
        }
    }

    assert!(has_positive, "Should produce positive results");
    assert!(has_negative, "Should produce negative results");
}

// =============================================================================
// Tests for Negate strategy
// =============================================================================

#[test]
fn test_integer_negate_positive() {
    let metadata = create_test_metadata(i128::MIN, i128::MAX);
    let mut rand = test_rand();
    let codec = random_codec(&mut rand);
    let input = encode_integer_with_codec(42, codec);

    let result = mutate(
        &input,
        metadata,
        codec,
        &mut rand,
        IntegerSemanticStrategy::Negate,
    )
    .unwrap();

    let decoded = decode_integer_with_codec(&result, codec);
    let value: i64 = decoded.try_into().unwrap();

    assert!(value < 0);
    assert_eq!(value % 42, 0);
}

#[test]
fn test_integer_negate_negative() {
    let metadata = create_test_metadata(i128::MIN, i128::MAX);
    let mut rand = test_rand();
    let codec = random_codec(&mut rand);
    let input = encode_integer_with_codec(-100, codec);

    let result = mutate(
        &input,
        metadata,
        codec,
        &mut rand,
        IntegerSemanticStrategy::Negate,
    )
    .unwrap();

    let decoded = decode_integer_with_codec(&result, codec);
    let value: i64 = decoded.try_into().unwrap();

    assert!(value > 0);
    assert_eq!(value % 100, 0);
}

#[test]
fn test_integer_negate_zero() {
    let metadata = create_test_metadata(i128::MIN, i128::MAX);
    let mut rand = test_rand();
    let codec = random_codec(&mut rand);
    let input = encode_integer_with_codec(0, codec);

    let result = mutate(
        &input,
        metadata,
        codec,
        &mut rand,
        IntegerSemanticStrategy::Negate,
    );

    assert!(matches!(result, Err(MutationError::InvalidValue)));
}

#[test]
fn test_integer_negate_large_value() {
    let metadata = create_test_metadata(i128::MIN, i128::MAX);
    let mut rand = test_rand();
    let codec = random_codec(&mut rand);
    let input = encode_integer_with_codec(i64::MAX, codec);

    let result = mutate(
        &input,
        metadata,
        codec,
        &mut rand,
        IntegerSemanticStrategy::Negate,
    )
    .unwrap();

    let decoded = decode_integer_with_codec(&result, codec);
    let value = integer_to_bigint(&decoded);

    assert!(value < -BigInt::from(i64::MAX));
    assert_eq!(value % BigInt::from(i64::MAX), BigInt::from(0));
}

// =============================================================================
// Tests for BitwiseFlip strategy
// =============================================================================

#[test]
fn test_integer_bitwise_flip_changes_value() {
    let metadata = create_test_metadata(i128::MIN, i128::MAX);
    let mut rand = test_rand();
    let codec = random_codec(&mut rand);
    let input = encode_integer_with_codec(255, codec); // 0xFF - all bits set in one byte

    let result = mutate(
        &input,
        metadata,
        codec,
        &mut rand,
        IntegerSemanticStrategy::BitwiseFlip,
    )
    .unwrap();

    let decoded = decode_integer_with_codec(&result, codec);
    let value: i64 = decoded.try_into().unwrap();

    // BitwiseFlip flips exactly one bit
    // 255 = 0b11111111, flipping one bit gives values with exactly one 0 bit
    // XOR of original and mutated should have exactly one bit set (power of 2)
    let xor_result = 255 ^ value;
    assert!(xor_result > 0, "Value should change");
    assert_eq!(
        xor_result & (xor_result - 1),
        0,
        "Exactly one bit should be flipped (XOR result should be power of 2)"
    );
}

#[test]
fn test_integer_bitwise_flip_zero() {
    let metadata = create_test_metadata(i128::MIN, i128::MAX);
    let mut rand = test_rand();
    let codec = random_codec(&mut rand);
    let input = encode_integer_with_codec(0, codec);

    let result = mutate(
        &input,
        metadata,
        codec,
        &mut rand,
        IntegerSemanticStrategy::BitwiseFlip,
    )
    .unwrap();

    let decoded = decode_integer_with_codec(&result, codec);
    let value = integer_to_bigint(&decoded);

    // Flipping a bit in 0 should give a power of 2 (exactly one bit set)
    assert_ne!(value, BigInt::from(0));
    // Verify it's a power of 2 by checking value & (value - 1) == 0
    let value_minus_one = &value - 1;
    assert_eq!(
        &value & value_minus_one,
        BigInt::from(0),
        "Result should be a power of 2"
    );
}

#[test]
fn test_integer_bitwise_flip_preserves_general_magnitude() {
    let metadata = create_test_metadata(i128::MIN, i128::MAX);
    let mut rand = test_rand();
    let codec = random_codec(&mut rand);
    let input = encode_integer_with_codec(1000000, codec);

    let result = mutate(
        &input,
        metadata,
        codec,
        &mut rand,
        IntegerSemanticStrategy::BitwiseFlip,
    )
    .unwrap();

    let decoded = decode_integer_with_codec(&result, codec);
    let value: i64 = decoded.try_into().unwrap();

    // Verify exactly one bit was flipped
    let xor_result = 1000000 ^ value;
    assert!(xor_result > 0, "Value should change");
    assert_eq!(
        xor_result & (xor_result - 1),
        0,
        "Exactly one bit should be flipped"
    );
}

// =============================================================================
// Tests for Double strategy
// =============================================================================

#[test]
fn test_integer_double_positive() {
    let metadata = create_test_metadata(i128::MIN, i128::MAX);
    let mut rand = test_rand();
    let codec = random_codec(&mut rand);
    let input = encode_integer_with_codec(21, codec);

    let result = mutate(
        &input,
        metadata,
        codec,
        &mut rand,
        IntegerSemanticStrategy::Double,
    )
    .unwrap();

    let decoded = decode_integer_with_codec(&result, codec);
    let value: i64 = decoded.try_into().unwrap();

    assert!(value > 21);
    assert!(((value / 21) as u64).is_power_of_two());
}

#[test]
fn test_integer_double_negative() {
    let metadata = create_test_metadata(i128::MIN, i128::MAX);
    let mut rand = test_rand();
    let codec = random_codec(&mut rand);
    let input = encode_integer_with_codec(-50, codec);

    let result = mutate(
        &input,
        metadata,
        codec,
        &mut rand,
        IntegerSemanticStrategy::Double,
    )
    .unwrap();

    let decoded = decode_integer_with_codec(&result, codec);
    let value: i64 = decoded.try_into().unwrap();

    assert!(value < -50);
    assert!(((value / -50) as u64).is_power_of_two());
}

#[test]
fn test_integer_double_zero() {
    let metadata = create_test_metadata(i128::MIN, i128::MAX);
    let mut rand = test_rand();
    let codec = random_codec(&mut rand);
    let input = encode_integer_with_codec(0, codec);

    let result = mutate(
        &input,
        metadata,
        codec,
        &mut rand,
        IntegerSemanticStrategy::Double,
    );

    assert!(matches!(result, Err(MutationError::InvalidValue)));
}

#[test]
fn test_integer_double_large_value() {
    let metadata = create_test_metadata(i128::MIN, i128::MAX);
    let large_value = BigInt::from(i64::MAX);
    let mut rand = test_rand();
    let codec = random_codec(&mut rand);
    let input = encode_big_integer_with_codec(large_value.clone(), codec);

    let result = mutate(
        &input,
        metadata,
        codec,
        &mut rand,
        IntegerSemanticStrategy::Double,
    )
    .unwrap();

    let decoded = decode_integer_with_codec(&result, codec);
    let value = integer_to_bigint(&decoded);

    assert!(value > large_value);
    assert_eq!(&value % &large_value, BigInt::from(0));
}

// =============================================================================
// Tests for Halve strategy
// =============================================================================

#[test]
fn test_integer_halve_even() {
    let metadata = create_test_metadata(i128::MIN, i128::MAX);
    let mut rand = test_rand();
    let codec = random_codec(&mut rand);
    let input = encode_integer_with_codec(100, codec);

    let result = mutate(
        &input,
        metadata,
        codec,
        &mut rand,
        IntegerSemanticStrategy::Halve,
    )
    .unwrap();

    let decoded = decode_integer_with_codec(&result, codec);
    let value: i64 = decoded.try_into().unwrap();

    assert!((0..50).contains(&value));
}

#[test]
fn test_integer_halve_odd() {
    let metadata = create_test_metadata(i128::MIN, i128::MAX);
    let mut rand = test_rand();
    let codec = random_codec(&mut rand);
    let input = encode_integer_with_codec(101, codec);

    let result = mutate(
        &input,
        metadata,
        codec,
        &mut rand,
        IntegerSemanticStrategy::Halve,
    )
    .unwrap();

    let decoded = decode_integer_with_codec(&result, codec);
    let value: i64 = decoded.try_into().unwrap();

    assert!((0..50).contains(&value));
}

#[test]
fn test_integer_halve_negative() {
    let metadata = create_test_metadata(i128::MIN, i128::MAX);
    let mut rand = test_rand();
    let codec = random_codec(&mut rand);
    let input = encode_integer_with_codec(-100, codec);

    let result = mutate(
        &input,
        metadata,
        codec,
        &mut rand,
        IntegerSemanticStrategy::Halve,
    )
    .unwrap();

    let decoded = decode_integer_with_codec(&result, codec);
    let value: i64 = decoded.try_into().unwrap();

    assert!((-50..0).contains(&value));
}

#[test]
fn test_integer_halve_one() {
    let metadata = create_test_metadata(i128::MIN, i128::MAX);
    let mut rand = test_rand();
    let codec = random_codec(&mut rand);
    let input = encode_integer_with_codec(1, codec);

    let result = mutate(
        &input,
        metadata,
        codec,
        &mut rand,
        IntegerSemanticStrategy::Halve,
    );

    assert!(matches!(result, Err(MutationError::InvalidValue)));
}

#[test]
fn test_integer_halve_zero() {
    let metadata = create_test_metadata(i128::MIN, i128::MAX);
    let mut rand = test_rand();
    let codec = random_codec(&mut rand);
    let input = encode_integer_with_codec(0, codec);

    let result = mutate(
        &input,
        metadata,
        codec,
        &mut rand,
        IntegerSemanticStrategy::Halve,
    );

    assert!(matches!(result, Err(MutationError::InvalidValue)));
}

// =============================================================================
// Tests for Increment strategy
// =============================================================================

#[test]
fn test_integer_increment_positive() {
    let metadata = create_test_metadata(i128::MIN, i128::MAX);
    let mut rand = test_rand();
    let codec = random_codec(&mut rand);
    let input = encode_integer_with_codec(41, codec);

    let result = mutate(
        &input,
        metadata,
        codec,
        &mut rand,
        IntegerSemanticStrategy::Increment,
    )
    .unwrap();

    let decoded = decode_integer_with_codec(&result, codec);
    let value: i64 = decoded.try_into().unwrap();

    assert!((42..=297).contains(&value));
}

#[test]
fn test_integer_increment_negative() {
    let metadata = create_test_metadata(i128::MIN, i128::MAX);
    let mut rand = test_rand();
    let codec = random_codec(&mut rand);
    let input = encode_integer_with_codec(-1, codec);

    let result = mutate(
        &input,
        metadata,
        codec,
        &mut rand,
        IntegerSemanticStrategy::Increment,
    )
    .unwrap();

    let decoded = decode_integer_with_codec(&result, codec);
    let value: i64 = decoded.try_into().unwrap();

    assert!((0..=255).contains(&value));
}

#[test]
fn test_integer_increment_zero() {
    let metadata = create_test_metadata(i128::MIN, i128::MAX);
    let mut rand = test_rand();
    let codec = random_codec(&mut rand);
    let input = encode_integer_with_codec(0, codec);

    let result = mutate(
        &input,
        metadata,
        codec,
        &mut rand,
        IntegerSemanticStrategy::Increment,
    )
    .unwrap();

    let decoded = decode_integer_with_codec(&result, codec);
    let value: i64 = decoded.try_into().unwrap();

    assert!((1..=256).contains(&value));
}

#[test]
fn test_integer_increment_large_value() {
    let metadata = create_test_metadata(i128::MIN, i128::MAX);
    let large_value = BigInt::from(i64::MAX);
    let mut rand = test_rand();
    let codec = random_codec(&mut rand);
    let input = encode_big_integer_with_codec(large_value.clone(), codec);

    let result = mutate(
        &input,
        metadata,
        codec,
        &mut rand,
        IntegerSemanticStrategy::Increment,
    )
    .unwrap();

    let decoded = decode_integer_with_codec(&result, codec);
    let value = integer_to_bigint(&decoded);

    assert!(value > large_value);
    assert!(value <= large_value + 256);
}

// =============================================================================
// Tests for Decrement strategy
// =============================================================================

#[test]
fn test_integer_decrement_positive() {
    let metadata = create_test_metadata(i128::MIN, i128::MAX);
    let mut rand = test_rand();
    let codec = random_codec(&mut rand);
    let input = encode_integer_with_codec(43, codec);

    let result = mutate(
        &input,
        metadata,
        codec,
        &mut rand,
        IntegerSemanticStrategy::Decrement,
    )
    .unwrap();

    let decoded = decode_integer_with_codec(&result, codec);
    let value: i64 = decoded.try_into().unwrap();

    assert!((-213..42).contains(&value));
}

#[test]
fn test_integer_decrement_one() {
    let metadata = create_test_metadata(i128::MIN, i128::MAX);
    let mut rand = test_rand();
    let codec = random_codec(&mut rand);
    let input = encode_integer_with_codec(1, codec);

    let result = mutate(
        &input,
        metadata,
        codec,
        &mut rand,
        IntegerSemanticStrategy::Decrement,
    )
    .unwrap();

    let decoded = decode_integer_with_codec(&result, codec);
    let value: i64 = decoded.try_into().unwrap();

    assert!((-255..=0).contains(&value));
}

#[test]
fn test_integer_decrement_zero() {
    let metadata = create_test_metadata(i128::MIN, i128::MAX);
    let mut rand = test_rand();
    let codec = random_codec(&mut rand);
    let input = encode_integer_with_codec(0, codec);

    let result = mutate(
        &input,
        metadata,
        codec,
        &mut rand,
        IntegerSemanticStrategy::Decrement,
    )
    .unwrap();

    let decoded = decode_integer_with_codec(&result, codec);
    let value: i64 = decoded.try_into().unwrap();

    assert!((-256..=-1).contains(&value));
}

#[test]
fn test_integer_decrement_large_negative() {
    let metadata = create_test_metadata(i128::MIN, i128::MAX);
    let large_value = BigInt::from(i64::MIN);
    let mut rand = test_rand();
    let codec = random_codec(&mut rand);
    let input = encode_big_integer_with_codec(large_value.clone(), codec);

    let result = mutate(
        &input,
        metadata,
        codec,
        &mut rand,
        IntegerSemanticStrategy::Decrement,
    )
    .unwrap();

    let decoded = decode_integer_with_codec(&result, codec);
    let value = integer_to_bigint(&decoded);

    assert!(value < large_value);
    assert!(value >= large_value - 256);
}

// =============================================================================
// Tests for SwapAdjacentBytes strategy
// =============================================================================

#[test]
fn test_integer_swap_adjacent_bytes_multi_byte() {
    let metadata = create_test_metadata(i128::MIN, i128::MAX);
    // Use a value that has distinct bytes: 0x0102 = 258
    let mut rand = test_rand();
    let codec = random_codec(&mut rand);
    let input = encode_integer_with_codec(258, codec);

    let result = mutate(
        &input,
        metadata,
        codec,
        &mut rand,
        IntegerSemanticStrategy::SwapAdjacentBytes,
    )
    .unwrap();

    let decoded = decode_integer_with_codec(&result, codec);
    let _value = integer_to_bigint(&decoded);
    // Just verify it decodes successfully
}

#[test]
fn test_integer_swap_adjacent_bytes_single_byte_unchanged() {
    let metadata = create_test_metadata(i128::MIN, i128::MAX);
    // Value 42 has a single-byte internal representation (to_signed_bytes_be() = [42])
    // SwapAdjacentBytes needs at least 2 bytes in the integer's representation, so returns unchanged
    let mut rand = test_rand();
    let codec = random_codec(&mut rand);
    let input = encode_integer_with_codec(42, codec);

    let result = mutate(
        &input,
        metadata,
        codec,
        &mut rand,
        IntegerSemanticStrategy::SwapAdjacentBytes,
    )
    .unwrap();

    let decoded = decode_integer_with_codec(&result, codec);
    let value: i64 = decoded.try_into().unwrap();

    // Value 42 has single-byte representation, no adjacent bytes to swap, returns unchanged
    assert_eq!(value, 42);
}

#[test]
fn test_integer_swap_adjacent_bytes_large_value() {
    let metadata = create_test_metadata(i128::MIN, i128::MAX);
    // Large value with multiple distinct bytes
    let mut rand = test_rand();
    let codec = random_codec(&mut rand);
    let input = encode_integer_with_codec(0x0102030405060708i64, codec);

    let result = mutate(
        &input,
        metadata,
        codec,
        &mut rand,
        IntegerSemanticStrategy::SwapAdjacentBytes,
    )
    .unwrap();

    // Should successfully decode
    let decoded = decode_integer_with_codec(&result, codec);
    let value: i64 = decoded.try_into().unwrap();

    // Swapping bytes should change the value
    assert_ne!(value, 0x0102030405060708i64);
}

// =============================================================================
// Tests for BitwiseXor strategy
// =============================================================================

#[test]
fn test_integer_bitwise_xor_changes_value() {
    let metadata = create_test_metadata(i128::MIN, i128::MAX);

    // BitwiseXor XORs each byte with 50% probability, so there's a chance
    // the value remains unchanged (all bytes skipped or XORed with 0).
    // Try multiple seeds to find one that changes the value.
    let mut changed = false;
    for seed in 0..100 {
        let mut rand = test_rand_with_seed(seed);
        let codec = random_codec(&mut rand);
        let input = encode_integer_with_codec(12345, codec);

        let result = mutate(
            &input,
            metadata,
            codec,
            &mut rand,
            IntegerSemanticStrategy::BitwiseXor,
        )
        .unwrap();

        let decoded = decode_integer_with_codec(&result, codec);
        let value: i64 = decoded.try_into().unwrap();

        if value != 12345 {
            changed = true;
            break;
        }
    }

    assert!(
        changed,
        "BitwiseXor should change the value at least sometimes"
    );
}

#[test]
fn test_integer_bitwise_xor_zero() {
    let metadata = create_test_metadata(i128::MIN, i128::MAX);
    let mut rand = test_rand();
    let codec = random_codec(&mut rand);
    let input = encode_integer_with_codec(0, codec);

    let result = mutate(
        &input,
        metadata,
        codec,
        &mut rand,
        IntegerSemanticStrategy::BitwiseXor,
    )
    .unwrap();

    // When value is 0 (empty bytes), XOR with random byte
    let decoded = decode_integer_with_codec(&result, codec);
    let _value = integer_to_bigint(&decoded);
    // Just verify it decodes successfully
}

#[test]
fn test_integer_bitwise_xor_preserves_decode() {
    let metadata = create_test_metadata(i128::MIN, i128::MAX);
    let mut rand = test_rand();
    let codec = random_codec(&mut rand);
    let input = encode_integer_with_codec(-987654321, codec);

    let result = mutate(
        &input,
        metadata,
        codec,
        &mut rand,
        IntegerSemanticStrategy::BitwiseXor,
    )
    .unwrap();

    // Should always produce valid encoding
    let _decoded = decode_integer_with_codec(&result, codec);
}

// =============================================================================
// Error handling tests
// =============================================================================

#[test]
fn test_decode_failure_returns_error_min() {
    let metadata = create_test_metadata(10, 100);
    let invalid_input = vec![0xFF, 0xFF, 0xFF];

    let mut rand = test_rand();
    let codec = random_codec(&mut rand);
    let result = mutate(
        &invalid_input,
        metadata,
        codec,
        &mut rand,
        IntegerSemanticStrategy::Min,
    );

    assert!(matches!(result, Err(MutationError::DecodeError)));
}

#[test]
fn test_decode_failure_returns_error_max() {
    let metadata = create_test_metadata(10, 100);
    let invalid_input = vec![0xFF, 0xFF, 0xFF];

    let mut rand = test_rand();
    let codec = random_codec(&mut rand);
    let result = mutate(
        &invalid_input,
        metadata,
        codec,
        &mut rand,
        IntegerSemanticStrategy::Max,
    );

    assert!(matches!(result, Err(MutationError::DecodeError)));
}

#[test]
fn test_decode_failure_returns_error_negate() {
    let metadata = create_test_metadata(10, 100);
    let invalid_input = vec![0xFF, 0xFF, 0xFF];

    let mut rand = test_rand();
    let codec = random_codec(&mut rand);
    let result = mutate(
        &invalid_input,
        metadata,
        codec,
        &mut rand,
        IntegerSemanticStrategy::Negate,
    );

    assert!(matches!(result, Err(MutationError::DecodeError)));
}

#[test]
fn test_decode_failure_returns_error_increment() {
    let metadata = create_test_metadata(10, 100);
    let invalid_input = vec![0xFF, 0xFF, 0xFF];

    let mut rand = test_rand();
    let codec = random_codec(&mut rand);
    let result = mutate(
        &invalid_input,
        metadata,
        codec,
        &mut rand,
        IntegerSemanticStrategy::Increment,
    );

    assert!(matches!(result, Err(MutationError::DecodeError)));
}

#[test]
fn test_empty_input_returns_error() {
    let metadata = create_test_metadata(10, 100);
    let empty_input: Vec<u8> = vec![];

    let mut rand = test_rand();
    let codec = random_codec(&mut rand);
    let result = mutate(
        &empty_input,
        metadata,
        codec,
        &mut rand,
        IntegerSemanticStrategy::Double,
    );

    assert!(matches!(result, Err(MutationError::DecodeError)));
}

#[test]
fn test_integer_increment_ber_codec() {
    let metadata = create_test_metadata(i128::MIN, i128::MAX);
    let input = rasn::ber::encode(&Integer::from(41)).unwrap();

    let mut rand = test_rand();
    let result = mutate(
        &input,
        metadata,
        Codec::Ber,
        &mut rand,
        IntegerSemanticStrategy::Increment,
    )
    .unwrap();

    let decoded: Integer = rasn::ber::decode(&result).unwrap();
    let value: i64 = decoded.try_into().unwrap();

    assert!((42..=297).contains(&value));
}

#[test]
fn test_integer_double_uper_codec() {
    let metadata = create_test_metadata(0, 1000);
    let input = rasn::uper::encode(&Integer::from(21)).unwrap();

    let mut rand = test_rand();
    let result = mutate(
        &input,
        metadata,
        Codec::Uper,
        &mut rand,
        IntegerSemanticStrategy::Double,
    )
    .unwrap();

    let decoded: Integer = rasn::uper::decode(&result).unwrap();
    let value: i64 = decoded.try_into().unwrap();

    assert!(value > 21);
    assert!(((value / 21) as u64).is_power_of_two());
}

#[test]
fn test_integer_negate_aper_codec() {
    let metadata = create_test_metadata(-1000, 1000);
    let input = rasn::aper::encode(&Integer::from(50)).unwrap();

    let mut rand = test_rand();
    let result = mutate(
        &input,
        metadata,
        Codec::Aper,
        &mut rand,
        IntegerSemanticStrategy::Negate,
    )
    .unwrap();

    let decoded: Integer = rasn::aper::decode(&result).unwrap();
    let value: i64 = decoded.try_into().unwrap();

    assert!(value < 0);
    assert_eq!(value % 50, 0);
}

// =============================================================================
// All strategies iterator test
// =============================================================================

#[test]
fn test_all_strategies_produce_valid_output() {
    let metadata = create_test_metadata(i128::MIN, i128::MAX);

    for strategy in IntegerSemanticStrategy::all() {
        let mut rand = test_rand();
        let codec = random_codec(&mut rand);
        let input = encode_integer_with_codec(12345, codec);

        let result = mutate(&input, metadata, codec, &mut rand, strategy);

        assert!(
            result.is_ok(),
            "Strategy {:?} failed to produce output",
            strategy
        );

        let bytes = result.unwrap();
        let decode_result = match codec {
            Codec::Der => rasn::der::decode::<Integer>(&bytes).map(|_| ()),
            Codec::Ber => rasn::ber::decode::<Integer>(&bytes).map(|_| ()),
            Codec::Uper => rasn::uper::decode::<Integer>(&bytes).map(|_| ()),
            Codec::Aper => rasn::aper::decode::<Integer>(&bytes).map(|_| ()),
            _ => panic!("Unsupported codec"),
        };
        assert!(
            decode_result.is_ok(),
            "Strategy {:?} produced invalid encoding",
            strategy
        );
    }
}
