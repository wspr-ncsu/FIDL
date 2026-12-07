//! Tests for composite type mutation strategies (SEQUENCE, SET, CHOICE)
//!
//! These tests verify the BER/DER-specific mutations for complex ASN.1 types:
//! - Indefinite length encoding
//! - Reordering of SET elements
//! - Duplicate field injection
//! - Tagging ambiguity for CHOICE
//! - Multiple variant encoding for CHOICE

use differential_harness::encodings::asn1::semantic::composite::{
    duplicate_fields, indefinite_length, more_than_one_type, reorder_types, tagging_ambiguity,
};
use differential_harness::encodings::asn1::MutationError;
use libafl_bolts::rands::StdRand;
use rasn::types::{Class, FieldOptionality, Tag, TypeMetadata};
use rasn::Codec;

// =========================================================================
// Indefinite Length Mutation Tests
// =========================================================================

#[test]
fn test_indefinite_length_ber_only() {
    let mut rand = StdRand::new();

    // BER SEQUENCE: 30 03 02 01 05 (SEQUENCE { INTEGER 5 })
    let ber_input = vec![0x30, 0x03, 0x02, 0x01, 0x05];

    // Should succeed for BER
    let result = indefinite_length(&ber_input, Codec::Ber, &mut rand);
    assert!(result.is_ok());

    // Should fail for DER (DER doesn't allow indefinite length)
    let result = indefinite_length(&ber_input, Codec::Der, &mut rand);
    assert!(matches!(result, Err(MutationError::UnsupportedType)));

    // Should fail for UPER (not TLV-based)
    let result = indefinite_length(&ber_input, Codec::Uper, &mut rand);
    assert!(matches!(result, Err(MutationError::UnsupportedType)));
}

#[test]
fn test_indefinite_length_converts_correctly() {
    let mut rand = StdRand::new();

    // BER SEQUENCE: 30 03 02 01 05 (SEQUENCE { INTEGER 5 })
    let input = vec![0x30, 0x03, 0x02, 0x01, 0x05];

    let result = indefinite_length(&input, Codec::Ber, &mut rand).unwrap();

    // Should have: 30 80 <contents> 00 00
    assert_eq!(result[0], 0x30); // SEQUENCE tag preserved
    assert_eq!(result[1], 0x80); // Indefinite length marker
    assert_eq!(result[result.len() - 2], 0x00); // EOC first byte
    assert_eq!(result[result.len() - 1], 0x00); // EOC second byte

    // Content should be preserved
    assert!(result[2..].starts_with(&[0x02, 0x01, 0x05]));
}

#[test]
fn test_indefinite_length_already_indefinite() {
    let mut rand = StdRand::new();

    // Already indefinite length: 30 80 02 01 05 00 00
    let input = vec![0x30, 0x80, 0x02, 0x01, 0x05, 0x00, 0x00];

    // Should still succeed but just copy indefinitely encoded content
    let result = indefinite_length(&input, Codec::Ber, &mut rand);
    assert!(result.is_ok());
}

#[test]
fn test_indefinite_length_primitive_fails() {
    let mut rand = StdRand::new();

    // Primitive INTEGER: 02 01 05
    let input = vec![0x02, 0x01, 0x05];

    // Primitive types cannot use indefinite length
    let result = indefinite_length(&input, Codec::Ber, &mut rand);
    assert!(matches!(result, Err(MutationError::UnsupportedType)));
}

#[test]
fn test_indefinite_length_nested_sequence() {
    let mut rand = StdRand::new();

    // Nested SEQUENCE: 30 08 30 06 02 01 05 02 01 06
    // (SEQUENCE { SEQUENCE { INTEGER 5, INTEGER 6 } })
    // Inner SEQUENCE: 30 06 (length 6 = 3+3 for two INTEGERs)
    // Outer SEQUENCE: 30 08 (length 8 = 2+6 for inner tag/length + content)
    let input = vec![0x30, 0x08, 0x30, 0x06, 0x02, 0x01, 0x05, 0x02, 0x01, 0x06];

    let result = indefinite_length(&input, Codec::Ber, &mut rand).unwrap();

    // Outer SEQUENCE should be indefinite
    assert_eq!(result[0], 0x30);
    assert_eq!(result[1], 0x80);

    // Should end with EOC
    assert_eq!(&result[result.len() - 2..], &[0x00, 0x00]);
}

// =========================================================================
// Reorder Types Mutation Tests
// =========================================================================

fn create_set_metadata() -> &'static TypeMetadata {
    Box::leak(Box::new(TypeMetadata {
        name: "TestSet",
        identifier: Some("TestSet"),
        asn_type_name: "SET",
        optionality: FieldOptionality::Required,
        is_extensible: false,
        constraints: &[],
        fields: None,
        is_recursive: false,
        is_extension: false,
        tag: None,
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

fn create_sequence_metadata() -> &'static TypeMetadata {
    Box::leak(Box::new(TypeMetadata {
        name: "TestSequence",
        identifier: Some("TestSequence"),
        asn_type_name: "SEQUENCE",
        optionality: FieldOptionality::Required,
        is_extensible: false,
        constraints: &[],
        fields: None,
        is_recursive: false,
        is_extension: false,
        tag: None,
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

fn create_choice_metadata() -> &'static TypeMetadata {
    Box::leak(Box::new(TypeMetadata {
        name: "TestChoice",
        identifier: Some("TestChoice"),
        asn_type_name: "CHOICE",
        optionality: FieldOptionality::Required,
        is_extensible: false,
        constraints: &[],
        fields: None,
        is_recursive: false,
        is_extension: false,
        tag: None,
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
fn test_reorder_types_requires_set() {
    let mut rand = StdRand::new();
    let seq_metadata = create_sequence_metadata();

    // SEQUENCE: 30 06 02 01 05 04 01 00
    let input = vec![0x30, 0x06, 0x02, 0x01, 0x05, 0x04, 0x01, 0x00];

    // Should fail for SEQUENCE (only SET can have reordering)
    let result = reorder_types(&input, seq_metadata, Codec::Ber, &mut rand);
    assert!(matches!(result, Err(MutationError::UnsupportedType)));
}

#[test]
fn test_reorder_types_set_shuffles() {
    let mut rand = StdRand::new();
    let set_metadata = create_set_metadata();

    // SET: 31 06 02 01 05 04 01 00 (SET { INTEGER 5, OCTET STRING 0x00 })
    let input = vec![0x31, 0x06, 0x02, 0x01, 0x05, 0x04, 0x01, 0x00];

    let result = reorder_types(&input, set_metadata, Codec::Ber, &mut rand);
    assert!(result.is_ok());

    let output = result.unwrap();
    // Total size should be preserved
    assert_eq!(output.len(), input.len());
    // Tag should be preserved
    assert_eq!(output[0], 0x31);
}

#[test]
fn test_reorder_types_single_element_unchanged() {
    let mut rand = StdRand::new();
    let set_metadata = create_set_metadata();

    // SET with single element: 31 03 02 01 05
    let input = vec![0x31, 0x03, 0x02, 0x01, 0x05];

    let result = reorder_types(&input, set_metadata, Codec::Ber, &mut rand);
    assert!(result.is_ok());

    // Single element can't be reordered, should be unchanged
    let output = result.unwrap();
    assert_eq!(output, input);
}

#[test]
fn test_reorder_types_per_unsupported() {
    let mut rand = StdRand::new();
    let set_metadata = create_set_metadata();

    let input = vec![0x31, 0x06, 0x02, 0x01, 0x05, 0x04, 0x01, 0x00];

    // UPER/APER don't use TLV encoding
    let result = reorder_types(&input, set_metadata, Codec::Uper, &mut rand);
    assert!(matches!(result, Err(MutationError::UnsupportedType)));
}

// =========================================================================
// Duplicate Fields Mutation Tests
// =========================================================================

#[test]
fn test_duplicate_fields_sequence() {
    let mut rand = StdRand::new();
    let seq_metadata = create_sequence_metadata();

    // SEQUENCE: 30 06 02 01 05 04 01 00
    let input = vec![0x30, 0x06, 0x02, 0x01, 0x05, 0x04, 0x01, 0x00];

    let result = duplicate_fields(&input, seq_metadata, Codec::Ber, &mut rand);
    assert!(result.is_ok());

    let output = result.unwrap();
    // Should be longer due to duplication
    assert!(output.len() > input.len());
    // Should still start with SEQUENCE tag
    assert_eq!(output[0], 0x30);
}

#[test]
fn test_duplicate_fields_set() {
    let mut rand = StdRand::new();
    let set_metadata = create_set_metadata();

    // SET: 31 06 02 01 05 04 01 00
    let input = vec![0x31, 0x06, 0x02, 0x01, 0x05, 0x04, 0x01, 0x00];

    let result = duplicate_fields(&input, set_metadata, Codec::Ber, &mut rand);
    assert!(result.is_ok());
}

#[test]
fn test_duplicate_fields_choice_fails() {
    let mut rand = StdRand::new();
    let choice_metadata = create_choice_metadata();

    // CHOICE doesn't make sense for duplicate_fields
    let input = vec![0x02, 0x01, 0x05]; // Just an INTEGER

    let result = duplicate_fields(&input, choice_metadata, Codec::Ber, &mut rand);
    assert!(matches!(result, Err(MutationError::UnsupportedType)));
}

#[test]
fn test_duplicate_fields_empty_sequence_fails() {
    let mut rand = StdRand::new();
    let seq_metadata = create_sequence_metadata();

    // Empty SEQUENCE: 30 00
    let input = vec![0x30, 0x00];

    let result = duplicate_fields(&input, seq_metadata, Codec::Ber, &mut rand);
    // Can't duplicate if there are no fields
    assert!(result.is_err());
}

// =========================================================================
// Tagging Ambiguity Mutation Tests
// =========================================================================

fn create_choice_with_fields_metadata() -> &'static TypeMetadata {
    let variant1: &'static TypeMetadata = Box::leak(Box::new(TypeMetadata {
        name: "variant1",
        identifier: Some("variant1"),
        asn_type_name: "INTEGER",
        optionality: FieldOptionality::Required,
        is_extensible: false,
        constraints: &[],
        fields: None,
        is_recursive: false,
        is_extension: false,
        tag: Some(Tag::new(Class::Context, 0)),
        enumerated_identifiers: None,
        enumerated_discriminants: None,
        decode_fn: None,
        encode_fn: None,
        clone_fn: None,
        get_field_fn: None,
        set_field_fn: None,
        choice_variant_index_fn: None,
    }));

    let variant2: &'static TypeMetadata = Box::leak(Box::new(TypeMetadata {
        name: "variant2",
        identifier: Some("variant2"),
        asn_type_name: "OCTET STRING",
        optionality: FieldOptionality::Required,
        is_extensible: false,
        constraints: &[],
        fields: None,
        is_recursive: false,
        is_extension: false,
        tag: Some(Tag::new(Class::Context, 1)),
        enumerated_identifiers: None,
        enumerated_discriminants: None,
        decode_fn: None,
        encode_fn: None,
        clone_fn: None,
        get_field_fn: None,
        set_field_fn: None,
        choice_variant_index_fn: None,
    }));

    let fields: &'static [TypeMetadata] = Box::leak(Box::new([variant1.clone(), variant2.clone()]));

    Box::leak(Box::new(TypeMetadata {
        name: "TestChoice",
        identifier: Some("TestChoice"),
        asn_type_name: "CHOICE",
        optionality: FieldOptionality::Required,
        is_extensible: false,
        constraints: &[],
        fields: Some(fields),
        is_recursive: false,
        is_extension: false,
        tag: None,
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
fn test_tagging_ambiguity_requires_choice() {
    let mut rand = StdRand::new();
    let seq_metadata = create_sequence_metadata();

    let input = vec![0x30, 0x03, 0x02, 0x01, 0x05];

    // Should fail for non-CHOICE types
    let result = tagging_ambiguity(&input, seq_metadata, Codec::Ber, &mut rand);
    assert!(matches!(result, Err(MutationError::UnsupportedType)));
}

#[test]
fn test_tagging_ambiguity_needs_multiple_variants() {
    let mut rand = StdRand::new();
    let choice_metadata = create_choice_metadata(); // No fields

    let input = vec![0x02, 0x01, 0x05]; // INTEGER

    // CHOICE without field definitions can't do tagging ambiguity
    let result = tagging_ambiguity(&input, choice_metadata, Codec::Ber, &mut rand);
    assert!(result.is_err());
}

#[test]
fn test_tagging_ambiguity_changes_tag() {
    let mut rand = StdRand::new();
    let choice_metadata = create_choice_with_fields_metadata();

    // Context tag [0] with value 5: 80 01 05
    let input = vec![0x80, 0x01, 0x05];

    let result = tagging_ambiguity(&input, choice_metadata, Codec::Ber, &mut rand);
    assert!(result.is_ok());

    let output = result.unwrap();
    // Content length should be preserved
    assert!(output.len() >= 3); // At least tag + length + value
}

// =========================================================================
// More Than One Type Mutation Tests
// =========================================================================

#[test]
fn test_more_than_one_type_requires_choice() {
    let mut rand = StdRand::new();
    let seq_metadata = create_sequence_metadata();

    let input = vec![0x02, 0x01, 0x05];

    // Should fail for non-CHOICE types
    let result = more_than_one_type(&input, seq_metadata, Codec::Ber, &mut rand);
    assert!(matches!(result, Err(MutationError::UnsupportedType)));
}

#[test]
fn test_more_than_one_type_appends_variant() {
    let mut rand = StdRand::new();
    let choice_metadata = create_choice_with_fields_metadata();

    // Context tag [0] with value 5: 80 01 05
    let input = vec![0x80, 0x01, 0x05];

    let result = more_than_one_type(&input, choice_metadata, Codec::Ber, &mut rand);
    assert!(result.is_ok());

    let output = result.unwrap();
    // Should be longer due to additional variant
    assert!(output.len() > input.len());
    // Should still start with original content
    assert_eq!(&output[0..3], &input[0..3]);
}
