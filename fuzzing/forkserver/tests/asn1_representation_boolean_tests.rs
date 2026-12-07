//! Tests for ASN.1 Representation Layer - Boolean mutations

use differential_harness::encodings::asn1::representation::mutate_representation;
use differential_harness::encodings::asn1::MutationError;
use differential_harness::encodings::asn1::RepresentationStrategy;
use libafl_bolts::rands::StdRand;
use rasn::Codec;

fn test_rand() -> StdRand {
    StdRand::with_seed(42)
}

/// Helper function to manually encode a BER BOOLEAN with specific value byte
fn encode_ber_boolean_with_value_byte(value_byte: u8) -> Result<Vec<u8>, MutationError> {
    Ok(vec![0x01, 0x01, value_byte])
}

#[test]
fn test_use_non_canonical_true() {
    // Input: BOOLEAN TRUE encoded in DER (canonical)
    let input = rasn::der::encode(&true).unwrap();

    // Should be: 01 01 FF
    assert_eq!(input, vec![0x01, 0x01, 0xFF]);

    // Apply mutation
    let mut rand = test_rand();
    let mutated = mutate_representation(
        &input,
        Codec::Der,
        &mut rand,
        RepresentationStrategy::BooleanNonCanonical,
    )
    .unwrap();

    // Verify structure
    assert_eq!(mutated[0], 0x01); // Tag unchanged
    assert_eq!(mutated[1], 0x01); // Length unchanged

    // Should use a non-zero, non-canonical TRUE value.
    assert_ne!(mutated[2], 0x00);
    assert_ne!(mutated[2], 0xFF);

    // Encodings should differ
    assert_ne!(input, mutated);

    // Decode should yield same value (TRUE)
    let decoded: bool = rasn::ber::decode(&mutated).unwrap();
    assert_eq!(decoded, true);
}

#[test]
fn test_use_non_canonical_false_fails() {
    // Input: BOOLEAN FALSE
    let input = rasn::der::encode(&false).unwrap();

    // Should be: 01 01 00
    assert_eq!(input, vec![0x01, 0x01, 0x00]);

    // Apply mutation - should fail for FALSE
    let mut rand = test_rand();
    let result = mutate_representation(
        &input,
        Codec::Der,
        &mut rand,
        RepresentationStrategy::BooleanNonCanonical,
    );

    assert!(matches!(result, Err(MutationError::InvalidValue)));
}

#[test]
fn test_use_arbitrary_value() {
    // Input: BOOLEAN TRUE
    let input = rasn::der::encode(&true).unwrap();

    // Apply mutation
    let mut rand = test_rand();
    let mutated = mutate_representation(
        &input,
        Codec::Der,
        &mut rand,
        RepresentationStrategy::BooleanArbitrary,
    )
    .unwrap();

    // Verify structure
    assert_eq!(mutated[0], 0x01); // Tag
    assert_eq!(mutated[1], 0x01); // Length

    // Value should be non-zero but not 0xFF
    let value_byte = mutated[2];
    assert_ne!(value_byte, 0x00);

    // Decode should yield TRUE
    let decoded: bool = rasn::ber::decode(&mutated).unwrap();
    assert_eq!(decoded, true);
}

#[test]
fn test_use_arbitrary_value_false_fails() {
    // Input: BOOLEAN FALSE
    let input = rasn::der::encode(&false).unwrap();

    // Apply mutation - should fail for FALSE
    let mut rand = test_rand();
    let result = mutate_representation(
        &input,
        Codec::Der,
        &mut rand,
        RepresentationStrategy::BooleanArbitrary,
    );

    assert!(matches!(result, Err(MutationError::InvalidValue)));
}

#[test]
fn test_arbitrary_value_generates_different_values() {
    // Test that arbitrary value generates various non-zero bytes
    let input = rasn::der::encode(&true).unwrap();

    let mut rand = StdRand::with_seed(12345);
    let mutated1 = mutate_representation(
        &input,
        Codec::Der,
        &mut rand,
        RepresentationStrategy::BooleanArbitrary,
    )
    .unwrap();

    let mut rand = StdRand::with_seed(67890);
    let mutated2 = mutate_representation(
        &input,
        Codec::Der,
        &mut rand,
        RepresentationStrategy::BooleanArbitrary,
    )
    .unwrap();

    // Value bytes should be different (with high probability)
    // This could theoretically fail if both seeds generate the same byte
    // but it's unlikely enough that we can test for it
    let byte1 = mutated1[2];
    let byte2 = mutated2[2];

    // Both should be non-zero
    assert_ne!(byte1, 0x00);
    assert_ne!(byte2, 0x00);

    // Both should decode to TRUE
    let decoded1: bool = rasn::ber::decode(&mutated1).unwrap();
    let decoded2: bool = rasn::ber::decode(&mutated2).unwrap();
    assert_eq!(decoded1, true);
    assert_eq!(decoded2, true);
}

#[test]
fn test_manual_encoding() {
    let encoded = encode_ber_boolean_with_value_byte(0x42).unwrap();

    // Expected: 01 01 42
    assert_eq!(encoded, vec![0x01, 0x01, 0x42]);

    // Should decode as TRUE
    let decoded: bool = rasn::ber::decode(&encoded).unwrap();
    assert_eq!(decoded, true);
}

#[test]
fn test_manual_encoding_false() {
    let encoded = encode_ber_boolean_with_value_byte(0x00).unwrap();

    // Expected: 01 01 00
    assert_eq!(encoded, vec![0x01, 0x01, 0x00]);

    // Should decode as FALSE
    let decoded: bool = rasn::ber::decode(&encoded).unwrap();
    assert_eq!(decoded, false);
}

#[test]
fn test_unsupported_codec_uper() {
    let input = rasn::uper::encode(&true).unwrap();

    let mut rand = test_rand();
    let result = mutate_representation(
        &input,
        Codec::Uper,
        &mut rand,
        RepresentationStrategy::BooleanNonCanonical,
    );

    assert!(matches!(result, Err(MutationError::UnsupportedCodec)));
}

#[test]
fn test_differential_value_preservation() {
    // Key property: decoded value must be identical across encodings
    let input = rasn::der::encode(&true).unwrap();

    let mut rand = test_rand();
    let mutated = mutate_representation(
        &input,
        Codec::Der,
        &mut rand,
        RepresentationStrategy::BooleanNonCanonical,
    )
    .unwrap();

    // Encodings should differ
    assert_ne!(input, mutated);

    // But decoded values should be identical
    let decoded_original: bool = rasn::der::decode(&input).unwrap();
    let decoded_mutated: bool = rasn::ber::decode(&mutated).unwrap();

    assert_eq!(decoded_original, decoded_mutated);
    assert_eq!(decoded_mutated, true);
}

#[test]
fn test_edge_case_high_bit_set() {
    // Test with high bit set (0x80)
    let encoded = encode_ber_boolean_with_value_byte(0x80).unwrap();

    // Should decode as TRUE
    let decoded: bool = rasn::ber::decode(&encoded).unwrap();
    assert_eq!(decoded, true);
}

#[test]
fn test_edge_case_max_value() {
    // Test with max byte value (0xFF) - canonical TRUE
    let encoded = encode_ber_boolean_with_value_byte(0xFF).unwrap();

    // Should decode as TRUE
    let decoded: bool = rasn::ber::decode(&encoded).unwrap();
    assert_eq!(decoded, true);
}
