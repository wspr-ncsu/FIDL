//! Integration tests for UTF8String semantic mutations
//!
//! These tests verify the UTF8String mutator correctly inserts various
//! Unicode characters including emojis, combining characters, and RTL controls.

use differential_harness::encodings::asn1::semantic::utf8_string::mutate;
use differential_harness::encodings::asn1::Utf8StringSemanticStrategy;
use libafl_bolts::rands::StdRand;
use rasn::types::constraints::{Bounded, Extensible, PatternConstraint, PermittedAlphabet, Size};
use rasn::types::{Constraint, Tag, TypeMetadata, Utf8String};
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

    // PermittedAlphabet constraint: A-Za-z (alphabetic only)
    let permitted: &'static [u32] = Box::leak(Box::new(
        (b'A'..=b'Z')
            .chain(b'a'..=b'z')
            .map(|b| b as u32)
            .collect::<Vec<_>>(),
    ));
    let alphabet = PermittedAlphabet::new(permitted);
    let alphabet_extensible = Extensible::new(alphabet);
    let alphabet_constraint: &'static Constraint =
        Box::leak(Box::new(Constraint::PermittedAlphabet(alphabet_extensible)));

    // Pattern constraint: alphabetic only
    let pattern_constraint: &'static PatternConstraint = Box::leak(Box::new(PatternConstraint {
        pattern: "^[A-Za-z]+$",
    }));
    let pattern_constraint_wrapped: &'static Constraint =
        Box::leak(Box::new(Constraint::Pattern(pattern_constraint)));

    let constraints: &'static [Constraint] = Box::leak(Box::new([
        *size_constraint,
        *alphabet_constraint,
        *pattern_constraint_wrapped,
    ]));

    Box::leak(Box::new(TypeMetadata {
        name: "TestUtf8String",
        identifier: None,
        tag: Some(Tag::UTF8_STRING),
        asn_type_name: "UTF8String",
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

// =============================================================================
// Tests for InsertInterestingUnicode strategy
// =============================================================================

#[test]
fn test_insert_interesting_unicode_adds_non_ascii() {
    let input = rasn::der::encode(&Utf8String::from("hello")).unwrap();
    let mut rand = test_rand();

    let result = mutate(
        &input,
        create_test_metadata(),
        Codec::Der,
        &mut rand,
        Utf8StringSemanticStrategy::InsertInterestingUnicode,
    )
    .unwrap();

    let decoded: Utf8String = rasn::der::decode(&result).unwrap();
    let content = decoded.to_string();

    // Should contain non-ASCII characters
    let has_non_ascii = content.chars().any(|c| c > '\u{007F}');

    assert!(has_non_ascii, "Should contain non-ASCII character");
}

#[test]
fn test_insert_interesting_unicode_multiple_insertions_possible() {
    let input = rasn::der::encode(&Utf8String::from("test")).unwrap();

    let mut has_multiple = false;
    for seed in 0..50 {
        let mut rand = test_rand_with_seed(seed);
        let result = mutate(
            &input,
            create_test_metadata(),
            Codec::Der,
            &mut rand,
            Utf8StringSemanticStrategy::InsertInterestingUnicode,
        )
        .unwrap();
        let decoded: Utf8String = rasn::der::decode(&result).unwrap();

        // Count non-ASCII characters
        let count = decoded.chars().filter(|&c| c as u32 > 127).count();
        if count > 1 {
            has_multiple = true;
            break;
        }
    }

    assert!(
        has_multiple,
        "Should be able to insert multiple interesting characters"
    );
}

#[test]
fn test_insert_interesting_unicode_empty_string() {
    let input = rasn::der::encode(&Utf8String::from("")).unwrap();
    let mut rand = test_rand();

    let result = mutate(
        &input,
        create_test_metadata(),
        Codec::Der,
        &mut rand,
        Utf8StringSemanticStrategy::InsertInterestingUnicode,
    )
    .unwrap();

    let decoded: Utf8String = rasn::der::decode(&result).unwrap();
    assert!(
        !decoded.is_empty(),
        "Should have added character to empty string"
    );
}

#[test]
fn test_insert_interesting_unicode_coverage() {
    // Run enough times to likely hit different categories
    let input = rasn::der::encode(&Utf8String::from("hello")).unwrap();

    let mut has_emoji = false;
    let mut has_combining = false;
    let mut has_zero_width = false;
    let mut has_private_use = false;

    for seed in 0..100 {
        let mut rand = test_rand_with_seed(seed);
        let result = mutate(
            &input,
            create_test_metadata(),
            Codec::Der,
            &mut rand,
            Utf8StringSemanticStrategy::InsertInterestingUnicode,
        )
        .unwrap();
        let decoded: Utf8String = rasn::der::decode(&result).unwrap();
        let content = decoded.to_string();

        for c in content.chars() {
            let cp = c as u32;
            if (0x1F600..=0x1F64F).contains(&cp) {
                has_emoji = true;
            }
            if (0x0300..=0x036F).contains(&cp) {
                has_combining = true;
            }
            if ['\u{200B}', '\u{200C}', '\u{200D}', '\u{FEFF}'].contains(&c) {
                has_zero_width = true;
            }
            if (0xE000..=0xF8FF).contains(&cp) {
                has_private_use = true;
            }
        }
    }

    // Note: This is probabilistic, but with 100 iterations and uniform distribution over 6 categories,
    // the probability of missing one is extremely low.
    assert!(has_emoji, "Should eventually generate emojis");
    assert!(has_combining, "Should eventually generate combining chars");
    assert!(
        has_zero_width,
        "Should eventually generate zero width chars"
    );
    assert!(
        has_private_use,
        "Should eventually generate private use chars"
    );
}

// =============================================================================
// Tests for InsertRtlOverride strategy
// =============================================================================

#[test]
fn test_insert_rtl_override_adds_directional_control() {
    let input = rasn::der::encode(&Utf8String::from("hello")).unwrap();
    let mut rand = test_rand();

    let result = mutate(
        &input,
        create_test_metadata(),
        Codec::Der,
        &mut rand,
        Utf8StringSemanticStrategy::InsertRtlOverride,
    )
    .unwrap();

    let decoded: Utf8String = rasn::der::decode(&result).unwrap();
    let content = decoded.to_string();

    // Check for RTL override characters
    let rtl_chars = [
        '\u{202A}', '\u{202B}', '\u{202C}', '\u{202D}', '\u{202E}', '\u{2066}', '\u{2067}',
        '\u{2068}', '\u{2069}',
    ];

    let has_rtl = content.chars().any(|c| rtl_chars.contains(&c));
    assert!(has_rtl, "Should contain RTL control characters");
}

#[test]
fn test_insert_rtl_override_at_start() {
    let input = rasn::der::encode(&Utf8String::from("test")).unwrap();
    let mut rand = test_rand();

    let result = mutate(
        &input,
        create_test_metadata(),
        Codec::Der,
        &mut rand,
        Utf8StringSemanticStrategy::InsertRtlOverride,
    )
    .unwrap();

    let decoded: Utf8String = rasn::der::decode(&result).unwrap();

    // RTL control should be at the beginning
    let first_char = decoded.chars().next().unwrap();
    let rtl_chars = [
        '\u{202A}', '\u{202B}', '\u{202C}', '\u{202D}', '\u{202E}', '\u{2066}', '\u{2067}',
        '\u{2068}', '\u{2069}',
    ];

    assert!(
        rtl_chars.contains(&first_char),
        "First character should be RTL control"
    );
}

// =============================================================================
// Tests for InsertSurrogateEdge strategy
// =============================================================================

#[test]
fn test_insert_surrogate_edge_adds_boundary_chars() {
    let input = rasn::der::encode(&Utf8String::from("hello")).unwrap();
    let mut rand = test_rand();

    let result = mutate(
        &input,
        create_test_metadata(),
        Codec::Der,
        &mut rand,
        Utf8StringSemanticStrategy::InsertSurrogateEdge,
    )
    .unwrap();

    let decoded: Utf8String = rasn::der::decode(&result).unwrap();
    let content = decoded.to_string();

    // Check for edge case characters
    let edge_chars = [
        '\u{D7FF}',   // Just before surrogates
        '\u{E000}',   // Just after surrogates (PUA start)
        '\u{FFFD}',   // Replacement character
        '\u{FFFF}',   // End of BMP
        '\u{10000}',  // Start of SMP
        '\u{10FFFF}', // Maximum Unicode
    ];

    let has_edge = content.chars().any(|c| edge_chars.contains(&c));
    assert!(has_edge, "Should contain surrogate edge characters");
}

// =============================================================================
// Codec tests
// =============================================================================

#[test]
fn test_utf8_string_ber_codec() {
    let input = rasn::ber::encode(&Utf8String::from("hello")).unwrap();
    let mut rand = test_rand();

    let result = mutate(
        &input,
        create_test_metadata(),
        Codec::Ber,
        &mut rand,
        Utf8StringSemanticStrategy::InsertInterestingUnicode,
    )
    .unwrap();

    let decoded: Utf8String = rasn::ber::decode(&result).unwrap();
    assert!(decoded.chars().count() > 5);
}

#[test]
fn test_utf8_string_uper_codec() {
    let input = rasn::uper::encode(&Utf8String::from("hello")).unwrap();
    let mut rand = test_rand();

    let result = mutate(
        &input,
        create_test_metadata(),
        Codec::Uper,
        &mut rand,
        Utf8StringSemanticStrategy::InsertInterestingUnicode,
    )
    .unwrap();

    let decoded: Utf8String = rasn::uper::decode(&result).unwrap();
    assert!(decoded.chars().count() > 5);
}

#[test]
fn test_utf8_string_aper_codec() {
    let input = rasn::aper::encode(&Utf8String::from("hello")).unwrap();
    let mut rand = test_rand();

    let result = mutate(
        &input,
        create_test_metadata(),
        Codec::Aper,
        &mut rand,
        Utf8StringSemanticStrategy::InsertInterestingUnicode,
    )
    .unwrap();

    let decoded: Utf8String = rasn::aper::decode(&result).unwrap();
    assert!(decoded.chars().count() > 5);
}

// =============================================================================
// All strategies iterator test
// =============================================================================

#[test]
fn test_all_utf8_string_strategies_produce_valid_output() {
    let input = rasn::der::encode(&Utf8String::from("hello world")).unwrap();

    for strategy in Utf8StringSemanticStrategy::all() {
        let mut rand = test_rand();

        let result = mutate(
            &input,
            create_test_metadata(),
            Codec::Der,
            &mut rand,
            strategy,
        );

        assert!(
            result.is_ok(),
            "Strategy {:?} failed to produce output",
            strategy
        );

        let bytes = result.unwrap();
        let decode_result = rasn::der::decode::<Utf8String>(&bytes);
        assert!(
            decode_result.is_ok(),
            "Strategy {:?} produced invalid encoding",
            strategy
        );
    }
}

// =============================================================================
// Unicode validity tests
// =============================================================================

#[test]
fn test_all_mutations_produce_valid_utf8() {
    let input = rasn::der::encode(&Utf8String::from("test string")).unwrap();

    for seed in 0..50 {
        for strategy in Utf8StringSemanticStrategy::all() {
            let mut rand = test_rand_with_seed(seed);
            let result = mutate(
                &input,
                create_test_metadata(),
                Codec::Der,
                &mut rand,
                strategy,
            )
            .unwrap();

            let decoded: Utf8String = rasn::der::decode(&result).unwrap();

            // Should be valid UTF-8 (Rust strings guarantee this)
            let _valid_str: &str = decoded.as_ref();
        }
    }
}
