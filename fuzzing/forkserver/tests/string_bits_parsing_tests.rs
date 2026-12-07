use differential_harness::encodings::asn1::semantic::string_bits::{
    mutate_bit_string, mutate_octet_string,
};
use differential_harness::encodings::asn1::StringBitsSemanticStrategy;
use libafl_bolts::rands::StdRand;
use rasn::types::{BitString, OctetString, Tag, TypeMetadata};
use rasn::Codec;

fn create_test_metadata_bit_string() -> &'static TypeMetadata {
    Box::leak(Box::new(TypeMetadata {
        name: "TestBitString",
        identifier: None,
        tag: Some(Tag::BIT_STRING),
        asn_type_name: "BIT STRING",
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

fn create_test_metadata_octet_string() -> &'static TypeMetadata {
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

/// Helper to create a BER/DER encoded BIT STRING
fn encode_bit_string_ber(bits: &[bool]) -> Vec<u8> {
    let bit_string = BitString::from_iter(bits.iter().copied());
    rasn::der::encode(&bit_string).unwrap()
}

/// Helper to create a BER/DER encoded OCTET STRING
fn encode_octet_string_ber(bytes: &[u8]) -> Vec<u8> {
    let octet_string = OctetString::from(bytes);
    rasn::der::encode(&octet_string).unwrap()
}

/// Helper to decode a BER/DER BIT STRING
fn decode_bit_string_ber(encoded: &[u8]) -> BitString {
    rasn::der::decode(encoded).unwrap()
}

/// Helper to decode a BER/DER OCTET STRING
fn decode_octet_string_ber(encoded: &[u8]) -> OctetString {
    rasn::der::decode(encoded).unwrap()
}

#[test]
fn test_bit_string_parsing_ber_byte_aligned() {
    // Create a BIT STRING with exactly 8 bits (byte-aligned)
    let bits = vec![true, false, true, false, true, false, true, false]; // 0xAA
    let encoded = encode_bit_string_ber(&bits);

    println!("Encoded BIT STRING (8 bits): {:02x?}", encoded);

    // Verify the encoding structure
    // Expected: 03 02 00 AA
    // Tag=03 (BIT STRING), Length=02, UnusedBits=00, Content=AA
    assert_eq!(encoded[0], 0x03, "Tag should be 0x03 for BIT STRING");
    assert_eq!(
        encoded[1], 0x02,
        "Length should be 2 (1 byte unused + 1 byte content)"
    );
    assert_eq!(encoded[2], 0x00, "Unused bits should be 0 for byte-aligned");
    assert_eq!(encoded[3], 0xAA, "Content should be 0xAA");

    // Try to mutate it - this will test parsing
    let mut rand = StdRand::with_seed(42);
    let metadata = create_test_metadata_bit_string();
    let result = mutate_bit_string(
        &encoded,
        metadata,
        Codec::Der,
        &mut rand,
        StringBitsSemanticStrategy::LengthOffByOne,
    );

    assert!(
        result.is_ok(),
        "Mutation should succeed for valid BIT STRING"
    );
}

#[test]
fn test_bit_string_parsing_ber_non_byte_aligned() {
    // Create a BIT STRING with 5 bits (non-byte-aligned)
    let bits = vec![true, false, true, false, true]; // 5 bits
    let encoded = encode_bit_string_ber(&bits);

    println!("Encoded BIT STRING (5 bits): {:02x?}", encoded);

    // Expected: 03 02 03 A8
    // Tag=03, Length=02, UnusedBits=03 (8-5=3), Content=A8 (10101000 with 3 unused bits)
    assert_eq!(encoded[0], 0x03, "Tag should be 0x03 for BIT STRING");
    assert_eq!(encoded[1], 0x02, "Length should be 2");
    assert_eq!(encoded[2], 0x03, "Unused bits should be 3 for 5-bit string");

    // Try to mutate it
    let mut rand = StdRand::with_seed(42);
    let metadata = create_test_metadata_bit_string();
    let result = mutate_bit_string(
        &encoded,
        metadata,
        Codec::Der,
        &mut rand,
        StringBitsSemanticStrategy::PartialByte7Bits,
    );

    assert!(
        result.is_ok(),
        "Mutation should succeed for non-byte-aligned BIT STRING"
    );
}

#[test]
fn test_bit_string_parsing_ber_single_bit() {
    // Create a BIT STRING with 1 bit
    let bits = vec![true]; // 1 bit
    let encoded = encode_bit_string_ber(&bits);

    println!("Encoded BIT STRING (1 bit): {:02x?}", encoded);

    // Expected: 03 02 07 80
    // Tag=03, Length=02, UnusedBits=07 (8-1=7), Content=80 (10000000 with 7 unused bits)
    assert_eq!(encoded[0], 0x03, "Tag should be 0x03 for BIT STRING");
    assert_eq!(encoded[1], 0x02, "Length should be 2");
    assert_eq!(encoded[2], 0x07, "Unused bits should be 7 for 1-bit string");

    let mut rand = StdRand::with_seed(42);
    let metadata = create_test_metadata_bit_string();
    let result = mutate_bit_string(
        &encoded,
        metadata,
        Codec::Der,
        &mut rand,
        StringBitsSemanticStrategy::PartialByte1Bit,
    );

    assert!(
        result.is_ok(),
        "Mutation should succeed for 1-bit BIT STRING"
    );
}

#[test]
fn test_bit_string_parsing_ber_multi_byte() {
    // Create a BIT STRING with 17 bits (spans 3 bytes)
    let bits: Vec<bool> = (0..17).map(|i| i % 2 == 0).collect();
    let encoded = encode_bit_string_ber(&bits);

    println!("Encoded BIT STRING (17 bits): {:02x?}", encoded);

    // Expected: 03 04 07 [3 bytes of content]
    // Tag=03, Length=04, UnusedBits=07 (24-17=7), Content=[3 bytes]
    assert_eq!(encoded[0], 0x03, "Tag should be 0x03 for BIT STRING");
    assert_eq!(
        encoded[1], 0x04,
        "Length should be 4 (1 unused + 3 content)"
    );
    assert_eq!(
        encoded[2], 0x07,
        "Unused bits should be 7 for 17-bit string"
    );

    let mut rand = StdRand::with_seed(42);
    let metadata = create_test_metadata_bit_string();
    let result = mutate_bit_string(
        &encoded,
        metadata,
        Codec::Der,
        &mut rand,
        StringBitsSemanticStrategy::ByteBoundary15to17,
    );

    assert!(
        result.is_ok(),
        "Mutation should succeed for multi-byte BIT STRING"
    );
}

#[test]
fn test_octet_string_parsing_ber_single_byte() {
    // Create an OCTET STRING with 1 byte
    let bytes = vec![0xAB];
    let encoded = encode_octet_string_ber(&bytes);

    println!("Encoded OCTET STRING (1 byte): {:02x?}", encoded);

    // Expected: 04 01 AB
    // Tag=04 (OCTET STRING), Length=01, Content=AB
    assert_eq!(encoded[0], 0x04, "Tag should be 0x04 for OCTET STRING");
    assert_eq!(encoded[1], 0x01, "Length should be 1");
    assert_eq!(encoded[2], 0xAB, "Content should be 0xAB");

    let mut rand = StdRand::with_seed(42);
    let metadata = create_test_metadata_octet_string();
    let result = mutate_octet_string(
        &encoded,
        metadata,
        Codec::Der,
        &mut rand,
        StringBitsSemanticStrategy::LengthOffByOne,
    );

    assert!(result.is_ok(), "Mutation should succeed for OCTET STRING");
}

#[test]
fn test_octet_string_parsing_ber_multi_byte() {
    // Create an OCTET STRING with multiple bytes
    let bytes = vec![0x01, 0x02, 0x03, 0x04, 0x05];
    let encoded = encode_octet_string_ber(&bytes);

    println!("Encoded OCTET STRING (5 bytes): {:02x?}", encoded);

    // Expected: 04 05 01 02 03 04 05
    // Tag=04, Length=05, Content=[5 bytes]
    assert_eq!(encoded[0], 0x04, "Tag should be 0x04 for OCTET STRING");
    assert_eq!(encoded[1], 0x05, "Length should be 5");
    assert_eq!(&encoded[2..7], &[0x01, 0x02, 0x03, 0x04, 0x05]);

    let mut rand = StdRand::with_seed(42);
    let metadata = create_test_metadata_octet_string();
    let result = mutate_octet_string(
        &encoded,
        metadata,
        Codec::Der,
        &mut rand,
        StringBitsSemanticStrategy::ByteBoundary7to9,
    );

    assert!(
        result.is_ok(),
        "Mutation should succeed for multi-byte OCTET STRING"
    );
}

#[test]
fn test_octet_string_parsing_ber_empty() {
    // Create an empty OCTET STRING
    let bytes = vec![];
    let encoded = encode_octet_string_ber(&bytes);

    println!("Encoded OCTET STRING (empty): {:02x?}", encoded);

    // Expected: 04 00
    // Tag=04, Length=00
    assert_eq!(encoded[0], 0x04, "Tag should be 0x04 for OCTET STRING");
    assert_eq!(encoded[1], 0x00, "Length should be 0 for empty");

    let mut rand = StdRand::with_seed(42);
    let metadata = create_test_metadata_octet_string();
    let result = mutate_octet_string(
        &encoded,
        metadata,
        Codec::Der,
        &mut rand,
        StringBitsSemanticStrategy::PartialByte7Bits,
    );

    // This might fail or succeed depending on the mutation strategy
    println!("Empty OCTET STRING mutation result: {:?}", result);
}

#[test]
fn test_bit_string_roundtrip_ber() {
    // Test that we can parse and re-encode a BIT STRING correctly
    let bits = vec![true, false, true, true, false, false, true, false, true]; // 9 bits
    let original_encoded = encode_bit_string_ber(&bits);

    println!("Original BIT STRING encoding: {:02x?}", original_encoded);

    // Decode it
    let decoded = decode_bit_string_ber(&original_encoded);
    let decoded_bits: Vec<bool> = decoded.iter().map(|b| *b).collect();

    println!("Decoded bits: {:?}", decoded_bits);
    assert_eq!(decoded_bits, bits, "Decoded bits should match original");

    // Re-encode it
    let re_encoded = rasn::der::encode(&decoded).unwrap();
    println!("Re-encoded BIT STRING: {:02x?}", re_encoded);

    assert_eq!(
        original_encoded, re_encoded,
        "Re-encoding should match original"
    );
}

#[test]
fn test_octet_string_roundtrip_ber() {
    // Test that we can parse and re-encode an OCTET STRING correctly
    let bytes = vec![0xDE, 0xAD, 0xBE, 0xEF];
    let original_encoded = encode_octet_string_ber(&bytes);

    println!("Original OCTET STRING encoding: {:02x?}", original_encoded);

    // Decode it
    let decoded = decode_octet_string_ber(&original_encoded);

    println!("Decoded bytes: {:02x?}", decoded.as_ref());
    assert_eq!(
        decoded.as_ref(),
        &bytes,
        "Decoded bytes should match original"
    );

    // Re-encode it
    let re_encoded = rasn::der::encode(&decoded).unwrap();
    println!("Re-encoded OCTET STRING: {:02x?}", re_encoded);

    assert_eq!(
        original_encoded, re_encoded,
        "Re-encoding should match original"
    );
}

#[test]
fn test_bit_string_mutation_preserves_structure() {
    // Test that mutation preserves the BIT STRING structure
    let bits = vec![true, false, true, false, true, false, true, false];
    let encoded = encode_bit_string_ber(&bits);

    let mut rand = StdRand::with_seed(42);
    let metadata = create_test_metadata_bit_string();
    let mutated = mutate_bit_string(
        &encoded,
        metadata,
        Codec::Der,
        &mut rand,
        StringBitsSemanticStrategy::BitShiftLeft,
    )
    .unwrap();

    println!("Original: {:02x?}", encoded);
    println!("Mutated:  {:02x?}", mutated);

    // Verify it's still a valid BIT STRING
    assert_eq!(mutated[0], 0x03, "Tag should still be 0x03");

    // Try to decode it
    let result = decode_bit_string_ber(&mutated);
    println!("Decoded mutated BIT STRING has {} bits", result.len());
}

#[test]
fn test_octet_string_mutation_preserves_structure() {
    // Test that mutation preserves the OCTET STRING structure
    let bytes = vec![0x11, 0x22, 0x33, 0x44];
    let encoded = encode_octet_string_ber(&bytes);

    let mut rand = StdRand::with_seed(42);
    let metadata = create_test_metadata_octet_string();
    let mutated = mutate_octet_string(
        &encoded,
        metadata,
        Codec::Der,
        &mut rand,
        StringBitsSemanticStrategy::BitRotate,
    )
    .unwrap();

    println!("Original: {:02x?}", encoded);
    println!("Mutated:  {:02x?}", mutated);

    // Verify it's still a valid OCTET STRING
    assert_eq!(mutated[0], 0x04, "Tag should still be 0x04");

    // Try to decode it
    let result = decode_octet_string_ber(&mutated);
    println!("Decoded mutated OCTET STRING has {} bytes", result.len());
}

#[test]
fn test_bit_string_vs_octet_string_parsing_difference() {
    // This test demonstrates the key difference between BIT STRING and OCTET STRING parsing

    // Create identical raw content bytes
    let content = vec![0xAB, 0xCD];

    // Encode as BIT STRING (16 bits, byte-aligned)
    let bits: Vec<bool> = content
        .iter()
        .flat_map(|byte| (0..8).rev().map(move |i| (byte >> i) & 1 == 1))
        .collect();
    let bit_string_encoded = encode_bit_string_ber(&bits);

    // Encode as OCTET STRING (2 bytes)
    let octet_string_encoded = encode_octet_string_ber(&content);

    println!("BIT STRING encoding:   {:02x?}", bit_string_encoded);
    println!("OCTET STRING encoding: {:02x?}", octet_string_encoded);

    // BIT STRING: 03 03 00 AB CD (tag, length=3, unused=0, content)
    // OCTET STRING: 04 02 AB CD (tag, length=2, content)

    assert_eq!(bit_string_encoded[0], 0x03, "BIT STRING tag");
    assert_eq!(octet_string_encoded[0], 0x04, "OCTET STRING tag");

    // The key difference: BIT STRING has an extra "unused bits" byte
    assert_eq!(
        bit_string_encoded.len(),
        5,
        "BIT STRING is longer due to unused bits field"
    );
    assert_eq!(
        octet_string_encoded.len(),
        4,
        "OCTET STRING has no unused bits field"
    );
}
