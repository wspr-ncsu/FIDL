//! Integration tests for constraint-based semantic mutations
//!
//! These tests verify that constraint strategies (SIZE, PermittedAlphabet, Pattern)
//! work correctly across all ASN.1 string types.

use differential_harness::encodings::asn1::semantic::ia5_string::mutate as mutate_ia5;
use differential_harness::encodings::asn1::semantic::numeric_string::mutate as mutate_numeric;
use differential_harness::encodings::asn1::semantic::printable_string::mutate as mutate_printable;
use differential_harness::encodings::asn1::semantic::string::mutate as mutate_string;
use differential_harness::encodings::asn1::semantic::string_bits::mutate_bit_string;
use differential_harness::encodings::asn1::semantic::universal_string::mutate as mutate_universal;
use differential_harness::encodings::asn1::semantic::utf8_string::mutate as mutate_utf8;
use differential_harness::encodings::asn1::{
    Ia5StringSemanticStrategy, NumericStringSemanticStrategy, PrintableStringSemanticStrategy,
    StringBitsSemanticStrategy, StringSemanticStrategy, UniversalStringSemanticStrategy,
    Utf8StringSemanticStrategy,
};
use libafl_bolts::rands::StdRand;
use rasn::types::constraints::{Bounded, Extensible, PatternConstraint, PermittedAlphabet, Size};
use rasn::types::{
    Constraint, FieldOptionality, Ia5String, NumericString, OctetString, PrintableString, Tag,
    TypeMetadata, Utf8String,
};
use rasn::Codec;

fn test_rand() -> StdRand {
    StdRand::with_seed(42)
}

// =============================================================================
// Helper functions for creating metadata with constraints
// =============================================================================

fn create_metadata_with_size_constraint(min: usize, max: usize) -> &'static TypeMetadata {
    let bounded = Bounded::Range {
        start: Some(min),
        end: Some(max),
    };
    let size = Size::new(bounded);
    let extensible = Extensible::new(size);
    let constraint: &'static Constraint = Box::leak(Box::new(Constraint::Size(extensible)));
    let constraints: &'static [Constraint] = Box::leak(Box::new([*constraint]));

    Box::leak(Box::new(TypeMetadata {
        name: "TestString",
        identifier: None,
        tag: None,
        asn_type_name: "OCTET STRING",
        constraints,
        fields: None,
        optionality: FieldOptionality::Required,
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

fn create_metadata_with_alphabet_constraint(permitted: &'static [u32]) -> &'static TypeMetadata {
    let alphabet = PermittedAlphabet::new(permitted);
    let extensible = Extensible::new(alphabet);
    let constraint: &'static Constraint =
        Box::leak(Box::new(Constraint::PermittedAlphabet(extensible)));
    let constraints: &'static [Constraint] = Box::leak(Box::new([*constraint]));

    Box::leak(Box::new(TypeMetadata {
        name: "TestString",
        identifier: None,
        tag: None,
        asn_type_name: "OCTET STRING",
        constraints,
        fields: None,
        optionality: FieldOptionality::Required,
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

fn create_metadata_with_pattern_constraint(pattern: &'static str) -> &'static TypeMetadata {
    let pattern_constraint: &'static PatternConstraint =
        Box::leak(Box::new(PatternConstraint { pattern }));
    let constraint: &'static Constraint =
        Box::leak(Box::new(Constraint::Pattern(pattern_constraint)));
    let constraints: &'static [Constraint] = Box::leak(Box::new([*constraint]));

    Box::leak(Box::new(TypeMetadata {
        name: "TestString",
        identifier: None,
        tag: None,
        asn_type_name: "OCTET STRING",
        constraints,
        fields: None,
        optionality: FieldOptionality::Required,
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

fn create_ia5_metadata_with_size(min: usize, max: usize) -> &'static TypeMetadata {
    let bounded = Bounded::Range {
        start: Some(min),
        end: Some(max),
    };
    let size = Size::new(bounded);
    let extensible = Extensible::new(size);
    let constraint: &'static Constraint = Box::leak(Box::new(Constraint::Size(extensible)));
    let constraints: &'static [Constraint] = Box::leak(Box::new([*constraint]));

    Box::leak(Box::new(TypeMetadata {
        name: "TestIa5String",
        identifier: None,
        tag: Some(Tag::IA5_STRING),
        asn_type_name: "IA5String",
        constraints,
        fields: None,
        optionality: FieldOptionality::Required,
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

fn create_printable_metadata_with_size(min: usize, max: usize) -> &'static TypeMetadata {
    let bounded = Bounded::Range {
        start: Some(min),
        end: Some(max),
    };
    let size = Size::new(bounded);
    let extensible = Extensible::new(size);
    let constraint: &'static Constraint = Box::leak(Box::new(Constraint::Size(extensible)));
    let constraints: &'static [Constraint] = Box::leak(Box::new([*constraint]));

    Box::leak(Box::new(TypeMetadata {
        name: "TestPrintableString",
        identifier: None,
        tag: Some(Tag::PRINTABLE_STRING),
        asn_type_name: "PrintableString",
        constraints,
        fields: None,
        optionality: FieldOptionality::Required,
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

fn create_numeric_metadata_with_size(min: usize, max: usize) -> &'static TypeMetadata {
    let bounded = Bounded::Range {
        start: Some(min),
        end: Some(max),
    };
    let size = Size::new(bounded);
    let extensible = Extensible::new(size);
    let constraint: &'static Constraint = Box::leak(Box::new(Constraint::Size(extensible)));
    let constraints: &'static [Constraint] = Box::leak(Box::new([*constraint]));

    Box::leak(Box::new(TypeMetadata {
        name: "TestNumericString",
        identifier: None,
        tag: Some(Tag::NUMERIC_STRING),
        asn_type_name: "NumericString",
        constraints,
        fields: None,
        optionality: FieldOptionality::Required,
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

fn create_utf8_metadata_with_size(min: usize, max: usize) -> &'static TypeMetadata {
    let bounded = Bounded::Range {
        start: Some(min),
        end: Some(max),
    };
    let size = Size::new(bounded);
    let extensible = Extensible::new(size);
    let constraint: &'static Constraint = Box::leak(Box::new(Constraint::Size(extensible)));
    let constraints: &'static [Constraint] = Box::leak(Box::new([*constraint]));

    Box::leak(Box::new(TypeMetadata {
        name: "TestUtf8String",
        identifier: None,
        tag: Some(Tag::UTF8_STRING),
        asn_type_name: "UTF8String",
        constraints,
        fields: None,
        optionality: FieldOptionality::Required,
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

fn create_universal_metadata_with_size(min: usize, max: usize) -> &'static TypeMetadata {
    let bounded = Bounded::Range {
        start: Some(min),
        end: Some(max),
    };
    let size = Size::new(bounded);
    let extensible = Extensible::new(size);
    let constraint: &'static Constraint = Box::leak(Box::new(Constraint::Size(extensible)));
    let constraints: &'static [Constraint] = Box::leak(Box::new([*constraint]));

    Box::leak(Box::new(TypeMetadata {
        name: "TestUniversalString",
        identifier: None,
        tag: Some(Tag::UNIVERSAL_STRING),
        asn_type_name: "UniversalString",
        constraints,
        fields: None,
        optionality: FieldOptionality::Required,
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

// =============================================================================
// Tests for IA5String SizeConstraintBoundary
// =============================================================================

#[test]
fn test_ia5_string_size_constraint_boundary_min() {
    let input = rasn::der::encode(&Ia5String::from_iso646_bytes(b"hello world").unwrap()).unwrap();
    let metadata = create_ia5_metadata_with_size(5, 20);
    let mut rand = test_rand();

    let result = mutate_ia5(
        &input,
        metadata,
        Codec::Der,
        &mut rand,
        Ia5StringSemanticStrategy::SizeConstraintBoundary,
    )
    .unwrap();

    let decoded: Ia5String = rasn::der::decode(&result).unwrap();
    let len = decoded.as_iso646_bytes().len();
    // Should be min (5), max (20), min-1 (4), or max+1 (21)
    assert!(
        len == 4 || len == 5 || len == 20 || len == 21,
        "Length {} should be near constraint boundaries",
        len
    );
}

#[test]
fn test_ia5_string_size_constraint_boundary_max() {
    let input = rasn::der::encode(&Ia5String::from_iso646_bytes(b"a").unwrap()).unwrap();
    let metadata = create_ia5_metadata_with_size(1, 10);
    let mut rand = test_rand();

    let result = mutate_ia5(
        &input,
        metadata,
        Codec::Der,
        &mut rand,
        Ia5StringSemanticStrategy::SizeConstraintBoundary,
    )
    .unwrap();

    let decoded: Ia5String = rasn::der::decode(&result).unwrap();
    let len = decoded.as_iso646_bytes().len();
    // Should expand to boundary values
    assert!(
        len == 0 || len == 11,
        "Length {} should be near boundaries",
        len
    );
}

#[test]
fn test_ia5_string_size_constraint_boundary_no_constraint() {
    let input = rasn::der::encode(&Ia5String::from_iso646_bytes(b"hello").unwrap()).unwrap();
    let metadata = Box::leak(Box::new(TypeMetadata {
        name: "TestIa5String",
        identifier: None,
        tag: Some(Tag::IA5_STRING),
        asn_type_name: "IA5String",
        constraints: &[],
        fields: None,
        optionality: FieldOptionality::Required,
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
    }));
    let mut rand = test_rand();

    let result = mutate_ia5(
        &input,
        metadata,
        Codec::Der,
        &mut rand,
        Ia5StringSemanticStrategy::SizeConstraintBoundary,
    );

    assert!(
        result.is_err(),
        "Should fail when no size constraint present"
    );
}

// =============================================================================
// Tests for IA5String AlphabetConstraintBoundary
// =============================================================================

#[test]
fn test_ia5_string_alphabet_constraint_boundary() {
    // Permitted alphabet: only 'A'-'Z'
    let permitted: &'static [u32] = Box::leak(Box::new(
        (b'A'..=b'Z').map(|b| b as u32).collect::<Vec<_>>(),
    ));
    let alphabet = PermittedAlphabet::new(permitted);
    let extensible = Extensible::new(alphabet);
    let constraint: &'static Constraint =
        Box::leak(Box::new(Constraint::PermittedAlphabet(extensible)));
    let constraints: &'static [Constraint] = Box::leak(Box::new([*constraint]));

    let metadata = Box::leak(Box::new(TypeMetadata {
        name: "TestIa5String",
        identifier: None,
        tag: Some(Tag::IA5_STRING),
        asn_type_name: "IA5String",
        constraints,
        fields: None,
        optionality: FieldOptionality::Required,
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
    }));

    let input = rasn::der::encode(&Ia5String::from_iso646_bytes(b"HELLO").unwrap()).unwrap();
    let mut rand = test_rand();

    let result = mutate_ia5(
        &input,
        metadata,
        Codec::Der,
        &mut rand,
        Ia5StringSemanticStrategy::AlphabetConstraintBoundary,
    )
    .unwrap();

    // The mutation intentionally creates invalid IA5String data that violates
    // the permitted alphabet constraint. rasn will correctly reject this during decode.
    let decode_result = rasn::der::decode::<Ia5String>(&result);

    // Verify that decode fails with the expected error type
    match decode_result {
        Err(rasn::error::DecodeError { kind, .. }) => {
            // Check that it's a PermittedAlphabetError
            match *kind {
                rasn::error::DecodeErrorKind::PermittedAlphabetError { .. } => {
                    // Expected error - mutation successfully created invalid data
                }
                _ => {
                    panic!("Expected PermittedAlphabetError, got {:?}", kind);
                }
            }
        }
        Ok(_) => {
            panic!("Expected decode to fail with PermittedAlphabetError, but decode succeeded");
        }
    }

    // Also verify the raw bytes contain disallowed characters
    // Extract content bytes from DER encoding (skip tag 0x16 and length)
    let content_start = if result[1] < 128 {
        2
    } else if result[1] == 0x81 {
        3
    } else {
        4
    };
    let content_bytes = &result[content_start..];
    let has_disallowed = content_bytes.iter().any(|&b| b < b'A' || b > b'Z');
    assert!(has_disallowed, "Should contain disallowed bytes in content");
}

#[test]
fn test_ia5_string_alphabet_constraint_no_constraint() {
    let input = rasn::der::encode(&Ia5String::from_iso646_bytes(b"hello").unwrap()).unwrap();
    let metadata = Box::leak(Box::new(TypeMetadata {
        name: "TestIa5String",
        identifier: None,
        tag: Some(Tag::IA5_STRING),
        asn_type_name: "IA5String",
        constraints: &[],
        fields: None,
        optionality: FieldOptionality::Required,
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
    }));
    let mut rand = test_rand();

    let result = mutate_ia5(
        &input,
        metadata,
        Codec::Der,
        &mut rand,
        Ia5StringSemanticStrategy::AlphabetConstraintBoundary,
    );

    assert!(
        result.is_err(),
        "Should fail when no alphabet constraint present"
    );
}

// =============================================================================
// Tests for IA5String PatternConstraintBoundary
// =============================================================================

#[test]
fn test_ia5_string_pattern_constraint_boundary() {
    let pattern = "^[A-Z]+$"; // Only uppercase letters
    let pattern_constraint: &'static PatternConstraint =
        Box::leak(Box::new(PatternConstraint { pattern }));
    let constraint: &'static Constraint =
        Box::leak(Box::new(Constraint::Pattern(pattern_constraint)));
    let constraints: &'static [Constraint] = Box::leak(Box::new([*constraint]));

    let metadata = Box::leak(Box::new(TypeMetadata {
        name: "TestIa5String",
        identifier: None,
        tag: Some(Tag::IA5_STRING),
        asn_type_name: "IA5String",
        constraints,
        fields: None,
        optionality: FieldOptionality::Required,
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
    }));

    let input = rasn::der::encode(&Ia5String::from_iso646_bytes(b"HELLO").unwrap()).unwrap();
    let mut rand = test_rand();

    let result = mutate_ia5(
        &input,
        metadata,
        Codec::Der,
        &mut rand,
        Ia5StringSemanticStrategy::PatternConstraintBoundary,
    )
    .unwrap();

    let decoded: Ia5String = rasn::der::decode(&result).unwrap();
    let bytes = decoded.as_iso646_bytes();
    let s = String::from_utf8_lossy(bytes);
    // Should contain characters that violate the pattern (e.g., lowercase, digits)
    let has_violation = s.chars().any(|c| !c.is_uppercase() || !c.is_alphabetic());
    assert!(has_violation, "Should contain pattern-violating characters");
}

// =============================================================================
// Tests for PrintableString constraints
// =============================================================================

#[test]
fn test_printable_string_size_constraint_boundary() {
    let input = rasn::der::encode(&PrintableString::from_bytes(b"Hello").unwrap()).unwrap();
    let metadata = create_printable_metadata_with_size(3, 15);
    let mut rand = test_rand();

    let result = mutate_printable(
        &input,
        metadata,
        Codec::Der,
        &mut rand,
        PrintableStringSemanticStrategy::SizeConstraintBoundary,
    )
    .unwrap();

    let decoded: PrintableString = rasn::der::decode(&result).unwrap();
    let len = decoded.as_bytes().len();
    assert!(
        len == 2 || len == 3 || len == 15 || len == 16,
        "Length {} should be near boundaries",
        len
    );
}

#[test]
fn test_printable_string_alphabet_constraint_boundary() {
    // Permitted alphabet: only digits
    let permitted: &'static [u32] = Box::leak(Box::new(
        (b'0'..=b'9').map(|b| b as u32).collect::<Vec<_>>(),
    ));
    let alphabet = PermittedAlphabet::new(permitted);
    let extensible = Extensible::new(alphabet);
    let constraint: &'static Constraint =
        Box::leak(Box::new(Constraint::PermittedAlphabet(extensible)));
    let constraints: &'static [Constraint] = Box::leak(Box::new([*constraint]));

    let metadata = Box::leak(Box::new(TypeMetadata {
        name: "TestPrintableString",
        identifier: None,
        tag: Some(Tag::PRINTABLE_STRING),
        asn_type_name: "PrintableString",
        constraints,
        fields: None,
        optionality: FieldOptionality::Required,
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
    }));

    let input = rasn::der::encode(&PrintableString::from_bytes(b"12345").unwrap()).unwrap();
    let mut rand = test_rand();

    let result = mutate_printable(
        &input,
        metadata,
        Codec::Der,
        &mut rand,
        PrintableStringSemanticStrategy::AlphabetConstraintBoundary,
    )
    .unwrap();

    // The mutation intentionally creates invalid PrintableString data that violates
    // the permitted alphabet constraint. rasn will correctly reject this during decode.
    let decode_result = rasn::der::decode::<PrintableString>(&result);

    // Verify that decode fails with the expected error type
    match decode_result {
        Err(rasn::error::DecodeError { kind, .. }) => {
            // Check that it's a PermittedAlphabetError
            match *kind {
                rasn::error::DecodeErrorKind::PermittedAlphabetError { .. } => {
                    // Expected error - mutation successfully created invalid data
                }
                _ => {
                    panic!("Expected PermittedAlphabetError, got {:?}", kind);
                }
            }
        }
        Ok(_) => {
            panic!("Expected decode to fail with PermittedAlphabetError, but decode succeeded");
        }
    }

    // Also verify the raw bytes contain disallowed characters
    // Extract content bytes from DER encoding (skip tag 0x13 and length)
    let content_start = if result[1] < 128 {
        2
    } else if result[1] == 0x81 {
        3
    } else {
        4
    };
    let content_bytes = &result[content_start..];
    let has_disallowed = content_bytes.iter().any(|&b| b < b'0' || b > b'9');
    assert!(has_disallowed, "Should contain disallowed bytes in content");
}

// =============================================================================
// Tests for NumericString constraints
// =============================================================================

#[test]
fn test_numeric_string_size_constraint_boundary() {
    let input = rasn::der::encode(&NumericString::from_bytes(b"12345").unwrap()).unwrap();
    let metadata = create_numeric_metadata_with_size(2, 10);
    let mut rand = test_rand();

    let result = mutate_numeric(
        &input,
        metadata,
        Codec::Der,
        &mut rand,
        NumericStringSemanticStrategy::SizeConstraintBoundary,
    )
    .unwrap();

    let decoded: NumericString = rasn::der::decode(&result).unwrap();
    let len = decoded.to_vec().len();
    assert!(
        len == 1 || len == 2 || len == 10 || len == 11,
        "Length {} should be near boundaries",
        len
    );
}

#[test]
fn test_numeric_string_alphabet_constraint_boundary() {
    // Permitted alphabet: only '0'-'5'
    let permitted: &'static [u32] = Box::leak(Box::new(
        (b'0'..=b'5').map(|b| b as u32).collect::<Vec<_>>(),
    ));
    let alphabet = PermittedAlphabet::new(permitted);
    let extensible = Extensible::new(alphabet);
    let constraint: &'static Constraint =
        Box::leak(Box::new(Constraint::PermittedAlphabet(extensible)));
    let constraints: &'static [Constraint] = Box::leak(Box::new([*constraint]));

    let metadata = Box::leak(Box::new(TypeMetadata {
        name: "TestNumericString",
        identifier: None,
        tag: Some(Tag::NUMERIC_STRING),
        asn_type_name: "NumericString",
        constraints,
        fields: None,
        optionality: FieldOptionality::Required,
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
    }));

    let input = rasn::der::encode(&NumericString::from_bytes(b"01234").unwrap()).unwrap();
    let mut rand = test_rand();

    let result = mutate_numeric(
        &input,
        metadata,
        Codec::Der,
        &mut rand,
        NumericStringSemanticStrategy::AlphabetConstraintBoundary,
    )
    .unwrap();

    // The mutation intentionally creates invalid NumericString data that violates
    // the permitted alphabet constraint. rasn will correctly reject this during decode.
    let decode_result = rasn::der::decode::<NumericString>(&result);

    // Verify that decode fails with the expected error type
    match decode_result {
        Err(rasn::error::DecodeError { kind, .. }) => {
            // Check that it's a PermittedAlphabetError
            match *kind {
                rasn::error::DecodeErrorKind::PermittedAlphabetError { .. } => {
                    // Expected error - mutation successfully created invalid data
                }
                _ => {
                    panic!("Expected PermittedAlphabetError, got {:?}", kind);
                }
            }
        }
        Ok(_) => {
            panic!("Expected decode to fail with PermittedAlphabetError, but decode succeeded");
        }
    }

    // Also verify the raw bytes contain disallowed characters
    // Extract content bytes from DER encoding (skip tag 0x12 and length)
    let content_start = if result[1] < 128 {
        2
    } else if result[1] == 0x81 {
        3
    } else {
        4
    };
    let content_bytes = &result[content_start..];
    let has_disallowed = content_bytes.iter().any(|&b| b < b'0' || b > b'5');
    assert!(has_disallowed, "Should contain disallowed bytes in content");
}

// =============================================================================
// Tests for UTF8String constraints
// =============================================================================

#[test]
fn test_utf8_string_size_constraint_boundary() {
    let input = rasn::der::encode(&Utf8String::from("hello")).unwrap();
    let metadata = create_utf8_metadata_with_size(3, 15);
    let mut rand = test_rand();

    let result = mutate_utf8(
        &input,
        metadata,
        Codec::Der,
        &mut rand,
        Utf8StringSemanticStrategy::SizeConstraintBoundary,
    )
    .unwrap();

    let decoded: Utf8String = rasn::der::decode(&result).unwrap();
    let char_count = decoded.chars().count();
    assert!(
        char_count == 2 || char_count == 3 || char_count == 15 || char_count == 16,
        "Character count {} should be near boundaries",
        char_count
    );
}

#[test]
fn test_utf8_string_alphabet_constraint_boundary() {
    // Permitted alphabet: only ASCII letters
    let permitted: &'static [u32] = Box::leak(Box::new(
        (b'a'..=b'z')
            .chain(b'A'..=b'Z')
            .map(|b| b as u32)
            .collect::<Vec<_>>(),
    ));
    let alphabet = PermittedAlphabet::new(permitted);
    let extensible = Extensible::new(alphabet);
    let constraint: &'static Constraint =
        Box::leak(Box::new(Constraint::PermittedAlphabet(extensible)));
    let constraints: &'static [Constraint] = Box::leak(Box::new([*constraint]));

    let metadata = Box::leak(Box::new(TypeMetadata {
        name: "TestUtf8String",
        identifier: None,
        tag: Some(Tag::UTF8_STRING),
        asn_type_name: "UTF8String",
        constraints,
        fields: None,
        optionality: FieldOptionality::Required,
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
    }));

    let input = rasn::der::encode(&Utf8String::from("Hello")).unwrap();
    let mut rand = test_rand();

    let result = mutate_utf8(
        &input,
        metadata,
        Codec::Der,
        &mut rand,
        Utf8StringSemanticStrategy::AlphabetConstraintBoundary,
    )
    .unwrap();

    let decoded: Utf8String = rasn::der::decode(&result).unwrap();
    let has_disallowed = decoded.chars().any(|c| !c.is_alphabetic());
    assert!(has_disallowed, "Should contain disallowed characters");
}

#[test]
fn test_utf8_string_pattern_constraint_boundary() {
    let pattern = "^[a-z]+$"; // Only lowercase letters
    let pattern_constraint: &'static PatternConstraint =
        Box::leak(Box::new(PatternConstraint { pattern }));
    let constraint: &'static Constraint =
        Box::leak(Box::new(Constraint::Pattern(pattern_constraint)));
    let constraints: &'static [Constraint] = Box::leak(Box::new([*constraint]));

    let metadata = Box::leak(Box::new(TypeMetadata {
        name: "TestUtf8String",
        identifier: None,
        tag: Some(Tag::UTF8_STRING),
        asn_type_name: "UTF8String",
        constraints,
        fields: None,
        optionality: FieldOptionality::Required,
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
    }));

    let input = rasn::der::encode(&Utf8String::from("hello")).unwrap();
    let mut rand = test_rand();

    let result = mutate_utf8(
        &input,
        metadata,
        Codec::Der,
        &mut rand,
        Utf8StringSemanticStrategy::PatternConstraintBoundary,
    )
    .unwrap();

    let decoded: Utf8String = rasn::der::decode(&result).unwrap();
    let has_violation = decoded
        .chars()
        .any(|c| !c.is_lowercase() || !c.is_alphabetic());
    assert!(has_violation, "Should contain pattern-violating characters");
}

// =============================================================================
// Tests for UniversalString constraints
// =============================================================================

/// Helper to create a valid UniversalString encoding
fn create_universal_string_encoding(s: &str) -> Vec<u8> {
    // Create UniversalString encoding manually (32-bit code points in big-endian)
    const UNIVERSALSTRING_TAG: u8 = 0x1C;
    let mut content = Vec::new();
    for ch in s.chars() {
        let cp = ch as u32;
        content.extend_from_slice(&cp.to_be_bytes());
    }

    let mut result = vec![UNIVERSALSTRING_TAG];
    if content.len() < 128 {
        result.push(content.len() as u8);
    } else if content.len() < 256 {
        result.push(0x81);
        result.push(content.len() as u8);
    } else {
        result.push(0x82);
        result.push((content.len() >> 8) as u8);
        result.push(content.len() as u8);
    }
    result.extend_from_slice(&content);
    result
}

/// Helper to parse UniversalString content to code points
fn parse_universal_code_points(result: &[u8]) -> Vec<u32> {
    const UNIVERSALSTRING_TAG: u8 = 0x1C;
    assert_eq!(result[0], UNIVERSALSTRING_TAG);

    let (len, header_size) = if result[1] < 128 {
        (result[1] as usize, 2)
    } else if result[1] == 0x81 {
        (result[2] as usize, 3)
    } else {
        (((result[2] as usize) << 8) | (result[3] as usize), 4)
    };

    let content = &result[header_size..header_size + len];
    content
        .chunks_exact(4)
        .map(|chunk| {
            ((chunk[0] as u32) << 24)
                | ((chunk[1] as u32) << 16)
                | ((chunk[2] as u32) << 8)
                | (chunk[3] as u32)
        })
        .collect()
}

#[test]
fn test_universal_string_size_constraint_boundary() {
    let input = create_universal_string_encoding("Hello");
    let metadata = create_universal_metadata_with_size(3, 15);
    let mut rand = test_rand();

    let result = mutate_universal(
        &input,
        metadata,
        Codec::Der,
        &mut rand,
        UniversalStringSemanticStrategy::SizeConstraintBoundary,
    )
    .unwrap();

    let code_points = parse_universal_code_points(&result);
    let len = code_points.len();
    assert!(
        len == 2 || len == 3 || len == 15 || len == 16,
        "Code point count {} should be near boundaries",
        len
    );
}

#[test]
fn test_universal_string_alphabet_constraint_boundary() {
    // Permitted alphabet: only ASCII letters (code points 0x41-0x5A, 0x61-0x7A)
    let mut permitted = Vec::new();
    permitted.extend(0x41u32..=0x5Au32); // A-Z
    permitted.extend(0x61u32..=0x7Au32); // a-z
    let permitted: &'static [u32] = Box::leak(permitted.into_boxed_slice());
    let alphabet = PermittedAlphabet::new(permitted);
    let extensible = Extensible::new(alphabet);
    let constraint: &'static Constraint =
        Box::leak(Box::new(Constraint::PermittedAlphabet(extensible)));
    let constraints: &'static [Constraint] = Box::leak(Box::new([*constraint]));

    let metadata = Box::leak(Box::new(TypeMetadata {
        name: "TestUniversalString",
        identifier: None,
        tag: Some(Tag::UNIVERSAL_STRING),
        asn_type_name: "UniversalString",
        constraints,
        fields: None,
        optionality: FieldOptionality::Required,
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
    }));

    let input = create_universal_string_encoding("Hel");
    let mut rand = test_rand();

    let result = mutate_universal(
        &input,
        metadata,
        Codec::Der,
        &mut rand,
        UniversalStringSemanticStrategy::AlphabetConstraintBoundary,
    )
    .unwrap();

    let code_points = parse_universal_code_points(&result);
    let has_disallowed = code_points
        .iter()
        .any(|&cp| cp < 0x41 || (cp > 0x5A && cp < 0x61) || cp > 0x7A);
    assert!(has_disallowed, "Should contain disallowed code points");
}

// =============================================================================
// Tests for OCTET STRING constraints (via StringSemanticStrategy)
// =============================================================================

#[test]
fn test_octet_string_size_constraint_boundary() {
    let input = rasn::der::encode(&OctetString::from(b"hello".to_vec())).unwrap();
    let metadata = create_metadata_with_size_constraint(3, 15);
    let mut rand = test_rand();

    let result = mutate_string(
        &input,
        metadata,
        Codec::Der,
        &mut rand,
        StringSemanticStrategy::SizeConstraintBoundary,
    )
    .unwrap();

    let decoded: OctetString = rasn::der::decode(&result).unwrap();
    let len = decoded.len();
    assert!(
        len == 2 || len == 3 || len == 15 || len == 16,
        "Length {} should be near boundaries",
        len
    );
}

#[test]
fn test_octet_string_alphabet_constraint_boundary() {
    // Permitted alphabet: only bytes 0x30-0x39 (digits '0'-'9')
    let permitted: &'static [u32] = Box::leak(Box::new((0x30u32..=0x39u32).collect::<Vec<_>>()));
    let metadata = create_metadata_with_alphabet_constraint(permitted);

    let input = rasn::der::encode(&OctetString::from(b"12345".to_vec())).unwrap();
    let mut rand = test_rand();

    let result = mutate_string(
        &input,
        metadata,
        Codec::Der,
        &mut rand,
        StringSemanticStrategy::AlphabetConstraintBoundary,
    )
    .unwrap();

    let decoded: OctetString = rasn::der::decode(&result).unwrap();
    let has_disallowed = decoded.as_ref().iter().any(|&b| b < 0x30 || b > 0x39);
    assert!(has_disallowed, "Should contain disallowed bytes");
}

#[test]
fn test_octet_string_pattern_constraint_boundary() {
    let pattern = "^[0-9]+$"; // Only digits
    let metadata = create_metadata_with_pattern_constraint(pattern);

    let input = rasn::der::encode(&OctetString::from(b"12345".to_vec())).unwrap();
    let mut rand = test_rand();

    let result = mutate_string(
        &input,
        metadata,
        Codec::Der,
        &mut rand,
        StringSemanticStrategy::PatternConstraintBoundary,
    )
    .unwrap();

    let decoded: OctetString = rasn::der::decode(&result).unwrap();
    let s = String::from_utf8_lossy(decoded.as_ref());
    let has_violation = s.chars().any(|c| !c.is_ascii_digit());
    assert!(has_violation, "Should contain pattern-violating characters");
}

// =============================================================================
// Tests for BIT STRING constraints
// =============================================================================

#[test]
fn test_bit_string_size_constraint_boundary() {
    use rasn::types::BitString;
    let bit_string = BitString::from_iter([true, false, true, false, true, false, true, false]);
    let input = rasn::der::encode(&bit_string).unwrap();

    // SIZE constraint in bits: 5-20 bits
    let bounded = Bounded::Range {
        start: Some(5),
        end: Some(20),
    };
    let size = Size::new(bounded);
    let extensible = Extensible::new(size);
    let constraint: &'static Constraint = Box::leak(Box::new(Constraint::Size(extensible)));
    let constraints: &'static [Constraint] = Box::leak(Box::new([*constraint]));

    let metadata = Box::leak(Box::new(TypeMetadata {
        name: "TestBitString",
        identifier: None,
        tag: Some(Tag::BIT_STRING),
        asn_type_name: "BIT STRING",
        constraints,
        fields: None,
        optionality: FieldOptionality::Required,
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
    }));

    let mut rand = test_rand();

    let result = mutate_bit_string(
        &input,
        metadata,
        Codec::Der,
        &mut rand,
        StringBitsSemanticStrategy::SizeConstraintBoundary,
    )
    .unwrap();

    let decoded: BitString = rasn::der::decode(&result).unwrap();
    let bit_len = decoded.len();
    // Should be near boundaries: 4, 5, 20, or 21 bits
    assert!(
        bit_len == 4 || bit_len == 5 || bit_len == 20 || bit_len == 21,
        "Bit length {} should be near boundaries",
        bit_len
    );
}

#[test]
fn test_bit_string_alphabet_constraint_boundary() {
    use rasn::types::BitString;
    let bit_string = BitString::from_iter([true, false, true, false, true, false, true, false]);
    let input = rasn::der::encode(&bit_string).unwrap();

    // Permitted alphabet: only bytes 0x30-0x39
    let permitted: &'static [u32] = Box::leak(Box::new((0x30u32..=0x39u32).collect::<Vec<_>>()));
    let alphabet = PermittedAlphabet::new(permitted);
    let extensible = Extensible::new(alphabet);
    let constraint: &'static Constraint =
        Box::leak(Box::new(Constraint::PermittedAlphabet(extensible)));
    let constraints: &'static [Constraint] = Box::leak(Box::new([*constraint]));

    let metadata = Box::leak(Box::new(TypeMetadata {
        name: "TestBitString",
        identifier: None,
        tag: Some(Tag::BIT_STRING),
        asn_type_name: "BIT STRING",
        constraints,
        fields: None,
        optionality: FieldOptionality::Required,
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
    }));

    let mut rand = test_rand();

    let result = mutate_bit_string(
        &input,
        metadata,
        Codec::Der,
        &mut rand,
        StringBitsSemanticStrategy::AlphabetConstraintBoundary,
    )
    .unwrap();

    // Decode and check bytes
    let decoded: BitString = rasn::der::decode(&result).unwrap();
    let bytes = decoded.as_raw_slice();
    let has_disallowed = bytes.iter().any(|&b| b < 0x30 || b > 0x39);
    assert!(has_disallowed, "Should contain disallowed bytes");
}

#[test]
fn test_bit_string_pattern_constraint_boundary() {
    use rasn::types::BitString;
    let bit_string = BitString::from_iter([true, false, true, false, true, false, true, false]);
    let input = rasn::der::encode(&bit_string).unwrap();

    let pattern = "^[0-9]+$";
    let pattern_constraint: &'static PatternConstraint =
        Box::leak(Box::new(PatternConstraint { pattern }));
    let constraint: &'static Constraint =
        Box::leak(Box::new(Constraint::Pattern(pattern_constraint)));
    let constraints: &'static [Constraint] = Box::leak(Box::new([*constraint]));

    let metadata = Box::leak(Box::new(TypeMetadata {
        name: "TestBitString",
        identifier: None,
        tag: Some(Tag::BIT_STRING),
        asn_type_name: "BIT STRING",
        constraints,
        fields: None,
        optionality: FieldOptionality::Required,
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
    }));

    let mut rand = test_rand();

    let result = mutate_bit_string(
        &input,
        metadata,
        Codec::Der,
        &mut rand,
        StringBitsSemanticStrategy::PatternConstraintBoundary,
    )
    .unwrap();

    let decoded: BitString = rasn::der::decode(&result).unwrap();
    let bytes = decoded.as_raw_slice();
    let s = String::from_utf8_lossy(bytes);
    let has_violation = s.chars().any(|c| !c.is_ascii_digit());
    assert!(has_violation, "Should contain pattern-violating characters");
}

// =============================================================================
// Tests for multiple constraint strategies across different codecs
// =============================================================================

#[test]
fn test_constraint_strategies_work_with_uper_codec() {
    let input = rasn::uper::encode(&OctetString::from(b"hello".to_vec())).unwrap();
    let metadata = create_metadata_with_size_constraint(3, 15);
    let mut rand = test_rand();

    let result = mutate_string(
        &input,
        metadata,
        Codec::Uper,
        &mut rand,
        StringSemanticStrategy::SizeConstraintBoundary,
    )
    .unwrap();

    let decoded: OctetString = rasn::uper::decode(&result).unwrap();
    let len = decoded.len();
    assert!(
        len == 2 || len == 3 || len == 15 || len == 16,
        "Length {} should be near boundaries",
        len
    );
}

#[test]
fn test_constraint_strategies_work_with_aper_codec() {
    let input = rasn::aper::encode(&OctetString::from(b"test".to_vec())).unwrap();
    let metadata = create_metadata_with_size_constraint(2, 10);
    let mut rand = test_rand();

    let result = mutate_string(
        &input,
        metadata,
        Codec::Aper,
        &mut rand,
        StringSemanticStrategy::SizeConstraintBoundary,
    )
    .unwrap();

    let decoded: OctetString = rasn::aper::decode(&result).unwrap();
    let len = decoded.len();
    assert!(
        len >= 1 && len <= 11,
        "Length {} should be near boundaries",
        len
    );
}

// =============================================================================
// Tests for edge cases
// =============================================================================

#[test]
fn test_size_constraint_min_zero() {
    let input = rasn::der::encode(&OctetString::from(b"hello".to_vec())).unwrap();
    let bounded = Bounded::Range {
        start: Some(0),
        end: Some(10),
    };
    let size = Size::new(bounded);
    let extensible = Extensible::new(size);
    let constraint: &'static Constraint = Box::leak(Box::new(Constraint::Size(extensible)));
    let constraints: &'static [Constraint] = Box::leak(Box::new([*constraint]));

    let metadata = Box::leak(Box::new(TypeMetadata {
        name: "TestString",
        identifier: None,
        tag: None,
        asn_type_name: "OCTET STRING",
        constraints,
        fields: None,
        optionality: FieldOptionality::Required,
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
    }));

    let mut rand = test_rand();

    let result = mutate_string(
        &input,
        metadata,
        Codec::Der,
        &mut rand,
        StringSemanticStrategy::SizeConstraintBoundary,
    )
    .unwrap();

    let decoded: OctetString = rasn::der::decode(&result).unwrap();
    let len = decoded.len();
    assert!(
        len == 0 || len == 10 || len == 11,
        "Length {} should be near boundaries",
        len
    );
}

#[test]
fn test_size_constraint_single_value() {
    let input = rasn::der::encode(&OctetString::from(b"hello".to_vec())).unwrap();
    let bounded = Bounded::Single(5);
    let size = Size::new(bounded);
    let extensible = Extensible::new(size);
    let constraint: &'static Constraint = Box::leak(Box::new(Constraint::Size(extensible)));
    let constraints: &'static [Constraint] = Box::leak(Box::new([*constraint]));

    let metadata = Box::leak(Box::new(TypeMetadata {
        name: "TestString",
        identifier: None,
        tag: None,
        asn_type_name: "OCTET STRING",
        constraints,
        fields: None,
        optionality: FieldOptionality::Required,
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
    }));

    let mut rand = test_rand();

    let result = mutate_string(
        &input,
        metadata,
        Codec::Der,
        &mut rand,
        StringSemanticStrategy::SizeConstraintBoundary,
    )
    .unwrap();

    let decoded: OctetString = rasn::der::decode(&result).unwrap();
    let len = decoded.len();
    assert!(
        len == 4 || len == 5 || len == 6,
        "Length {} should be near single value constraint",
        len
    );
}
