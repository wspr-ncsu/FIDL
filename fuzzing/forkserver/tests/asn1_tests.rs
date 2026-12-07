use differential_harness::encodings::asn1::*;
use rasn::Codec;

#[test]
fn test_parse_codec_uper() {
    assert!(matches!(parse_codec("uper"), Ok(Codec::Uper)));
    assert!(matches!(parse_codec("UPER"), Ok(Codec::Uper)));
    assert!(matches!(parse_codec("Uper"), Ok(Codec::Uper)));
    assert!(matches!(parse_codec("uPeR"), Ok(Codec::Uper)));
}

#[test]
fn test_parse_codec_aper() {
    assert!(matches!(parse_codec("aper"), Ok(Codec::Aper)));
    assert!(matches!(parse_codec("APER"), Ok(Codec::Aper)));
    assert!(matches!(parse_codec("Aper"), Ok(Codec::Aper)));
    assert!(matches!(parse_codec("ApEr"), Ok(Codec::Aper)));
}

#[test]
fn test_parse_codec_ber() {
    assert!(matches!(parse_codec("ber"), Ok(Codec::Ber)));
    assert!(matches!(parse_codec("BER"), Ok(Codec::Ber)));
    assert!(matches!(parse_codec("Ber"), Ok(Codec::Ber)));
    assert!(matches!(parse_codec("BeR"), Ok(Codec::Ber)));
}

#[test]
fn test_parse_codec_der() {
    assert!(matches!(parse_codec("der"), Ok(Codec::Der)));
    assert!(matches!(parse_codec("DER"), Ok(Codec::Der)));
    assert!(matches!(parse_codec("Der"), Ok(Codec::Der)));
    assert!(matches!(parse_codec("DeR"), Ok(Codec::Der)));
}

#[test]
fn test_parse_codec_invalid() {
    assert!(parse_codec("invalid").is_err());
    assert!(parse_codec("").is_err());
    assert!(parse_codec("uper ").is_err()); // trailing space
    assert!(parse_codec(" uper").is_err()); // leading space
}

#[test]
fn test_parse_codec_error_message() {
    let err = parse_codec("invalid").unwrap_err();
    assert!(err.contains("Unsupported codec"));
    assert!(err.contains("invalid"));
}

#[test]
fn test_asn1_config_creation() {
    let config = Asn1Config {
        type_name: "FANSAirport".to_string(),
        codec: Codec::Uper,
    };
    assert_eq!(config.type_name, "FANSAirport");
    assert!(matches!(config.codec, Codec::Uper));
}

#[test]
fn test_asn1_config_clone() {
    let config1 = Asn1Config {
        type_name: "AMFIdentifier".to_string(),
        codec: Codec::Der,
    };
    let config2 = config1.clone();
    assert_eq!(config1.type_name, config2.type_name);
    assert!(matches!(config1.codec, Codec::Der));
    assert!(matches!(config2.codec, Codec::Der));
}

#[test]
fn test_asn1_config_debug() {
    let config = Asn1Config {
        type_name: "WLANName".to_string(),
        codec: Codec::Aper,
    };
    let debug_str = format!("{:?}", config);
    assert!(debug_str.contains("WLANName"));
    assert!(debug_str.contains("Asn1Config"));
}

#[test]
fn test_asn1_config_different_codecs() {
    let codecs = vec![Codec::Aper, Codec::Ber, Codec::Der, Codec::Uper];
    for codec in codecs {
        let config = Asn1Config {
            type_name: "CellIdentity".to_string(),
            codec,
        };
        assert_eq!(config.type_name, "CellIdentity");
        // Verify codec is stored correctly
        match codec {
            Codec::Aper => assert!(matches!(config.codec, Codec::Aper)),
            Codec::Ber => assert!(matches!(config.codec, Codec::Ber)),
            Codec::Der => assert!(matches!(config.codec, Codec::Der)),
            Codec::Uper => assert!(matches!(config.codec, Codec::Uper)),
            _ => unreachable!("Unexpected codec variant"),
        }
    }
}

#[test]
fn test_validate_asn1_type_nonexistent() {
    // Test with a type that definitely doesn't exist
    let result = validate_asn1_type("DefinitelyNonExistentType12345");
    assert!(result.is_err());

    let err = result.unwrap_err();
    assert!(err.contains("DefinitelyNonExistentType12345"));
    assert!(err.contains("not found in inventory"));
    assert!(err.contains("Available types"));
    assert!(err.contains("Hint:"));
}

#[test]
fn test_validate_asn1_type_error_format() {
    // Verify error message structure
    let result = validate_asn1_type("NonExistentType");
    assert!(result.is_err());

    let err = result.unwrap_err();
    // Error should contain the type name
    assert!(err.contains("NonExistentType"));
    // Error should mention inventory
    assert!(err.contains("inventory"));
    // Error should provide hint
    assert!(err.contains("Hint"));
}

#[test]
fn test_parse_codec_with_parse_and_create_config() {
    // Integration test: parse codec and create Asn1Config
    let codec = parse_codec("uper").unwrap();
    let config = Asn1Config {
        type_name: "AMFPointer".to_string(),
        codec,
    };
    assert!(matches!(config.codec, Codec::Uper));
    assert_eq!(config.type_name, "AMFPointer");
}

#[test]
fn test_all_codec_variants() {
    // Test that we can create configs with all supported codecs
    let codec_strings = vec!["aper", "ber", "der", "uper"];
    let codec_variants = vec![Codec::Aper, Codec::Ber, Codec::Der, Codec::Uper];

    for (codec_str, expected_codec) in codec_strings.iter().zip(codec_variants.iter()) {
        let parsed = parse_codec(codec_str).unwrap();
        match expected_codec {
            Codec::Aper => assert!(matches!(parsed, Codec::Aper)),
            Codec::Ber => assert!(matches!(parsed, Codec::Ber)),
            Codec::Der => assert!(matches!(parsed, Codec::Der)),
            Codec::Uper => assert!(matches!(parsed, Codec::Uper)),
            _ => unreachable!("Unexpected codec variant"),
        }
    }
}
