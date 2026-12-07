use differential_harness::encodings::asn1::semantic::string_bits::mutate_octet_string;
use differential_harness::encodings::asn1::{MutationError, StringBitsSemanticStrategy};
use libafl_bolts::rands::StdRand;
use rasn::prelude::OctetString;
use rasn::prelude::Tag;
use rasn::prelude::TypeMetadata;
use rasn::Codec;

fn test_rand() -> StdRand {
    StdRand::with_seed(42)
}

// Tests for OCTET STRING mutations using StringBitsSemanticStrategy
// These test bit-level mutations on byte-aligned OCTET STRING data

fn create_test_metadata() -> &'static TypeMetadata {
    Box::leak(Box::new(TypeMetadata {
        name: "TestOctetString",
        identifier: None,
        tag: Some(Tag::OCTET_STRING),
        asn_type_name: "OCTET STRING",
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
fn test_octet_string_length_off_by_one() {
    let input = rasn::der::encode(&OctetString::from(vec![0x41; 10])).unwrap();

    let mut rand = test_rand();
    let result = mutate_octet_string(
        &input,
        create_test_metadata(),
        Codec::Der,
        &mut rand,
        StringBitsSemanticStrategy::LengthOffByOne,
    )
    .unwrap();

    let decoded: OctetString = rasn::der::decode(&result).unwrap();
    // Length should be off by one bit (80 bits ±1 = 79 or 81 bits)
    // 79 bits = 10 bytes (rounded up), 81 bits = 11 bytes (rounded up)
    assert!(
        decoded.len() == 10 || decoded.len() == 11,
        "Expected 10 or 11 bytes, got {}",
        decoded.len()
    );
}

#[test]
fn test_octet_string_partial_byte_7bits() {
    let input = rasn::der::encode(&OctetString::from(vec![0xAB, 0xCD])).unwrap();

    let mut rand = test_rand();
    let result = mutate_octet_string(
        &input,
        create_test_metadata(),
        Codec::Der,
        &mut rand,
        StringBitsSemanticStrategy::PartialByte7Bits,
    )
    .unwrap();

    let decoded: OctetString = rasn::der::decode(&result).unwrap();
    // Should truncate to 7 bits, which means 1 byte (rounded up)
    assert_eq!(decoded.len(), 1);
}

#[test]
fn test_octet_string_partial_byte_1bit() {
    let input = rasn::der::encode(&OctetString::from(vec![0xFF, 0xFF])).unwrap();

    let mut rand = test_rand();
    let result = mutate_octet_string(
        &input,
        create_test_metadata(),
        Codec::Der,
        &mut rand,
        StringBitsSemanticStrategy::PartialByte1Bit,
    )
    .unwrap();

    let decoded: OctetString = rasn::der::decode(&result).unwrap();
    // Should truncate to 1 bit, which means 1 byte (rounded up)
    assert_eq!(decoded.len(), 1);
}

#[test]
fn test_octet_string_bit_shift_left() {
    let input = rasn::der::encode(&OctetString::from(vec![0b10101010, 0b11001100])).unwrap();

    let mut rand = test_rand();
    let result = mutate_octet_string(
        &input,
        create_test_metadata(),
        Codec::Der,
        &mut rand,
        StringBitsSemanticStrategy::BitShiftLeft,
    )
    .unwrap();

    let decoded: OctetString = rasn::der::decode(&result).unwrap();
    // Length should remain the same
    assert_eq!(decoded.len(), 2);
    // Bits should be shifted (values will differ)
    assert_ne!(decoded.as_ref(), &[0b10101010, 0b11001100]);
}

#[test]
fn test_octet_string_bit_shift_right() {
    let input = rasn::der::encode(&OctetString::from(vec![0b10101010, 0b11001100])).unwrap();

    let mut rand = test_rand();
    let result = mutate_octet_string(
        &input,
        create_test_metadata(),
        Codec::Der,
        &mut rand,
        StringBitsSemanticStrategy::BitShiftRight,
    )
    .unwrap();

    let decoded: OctetString = rasn::der::decode(&result).unwrap();
    // Length should remain the same
    assert_eq!(decoded.len(), 2);
    // Bits should be shifted
    assert_ne!(decoded.as_ref(), &[0b10101010, 0b11001100]);
}

#[test]
fn test_octet_string_bit_rotate() {
    let input = rasn::der::encode(&OctetString::from(vec![0x12, 0x34, 0x56])).unwrap();

    let mut rand = test_rand();
    let result = mutate_octet_string(
        &input,
        create_test_metadata(),
        Codec::Der,
        &mut rand,
        StringBitsSemanticStrategy::BitRotate,
    )
    .unwrap();

    let decoded: OctetString = rasn::der::decode(&result).unwrap();
    // Length should remain the same
    assert_eq!(decoded.len(), 3);
    // Bits should be rotated (values will differ)
    assert_ne!(decoded.as_ref(), &[0x12, 0x34, 0x56]);
}

#[test]
fn test_octet_string_flip_boundary_bits() {
    let input = rasn::der::encode(&OctetString::from(vec![0xFF; 4])).unwrap();

    let mut rand = test_rand();
    let result = mutate_octet_string(
        &input,
        create_test_metadata(),
        Codec::Der,
        &mut rand,
        StringBitsSemanticStrategy::FlipBoundaryBits,
    )
    .unwrap();

    let decoded: OctetString = rasn::der::decode(&result).unwrap();
    // Length should remain the same
    assert_eq!(decoded.len(), 4);
    // At least one bit should be flipped at a byte boundary
    assert_ne!(decoded.as_ref(), &[0xFF, 0xFF, 0xFF, 0xFF]);
}

#[test]
fn test_octet_string_byte_boundary_7to9() {
    let input = rasn::der::encode(&OctetString::from(vec![0xAA; 2])).unwrap();

    let mut rand = test_rand();
    let result = mutate_octet_string(
        &input,
        create_test_metadata(),
        Codec::Der,
        &mut rand,
        StringBitsSemanticStrategy::ByteBoundary7to9,
    )
    .unwrap();

    let decoded: OctetString = rasn::der::decode(&result).unwrap();
    // Should be truncated to 7, 8, or 9 bits = 1 or 2 bytes
    assert!(decoded.len() >= 1 && decoded.len() <= 2);
}

#[test]
fn test_octet_string_padding_all_zeros() {
    let input = rasn::der::encode(&OctetString::from(vec![0xFF, 0xFF])).unwrap();

    let mut rand = test_rand();
    let result = mutate_octet_string(
        &input,
        create_test_metadata(),
        Codec::Der,
        &mut rand,
        StringBitsSemanticStrategy::PaddingAllZeros,
    )
    .unwrap();

    // Should succeed (creates partial byte then pads with zeros)
    let decoded: OctetString = rasn::der::decode(&result).unwrap();
    assert!(decoded.len() >= 1);
}

#[test]
fn test_octet_string_uper_codec() {
    let input = rasn::uper::encode(&OctetString::from(vec![0xDE, 0xAD, 0xBE, 0xEF])).unwrap();

    let mut rand = test_rand();
    let result = mutate_octet_string(
        &input,
        create_test_metadata(),
        Codec::Uper,
        &mut rand,
        StringBitsSemanticStrategy::BitRotate,
    )
    .unwrap();

    // Should be decodable with UPER
    let decoded: OctetString = rasn::uper::decode(&result).unwrap();
    assert_eq!(decoded.len(), 4);
}

#[test]
fn test_decode_failure_returns_error() {
    let invalid_input = vec![0xFF, 0xFF, 0xFF]; // Invalid encoding

    let mut rand = test_rand();
    let result = mutate_octet_string(
        &invalid_input,
        create_test_metadata(),
        Codec::Der,
        &mut rand,
        StringBitsSemanticStrategy::LengthOffByOne,
    );

    assert!(matches!(result, Err(MutationError::DecodeError)));
}
