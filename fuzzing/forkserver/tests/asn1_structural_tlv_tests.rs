use differential_harness::encodings::asn1::structural::tlv::Tlv;
use differential_harness::encodings::asn1::MutationError;

#[test]
fn test_parse_simple_integer() {
    // INTEGER 127: 02 01 7F
    let input = vec![0x02, 0x01, 0x7F];
    let tlv = Tlv::parse(&input).unwrap();

    assert_eq!(tlv.tag, vec![0x02]);
    assert_eq!(tlv.length, vec![0x01]);
    assert_eq!(tlv.value, vec![0x7F]);
    assert_eq!(tlv.tag_class(), 0); // Universal
    assert!(!tlv.is_constructed());
    assert_eq!(tlv.tag_number(), 2); // INTEGER
    assert_eq!(tlv.content_length(), 1);
    assert!(tlv.is_valid());
}

#[test]
fn test_parse_boolean() {
    // BOOLEAN TRUE: 01 01 FF
    let input = vec![0x01, 0x01, 0xFF];
    let tlv = Tlv::parse(&input).unwrap();

    assert_eq!(tlv.tag, vec![0x01]);
    assert_eq!(tlv.length, vec![0x01]);
    assert_eq!(tlv.value, vec![0xFF]);
    assert_eq!(tlv.tag_number(), 1); // BOOLEAN
}

#[test]
fn test_parse_sequence() {
    // SEQUENCE (constructed): 30 03 02 01 05
    // SEQUENCE containing INTEGER 5
    let input = vec![0x30, 0x03, 0x02, 0x01, 0x05];
    let tlv = Tlv::parse(&input).unwrap();

    assert_eq!(tlv.tag, vec![0x30]);
    assert_eq!(tlv.length, vec![0x03]);
    assert_eq!(tlv.value, vec![0x02, 0x01, 0x05]);
    assert_eq!(tlv.tag_class(), 0); // Universal
    assert!(tlv.is_constructed());
    assert_eq!(tlv.tag_number(), 16); // SEQUENCE
    assert_eq!(tlv.content_length(), 3);
}

#[test]
fn test_parse_long_form_length() {
    // INTEGER with 200 bytes: 02 81 C8 [200 bytes of 0x01]
    let mut input = vec![0x02, 0x81, 0xC8];
    input.extend(vec![0x01; 200]);

    let tlv = Tlv::parse(&input).unwrap();

    assert_eq!(tlv.tag, vec![0x02]);
    assert_eq!(tlv.length, vec![0x81, 0xC8]);
    assert_eq!(tlv.value.len(), 200);
    assert!(tlv.value.iter().all(|&b| b == 0x01));
    assert!(tlv.is_valid());
}

#[test]
fn test_parse_very_long_length() {
    // Length requires 2 bytes: 0x0100 (256)
    let mut input = vec![0x02, 0x82, 0x01, 0x00];
    input.extend(vec![0x42; 256]);

    let tlv = Tlv::parse(&input).unwrap();

    assert_eq!(tlv.tag, vec![0x02]);
    assert_eq!(tlv.length, vec![0x82, 0x01, 0x00]);
    assert_eq!(tlv.value.len(), 256);
}

#[test]
fn test_parse_high_tag_number() {
    // Context-specific tag 100: BF 64 01 42
    // Tag: BF 64 (context, constructed, tag=100)
    // Length: 01
    // Value: 42
    let input = vec![0xBF, 0x64, 0x01, 0x42];
    let tlv = Tlv::parse(&input).unwrap();

    assert_eq!(tlv.tag, vec![0xBF, 0x64]);
    assert_eq!(tlv.length, vec![0x01]);
    assert_eq!(tlv.value, vec![0x42]);
    assert_eq!(tlv.tag_class(), 2); // Context-specific
    assert!(tlv.is_constructed());
    assert_eq!(tlv.tag_number(), 100);
}

#[test]
fn test_to_bytes_roundtrip() {
    let input = vec![0x02, 0x01, 0x7F];
    let tlv = Tlv::parse(&input).unwrap();
    let reconstructed = tlv.to_bytes();

    assert_eq!(input, reconstructed);
}

#[test]
fn test_to_bytes_roundtrip_long_length() {
    let mut input = vec![0x02, 0x81, 0xC8];
    input.extend(vec![0x01; 200]);

    let tlv = Tlv::parse(&input).unwrap();
    let reconstructed = tlv.to_bytes();

    assert_eq!(input, reconstructed);
}

#[test]
fn test_parse_empty_input() {
    let input = vec![];
    let result = Tlv::parse(&input);

    assert!(matches!(result, Err(MutationError::DecodeError)));
}

#[test]
fn test_parse_truncated_tag() {
    // High-tag-number form but incomplete
    let input = vec![0x9F, 0x84]; // Missing final byte
    let result = Tlv::parse(&input);

    assert!(matches!(result, Err(MutationError::DecodeError)));
}

#[test]
fn test_parse_truncated_length() {
    // Long form length but not enough bytes
    let input = vec![0x02, 0x82, 0x01]; // Says 2 length bytes but only 1 provided
    let result = Tlv::parse(&input);

    assert!(matches!(result, Err(MutationError::DecodeError)));
}

#[test]
fn test_parse_truncated_value() {
    // Length says 10 bytes but only 5 provided
    let input = vec![0x02, 0x0A, 0x01, 0x02, 0x03, 0x04, 0x05];
    let result = Tlv::parse(&input);

    assert!(matches!(result, Err(MutationError::DecodeError)));
}

#[test]
fn test_encode_length_short_form() {
    assert_eq!(Tlv::encode_length(0), vec![0x00]);
    assert_eq!(Tlv::encode_length(1), vec![0x01]);
    assert_eq!(Tlv::encode_length(127), vec![0x7F]);
}

#[test]
fn test_encode_length_long_form() {
    assert_eq!(Tlv::encode_length(128), vec![0x81, 0x80]);
    assert_eq!(Tlv::encode_length(200), vec![0x81, 0xC8]);
    assert_eq!(Tlv::encode_length(255), vec![0x81, 0xFF]);
    assert_eq!(Tlv::encode_length(256), vec![0x82, 0x01, 0x00]);
    assert_eq!(Tlv::encode_length(65535), vec![0x82, 0xFF, 0xFF]);
}

#[test]
fn test_is_valid_correct_length() {
    let tlv = Tlv {
        tag: vec![0x02],
        length: vec![0x03],
        value: vec![0x01, 0x02, 0x03],
    };
    assert!(tlv.is_valid());
}

#[test]
fn test_is_valid_incorrect_length() {
    let tlv = Tlv {
        tag: vec![0x02],
        length: vec![0x05], // Says 5 but only 3 bytes in value
        value: vec![0x01, 0x02, 0x03],
    };
    assert!(!tlv.is_valid());
}

#[test]
fn test_is_valid_empty_tag() {
    let tlv = Tlv {
        tag: vec![],
        length: vec![0x01],
        value: vec![0x42],
    };
    assert!(!tlv.is_valid());
}

#[test]
fn test_context_specific_tag() {
    // Context [5]: A5 03 02 01 0A
    let input = vec![0xA5, 0x03, 0x02, 0x01, 0x0A];
    let tlv = Tlv::parse(&input).unwrap();

    assert_eq!(tlv.tag_class(), 2); // Context-specific
    assert!(tlv.is_constructed());
    assert_eq!(tlv.tag_number(), 5);
}

#[test]
fn test_application_tag() {
    // Application [3]: 43 01 42
    let input = vec![0x43, 0x01, 0x42];
    let tlv = Tlv::parse(&input).unwrap();

    assert_eq!(tlv.tag_class(), 1); // Application
    assert!(!tlv.is_constructed());
    assert_eq!(tlv.tag_number(), 3);
}

#[test]
fn test_private_tag() {
    // Private [10]: EA 01 42 (constructed)
    let input = vec![0xEA, 0x01, 0x42];
    let tlv = Tlv::parse(&input).unwrap();

    assert_eq!(tlv.tag_class(), 3); // Private
    assert!(tlv.is_constructed());
    assert_eq!(tlv.tag_number(), 10);
}
