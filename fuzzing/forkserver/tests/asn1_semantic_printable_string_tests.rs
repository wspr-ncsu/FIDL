//! Integration tests for PrintableString semantic mutations
//!
//! These tests verify the PrintableString mutator correctly inserts invalid
//! characters like @, &, * that are not allowed in PrintableString.

use differential_harness::encodings::asn1::semantic::printable_string::mutate;
use differential_harness::encodings::asn1::PrintableStringSemanticStrategy;
use libafl_bolts::rands::StdRand;
use rasn::types::constraints::{Bounded, Extensible, PatternConstraint, PermittedAlphabet, Size};
use rasn::types::{Constraint, PrintableString, Tag, TypeMetadata};
use rasn::Codec;

fn test_rand() -> StdRand {
    StdRand::with_seed(42)
}

fn test_rand_with_seed(seed: u64) -> StdRand {
    StdRand::with_seed(seed)
}

fn create_test_metadata() -> &'static TypeMetadata {
    // Create metadata with all constraint types so all strategies work
    // Size constraint: 0..1000 (wide range to not interfere with other strategies)
    let size_bounded = Bounded::Range {
        start: Some(0),
        end: Some(1000),
    };
    let size = Size::new(size_bounded);
    let size_extensible = Extensible::new(size);
    let size_constraint: &'static Constraint =
        Box::leak(Box::new(Constraint::Size(size_extensible)));

    // PermittedAlphabet constraint: A-Za-z0-9 (common subset)
    let permitted: &'static [u32] = Box::leak(Box::new(
        (b'A'..=b'Z')
            .chain(b'a'..=b'z')
            .chain(b'0'..=b'9')
            .map(|b| b as u32)
            .collect::<Vec<_>>(),
    ));
    let alphabet = PermittedAlphabet::new(permitted);
    let alphabet_extensible = Extensible::new(alphabet);
    let alphabet_constraint: &'static Constraint =
        Box::leak(Box::new(Constraint::PermittedAlphabet(alphabet_extensible)));

    // Pattern constraint: alphanumeric
    let pattern_constraint: &'static PatternConstraint = Box::leak(Box::new(PatternConstraint {
        pattern: "^[A-Za-z0-9]+$",
    }));
    let pattern_constraint_wrapped: &'static Constraint =
        Box::leak(Box::new(Constraint::Pattern(pattern_constraint)));

    let constraints: &'static [Constraint] = Box::leak(Box::new([
        *size_constraint,
        *alphabet_constraint,
        *pattern_constraint_wrapped,
    ]));

    Box::leak(Box::new(TypeMetadata {
        name: "TestPrintableString",
        identifier: None,
        tag: Some(Tag::PRINTABLE_STRING),
        asn_type_name: "PrintableString",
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

/// PrintableString tag constant
const PRINTABLESTRING_TAG: u8 = 0x13;

/// Characters that are NOT allowed in PrintableString
const INVALID_CHARS: &[u8] = &[
    0x00, 0x01, 0x02, 0x03, 0x04, 0x05, 0x06, 0x07, 0x08, 0x09, 0x0A, 0x0B, 0x0C, 0x0D, 0x0E, 0x0F,
    0x10, 0x11, 0x12, 0x13, 0x14, 0x15, 0x16, 0x17, 0x18, 0x19, 0x1A, 0x1B, 0x1C, 0x1D, 0x1E, 0x1F,
    b'!', b'"', b'#', b'$', b'%', b'&', b'*', b';', b'<', b'>', b'@', b'[', b'\\', b']', b'^',
    b'_', b'`', b'{', b'|', b'}', b'~', 0x7F,
];

// =============================================================================
// Tests for InsertAtSign strategy
// =============================================================================

// =============================================================================
// Tests for InsertAmpersand strategy
// =============================================================================

// =============================================================================
// Tests for InsertAsterisk strategy
// =============================================================================

// =============================================================================
// Tests for InsertInvalidChars strategy
// =============================================================================

#[test]
fn test_insert_invalid_chars_adds_disallowed_characters() {
    let input = rasn::der::encode(&PrintableString::from_bytes(b"hello world").unwrap()).unwrap();
    let mut rand = test_rand();

    let metadata = create_test_metadata();
    let result = mutate(
        &input,
        metadata,
        Codec::Der,
        &mut rand,
        PrintableStringSemanticStrategy::InsertInvalidChars,
    )
    .unwrap();

    let len = result[1] as usize;
    let content = &result[2..2 + len];

    // Should contain at least one invalid character
    assert!(
        content.iter().any(|b| INVALID_CHARS.contains(b)),
        "Should contain at least one invalid character"
    );
}

#[test]
fn test_insert_invalid_chars_multiple_insertions() {
    let input = rasn::der::encode(&PrintableString::from_bytes(b"test data").unwrap()).unwrap();

    let mut has_multiple = false;
    for seed in 0..50 {
        let mut rand = test_rand_with_seed(seed);
        let metadata = create_test_metadata();
        let result = mutate(
            &input,
            metadata,
            Codec::Der,
            &mut rand,
            PrintableStringSemanticStrategy::InsertInvalidChars,
        )
        .unwrap();

        let len = result[1] as usize;
        let content = &result[2..2 + len];

        let invalid_count = content.iter().filter(|b| INVALID_CHARS.contains(b)).count();
        if invalid_count > 1 {
            has_multiple = true;
            break;
        }
    }

    assert!(
        has_multiple,
        "Should be able to insert multiple invalid characters"
    );
}

#[test]
fn test_insert_invalid_chars_variety() {
    let input = rasn::der::encode(&PrintableString::from_bytes(b"test").unwrap()).unwrap();

    let mut found_chars: Vec<u8> = Vec::new();
    for seed in 0..100 {
        let mut rand = test_rand_with_seed(seed);
        let metadata = create_test_metadata();
        let result = mutate(
            &input,
            metadata,
            Codec::Der,
            &mut rand,
            PrintableStringSemanticStrategy::InsertInvalidChars,
        )
        .unwrap();

        let len = result[1] as usize;
        let content = &result[2..2 + len];

        for &b in content {
            if INVALID_CHARS.contains(&b) && !found_chars.contains(&b) {
                found_chars.push(b);
            }
        }
    }

    assert!(
        found_chars.len() > 5,
        "Should find variety of invalid characters, got {} unique",
        found_chars.len()
    );
}

// =============================================================================
// Tests for AllInvalidChars strategy
// =============================================================================

#[test]
fn test_all_invalid_chars_replaces_all_content() {
    let input = rasn::der::encode(&PrintableString::from_bytes(b"hello").unwrap()).unwrap();
    let mut rand = test_rand();

    let metadata = create_test_metadata();
    let result = mutate(
        &input,
        metadata,
        Codec::Der,
        &mut rand,
        PrintableStringSemanticStrategy::AllInvalidChars,
    )
    .unwrap();

    let len = result[1] as usize;
    let content = &result[2..2 + len];

    // All bytes should be invalid characters
    assert!(
        content.iter().all(|b| INVALID_CHARS.contains(b)),
        "All bytes should be invalid characters"
    );
}

#[test]
fn test_all_invalid_chars_preserves_length() {
    let input = rasn::der::encode(&PrintableString::from_bytes(b"12345").unwrap()).unwrap();
    let mut rand = test_rand();

    let metadata = create_test_metadata();
    let result = mutate(
        &input,
        metadata,
        Codec::Der,
        &mut rand,
        PrintableStringSemanticStrategy::AllInvalidChars,
    )
    .unwrap();

    let len = result[1] as usize;
    assert_eq!(len, 5, "Should preserve original length");
}

// =============================================================================
// Empty string handling tests
// =============================================================================

#[test]
fn test_empty_string_generates_content() {
    let input = rasn::der::encode(&PrintableString::from_bytes(b"").unwrap()).unwrap();
    let mut rand = test_rand();

    let metadata = create_test_metadata();
    let result = mutate(
        &input,
        metadata,
        Codec::Der,
        &mut rand,
        PrintableStringSemanticStrategy::InsertInvalidChars,
    )
    .unwrap();

    let len = result[1] as usize;
    assert!(len > 0, "Should generate content for empty string");
}

#[test]
fn test_empty_string_all_invalid() {
    let input = rasn::der::encode(&PrintableString::from_bytes(b"").unwrap()).unwrap();
    let mut rand = test_rand();

    let metadata = create_test_metadata();
    let result = mutate(
        &input,
        metadata,
        Codec::Der,
        &mut rand,
        PrintableStringSemanticStrategy::AllInvalidChars,
    )
    .unwrap();

    let len = result[1] as usize;
    assert!(len == 0, "Should not add content");
}

// =============================================================================
// BER codec tests
// =============================================================================

#[test]
fn test_printable_string_ber_codec() {
    let input = rasn::ber::encode(&PrintableString::from_bytes(b"hello").unwrap()).unwrap();
    let mut rand = test_rand();

    let metadata = create_test_metadata();
    let result = mutate(
        &input,
        metadata,
        Codec::Ber,
        &mut rand,
        PrintableStringSemanticStrategy::AllInvalidChars,
    )
    .unwrap();

    assert_eq!(result[0], PRINTABLESTRING_TAG);

    let len = result[1] as usize;
    let content = &result[2..2 + len];
    assert!(!content.is_empty());
    assert!(content != b"hello")
}

// =============================================================================
// All strategies iterator test
// =============================================================================

#[test]
fn test_all_printable_string_strategies_produce_valid_output() {
    let input = rasn::der::encode(&PrintableString::from_bytes(b"hello world").unwrap()).unwrap();

    for strategy in PrintableStringSemanticStrategy::all() {
        let mut rand = test_rand();

        let metadata = create_test_metadata();
        let result = mutate(&input, metadata, Codec::Der, &mut rand, strategy);

        assert!(
            result.is_ok(),
            "Strategy {:?} failed to produce output",
            strategy
        );

        let bytes = result.unwrap();
        assert_eq!(
            bytes[0], PRINTABLESTRING_TAG,
            "Strategy {:?} should preserve tag",
            strategy
        );
    }
}

// =============================================================================
// Specifically disallowed characters tests
// =============================================================================

// =============================================================================
// Property-based tests
// =============================================================================

#[test]
fn test_output_always_has_correct_tlv_structure() {
    let input = rasn::der::encode(&PrintableString::from_bytes(b"test").unwrap()).unwrap();

    for seed in 0..100 {
        for strategy in PrintableStringSemanticStrategy::all() {
            let mut rand = test_rand_with_seed(seed);
            let metadata = create_test_metadata();
            let result = mutate(&input, metadata, Codec::Der, &mut rand, strategy).unwrap();

            // Verify TLV structure
            assert_eq!(
                result[0], PRINTABLESTRING_TAG,
                "Tag should be PrintableString"
            );

            // Parse length and verify content length matches
            let (len, header_size) = if result[1] < 128 {
                (result[1] as usize, 2)
            } else if result[1] == 0x81 {
                (result[2] as usize, 3)
            } else {
                (((result[2] as usize) << 8) | (result[3] as usize), 4)
            };

            assert_eq!(
                result.len(),
                header_size + len,
                "Content length should match header"
            );
        }
    }
}
