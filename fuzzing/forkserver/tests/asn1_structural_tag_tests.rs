use differential_harness::encodings::asn1::structural::tag::*;
use differential_harness::encodings::asn1::structural::tlv::Tlv;
use libafl_bolts::rands::StdRand;
use rasn::Codec;

fn test_rand() -> StdRand {
    StdRand::with_seed(42)
}

#[test]
fn test_flip_constructed_bit_integer() {
    // INTEGER (primitive): 02 01 7F
    let input = vec![0x02, 0x01, 0x7F];
    let mut rand = test_rand();
    let mutated = flip_constructed_bit(&input, Codec::Der, &mut rand).unwrap();

    // Should become 22 01 7F (constructed)
    assert_eq!(mutated[0], 0x22);

    // Parse to verify structure
    let tlv = Tlv::parse(&mutated).unwrap();
    assert!(tlv.is_constructed());
    assert_eq!(tlv.value, vec![0x7F]);
}

#[test]
fn test_flip_constructed_bit_sequence() {
    // SEQUENCE (constructed): 30 03 02 01 05
    let input = vec![0x30, 0x03, 0x02, 0x01, 0x05];
    let mut rand = test_rand();
    let mutated = flip_constructed_bit(&input, Codec::Der, &mut rand).unwrap();

    // Should become 10 03 02 01 05 (primitive)
    assert_eq!(mutated[0], 0x10);

    let tlv = Tlv::parse(&mutated).unwrap();
    assert!(!tlv.is_constructed());
}

#[test]
fn test_flip_constructed_bit_roundtrip() {
    let input = vec![0x02, 0x01, 0x7F];
    let mut rand = test_rand();
    let mutated1 = flip_constructed_bit(&input, Codec::Der, &mut rand).unwrap();
    let mutated2 = flip_constructed_bit(&mutated1, Codec::Der, &mut rand).unwrap();

    let restored = Tlv::parse(&mutated2).unwrap();
    assert_eq!(restored.tag, vec![0x02]);
    assert_eq!(restored.value, vec![0x7F]);
}

#[test]
fn test_change_tag_class_universal_to_others() {
    // INTEGER (Universal): 02 01 7F
    let input = vec![0x02, 0x01, 0x7F];

    let mut rand = test_rand();
    let mutated = change_tag_class(&input, Codec::Der, &mut rand).unwrap();

    // Should have different class
    let tlv_orig = Tlv::parse(&input).unwrap();
    let tlv_mut = Tlv::parse(&mutated).unwrap();

    assert_ne!(tlv_orig.tag_class(), tlv_mut.tag_class());

    // Other fields should be unchanged
    assert_eq!(tlv_mut.length, vec![0x01]);
    assert_eq!(tlv_mut.value, vec![0x7F]);
}

#[test]
fn test_change_tag_class_preserves_constructed_bit() {
    // SEQUENCE (Universal, Constructed): 30 03 ...
    let input = vec![0x30, 0x03, 0x02, 0x01, 0x05];

    let mut rand = test_rand();
    let mutated = change_tag_class(&input, Codec::Der, &mut rand).unwrap();

    let tlv = Tlv::parse(&mutated).unwrap();
    assert!(tlv.is_constructed()); // Should still be constructed
    assert_ne!(tlv.tag_class(), 0); // Should not be Universal anymore
}

#[test]
fn test_change_tag_class_preserves_tag_number() {
    let input = vec![0x02, 0x01, 0x7F];

    let mut rand = test_rand();
    let mutated = change_tag_class(&input, Codec::Der, &mut rand).unwrap();

    let tlv_orig = Tlv::parse(&input).unwrap();
    let tlv_mut = Tlv::parse(&mutated).unwrap();

    // Tag number should be preserved (only class changes)
    assert_eq!(tlv_orig.tag_number(), tlv_mut.tag_number());
}

#[test]
fn test_corrupt_tag_number_increment() {
    let input = vec![0x02, 0x01, 0x7F]; // INTEGER (tag=2)

    let mut rand = StdRand::with_seed(0); // Seed that produces increment
    let mutated = corrupt_tag_number(&input, Codec::Der, &mut rand).unwrap();

    let tlv = Tlv::parse(&mutated).unwrap();
    let orig_tag = 2;
    let new_tag = tlv.tag_number();

    // Tag should be different
    assert_ne!(orig_tag, new_tag);
}

#[test]
fn test_corrupt_tag_number_preserves_class() {
    let input = vec![0x02, 0x01, 0x7F];

    let mut rand = test_rand();
    let mutated = corrupt_tag_number(&input, Codec::Der, &mut rand).unwrap();

    let tlv_orig = Tlv::parse(&input).unwrap();
    let tlv_mut = Tlv::parse(&mutated).unwrap();

    // Class should be preserved
    assert_eq!(tlv_orig.tag_class(), tlv_mut.tag_class());
}

#[test]
fn test_corrupt_tag_number_high_tag_form() {
    // High-tag-number form: 9F 64 01 42
    let input = vec![0x9F, 0x64, 0x01, 0x42];

    let mut rand = test_rand();
    let mutated = corrupt_tag_number(&input, Codec::Der, &mut rand).unwrap();

    // Tag bytes should be different
    let tlv_orig = Tlv::parse(&input).unwrap();
    let tlv_mut = Tlv::parse(&mutated).unwrap();

    assert_ne!(tlv_orig.tag, tlv_mut.tag);
}

#[test]
fn test_use_invalid_tag_encoding_creates_invalid() {
    let input = vec![0x02, 0x01, 0x7F];

    let mut rand = test_rand();
    let mutated = use_invalid_tag_encoding(&input, Codec::Der, &mut rand).unwrap();

    // The mutated tag should use high-tag-number form
    assert_eq!(mutated[0] & 0x1F, 0x1F);

    // Should have multiple tag bytes
    assert!(mutated.len() > input.len());
}

#[test]
fn test_use_invalid_tag_encoding_preserves_class() {
    let input = vec![0x02, 0x01, 0x7F];

    let mut rand = test_rand();
    let mutated = use_invalid_tag_encoding(&input, Codec::Der, &mut rand).unwrap();

    // First byte should preserve class bits
    let orig_class = (input[0] >> 6) & 0x03;
    let mut_class = (mutated[0] >> 6) & 0x03;

    assert_eq!(orig_class, mut_class);
}

#[test]
fn test_add_extra_tag_bytes() {
    let input = vec![0x02, 0x01, 0x7F];

    let mut rand = test_rand();
    let mutated = add_extra_tag_bytes(&input, Codec::Der, &mut rand).unwrap();

    // Should be longer (added 1-3 bytes)
    assert!(mutated.len() > input.len());
    assert!(mutated.len() >= 4); // At minimum: tag + 1 extra + length + value
    assert!(mutated.len() <= 6); // At maximum: tag + 3 extras + length + value

    // Tag should be preserved
    assert_eq!(mutated[0], 0x02);
}

#[test]
fn test_add_extra_tag_bytes_preserves_value() {
    let input = vec![0x02, 0x01, 0x7F];

    let mut rand = test_rand();
    let mutated = add_extra_tag_bytes(&input, Codec::Der, &mut rand).unwrap();

    // Original tag and value should be present somewhere
    assert_eq!(mutated[0], 0x02);
    assert_eq!(*mutated.last().unwrap(), 0x7F);
}

#[test]
fn test_tag_mutations_with_sequence() {
    // SEQUENCE: 30 03 02 01 05
    let input = vec![0x30, 0x03, 0x02, 0x01, 0x05];

    // Test flip constructed
    let mut rand = test_rand();
    let mutated = flip_constructed_bit(&input, Codec::Der, &mut rand).unwrap();
    assert_eq!(mutated[0], 0x10); // Primitive SEQUENCE (invalid)

    // Test change class
    let mutated = change_tag_class(&input, Codec::Der, &mut rand).unwrap();
    assert_ne!(mutated[0] & 0xC0, 0x00); // Not Universal anymore
}

#[test]
fn test_tag_mutations_with_context_specific() {
    // Context [5]: A5 03 02 01 0A
    let input = vec![0xA5, 0x03, 0x02, 0x01, 0x0A];

    let mut rand = test_rand();
    let mutated = flip_constructed_bit(&input, Codec::Der, &mut rand).unwrap();
    assert_eq!(mutated[0], 0x85); // Primitive context [5]

    let tlv = Tlv::parse(&mutated).unwrap();
    assert_eq!(tlv.tag_class(), 2); // Still context
    assert_eq!(tlv.tag_number(), 5); // Still tag 5
    assert!(!tlv.is_constructed()); // Now primitive
}

#[test]
fn test_all_tag_classes() {
    // Test all four tag classes
    let inputs = vec![
        vec![0x02, 0x01, 0x7F], // Universal
        vec![0x42, 0x01, 0x7F], // Application
        vec![0x82, 0x01, 0x7F], // Context
        vec![0xC2, 0x01, 0x7F], // Private
    ];

    for input in inputs {
        let tlv = Tlv::parse(&input).unwrap();
        let orig_class = tlv.tag_class();

        let mut rand = test_rand();
        let mutated = change_tag_class(&input, Codec::Der, &mut rand).unwrap();
        let tlv_mut = Tlv::parse(&mutated).unwrap();

        // Class should be different
        assert_ne!(orig_class, tlv_mut.tag_class());
    }
}

#[test]
fn test_tag_mutations_on_long_length() {
    // INTEGER with long form length: 02 81 C8 [200 bytes]
    let mut input = vec![0x02, 0x81, 0xC8];
    input.extend(vec![0x01; 200]);

    let mut rand = test_rand();
    let mutated = flip_constructed_bit(&input, Codec::Der, &mut rand).unwrap();
    assert_eq!(mutated[0], 0x22);

    let tlv = Tlv::parse(&mutated).unwrap();
    assert_eq!(tlv.value.len(), 200);
}
