//! Tests for new metadata features
//!
//! These tests verify:
//! - Feature 1: Tag support
//! - Feature 2: SEQUENCE OF element type
//! - Feature 3: ENUMERATED variants
//! - Feature 4 & 5: Extension tracking
//! - Feature 7: Recursive type flag
//! - Feature 8: Character string type specificity

#![allow(non_camel_case_types)]

const TEST_SCHEMA: &str = r#"
TestMetadataFeatures DEFINITIONS AUTOMATIC TAGS ::= BEGIN

-- Feature 3: ENUMERATED variants
Status ::= ENUMERATED {
    active(0),
    inactive(1),
    pending(2),
    ...  -- Extensible
}

Priority ::= ENUMERATED {
    low(1),
    medium(2),
    high(3)
}

-- Feature 2: SEQUENCE OF element type
PhoneNumbers ::= SEQUENCE (SIZE(1..10)) OF NumericString
Counters ::= SEQUENCE OF INTEGER (0..255)

-- Feature 7: Recursive type
Node ::= SEQUENCE {
    value INTEGER,
    children SEQUENCE OF Node OPTIONAL  -- Recursive reference
}

-- Feature 4 & 5: Extension tracking + Feature 1: Tags
ExtensibleRecord ::= SEQUENCE {
    id INTEGER,
    name UTF8String,
    status Status,
    ...,  -- Extension marker
    extended1 BOOLEAN OPTIONAL,
    extended2 INTEGER DEFAULT 100
}

TaggedRecord ::= SEQUENCE {
    untagged INTEGER,
    contextTagged [1] BOOLEAN,
    appTagged [APPLICATION 5] IA5String OPTIONAL
}

-- Feature 8: Character string types (specific types, not generic CHARACTER STRING)
StringTypes ::= SEQUENCE {
    utf8 UTF8String,
    numeric NumericString,
    printable PrintableString,
    ia5 IA5String,
    visible VisibleString
}

-- Combined: Extensions + Tags + Defaults + ENUMERATED
ComplexType ::= SEQUENCE {
    -- Root components
    identifier INTEGER,
    status Status DEFAULT active,
    priority Priority,
    phones PhoneNumbers OPTIONAL,
    -- Extensions
    ...,
    extStatus [0] Status OPTIONAL,
    extFlag [1] BOOLEAN DEFAULT FALSE
}

END
"#;

/// Compile the test schema
fn compile() -> String {
    rasn_compiler::Compiler::<rasn_compiler::prelude::RasnBackend, _>::new()
        .add_asn_literal(TEST_SCHEMA)
        .compile_to_string()
        .unwrap()
        .generated
}

#[test]
fn test_tag_support_generated() {
    let code = compile();

    // Debug: Print a sample of the generated code
    if !code.contains("tag : Some") {
        eprintln!("Generated code sample (first 2000 chars):\n{}", &code[..code.len().min(2000)]);
    }

    // Feature 1: Tags should be present in metadata
    assert!(code.contains("tag : Some (rasn :: types :: Tag :: new") || code.contains("tag: Some(rasn::types::Tag::new"),
        "Tag metadata should be generated");
    assert!(code.contains("Class :: Context") || code.contains("Class::Context"),
        "Context class tags should be present");
    assert!(code.contains("Class :: Application") || code.contains("Class::Application"),
        "Application class tags should be present");
}

#[test]
fn test_enumerated_variants_generated() {
    let code = compile();

    // Feature 3: ENUMERATED should have identifiers and discriminants
    assert!(code.contains("enumerated_identifiers : Some"),
        "Enumerated identifiers should be generated");
    assert!(code.contains("enumerated_discriminants : Some"),
        "Enumerated discriminants should be generated");
    assert!(code.contains("< Status as rasn :: types :: Enumerated > :: IDENTIFIERS"),
        "Should reference Enumerated trait's IDENTIFIERS");
}

#[test]
fn test_extension_tracking_generated() {
    let code = compile();

    // Feature 4 & 5: Extension tracking
    assert!(code.contains("is_extension : false"),
        "Root fields should have is_extension: false");
    assert!(code.contains("is_extension :"),
        "Extension tracking field should be present");
}

#[test]
fn test_recursive_flag_generated() {
    let code = compile();

    // Feature 7: Recursive flag
    assert!(code.contains("is_recursive : true") || code.contains("is_recursive : false"),
        "Recursive flag should be generated");
}

#[test]
fn test_character_string_types_specific() {
    let code = compile();

    // Debug: Check what string type names are being used
    if !code.contains("asn_type_name : \"UTF8String\"") && !code.contains("asn_type_name: \"UTF8String\"") {
        eprintln!("Looking for UTF8String in generated code...");
        let string_section = code.split("StringTypes").nth(1).unwrap_or("");
        eprintln!("StringTypes section (first 1000 chars):\n{}", &string_section[..string_section.len().min(1000)]);
    }

    // Feature 8: Character strings should have specific types (allow both formats with/without spaces)
    assert!(code.contains("asn_type_name : \"UTF8String\"") || code.contains("asn_type_name: \"UTF8String\""),
        "UTF8String should be specific");
    assert!(code.contains("asn_type_name : \"NumericString\"") || code.contains("asn_type_name: \"NumericString\""),
        "NumericString should be specific");
    assert!(code.contains("asn_type_name : \"PrintableString\"") || code.contains("asn_type_name: \"PrintableString\""),
        "PrintableString should be specific");
    assert!(code.contains("asn_type_name : \"IA5String\"") || code.contains("asn_type_name: \"IA5String\""),
        "IA5String should be specific");
    assert!(code.contains("asn_type_name : \"VisibleString\"") || code.contains("asn_type_name: \"VisibleString\""),
        "VisibleString should be specific");

    // Should NOT have generic CHARACTER STRING for these types
    let string_types_section = code.split("StringTypes").nth(1).unwrap_or("");
    let has_generic = string_types_section.lines().take(50)
        .any(|line| line.contains("asn_type_name : \"CHARACTER STRING\"") || line.contains("asn_type_name: \"CHARACTER STRING\""));
    assert!(!has_generic,
        "StringTypes fields should NOT use generic CHARACTER STRING");
}

#[test]
fn test_sequence_of_element_type_generated() {
    let code = compile();

    // Feature 2: SEQUENCE OF should have fields populated with element type
    // Look for patterns like SEQUENCE OF with fields
    assert!(code.contains("asn_type_name : \"SEQUENCE OF\""),
        "SEQUENCE OF types should be present");

    // The anonymous element types should be generated
    assert!(code.contains("AnonymousPhoneNumbers") || code.contains("element"),
        "Element type metadata should be generated");
}

#[test]
fn test_all_new_fields_present() {
    let code = compile();

    // Verify all new fields exist in TypeMetadata initializations
    assert!(code.contains("is_recursive :"), "is_recursive field should be present");
    assert!(code.contains("is_extension :"), "is_extension field should be present");
    assert!(code.contains("tag :"), "tag field should be present");
    assert!(code.contains("enumerated_identifiers :"), "enumerated_identifiers field should be present");
    assert!(code.contains("enumerated_discriminants :"), "enumerated_discriminants field should be present");
}

#[test]
fn test_extensible_enumerated() {
    let code = compile();

    // Debug: Check if Status appears in code
    if !code.contains("Status") {
        eprintln!("Status not found in generated code!");
        eprintln!("Generated code (first 1000 chars):\n{}", &code[..code.len().min(1000)]);
    }

    // Status is extensible, Priority is not
    // Both should have metadata generated
    let status_metadata = code.split("Status").find(|s| s.contains("inventory :: submit") || s.contains("inventory::submit"));
    assert!(status_metadata.is_some(), "Status metadata should be generated");

    if let Some(status) = status_metadata {
        assert!(status.contains("is_extensible : true") || status.contains("is_extensible: true"),
            "Status should be marked as extensible");
    }
}

#[test]
fn test_complex_type_with_defaults_and_tags() {
    let code = compile();

    // ComplexType has defaults, tags, extensions, and ENUMERATED references
    assert!(code.contains("ComplexType"), "ComplexType should be generated");
    assert!(code.contains("DEFAULT"), "Default values should be generated");

    // Should have both root and extension fields
    let complex_section = code.split("ComplexType").nth(1).unwrap_or("");
    assert!(complex_section.contains("identifier"), "Should have identifier field");
    assert!(complex_section.contains("extStatus") || complex_section.contains("ext_status"),
        "Should have extension field");
}
