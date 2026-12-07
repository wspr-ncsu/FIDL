use differential_harness::encodings::asn1::representation::integer_padding::{
    add_leading_ones, add_leading_zeros, encode_ber_integer_with_value_bytes, use_longest_encoding,
};
use libafl_bolts::rands::StdRand;
use rasn::types::Integer;
use rasn::Codec;

fn test_rand() -> StdRand {
    StdRand::with_seed(42)
}

#[test]
fn test_add_leading_zeros_positive_integer() {
    // Input: INTEGER 127 encoded in DER
    let value = Integer::from(127);
    let input = rasn::der::encode(&value).unwrap();

    // Should be: 02 01 7F
    assert_eq!(input, vec![0x02, 0x01, 0x7F]);

    // Apply mutation
    let mut rand = test_rand();
    let mutated = add_leading_zeros(&input, Codec::Der, &mut rand).unwrap();

    // Verify structure
    assert_eq!(mutated[0], 0x02); // Tag unchanged

    // Length should be greater than original
    let original_length = input[1];
    let mutated_length = mutated[1];
    assert!(mutated_length > original_length);

    // Should have leading zeros
    assert_eq!(mutated[2], 0x00); // First byte of value should be 0x00

    // Last byte should still be 0x7F
    assert_eq!(mutated[mutated.len() - 1], 0x7F);

    // Decode should yield same value
    let decoded: Integer = rasn::ber::decode(&mutated).unwrap();
    assert_eq!(decoded, Integer::from(127));
}

#[test]
fn test_add_leading_zeros_negative_integer() {
    // Input: INTEGER -128
    let value = Integer::from(-128);
    let input = rasn::der::encode(&value).unwrap();

    // Should be: 02 01 80
    assert_eq!(input, vec![0x02, 0x01, 0x80]);

    // Apply mutation
    let mut rand = test_rand();
    let mutated = add_leading_zeros(&input, Codec::Der, &mut rand).unwrap();

    // Verify structure
    assert_eq!(mutated[0], 0x02);

    // Should have leading 0xFF bytes (for negative)
    assert_eq!(mutated[2], 0xFF);

    // Decode should yield same value
    let decoded: Integer = rasn::ber::decode(&mutated).unwrap();
    assert_eq!(decoded, Integer::from(-128));
}

#[test]
fn test_add_leading_zeros_zero() {
    // Input: INTEGER 0
    let value = Integer::from(0);
    let input = rasn::der::encode(&value).unwrap();

    // Apply mutation
    let mut rand = test_rand();
    let mutated = add_leading_zeros(&input, Codec::Der, &mut rand).unwrap();

    // Should have leading zeros
    assert_eq!(mutated[0], 0x02);

    // Decode should yield same value
    let decoded: Integer = rasn::ber::decode(&mutated).unwrap();
    assert_eq!(decoded, Integer::from(0));
}

#[test]
fn test_add_leading_ones_negative() {
    // Input: INTEGER -1
    let value = Integer::from(-1);
    let input = rasn::der::encode(&value).unwrap();

    // Should be: 02 01 FF
    assert_eq!(input, vec![0x02, 0x01, 0xFF]);

    // Apply mutation
    let mut rand = test_rand();
    let mutated = add_leading_ones(&input, Codec::Der, &mut rand).unwrap();

    // Should have multiple 0xFF bytes
    assert_eq!(mutated[0], 0x02);
    assert_eq!(mutated[2], 0xFF);
    assert_eq!(mutated[mutated.len() - 1], 0xFF);

    // Decode should yield same value
    let decoded: Integer = rasn::ber::decode(&mutated).unwrap();
    assert_eq!(decoded, Integer::from(-1));
}

#[test]
fn test_add_leading_ones_positive_fails() {
    // Input: INTEGER 42 (positive)
    let value = Integer::from(42);
    let input = rasn::der::encode(&value).unwrap();

    // Apply mutation - should fail for positive numbers
    let mut rand = test_rand();
    let result = add_leading_ones(&input, Codec::Der, &mut rand);

    assert!(matches!(
        result,
        Err(differential_harness::encodings::asn1::MutationError::InvalidValue)
    ));
}

#[test]
fn test_longest_encoding() {
    // Input: INTEGER 255
    let value = Integer::from(255);
    let input = rasn::der::encode(&value).unwrap();

    // Apply mutation
    let mut rand = test_rand();
    let mutated = use_longest_encoding(&input, Codec::Der, &mut rand).unwrap();

    // Verify tag
    assert_eq!(mutated[0], 0x02);

    // Verify long-form length encoding (> 127 bytes)
    // Should be: 02 81 XX ... (long form)
    assert_eq!(mutated[1] & 0x80, 0x80); // Long form indicator

    // Decode should yield same value
    let decoded: Integer = rasn::ber::decode(&mutated).unwrap();
    assert_eq!(decoded, Integer::from(255));
}

#[test]
fn test_manual_encoding_small_value() {
    let value_bytes = vec![0x7F];
    let encoded = encode_ber_integer_with_value_bytes(&value_bytes).unwrap();

    // Expected: 02 01 7F
    assert_eq!(encoded, vec![0x02, 0x01, 0x7F]);
}

#[test]
fn test_manual_encoding_padded_value() {
    let value_bytes = vec![0x00, 0x7F]; // Padded
    let encoded = encode_ber_integer_with_value_bytes(&value_bytes).unwrap();

    // Expected: 02 02 00 7F
    assert_eq!(encoded, vec![0x02, 0x02, 0x00, 0x7F]);
}

#[test]
fn test_manual_encoding_large_value() {
    // 200 bytes (requires long-form length)
    let value_bytes = vec![0x01; 200];
    let encoded = encode_ber_integer_with_value_bytes(&value_bytes).unwrap();

    // Expected: 02 81 C8 [200 bytes of 0x01]
    assert_eq!(encoded[0], 0x02); // Tag
    assert_eq!(encoded[1], 0x81); // Long form, 1 octet
    assert_eq!(encoded[2], 0xC8); // 200 in hex
    assert_eq!(encoded.len(), 3 + 200); // Tag + length + value

    // Verify all value bytes
    assert!(encoded[3..].iter().all(|&b| b == 0x01));
}

#[test]
fn test_unsupported_codec_uper() {
    let value = Integer::from(127);
    let input = rasn::uper::encode(&value).unwrap();

    let mut rand = test_rand();
    let result = add_leading_zeros(&input, Codec::Uper, &mut rand);

    assert!(matches!(
        result,
        Err(differential_harness::encodings::asn1::MutationError::UnsupportedCodec)
    ));
}

#[test]
fn test_differential_value_preservation() {
    // This test verifies the key property for differential fuzzing:
    // The decoded value must be identical, even if encodings differ

    let original_value = Integer::from(12345);
    let input = rasn::der::encode(&original_value).unwrap();

    let mut rand = test_rand();
    let mutated = add_leading_zeros(&input, Codec::Der, &mut rand).unwrap();

    // Encodings should differ
    assert_ne!(input, mutated);

    // But decoded values should be identical
    let decoded_original: Integer = rasn::der::decode(&input).unwrap();
    let decoded_mutated: Integer = rasn::ber::decode(&mutated).unwrap();

    assert_eq!(decoded_original, decoded_mutated);
    assert_eq!(decoded_mutated, original_value);
}
