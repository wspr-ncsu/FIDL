use differential_harness::encodings::asn1::semantic::enumerated::EnumeratedValue;
use differential_harness::encodings::asn1::semantic::mutate_semantic;
use differential_harness::encodings::asn1::{
    EnumeratedSemanticStrategy, IntegerSemanticStrategy, SemanticStrategy,
};
use libafl_bolts::rands::StdRand;
use rasn::types::{Integer, Tag, TypeMetadata};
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

fn create_integer_metadata(min: i128, max: i128) -> &'static TypeMetadata {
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

#[test]
fn test_semantic_integer_dispatch() {
    let metadata = create_integer_metadata(10, 100);
    let input = rasn::der::encode(&Integer::from(50)).unwrap();

    let mut rand = test_rand();
    let result = mutate_semantic(
        &input,
        metadata,
        Codec::Der,
        &mut rand,
        SemanticStrategy::Integer(IntegerSemanticStrategy::Increment),
    )
    .unwrap();

    let decoded: Integer = rasn::der::decode(&result).unwrap();
    let value: i128 = decoded.try_into().unwrap();

    assert_eq!(value, 51);
}

#[derive(AsnType, Debug, Clone, Copy, Decode, Encode, PartialEq, Eq, Hash)]
#[rasn(enumerated)]
pub enum TestEnumForDispatch {
    Red = 0,
    Green = 1,
    Blue = 2,
}

const TEST_ENUM_FOR_DISPATCH_DISCRIMINANTS: &[isize] = &[0, 1, 2];

fn decode_test_enum_for_dispatch(
    bytes: &[u8],
    codec: Codec,
) -> Result<Box<dyn core::any::Any>, rasn::error::DecodeError> {
    decode_enumerated_helper::<TestEnumForDispatch>(bytes, codec)
}

fn encode_test_enum_for_dispatch(
    any: &dyn core::any::Any,
    codec: Codec,
) -> Result<Vec<u8>, rasn::error::EncodeError> {
    encode_enumerated_helper::<TestEnumForDispatch>(any, codec, "TestEnumForDispatch")
}

#[test]
fn test_semantic_enumerated_dispatch() {
    let metadata = Box::leak(Box::new(TypeMetadata {
        name: "TestEnumForDispatch",
        identifier: Some("TestEnumForDispatch"),
        tag: None,
        asn_type_name: "ENUMERATED",
        constraints: &[],
        fields: None,
        optionality: rasn::types::FieldOptionality::Required,
        is_recursive: false,
        is_extensible: false,
        is_extension: false,
        enumerated_identifiers: Some(&["Red", "Green", "Blue"]),
        enumerated_discriminants: Some(TEST_ENUM_FOR_DISPATCH_DISCRIMINANTS),
        decode_fn: Some(decode_test_enum_for_dispatch),
        encode_fn: Some(encode_test_enum_for_dispatch),
        clone_fn: None,
        get_field_fn: None,
        set_field_fn: None,
        choice_variant_index_fn: None,
    }));

    let input = rasn::der::encode(&TestEnumForDispatch::Green).unwrap();

    let mut rand = test_rand();
    let result = mutate_semantic(
        &input,
        metadata,
        Codec::Der,
        &mut rand,
        SemanticStrategy::Enumerated(EnumeratedSemanticStrategy::Valid),
    )
    .unwrap();

    // Decode as raw ENUMERATED (not as Integer, since it's encoded with tag 10)
    let decoded: EnumeratedValue = rasn::der::decode(&result).unwrap();
    let value = decoded.0;

    // Should apply Valid strategy: one of [0, 1, 2]
    assert!(value >= 0 && value <= 2);
}

#[test]
fn test_semantic_multiple_strategies_same_input() {
    let metadata = create_integer_metadata(10, 100);
    let input = rasn::der::encode(&Integer::from(50)).unwrap();

    // Test multiple strategies on the same input
    let strategies = vec![
        IntegerSemanticStrategy::Increment,
        IntegerSemanticStrategy::Decrement,
        IntegerSemanticStrategy::Double,
        IntegerSemanticStrategy::Halve,
    ];

    let expected_values = vec![51, 49, 100, 25];

    for (strategy, expected) in strategies.iter().zip(expected_values.iter()) {
        let mut rand = test_rand();
        let result = mutate_semantic(
            &input,
            metadata,
            Codec::Der,
            &mut rand,
            SemanticStrategy::Integer(*strategy),
        )
        .unwrap();

        let decoded: Integer = rasn::der::decode(&result).unwrap();
        let value: i128 = decoded.try_into().unwrap();

        assert_eq!(value, *expected, "Strategy {:?} failed", strategy);
    }
}
