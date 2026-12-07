use differential_harness::encodings::asn1::structural::tlv::Tlv;
use differential_harness::encodings::asn1::structural::value::*;
use libafl_bolts::rands::StdRand;
use rasn::Codec;

fn test_rand() -> StdRand {
    StdRand::with_seed(42)
}

#[test]
fn test_flip_random_bits() {
    let input = vec![0x02, 0x03, 0x01, 0x02, 0x03];

    let mut rand = test_rand();
    let mutated = flip_random_bits(&input, Codec::Der, &mut rand).unwrap();

    // Structure should be preserved
    assert_eq!(mutated[0], 0x02); // Tag
    assert_eq!(mutated[1], 0x03); // Length

    // Value should be different
    let orig_value = &input[2..];
    let mut_value = &mutated[2..];
    assert_ne!(orig_value, mut_value);
}

#[test]
fn test_flip_random_bits_changes_value() {
    let input = vec![0x02, 0x01, 0x00];

    let mut rand = test_rand();
    let mutated = flip_random_bits(&input, Codec::Der, &mut rand).unwrap();

    // Value byte should be different (some bit flipped)
    assert_ne!(mutated[2], 0x00);
}

#[test]
fn test_replace_with_random_bytes() {
    let input = vec![0x02, 0x03, 0x01, 0x02, 0x03];

    let mut rand = test_rand();
    let mutated = replace_with_random_bytes(&input, Codec::Der, &mut rand).unwrap();

    // Tag and length preserved
    assert_eq!(mutated[0], 0x02);
    assert_eq!(mutated[1], 0x03);
    assert_eq!(mutated.len(), input.len());

    // Value should be completely different
    assert_ne!(&mutated[2..], &input[2..]);
}

#[test]
fn test_replace_with_random_bytes_single_byte() {
    let input = vec![0x02, 0x01, 0x42];

    let mut rand = test_rand();
    let mutated = replace_with_random_bytes(&input, Codec::Der, &mut rand).unwrap();

    assert_eq!(mutated.len(), 3);
    assert_ne!(mutated[2], 0x42);
}

#[test]
fn test_insert_random_bytes() {
    let input = vec![0x02, 0x03, 0x01, 0x02, 0x03];

    let mut rand = test_rand();
    let mutated = insert_random_bytes(&input, Codec::Der, &mut rand).unwrap();

    // Should be longer
    assert!(mutated.len() > input.len());

    // Tag preserved
    assert_eq!(mutated[0], 0x02);

    // Length should be updated
    let tlv = Tlv::parse(&mutated).unwrap();
    assert!(tlv.value.len() > 3);
    assert!(tlv.is_valid()); // Length matches value
}

#[test]
fn test_insert_random_bytes_empty_value() {
    let input = vec![0x02, 0x00];

    let mut rand = test_rand();
    let mutated = insert_random_bytes(&input, Codec::Der, &mut rand).unwrap();

    // Should have added bytes
    assert!(mutated.len() > 2);

    let tlv = Tlv::parse(&mutated).unwrap();
    assert!(!tlv.value.is_empty());
    assert!(tlv.is_valid());
}

#[test]
fn test_delete_random_bytes() {
    let input = vec![0x02, 0x05, 0x01, 0x02, 0x03, 0x04, 0x05];

    let mut rand = test_rand();
    let mutated = delete_random_bytes(&input, Codec::Der, &mut rand).unwrap();

    // Should be shorter
    assert!(mutated.len() < input.len());

    // Tag preserved
    assert_eq!(mutated[0], 0x02);

    // Length should be updated
    let tlv = Tlv::parse(&mutated).unwrap();
    assert!(tlv.value.len() < 5);
    assert!(tlv.is_valid());
}

#[test]
fn test_delete_random_bytes_multiple_deletions() {
    let input = vec![
        0x02, 0x0A, 0x01, 0x02, 0x03, 0x04, 0x05, 0x06, 0x07, 0x08, 0x09, 0x0A,
    ];

    let mut rand = test_rand();
    let mutated = delete_random_bytes(&input, Codec::Der, &mut rand).unwrap();

    let tlv = Tlv::parse(&mutated).unwrap();
    assert!(tlv.value.len() < 10);
    assert!(!tlv.value.is_empty());
    assert!(tlv.is_valid());
}

#[test]
fn test_set_value_to_zeros() {
    let input = vec![0x02, 0x03, 0x01, 0x02, 0x03];
    let mut rand = test_rand();
    let mutated = set_value_to_zeros(&input, Codec::Der, &mut rand).unwrap();

    let tlv = Tlv::parse(&mutated).unwrap();
    assert_eq!(tlv.tag, vec![0x02]);
    assert_eq!(tlv.value, vec![0x00, 0x00, 0x00]);
}

#[test]
fn test_set_value_to_zeros_single_byte() {
    let input = vec![0x02, 0x01, 0xFF];
    let mut rand = test_rand();
    let mutated = set_value_to_zeros(&input, Codec::Der, &mut rand).unwrap();

    let tlv = Tlv::parse(&mutated).unwrap();
    assert_eq!(tlv.value, vec![0x00]);
}

#[test]
fn test_set_value_to_ones() {
    let input = vec![0x02, 0x03, 0x01, 0x02, 0x03];
    let mut rand = test_rand();
    let mutated = set_value_to_ones(&input, Codec::Der, &mut rand).unwrap();

    let tlv = Tlv::parse(&mutated).unwrap();
    assert_eq!(tlv.value, vec![0xFF, 0xFF, 0xFF]);
}

#[test]
fn test_set_value_to_ones_preserves_structure() {
    let input = vec![0x02, 0x05, 0x00, 0x11, 0x22, 0x33, 0x44];
    let mut rand = test_rand();
    let mutated = set_value_to_ones(&input, Codec::Der, &mut rand).unwrap();

    let tlv = Tlv::parse(&mutated).unwrap();
    assert_eq!(tlv.tag, vec![0x02]);
    assert_eq!(tlv.value.len(), 5);
    assert!(tlv.value.iter().all(|&b| b == 0xFF));
}

#[test]
fn test_duplicate_value_bytes() {
    let input = vec![0x02, 0x03, 0x01, 0x02, 0x03];

    let mut rand = test_rand();
    let mutated = duplicate_value_bytes(&input, Codec::Der, &mut rand).unwrap();

    // Should be longer
    assert!(mutated.len() > input.len());

    // Tag preserved
    assert_eq!(mutated[0], 0x02);

    // Length should be updated
    let tlv = Tlv::parse(&mutated).unwrap();
    assert!(tlv.value.len() > 3);
    assert!(tlv.is_valid());
}

#[test]
fn test_duplicate_value_bytes_creates_repetition() {
    let input = vec![0x02, 0x02, 0xAA, 0xBB];

    let mut rand = StdRand::with_seed(0);
    let mutated = duplicate_value_bytes(&input, Codec::Der, &mut rand).unwrap();

    // Should have duplicated some bytes
    let tlv = Tlv::parse(&mutated).unwrap();
    assert!(tlv.value.len() > 2);
}

#[test]
fn test_value_mutations_preserve_tag() {
    let input = vec![0x30, 0x03, 0x02, 0x01, 0x05]; // SEQUENCE
    let mut rand = test_rand();

    let mutations = vec![
        flip_random_bits(&input, Codec::Der, &mut rand).unwrap(),
        replace_with_random_bytes(&input, Codec::Der, &mut rand).unwrap(),
        set_value_to_zeros(&input, Codec::Der, &mut rand).unwrap(),
        set_value_to_ones(&input, Codec::Der, &mut rand).unwrap(),
    ];

    for mutated in mutations {
        assert_eq!(mutated[0], 0x30); // Tag preserved
    }
}

#[test]
fn test_value_mutations_update_length_correctly() {
    let input = vec![0x02, 0x03, 0x01, 0x02, 0x03];
    let mut rand = test_rand();

    let mutations_with_length_update = vec![
        insert_random_bytes(&input, Codec::Der, &mut rand).unwrap(),
        delete_random_bytes(&input, Codec::Der, &mut rand).unwrap(),
        duplicate_value_bytes(&input, Codec::Der, &mut rand).unwrap(),
    ];

    for mutated in mutations_with_length_update {
        let tlv = Tlv::parse(&mutated).unwrap();
        assert!(tlv.is_valid()); // Length should match value
    }
}

#[test]
fn test_all_value_mutations_on_same_input() {
    let input = vec![0x02, 0x05, 0x01, 0x02, 0x03, 0x04, 0x05];
    let mut rand = test_rand();

    // All mutations should succeed
    let _ = flip_random_bits(&input, Codec::Der, &mut rand).unwrap();
    let _ = replace_with_random_bytes(&input, Codec::Der, &mut rand).unwrap();
    let _ = insert_random_bytes(&input, Codec::Der, &mut rand).unwrap();
    let _ = delete_random_bytes(&input, Codec::Der, &mut rand).unwrap();
    let _ = set_value_to_zeros(&input, Codec::Der, &mut rand).unwrap();
    let _ = set_value_to_ones(&input, Codec::Der, &mut rand).unwrap();
    let _ = duplicate_value_bytes(&input, Codec::Der, &mut rand).unwrap();
}

#[test]
fn test_value_mutations_with_long_length() {
    // Input with long-form length: 02 81 C8 [200 bytes]
    let mut input = vec![0x02, 0x81, 0xC8];
    input.extend(vec![0x42; 200]);

    let mut rand = test_rand();

    let mutated = flip_random_bits(&input, Codec::Der, &mut rand).unwrap();
    assert_eq!(mutated[0], 0x02);
    assert_eq!(mutated[1], 0x81);
    assert_eq!(mutated[2], 0xC8);

    let tlv = Tlv::parse(&mutated).unwrap();
    assert_eq!(tlv.value.len(), 200);
}

#[test]
fn test_delete_preserves_at_least_one_byte() {
    let input = vec![0x02, 0x02, 0x01, 0x02];

    let mut rand = test_rand();
    let mutated = delete_random_bytes(&input, Codec::Der, &mut rand).unwrap();

    let tlv = Tlv::parse(&mutated).unwrap();
    assert!(!tlv.value.is_empty()); // Should keep at least one byte
}

#[test]
fn test_insert_at_boundaries() {
    let input = vec![0x02, 0x03, 0x01, 0x02, 0x03];

    // Test multiple insertions to hit different positions
    for seed in 0..10 {
        let mut rand = StdRand::with_seed(seed);
        let mutated = insert_random_bytes(&input, Codec::Der, &mut rand).unwrap();

        let tlv = Tlv::parse(&mutated).unwrap();
        assert!(tlv.value.len() > 3);
        assert!(tlv.is_valid());
    }
}

#[test]
fn test_duplicate_with_various_seeds() {
    let input = vec![0x02, 0x05, 0x11, 0x22, 0x33, 0x44, 0x55];

    for seed in 0..5 {
        let mut rand = StdRand::with_seed(seed);
        let mutated = duplicate_value_bytes(&input, Codec::Der, &mut rand).unwrap();

        let tlv = Tlv::parse(&mutated).unwrap();
        assert!(tlv.value.len() > 5);
        assert!(tlv.is_valid());
    }
}
