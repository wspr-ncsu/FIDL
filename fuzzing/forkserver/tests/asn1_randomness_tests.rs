use std::collections::HashSet;

use chrono::{TimeZone, Utc};
use differential_harness::encodings::asn1::{
    protocol::mutate_protocol,
    representation::{boolean, integer_padding},
    semantic::{composite, integer, real, string, string_bits, time},
    structural::mutate_structural,
    IntegerSemanticStrategy, ProtocolStrategy, RealSemanticStrategy, RepresentationStrategy,
    StringBitsSemanticStrategy, StringSemanticStrategy, StructuralStrategy, TimeSemanticStrategy,
};
use libafl_bolts::rands::StdRand;
use rasn::types::{BitString, Integer, OctetString, Tag, TypeMetadata, UtcTime};
use rasn::Codec;

fn metadata(tag: Tag, asn_type_name: &'static str) -> TypeMetadata {
    TypeMetadata {
        name: asn_type_name,
        identifier: None,
        tag: Some(tag),
        asn_type_name,
        constraints: &[],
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
    }
}

fn assert_seeded_variation<F>(name: &str, run: F)
where
    F: Fn(u64) -> Option<Vec<u8>>,
{
    assert_eq!(
        run(7),
        run(7),
        "{name} is not reproducible for a fixed seed"
    );

    let outputs: HashSet<Vec<u8>> = (0..64).filter_map(run).collect();
    assert!(
        outputs.len() > 1,
        "{name} produced fewer than two distinct successful outputs"
    );
}

#[test]
fn deterministic_integer_arms_now_vary_by_seed() {
    let metadata = metadata(Tag::INTEGER, "INTEGER");
    let input = rasn::der::encode(&Integer::from(1024)).unwrap();
    let strategies = [
        IntegerSemanticStrategy::RandomSigned,
        IntegerSemanticStrategy::RandomUnsigned,
        IntegerSemanticStrategy::Negate,
        IntegerSemanticStrategy::Double,
        IntegerSemanticStrategy::Halve,
        IntegerSemanticStrategy::Increment,
        IntegerSemanticStrategy::Decrement,
    ];

    for strategy in strategies {
        assert_seeded_variation(&format!("Integer::{strategy:?}"), |seed| {
            let mut rand = StdRand::with_seed(seed);
            integer::mutate(&input, &metadata, Codec::Der, &mut rand, strategy).ok()
        });
    }
}

#[test]
fn fixed_real_arms_now_vary_by_seed() {
    let metadata = metadata(Tag::REAL, "REAL");
    let strategies = [
        RealSemanticStrategy::PositiveInfinity,
        RealSemanticStrategy::NegativeInfinity,
        RealSemanticStrategy::PositiveZero,
        RealSemanticStrategy::NegativeZero,
        RealSemanticStrategy::NotANumber,
    ];

    for strategy in strategies {
        assert_seeded_variation(&format!("Real::{strategy:?}"), |seed| {
            let mut rand = StdRand::with_seed(seed);
            real::mutate(&[], &metadata, Codec::Der, &mut rand, strategy).ok()
        });
    }
}

#[test]
fn fixed_string_arms_now_vary_by_seed() {
    let metadata = metadata(Tag::OCTET_STRING, "OCTET STRING");
    let empty = rasn::der::encode(&OctetString::from(Vec::<u8>::new())).unwrap();
    let populated = rasn::der::encode(&OctetString::from(b"abcdef".to_vec())).unwrap();

    for (strategy, input) in [
        (StringSemanticStrategy::ControlCharNull, empty.as_slice()),
        (StringSemanticStrategy::SizeMinimum, populated.as_slice()),
        (StringSemanticStrategy::SizeEmpty, populated.as_slice()),
    ] {
        assert_seeded_variation(&format!("String::{strategy:?}"), |seed| {
            let mut rand = StdRand::with_seed(seed);
            string::mutate(input, &metadata, Codec::Der, &mut rand, strategy).ok()
        });
    }
}

#[test]
fn fixed_string_bit_arms_now_vary_by_seed() {
    let metadata = metadata(Tag::BIT_STRING, "BIT STRING");
    let value = BitString::from_iter([
        true, false, true, false, true, false, true, false, true, false, true, false, true, false,
        true, false,
    ]);
    let input = rasn::der::encode(&value).unwrap();
    let strategies = [
        StringBitsSemanticStrategy::LengthAsBits,
        StringBitsSemanticStrategy::PartialByte7Bits,
        StringBitsSemanticStrategy::PartialByte1Bit,
        StringBitsSemanticStrategy::PaddingAllZeros,
        StringBitsSemanticStrategy::PaddingAllOnes,
        StringBitsSemanticStrategy::PaddingInvalidLength,
    ];

    for strategy in strategies {
        assert_seeded_variation(&format!("StringBits::{strategy:?}"), |seed| {
            let mut rand = StdRand::with_seed(seed);
            string_bits::mutate_bit_string(&input, &metadata, Codec::Der, &mut rand, strategy).ok()
        });
    }
}

#[test]
fn timezone_and_indefinite_composite_arms_now_vary_by_seed() {
    let time_metadata = metadata(Tag::UTC_TIME, "UTCTime");
    let datetime = Utc.with_ymd_and_hms(2023, 1, 1, 12, 0, 0).unwrap();
    let time_input = rasn::der::encode(&UtcTime::from(datetime)).unwrap();
    assert_seeded_variation("Time::TimezoneFlip", |seed| {
        let mut rand = StdRand::with_seed(seed);
        time::mutate(
            &time_input,
            &time_metadata,
            Codec::Der,
            &mut rand,
            TimeSemanticStrategy::TimezoneFlip,
        )
        .ok()
    });

    let sequence = [0x30, 0x03, 0x02, 0x01, 0x05];
    assert_seeded_variation("Composite::IndefiniteLength", |seed| {
        let mut rand = StdRand::with_seed(seed);
        composite::indefinite_length(&sequence, Codec::Ber, &mut rand).ok()
    });
}

#[test]
fn fixed_representation_arms_now_vary_by_seed() {
    let integer_input = rasn::der::encode(&Integer::from(42)).unwrap();
    assert_seeded_variation("Representation::IntegerLongestEncoding", |seed| {
        let mut rand = StdRand::with_seed(seed);
        integer_padding::use_longest_encoding(&integer_input, Codec::Der, &mut rand).ok()
    });

    let boolean_input = rasn::der::encode(&true).unwrap();
    assert_seeded_variation("Representation::BooleanNonCanonical", |seed| {
        let mut rand = StdRand::with_seed(seed);
        boolean::use_non_canonical_true(&boolean_input, Codec::Der, &mut rand).ok()
    });

    let _ = RepresentationStrategy::BooleanNonCanonical;
}

#[test]
fn fixed_structural_arms_now_vary_by_seed() {
    let integer = [0x02, 0x03, 0x01, 0x02, 0x03];
    let sequence = [0x30, 0x03, 0x02, 0x01, 0x05];
    let high_tag = [0x1f, 0x81, 0x01, 0x01, 0x00];
    let cases = [
        (StructuralStrategy::TagFlipConstructed, integer.as_slice()),
        (StructuralStrategy::TagCorruptNumber, high_tag.as_slice()),
        (StructuralStrategy::LengthNonMinimal, integer.as_slice()),
        (StructuralStrategy::LengthIndefinite, sequence.as_slice()),
        (StructuralStrategy::ValueAllZeros, integer.as_slice()),
        (StructuralStrategy::ValueAllOnes, integer.as_slice()),
    ];

    for (strategy, input) in cases {
        assert_seeded_variation(&format!("Structural::{strategy:?}"), |seed| {
            let mut rand = StdRand::with_seed(seed);
            mutate_structural(input, Codec::Der, &mut rand, strategy).ok()
        });
    }
}

#[test]
fn fixed_protocol_arms_now_vary_by_seed() {
    let integer = [0x02, 0x03, 0x01, 0x02, 0x03];
    let sequence = [0x30, 0x03, 0x02, 0x01, 0x05];
    let oid = [0x06, 0x03, 0x2a, 0x03, 0x04];
    let cases = [
        (
            ProtocolStrategy::DerRequireMinimalLength,
            integer.as_slice(),
        ),
        (
            ProtocolStrategy::DerRequireDefiniteLength,
            sequence.as_slice(),
        ),
        (ProtocolStrategy::DerRequireShortestOid, oid.as_slice()),
    ];

    for (strategy, input) in cases {
        assert_seeded_variation(&format!("Protocol::{strategy:?}"), |seed| {
            let mut rand = StdRand::with_seed(seed);
            mutate_protocol(input, Codec::Der, &mut rand, strategy).ok()
        });
    }
}
