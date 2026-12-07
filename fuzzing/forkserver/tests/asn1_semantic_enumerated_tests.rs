use differential_harness::encodings::asn1::semantic::enumerated::{mutate, EnumeratedValue};
use differential_harness::encodings::asn1::EnumeratedSemanticStrategy;
use differential_harness::encodings::asn1::MutationError;
use libafl_bolts::rands::StdRand;
use rasn::types::TypeMetadata;
use rasn::{AsnType, Codec, Decode, Encode};

fn test_rand() -> StdRand {
    StdRand::with_seed(42)
}

// Generic helper functions to avoid duplication
fn decode_enumerated_helper<T>(
    bytes: &[u8],
    codec: Codec,
) -> Result<Box<dyn core::any::Any>, rasn::error::DecodeError>
where
    T: AsnType + Decode + 'static,
{
    let value: T = codec.decode_from_binary(bytes)?;
    Ok(Box::new(value))
}

fn encode_enumerated_helper<T>(
    any: &dyn core::any::Any,
    codec: Codec,
    type_name: &str,
) -> Result<Vec<u8>, rasn::error::EncodeError>
where
    T: AsnType + Encode + 'static,
{
    let value = any.downcast_ref::<T>().ok_or_else(|| {
        rasn::error::EncodeError::from_kind(
            rasn::error::EncodeErrorKind::Custom {
                msg: format!("Type mismatch: expected {}", type_name).into(),
            },
            codec,
        )
    })?;
    codec.encode_to_binary(value)
}

// Define custom ENUMERATED types for testing
#[derive(AsnType, Debug, Clone, Copy, Decode, Encode, PartialEq, Eq, Hash)]
#[rasn(enumerated)]
pub enum TestEnumPositive {
    Red = 0,
    Green = 1,
    Blue = 2,
}

const TEST_ENUM_POSITIVE_DISCRIMINANTS: &[isize] = &[0, 1, 2];

fn decode_test_enum_positive(
    bytes: &[u8],
    codec: Codec,
) -> Result<Box<dyn core::any::Any>, rasn::error::DecodeError> {
    decode_enumerated_helper::<TestEnumPositive>(bytes, codec)
}

fn encode_test_enum_positive(
    any: &dyn core::any::Any,
    codec: Codec,
) -> Result<Vec<u8>, rasn::error::EncodeError> {
    encode_enumerated_helper::<TestEnumPositive>(any, codec, "TestEnumPositive")
}

#[derive(AsnType, Debug, Clone, Copy, Decode, Encode, PartialEq, Eq, Hash)]
#[rasn(enumerated)]
pub enum TestEnumNegative {
    Neg = -1,
    Zero = 0,
    Pos = 1,
}

const TEST_ENUM_NEGATIVE_DISCRIMINANTS: &[isize] = &[-1, 0, 1];

fn decode_test_enum_negative(
    bytes: &[u8],
    codec: Codec,
) -> Result<Box<dyn core::any::Any>, rasn::error::DecodeError> {
    decode_enumerated_helper::<TestEnumNegative>(bytes, codec)
}

fn encode_test_enum_negative(
    any: &dyn core::any::Any,
    codec: Codec,
) -> Result<Vec<u8>, rasn::error::EncodeError> {
    encode_enumerated_helper::<TestEnumNegative>(any, codec, "TestEnumNegative")
}

// Helper to create metadata with enumerated discriminants
fn create_test_metadata_positive() -> &'static TypeMetadata {
    Box::leak(Box::new(TypeMetadata {
        name: "TestEnumPositive",
        identifier: Some("TestEnumPositive"),
        tag: None,
        asn_type_name: "ENUMERATED",
        constraints: &[],
        fields: None,
        optionality: rasn::types::FieldOptionality::Required,
        is_recursive: false,
        is_extensible: false,
        is_extension: false,
        enumerated_identifiers: Some(&["Red", "Green", "Blue"]),
        enumerated_discriminants: Some(TEST_ENUM_POSITIVE_DISCRIMINANTS),
        decode_fn: Some(decode_test_enum_positive),
        encode_fn: Some(encode_test_enum_positive),
        clone_fn: None,
        get_field_fn: None,
        set_field_fn: None,
        choice_variant_index_fn: None,
    }))
}

fn create_test_metadata_negative() -> &'static TypeMetadata {
    Box::leak(Box::new(TypeMetadata {
        name: "TestEnumNegative",
        identifier: Some("TestEnumNegative"),
        tag: None,
        asn_type_name: "ENUMERATED",
        constraints: &[],
        fields: None,
        optionality: rasn::types::FieldOptionality::Required,
        is_recursive: false,
        is_extensible: false,
        is_extension: false,
        enumerated_identifiers: Some(&["Neg", "Zero", "Pos"]),
        enumerated_discriminants: Some(TEST_ENUM_NEGATIVE_DISCRIMINANTS),
        decode_fn: Some(decode_test_enum_negative),
        encode_fn: Some(encode_test_enum_negative),
        clone_fn: None,
        get_field_fn: None,
        set_field_fn: None,
        choice_variant_index_fn: None,
    }))
}

#[test]
fn test_enumerated_value() {
    // Simple test to verify enum encoding works
    let val = TestEnumPositive::Green;
    let input = rasn::uper::encode(&val).unwrap();
    println!("Encoded TestEnumPositive::Green: {:?}", input);

    let decoded: TestEnumPositive = rasn::uper::decode(&input).unwrap();
    assert_eq!(decoded, TestEnumPositive::Green);
}

#[test]
fn test_enumerated_valid() {
    let metadata = create_test_metadata_positive();

    // Start with TestEnumPositive::Green (value 1)
    let input = rasn::der::encode(&TestEnumPositive::Green).unwrap();

    let mut rand = test_rand();
    let result = mutate(
        &input,
        metadata,
        Codec::Der,
        &mut rand,
        EnumeratedSemanticStrategy::Valid,
    )
    .unwrap();

    // Decode as TestEnumPositive to verify it's a valid enum value
    let decoded: TestEnumPositive = rasn::der::decode(&result).unwrap();

    // Should be one of Red(0), Green(1), or Blue(2)
    assert!(
        decoded == TestEnumPositive::Red
            || decoded == TestEnumPositive::Green
            || decoded == TestEnumPositive::Blue
    );
}

#[test]
fn test_enumerated_invalid() {
    let metadata = create_test_metadata_positive();

    // Start with valid enum value
    let input = rasn::der::encode(&TestEnumPositive::Green).unwrap();

    let mut rand = test_rand();
    let result = mutate(
        &input,
        metadata,
        Codec::Der,
        &mut rand,
        EnumeratedSemanticStrategy::Invalid,
    )
    .unwrap();

    // Result should be an ENUMERATED with discriminant value 3 (max + 1)
    let decoded: EnumeratedValue = rasn::der::decode(&result).unwrap();
    let value = decoded.0;

    // Should be invalid (not 0, 1, or 2)
    assert!(
        value < 0 || value > 2,
        "Invalid strategy should produce value outside 0-2 range, got {}",
        value
    );

    // Verify it cannot be decoded as the enum type (invalid discriminant)
    let enum_decode_result: Result<TestEnumPositive, _> = rasn::der::decode(&result);
    assert!(
        enum_decode_result.is_err(),
        "Invalid discriminant should fail enum decode"
    );
}

#[test]
fn test_enumerated_negative() {
    let metadata = create_test_metadata_positive();

    // Start with valid enum value
    let input = rasn::der::encode(&TestEnumPositive::Green).unwrap();

    let mut rand = test_rand();
    let result = mutate(
        &input,
        metadata,
        Codec::Der,
        &mut rand,
        EnumeratedSemanticStrategy::Negative,
    )
    .unwrap();

    // Decode as raw ENUMERATED
    let decoded: EnumeratedValue = rasn::der::decode(&result).unwrap();
    let value = decoded.0;

    // Should be negative
    assert!(value < 0);
}

#[test]
fn test_enumerated_with_negative_discriminants() {
    let metadata = create_test_metadata_negative();

    // Start with TestEnumNegative::Zero (value 0)
    let input = rasn::der::encode(&TestEnumNegative::Zero).unwrap();

    let mut rand = test_rand();
    let result = mutate(
        &input,
        metadata,
        Codec::Der,
        &mut rand,
        EnumeratedSemanticStrategy::Valid,
    )
    .unwrap();

    // Decode as TestEnumNegative to verify it's a valid enum value
    let decoded: TestEnumNegative = rasn::der::decode(&result).unwrap();

    // Should be one of Neg(-1), Zero(0), or Pos(1)
    assert!(
        decoded == TestEnumNegative::Neg
            || decoded == TestEnumNegative::Zero
            || decoded == TestEnumNegative::Pos
    );
}

#[test]
fn test_enumerated_invalid_with_negative_discriminants() {
    let metadata = create_test_metadata_negative();

    // Start with valid enum value
    let input = rasn::der::encode(&TestEnumNegative::Zero).unwrap();

    let mut rand = test_rand();
    let result = mutate(
        &input,
        metadata,
        Codec::Der,
        &mut rand,
        EnumeratedSemanticStrategy::Negative,
    )
    .unwrap();

    // Decode as raw ENUMERATED
    let decoded: EnumeratedValue = rasn::der::decode(&result).unwrap();
    let value = decoded.0;

    // Should be negative (< 0)
    assert!(
        value < 0,
        "Negative strategy should produce value < 0, got {}",
        value
    );
}

#[test]
fn test_enumerated_missing_discriminants() {
    let metadata = Box::leak(Box::new(TypeMetadata {
        name: "TestEnumerated",
        identifier: None,
        tag: None,
        asn_type_name: "ENUMERATED",
        constraints: &[],
        fields: None,
        optionality: rasn::types::FieldOptionality::Required,
        is_recursive: false,
        is_extensible: false,
        is_extension: false,
        enumerated_identifiers: None,
        enumerated_discriminants: None,             // Missing!
        decode_fn: Some(decode_test_enum_positive), // Need some decode_fn
        encode_fn: Some(encode_test_enum_positive),
        clone_fn: None,
        get_field_fn: None,
        set_field_fn: None,
        choice_variant_index_fn: None,
    }));

    let input = rasn::der::encode(&TestEnumPositive::Green).unwrap();

    let mut rand = test_rand();
    let result = mutate(
        &input,
        metadata,
        Codec::Der,
        &mut rand,
        EnumeratedSemanticStrategy::Valid,
    );

    // Should fail with InvalidValue due to missing discriminants
    assert!(matches!(result, Err(MutationError::InvalidValue)));
}

#[test]
fn test_decode_failure_returns_error() {
    let metadata = create_test_metadata_positive();

    let invalid_input = vec![0xFF, 0xFF, 0xFF]; // Invalid encoding

    let mut rand = test_rand();
    let result = mutate(
        &invalid_input,
        metadata,
        Codec::Der,
        &mut rand,
        EnumeratedSemanticStrategy::Valid,
    );

    assert!(matches!(result, Err(MutationError::DecodeError)));
}
