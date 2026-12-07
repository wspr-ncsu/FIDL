use differential_harness::encodings::asn1::semantic::string_bits::{
    mutate_bit_string, mutate_octet_string,
};
use differential_harness::encodings::asn1::StringBitsSemanticStrategy;
use libafl_bolts::rands::StdRand;
use rasn::prelude::Tag;
use rasn::prelude::TypeMetadata;
use rasn::types::{BitString, OctetString};
use rasn::Codec;

fn create_test_metadata() -> &'static TypeMetadata {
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

#[test]
fn test_bit_string_parsing_with_rasn() {
    // Create a BIT STRING with 8 bits using rasn
    let bits = vec![true, false, true, false, true, false, true, false];
    let bit_string = BitString::from_iter(bits.iter().copied());
    let encoded = rasn::der::encode(&bit_string).unwrap();

    println!("Encoded BIT STRING: {:02x?}", encoded);

    // Mutate it using our refactored code
    let mut rand = StdRand::with_seed(42);
    let result = mutate_bit_string(
        &encoded,
        create_test_metadata(),
        Codec::Der,
        &mut rand,
        StringBitsSemanticStrategy::LengthOffByOne,
    );

    assert!(result.is_ok(), "Mutation should succeed");

    // Verify we can decode the result
    let mutated = result.unwrap();
    let decoded: Result<BitString, _> = rasn::der::decode(&mutated);
    assert!(decoded.is_ok(), "Mutated BIT STRING should be decodable");

    println!(
        "Original bits: {}, Mutated bits: {}",
        bits.len(),
        decoded.unwrap().len()
    );
}

#[test]
fn test_octet_string_parsing_with_rasn() {
    // Create an OCTET STRING using rasn
    let bytes = vec![0xDE, 0xAD, 0xBE, 0xEF];
    let octet_string = OctetString::from(bytes.clone());
    let encoded = rasn::der::encode(&octet_string).unwrap();

    println!("Encoded OCTET STRING: {:02x?}", encoded);

    // Mutate it using our refactored code
    let mut rand = StdRand::with_seed(42);
    let result = mutate_octet_string(
        &encoded,
        create_test_metadata(),
        Codec::Der,
        &mut rand,
        StringBitsSemanticStrategy::BitRotate,
    );

    assert!(result.is_ok(), "Mutation should succeed");

    // Verify we can decode the result
    let mutated = result.unwrap();
    let decoded: Result<OctetString, _> = rasn::der::decode(&mutated);
    assert!(decoded.is_ok(), "Mutated OCTET STRING should be decodable");

    println!(
        "Original bytes: {:?}, Mutated bytes: {:?}",
        bytes,
        decoded.unwrap().as_ref()
    );
}

#[test]
fn test_bit_string_non_byte_aligned() {
    // Create a BIT STRING with 5 bits (non-byte-aligned)
    let bits = vec![true, false, true, false, true];
    let bit_string = BitString::from_iter(bits.iter().copied());
    let encoded = rasn::der::encode(&bit_string).unwrap();

    println!("Encoded 5-bit BIT STRING: {:02x?}", encoded);

    // Apply partial byte mutation
    let mut rand = StdRand::with_seed(42);
    let result = mutate_bit_string(
        &encoded,
        create_test_metadata(),
        Codec::Der,
        &mut rand,
        StringBitsSemanticStrategy::PartialByte7Bits,
    );

    assert!(
        result.is_ok(),
        "Mutation should succeed for non-byte-aligned"
    );

    let mutated = result.unwrap();
    let decoded: BitString = rasn::der::decode(&mutated).unwrap();

    println!("Mutated to {} bits", decoded.len());
    assert_eq!(decoded.len(), 7, "Should have 7 bits after mutation");
}

#[test]
fn test_bit_string_shift_mutation() {
    // Create a BIT STRING and test bit shifting
    let bits = vec![true, true, false, false, true, true, false, false];
    let bit_string = BitString::from_iter(bits.iter().copied());
    let encoded = rasn::der::encode(&bit_string).unwrap();

    let mut rand = StdRand::with_seed(42);
    let result = mutate_bit_string(
        &encoded,
        create_test_metadata(),
        Codec::Der,
        &mut rand,
        StringBitsSemanticStrategy::BitShiftLeft,
    );

    assert!(result.is_ok(), "Bit shift mutation should succeed");

    let mutated = result.unwrap();
    let decoded: BitString = rasn::der::decode(&mutated).unwrap();

    // The bits should be shifted
    let decoded_bits: Vec<bool> = decoded.iter().map(|b| *b).collect();
    println!("Original: {:?}", bits);
    println!("Shifted:  {:?}", decoded_bits);

    // Should still be 8 bits
    assert_eq!(decoded.len(), 8);
}

#[test]
fn test_octet_string_byte_boundary() {
    // Create an OCTET STRING and test byte boundary mutation
    let bytes = vec![0x11, 0x22, 0x33, 0x44, 0x55];
    let octet_string = OctetString::from(bytes.clone());
    let encoded = rasn::der::encode(&octet_string).unwrap();

    let mut rand = StdRand::with_seed(42);
    let result = mutate_octet_string(
        &encoded,
        create_test_metadata(),
        Codec::Der,
        &mut rand,
        StringBitsSemanticStrategy::ByteBoundary7to9,
    );

    assert!(result.is_ok(), "Byte boundary mutation should succeed");

    let mutated = result.unwrap();
    let decoded: OctetString = rasn::der::decode(&mutated).unwrap();

    println!(
        "Original bytes: {}, Mutated bytes: {}",
        bytes.len(),
        decoded.len()
    );
}

#[test]
fn test_bit_string_uper_codec() {
    // Test with UPER codec
    let bits = vec![true, false, true, true, false, false, true, false];
    let bit_string = BitString::from_iter(bits.iter().copied());
    let encoded = rasn::uper::encode(&bit_string).unwrap();

    println!("Encoded BIT STRING (UPER): {:02x?}", encoded);

    let mut rand = StdRand::with_seed(42);
    let result = mutate_bit_string(
        &encoded,
        create_test_metadata(),
        Codec::Uper,
        &mut rand,
        StringBitsSemanticStrategy::BitRotate,
    );

    assert!(result.is_ok(), "UPER mutation should succeed");

    let mutated = result.unwrap();
    let decoded: Result<BitString, _> = rasn::uper::decode(&mutated);
    assert!(
        decoded.is_ok(),
        "Mutated UPER BIT STRING should be decodable"
    );
}

#[test]
fn test_octet_string_uper_codec() {
    // Test with UPER codec
    let bytes = vec![0xAB, 0xCD, 0xEF];
    let octet_string = OctetString::from(bytes.clone());
    let encoded = rasn::uper::encode(&octet_string).unwrap();

    println!("Encoded OCTET STRING (UPER): {:02x?}", encoded);

    let mut rand = StdRand::with_seed(42);
    let result = mutate_octet_string(
        &encoded,
        create_test_metadata(),
        Codec::Uper,
        &mut rand,
        StringBitsSemanticStrategy::FlipBoundaryBits,
    );

    assert!(result.is_ok(), "UPER mutation should succeed");

    let mutated = result.unwrap();
    let decoded: Result<OctetString, _> = rasn::uper::decode(&mutated);
    assert!(
        decoded.is_ok(),
        "Mutated UPER OCTET STRING should be decodable"
    );
}
