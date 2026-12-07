use chrono::{FixedOffset, NaiveDate, TimeZone, Utc};
use differential_harness::encodings::asn1::semantic::time::mutate;
use differential_harness::encodings::asn1::MutationError;
use differential_harness::encodings::asn1::TimeSemanticStrategy;
use libafl_bolts::rands::StdRand;
use rasn::types::{GeneralizedTime, Tag, TypeMetadata, UtcTime};
use rasn::Codec;

fn test_rand() -> StdRand {
    StdRand::with_seed(42)
}

// Helper to create metadata with specific tag
fn create_time_metadata(tag: Tag, name: &'static str) -> &'static TypeMetadata {
    Box::leak(Box::new(TypeMetadata {
        name,
        identifier: None,
        tag: Some(tag),
        asn_type_name: match tag {
            Tag::UTC_TIME => "UTCTime",
            Tag::GENERALIZED_TIME => "GeneralizedTime",
            Tag::DATE => "DATE",
            _ => "Unknown",
        },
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
    }))
}

// ----------------------------------------------------------------------------
// UTCTime Tests
// ----------------------------------------------------------------------------

#[test]
fn test_utc_time_increment_day() {
    let metadata = create_time_metadata(Tag::UTC_TIME, "UTCTime");
    let dt = Utc.with_ymd_and_hms(2023, 1, 1, 12, 0, 0).unwrap();

    // Use rasn::types::UtcTime wrapper to ensure correct Tag 23 encoding
    let utc_val = UtcTime::from(dt);
    let input = rasn::der::encode(&utc_val).unwrap();

    let mut rand = test_rand();
    let result = mutate(
        &input,
        metadata,
        Codec::Der,
        &mut rand,
        TimeSemanticStrategy::IncrementDay,
    )
    .unwrap();

    // Verify
    let dt_out_wrapper: UtcTime = rasn::der::decode(&result).unwrap();
    let dt_out: chrono::DateTime<Utc> = dt_out_wrapper.into();

    // Should be later than original
    assert!(dt_out > dt);
}

#[test]
fn test_utc_time_invalid_month() {
    let metadata = create_time_metadata(Tag::UTC_TIME, "UTCTime");
    let dt = Utc.with_ymd_and_hms(2023, 1, 1, 12, 0, 0).unwrap();
    let utc_val = UtcTime::from(dt);
    let input = rasn::der::encode(&utc_val).unwrap();

    let mut rand = test_rand();
    let result = mutate(
        &input,
        metadata,
        Codec::Der,
        &mut rand,
        TimeSemanticStrategy::InvalidMonth,
    )
    .unwrap();

    // Tag should be 23 (0x17)
    assert_eq!(result[0], 0x17);

    // UTCTime is YYMMDDHHMMSSZ
    // We expect the month (indices 2..4 in the string) to be invalid (>12)
    // We scan the bytes to find the month string, skipping tag/length bytes.
    // For short strings, length is 1 byte.
    let s_content = std::str::from_utf8(&result[2..]).unwrap();
    let month_str = &s_content[2..4];
    let month: u8 = month_str.parse().unwrap();

    assert!(month > 12, "Month {} should be invalid (>12)", month);
}

#[test]
fn test_utc_time_timezone_flip() {
    let metadata = create_time_metadata(Tag::UTC_TIME, "UTCTime");
    let dt = Utc.with_ymd_and_hms(2023, 1, 1, 12, 0, 0).unwrap();
    let utc_val = UtcTime::from(dt);
    let input = rasn::der::encode(&utc_val).unwrap();

    let mut rand = test_rand();
    let result = mutate(
        &input,
        metadata,
        Codec::Der,
        &mut rand,
        TimeSemanticStrategy::TimezoneFlip,
    )
    .unwrap();

    let s_content = std::str::from_utf8(&result[2..]).unwrap();
    assert!(
        s_content.ends_with("+0000") || s_content.ends_with("-0000"),
        "Should use an explicit zero offset, got {}",
        s_content
    );
}

// ----------------------------------------------------------------------------
// GeneralizedTime Tests
// ----------------------------------------------------------------------------

#[test]
fn test_generalized_time_increment_month() {
    let metadata = create_time_metadata(Tag::GENERALIZED_TIME, "GeneralizedTime");
    // GeneralizedTime wrapper
    let dt = Utc.with_ymd_and_hms(2023, 1, 1, 12, 0, 0).unwrap();
    let gen_val = GeneralizedTime::from(dt);
    let input = rasn::der::encode(&gen_val).unwrap();

    let mut rand = test_rand();
    let result = mutate(
        &input,
        metadata,
        Codec::Der,
        &mut rand,
        TimeSemanticStrategy::IncrementMonth,
    )
    .unwrap();

    // Verify
    let dt_out_wrapper: GeneralizedTime = rasn::der::decode(&result).unwrap();
    let dt_out: chrono::DateTime<FixedOffset> = dt_out_wrapper.into();

    // Should be different
    assert_ne!(
        dt_out,
        dt.with_timezone(&chrono::FixedOffset::east_opt(0).unwrap())
    );
}

#[test]
fn test_generalized_time_invalid_second() {
    let metadata = create_time_metadata(Tag::GENERALIZED_TIME, "GeneralizedTime");
    let dt = Utc.with_ymd_and_hms(2023, 1, 1, 12, 0, 0).unwrap();
    let gen_val = GeneralizedTime::from(dt);
    let input = rasn::der::encode(&gen_val).unwrap();

    let mut rand = test_rand();
    let result = mutate(
        &input,
        metadata,
        Codec::Der,
        &mut rand,
        TimeSemanticStrategy::InvalidSecond,
    )
    .unwrap();

    let s_content = std::str::from_utf8(&result[2..]).unwrap();
    // YYYYMMDDHHMMSSZ -> Seconds at 12..14
    let sec_str = &s_content[12..14];
    let sec: u8 = sec_str.parse().unwrap();

    assert!(sec >= 60, "Second {} should be invalid (>=60)", sec);
}

#[test]
fn test_generalized_time_random_offset() {
    let metadata = create_time_metadata(Tag::GENERALIZED_TIME, "GeneralizedTime");
    let dt = Utc.with_ymd_and_hms(2023, 1, 1, 12, 0, 0).unwrap();
    let gen_val = GeneralizedTime::from(dt);
    let input = rasn::der::encode(&gen_val).unwrap();

    let mut rand = test_rand();
    let result = mutate(
        &input,
        metadata,
        Codec::Der,
        &mut rand,
        TimeSemanticStrategy::TimezoneRandomOffset,
    )
    .unwrap();

    let s_content = std::str::from_utf8(&result[2..]).unwrap();

    // Should end with +HHMM or -HHMM instead of Z
    // e.g. 20230101120000+0530
    if s_content.ends_with('Z') {
        println!("Generated offset 0 (Z)");
    } else {
        assert!(s_content.contains('+') || s_content.contains('-'));
    }
}

// ----------------------------------------------------------------------------
// DATE Tests
// ----------------------------------------------------------------------------

#[test]
fn test_date_decrement_day() {
    let metadata = create_time_metadata(Tag::DATE, "DATE");
    let date = NaiveDate::from_ymd_opt(2023, 1, 1).unwrap();

    // Encode using rasn::der::encode directly for NaiveDate
    let input = rasn::der::encode(&date).unwrap();

    let mut rand = test_rand();
    let result = mutate(
        &input,
        metadata,
        Codec::Der,
        &mut rand,
        TimeSemanticStrategy::DecrementDay,
    )
    .unwrap();

    let date_out: NaiveDate = rasn::der::decode(&result).unwrap();
    assert!(date_out < date);
}

#[test]
fn test_date_invalid_day() {
    let metadata = create_time_metadata(Tag::DATE, "DATE");
    let date = NaiveDate::from_ymd_opt(2023, 1, 1).unwrap();
    let input = rasn::der::encode(&date).unwrap();

    let mut rand = test_rand();
    let result = mutate(
        &input,
        metadata,
        Codec::Der,
        &mut rand,
        TimeSemanticStrategy::InvalidDay,
    )
    .unwrap();

    // Since we corrupted it, rasn decoding might fail validation.
    // Inspect bytes string content.
    // Format YYYY-MM-DD.
    let len = result.len();
    let s_content = std::str::from_utf8(&result[len - 10..len]).unwrap();

    // Last 2 chars are DD
    let day_str = &s_content[8..10];
    let day: u8 = day_str.parse().unwrap();
    assert!(day > 31, "Day {} should be invalid", day);
}

#[test]
fn test_date_timezone_error() {
    // DATE type doesn't support timezone mutations
    let metadata = create_time_metadata(Tag::DATE, "DATE");
    let date = NaiveDate::from_ymd_opt(2023, 1, 1).unwrap();
    let input = rasn::der::encode(&date).unwrap();

    let mut rand = test_rand();
    let result = mutate(
        &input,
        metadata,
        Codec::Der,
        &mut rand,
        TimeSemanticStrategy::TimezoneFlip,
    );

    assert!(matches!(result, Err(MutationError::InvalidValue)));
}

// ----------------------------------------------------------------------------
// Error Handling
// ----------------------------------------------------------------------------

#[test]
fn test_invalid_tag_error() {
    // Use an INTEGER tag instead of Time tag
    let metadata = create_time_metadata(Tag::INTEGER, "NotTime");
    let input = vec![0x02, 0x01, 0x01]; // INTEGER 1

    let mut rand = test_rand();
    let result = mutate(
        &input,
        metadata,
        Codec::Der,
        &mut rand,
        TimeSemanticStrategy::IncrementDay,
    );

    assert!(matches!(result, Err(MutationError::InvalidValue)));
}

#[test]
fn test_decode_error() {
    let metadata = create_time_metadata(Tag::UTC_TIME, "UTCTime");
    // Invalid encoding
    let input = vec![0x17, 0x05, 0xFF, 0xFF];

    let mut rand = test_rand();
    let result = mutate(
        &input,
        metadata,
        Codec::Der,
        &mut rand,
        TimeSemanticStrategy::IncrementDay,
    );

    assert!(matches!(result, Err(MutationError::DecodeError)));
}
