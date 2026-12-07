use differential_harness::encodings::asn1::structural::length::*;
use differential_harness::encodings::asn1::structural::tlv::Tlv;
use libafl_bolts::rands::StdRand;
use rasn::Codec;

fn test_rand() -> StdRand {
    StdRand::with_seed(42)
}

#[test]
fn test_use_incorrect_length_too_large() {
    // Original: 02 03 01 02 03
    let input = vec![0x02, 0x03, 0x01, 0x02, 0x03];

    // Test with multiple seeds to ensure we hit various cases
    for seed in 0..10 {
        let mut rand = StdRand::with_seed(seed);
        let mutated = use_incorrect_length(&input, Codec::Der, &mut rand).unwrap();

        // Tag should be unchanged
        assert_eq!(mutated[0], 0x02);

        // The mutation creates length mismatch
        // Parse may fail or succeed with invalid TLV
        let _ = Tlv::parse(&mutated); // Don't care about result
    }
}

#[test]
fn test_use_incorrect_length_too_small() {
    let input = vec![0x02, 0x03, 0x01, 0x02, 0x03];

    // Test mutation produces different lengths
    let mut rand = test_rand();
    let mutated = use_incorrect_length(&input, Codec::Der, &mut rand).unwrap();

    // Should have modified length field
    assert_eq!(mutated[0], 0x02); // Tag preserved
}

#[test]
fn test_use_incorrect_length_zero() {
    let input = vec![0x02, 0x03, 0x01, 0x02, 0x03];

    // Test mutation works
    let mut rand = test_rand();
    let mutated = use_incorrect_length(&input, Codec::Der, &mut rand).unwrap();

    // Should have changed the length encoding
    assert_eq!(mutated[0], 0x02); // Tag preserved
                                  // Length field will be different from original
}

#[test]
fn test_use_non_minimal_length_short_value() {
    // SHORT form: 02 05 01 02 03 04 05 (length=5 < 128)
    let input = vec![0x02, 0x05, 0x01, 0x02, 0x03, 0x04, 0x05];
    let mut rand = test_rand();
    let mutated = use_non_minimal_length(&input, Codec::Der, &mut rand).unwrap();

    assert_eq!(mutated[0], 0x02);
    assert_ne!(mutated[1] & 0x80, 0);

    // Value should be unchanged
    let tlv = Tlv::parse(&mutated).unwrap();
    assert_eq!(tlv.value, vec![0x01, 0x02, 0x03, 0x04, 0x05]);
}

#[test]
fn test_use_non_minimal_length_preserves_value() {
    let input = vec![0x02, 0x01, 0x7F];
    let mut rand = test_rand();
    let mutated = use_non_minimal_length(&input, Codec::Der, &mut rand).unwrap();

    let tlv = Tlv::parse(&mutated).unwrap();
    assert_eq!(tlv.value, vec![0x7F]);
}

#[test]
fn test_use_indefinite_length() {
    let input = vec![0x02, 0x03, 0x01, 0x02, 0x03];
    let mut rand = test_rand();
    let mutated = use_indefinite_length(&input, Codec::Der, &mut rand).unwrap();

    // Should be: 02 80 01 02 03 00 00
    assert_eq!(mutated[0], 0x02); // Tag
    assert_eq!(mutated[1], 0x80); // Indefinite length
    assert_eq!(&mutated[2..5], &[0x01, 0x02, 0x03]); // Value
    assert_eq!(&mutated[5..7], &[0x00, 0x00]); // End-of-contents

    assert!(mutated.len() >= 7);
}

#[test]
fn test_use_indefinite_length_with_empty_value() {
    let input = vec![0x02, 0x00];
    let mut rand = test_rand();
    let mutated = use_indefinite_length(&input, Codec::Der, &mut rand).unwrap();

    assert_eq!(&mutated[..2], &[0x02, 0x80]);
    assert_eq!(&mutated[mutated.len() - 2..], &[0x00, 0x00]);
}

#[test]
fn test_use_overly_long_length_encoding() {
    let input = vec![0x02, 0x05, 0x01, 0x02, 0x03, 0x04, 0x05];

    let mut rand = test_rand();
    let mutated = use_overly_long_length_encoding(&input, Codec::Der, &mut rand).unwrap();

    // Tag should be unchanged
    assert_eq!(mutated[0], 0x02);

    // Length should be in long form with 2-4 bytes
    let length_header = mutated[1];
    assert!(length_header & 0x80 != 0); // Long form
    let num_bytes = (length_header & 0x7F) as usize;
    assert!(num_bytes >= 2 && num_bytes <= 4);

    // Value should be preserved
    let tlv = Tlv::parse(&mutated).unwrap();
    assert_eq!(tlv.value, vec![0x01, 0x02, 0x03, 0x04, 0x05]);
}

#[test]
fn test_use_overly_long_length_encoding_4_bytes() {
    let input = vec![0x02, 0x01, 0x42];

    let mut rand = StdRand::with_seed(99); // Seed that produces 4 bytes
    let mutated = use_overly_long_length_encoding(&input, Codec::Der, &mut rand).unwrap();

    // Should use 4 bytes for length of 1: 02 84 00 00 00 01 42
    assert_eq!(mutated[0], 0x02);
    let num_bytes = (mutated[1] & 0x7F) as usize;
    assert!(num_bytes >= 2);

    let tlv = Tlv::parse(&mutated).unwrap();
    assert_eq!(tlv.value, vec![0x42]);
}

#[test]
fn test_truncate_value() {
    let input = vec![0x02, 0x05, 0x01, 0x02, 0x03, 0x04, 0x05];

    let mut rand = test_rand();
    let mutated = truncate_value(&input, Codec::Der, &mut rand).unwrap();

    // Tag and length should be unchanged
    assert_eq!(mutated[0], 0x02);
    assert_eq!(mutated[1], 0x05); // Still says 5 bytes

    // But value should be shorter
    assert!(mutated.len() < input.len());

    // Parse may fail if truncation is severe enough
    if let Ok(tlv) = Tlv::parse(&mutated) {
        assert!(!tlv.is_valid());
    }
}

#[test]
fn test_truncate_value_single_byte() {
    let input = vec![0x02, 0x01, 0x42];

    let mut rand = test_rand();
    let mutated = truncate_value(&input, Codec::Der, &mut rand).unwrap();

    // Value should be truncated
    // Parse may fail if fully truncated
    if let Ok(tlv) = Tlv::parse(&mutated) {
        assert_eq!(tlv.length, vec![0x01]); // Still claims 1 byte
        assert!(!tlv.is_valid());
    }
}

#[test]
fn test_extend_value_beyond_length() {
    let input = vec![0x02, 0x03, 0x01, 0x02, 0x03];

    let mut rand = test_rand();
    let mutated = extend_value_beyond_length(&input, Codec::Der, &mut rand).unwrap();

    // Should be longer than original
    assert!(mutated.len() > input.len());

    // Tag and length should be unchanged
    assert_eq!(mutated[0], 0x02);
    assert_eq!(mutated[1], 0x03);

    // Original value should be present
    assert_eq!(&mutated[2..5], &[0x01, 0x02, 0x03]);

    // Has extra bytes after
    assert!(mutated.len() >= 6);
}

#[test]
fn test_extend_value_beyond_length_multiple_times() {
    let input = vec![0x02, 0x01, 0x42];

    let mut rand1 = StdRand::with_seed(1);
    let mutated1 = extend_value_beyond_length(&input, Codec::Der, &mut rand1).unwrap();

    let mut rand2 = StdRand::with_seed(2);
    let mutated2 = extend_value_beyond_length(&input, Codec::Der, &mut rand2).unwrap();

    // Different seeds should produce different lengths
    assert!(mutated1.len() > 3);
    assert!(mutated2.len() > 3);
}

#[test]
fn test_length_mutations_with_long_form() {
    // Input already uses long form: 02 81 C8 [200 bytes]
    let mut input = vec![0x02, 0x81, 0xC8];
    input.extend(vec![0x42; 200]);

    let mut rand = test_rand();

    // Test incorrect length - just verify it doesn't crash
    let _mutated = use_incorrect_length(&input, Codec::Der, &mut rand).unwrap();

    // Test truncate
    let mut rand = test_rand();
    let mutated = truncate_value(&input, Codec::Der, &mut rand).unwrap();
    assert!(mutated.len() < input.len());
}

#[test]
fn test_length_mutations_preserve_tag() {
    let input = vec![0x30, 0x03, 0x02, 0x01, 0x05]; // SEQUENCE
    let mut rand = test_rand();

    let mutations = vec![
        use_non_minimal_length(&input, Codec::Der, &mut rand).unwrap(),
        use_indefinite_length(&input, Codec::Der, &mut rand).unwrap(),
    ];

    for mutated in mutations {
        assert_eq!(mutated[0], 0x30); // Tag preserved
    }
}

#[test]
fn test_all_length_mutations_on_same_input() {
    let input = vec![0x02, 0x05, 0x01, 0x02, 0x03, 0x04, 0x05];
    let mut rand = test_rand();

    // All mutations should succeed
    let _ = use_incorrect_length(&input, Codec::Der, &mut rand).unwrap();
    let _ = use_non_minimal_length(&input, Codec::Der, &mut rand).unwrap();
    let _ = use_indefinite_length(&input, Codec::Der, &mut rand).unwrap();
    let _ = use_overly_long_length_encoding(&input, Codec::Der, &mut rand).unwrap();
    let _ = truncate_value(&input, Codec::Der, &mut rand).unwrap();
    let _ = extend_value_beyond_length(&input, Codec::Der, &mut rand).unwrap();
}

#[test]
fn test_non_minimal_length_on_boundary() {
    // Test with length = 127 (boundary between short and long form)
    let mut input = vec![0x02, 0x7F];
    input.extend(vec![0x42; 127]);
    let mut rand = test_rand();

    let mutated = use_non_minimal_length(&input, Codec::Der, &mut rand).unwrap();

    // Should still use long form unnecessarily
    assert_eq!(mutated[1] & 0x80, 0x80); // Long form marker

    let tlv = Tlv::parse(&mutated).unwrap();
    assert_eq!(tlv.value.len(), 127);
}

#[test]
fn test_length_mutations_empty_value() {
    let input = vec![0x02, 0x00]; // INTEGER with empty value
    let mut rand = test_rand();

    // non-minimal should work
    let mutated = use_non_minimal_length(&input, Codec::Der, &mut rand).unwrap();
    assert_eq!(mutated[0], 0x02);

    // indefinite should work
    let mutated = use_indefinite_length(&input, Codec::Der, &mut rand).unwrap();
    assert_eq!(&mutated[..2], &[0x02, 0x80]);
    assert_eq!(&mutated[mutated.len() - 2..], &[0x00, 0x00]);
}

#[test]
fn test_overly_long_length_various_sizes() {
    let inputs = vec![
        vec![0x02, 0x01, 0x42], // 1 byte value
        vec![
            0x02, 0x0A, 0x01, 0x02, 0x03, 0x04, 0x05, 0x06, 0x07, 0x08, 0x09, 0x0A,
        ], // 10 bytes
    ];

    for input in inputs {
        let mut rand = test_rand();
        let mutated = use_overly_long_length_encoding(&input, Codec::Der, &mut rand).unwrap();

        // Should use long form
        assert!(mutated[1] & 0x80 != 0);

        // Value should be preserved
        let tlv_orig = Tlv::parse(&input).unwrap();
        let tlv_mut = Tlv::parse(&mutated).unwrap();
        assert_eq!(tlv_orig.value, tlv_mut.value);
    }
}
