//! Tests for metadata structure definitions and helper methods
//!
//! These tests validate the TypeMetadata structures, FieldOptionality enum,
//! DefaultValue enum, and helper methods work correctly.
//!
//! Note: These tests work with the structures directly and don't require
//! compiler-generated types to be in the inventory.

#![allow(clippy::disallowed_names)]

use rasn::types::{DefaultValue, FieldOptionality, TypeMetadata};

#[test]
fn test_field_optionality_required() {
    let optionality = FieldOptionality::Required;
    assert!(!matches!(optionality, FieldOptionality::Optional | FieldOptionality::Default(_)));
    
    // Test helper would work if we had a TypeMetadata
    let metadata = TypeMetadata {
        name: "test",
        identifier: Some("test"),
        asn_type_name: "INTEGER",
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
    };

    assert!(!metadata.is_optional());
    assert!(metadata.default_value().is_none());
}

#[test]
fn test_field_optionality_optional() {
    let optionality = FieldOptionality::Optional;
    assert!(matches!(optionality, FieldOptionality::Optional));
    
    let metadata = TypeMetadata {
        name: "test",
        identifier: Some("test"),
        asn_type_name: "UTF8String",
        optionality: FieldOptionality::Optional,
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
    };

    assert!(metadata.is_optional());
    assert!(metadata.default_value().is_none());
}

#[test]
fn test_field_optionality_default() {
    const DEFAULT_VAL: DefaultValue = DefaultValue::Integer(42);
    let optionality = FieldOptionality::Default(&DEFAULT_VAL);
    assert!(matches!(optionality, FieldOptionality::Default(_)));
    
    let metadata = TypeMetadata {
        name: "test",
        identifier: Some("test"),
        asn_type_name: "INTEGER",
        optionality: FieldOptionality::Default(&DEFAULT_VAL),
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
    };

    assert!(metadata.is_optional());
    assert!(metadata.default_value().is_some());
    assert_eq!(*metadata.default_value().unwrap(), DEFAULT_VAL);
}

#[test]
fn test_default_value_variants() {
    // Test all DefaultValue variants can be created
    let _bool_val = DefaultValue::Boolean(true);
    let _int_val = DefaultValue::Integer(42);
    let _real_val = DefaultValue::Real(3.14);
    let _str_val = DefaultValue::String("test");
    let _octet_val = DefaultValue::OctetString(&[1, 2, 3]);
    let _bit_val = DefaultValue::BitString(&[true, false, true]);
    let _enum_val = DefaultValue::Enumerated("active");
    let _ref_val = DefaultValue::Reference("SomeConstant");
    
    // Test complex variants
    const INNER: DefaultValue = DefaultValue::Integer(5);
    let _choice_val = DefaultValue::Choice {
        variant_name: "option",
        inner_value: &INNER,
    };
    
    let _seq_val = DefaultValue::SequenceOrSet(&[
        (Some("field1"), &DefaultValue::Integer(1)),
        (None, &DefaultValue::String("value")),
    ]);
}

#[test]
fn test_default_value_equality() {
    let val1 = DefaultValue::Integer(42);
    let val2 = DefaultValue::Integer(42);
    let val3 = DefaultValue::Integer(43);
    
    assert_eq!(val1, val2);
    assert_ne!(val1, val3);
    
    let str1 = DefaultValue::String("test");
    let str2 = DefaultValue::String("test");
    let str3 = DefaultValue::String("other");
    
    assert_eq!(str1, str2);
    assert_ne!(str1, str3);
}

#[test]
fn test_type_metadata_fields() {
    const FIELD1: TypeMetadata = TypeMetadata {
        name: "field1",
        identifier: Some("field1"),
        asn_type_name: "INTEGER",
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
    };
    
    const FIELD2: TypeMetadata = TypeMetadata {
        name: "field2",
        identifier: Some("field2"),
        asn_type_name: "UTF8String",
        optionality: FieldOptionality::Optional,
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
    };
    
    static FIELDS: &[TypeMetadata] = &[FIELD1, FIELD2];
    
    let metadata = TypeMetadata {
        name: "TestStruct",
        identifier: Some("TestStruct"),
        asn_type_name: "SEQUENCE",
        optionality: FieldOptionality::Required,
        is_extensible: false,
        constraints: &[],
        fields: Some(FIELDS),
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
    };
    
    assert!(metadata.fields.is_some());
    let fields = metadata.fields.unwrap();
    assert_eq!(fields.len(), 2);
    assert_eq!(fields[0].name, "field1");
    assert_eq!(fields[1].name, "field2");
    assert!(!fields[0].is_optional());
    assert!(fields[1].is_optional());
}

#[test]
fn test_constraints_tracking() {
    // Empty constraints
    let no_constraints = TypeMetadata {
        name: "name",
        identifier: Some("name"),
        asn_type_name: "UTF8String",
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
    };
    assert_eq!(no_constraints.constraints.len(), 0);

    // Test that TypeMetadata can hold constraints reference
    let metadata_with_constraints = TypeMetadata {
        name: "test",
        identifier: Some("test"),
        asn_type_name: "INTEGER",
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
    };
    assert!(metadata_with_constraints.constraints.is_empty());
}

#[test]
fn test_nested_structure() {
    const INNER_FIELD: TypeMetadata = TypeMetadata {
        name: "inner",
        identifier: Some("inner"),
        asn_type_name: "INTEGER",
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
    };
    
    static INNER_FIELDS: &[TypeMetadata] = &[INNER_FIELD];
    
    const OUTER_FIELD: TypeMetadata = TypeMetadata {
        name: "nested",
        identifier: Some("nested"),
        asn_type_name: "SEQUENCE",
        optionality: FieldOptionality::Required,
        is_extensible: false,
        constraints: &[],
        fields: Some(INNER_FIELDS),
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
    };
    
    static OUTER_FIELDS: &[TypeMetadata] = &[OUTER_FIELD];
    
    let outer = TypeMetadata {
        name: "Outer",
        identifier: Some("Outer"),
        asn_type_name: "SEQUENCE",
        optionality: FieldOptionality::Required,
        is_extensible: false,
        constraints: &[],
        fields: Some(OUTER_FIELDS),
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
    };
    
    assert!(outer.fields.is_some());
    let nested = &outer.fields.unwrap()[0];
    assert_eq!(nested.name, "nested");
    assert!(nested.fields.is_some());
    assert_eq!(nested.fields.unwrap()[0].name, "inner");
}

#[test]
fn test_default_value_extraction() {
    const DEFAULT_INT: DefaultValue = DefaultValue::Integer(100);
    let metadata = TypeMetadata {
        name: "field",
        identifier: Some("field"),
        asn_type_name: "INTEGER",
        optionality: FieldOptionality::Default(&DEFAULT_INT),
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
    };
    
    let extracted = metadata.default_value();
    assert!(extracted.is_some());
    assert_eq!(*extracted.unwrap(), DEFAULT_INT);
    
    // Test with Optional
    let optional_metadata = TypeMetadata {
        name: "field",
        identifier: Some("field"),
        asn_type_name: "UTF8String",
        optionality: FieldOptionality::Optional,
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
    };
    
    assert!(optional_metadata.default_value().is_none());
}
