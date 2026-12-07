//! Semantic mutations for TIME types
//!
//! This module implements logical value mutations for ASN.1 time types:
//! - UTCTime: 2-digit year format (YYMMDDHHMMSSZ)
//! - GeneralizedTime: 4-digit year format (YYYYMMDDHHMMSSZ)
//! - DATE: Date only (YYYY-MM-DD)
//!
//! All mutations operate on decoded values and produce validly or strategically
//! invalidly encoded results for differential testing.

use chrono::{DateTime, FixedOffset, Utc};
use libafl_bolts::rands::Rand;
use rasn::types::{Constraints, GeneralizedTime, Identifier, Tag, TypeMetadata, UtcTime};
use rasn::{AsnType, Codec, Encode, Encoder};

use crate::encodings::asn1::strategies::TimeSemanticStrategy;
use crate::encodings::asn1::{decode_with_codec, encode_with_codec, MutationError};

/// Time type classification based on ASN.1 tag
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum TimeType {
    Utc,         // UTCTime (Tag 23)
    Generalized, // GeneralizedTime (Tag 24)
    Date,        // DATE (Tag 31)
}

/// Time component for string manipulation
#[derive(Debug, Clone, Copy)]
enum TimeComponent {
    Month,
    Day,
    Hour,
    Minute,
    Second,
}

/// Apply semantic mutation to a TIME type
///
/// This function uses a hybrid approach:
/// - For valid mutations (date arithmetic): Use chrono types
/// - For invalid mutations (Feb 30, hour 25): Manipulate string representation
pub fn mutate<R: Rand>(
    input_bytes: &[u8],
    metadata: &TypeMetadata,
    codec: Codec,
    rand: &mut R,
    strategy: TimeSemanticStrategy,
) -> Result<Vec<u8>, MutationError> {
    // Determine time type from metadata tag
    let time_type = match metadata.tag {
        Some(tag) if tag == Tag::UTC_TIME => TimeType::Utc,
        Some(tag) if tag == Tag::GENERALIZED_TIME => TimeType::Generalized,
        Some(tag) if tag == Tag::DATE => TimeType::Date,
        _ => return Err(MutationError::InvalidValue),
    };

    // Route to appropriate mutation implementation
    match strategy {
        // Valid date arithmetic mutations
        TimeSemanticStrategy::IncrementDay => {
            mutate_increment_day(input_bytes, codec, rand, time_type)
        }
        TimeSemanticStrategy::DecrementDay => {
            mutate_decrement_day(input_bytes, codec, rand, time_type)
        }
        TimeSemanticStrategy::IncrementMonth => {
            mutate_increment_month(input_bytes, codec, rand, time_type)
        }

        // Invalid component mutations (string manipulation)
        TimeSemanticStrategy::InvalidMonth => {
            mutate_time_component(input_bytes, codec, time_type, TimeComponent::Month, rand)
        }
        TimeSemanticStrategy::InvalidDay => {
            mutate_time_component(input_bytes, codec, time_type, TimeComponent::Day, rand)
        }
        TimeSemanticStrategy::InvalidHour => {
            mutate_time_component(input_bytes, codec, time_type, TimeComponent::Hour, rand)
        }
        TimeSemanticStrategy::InvalidMinute => {
            mutate_time_component(input_bytes, codec, time_type, TimeComponent::Minute, rand)
        }
        TimeSemanticStrategy::InvalidSecond => {
            mutate_time_component(input_bytes, codec, time_type, TimeComponent::Second, rand)
        }

        // Timezone mutations (GeneralizedTime and UTCTime)
        TimeSemanticStrategy::TimezoneFlip => {
            mutate_timezone_flip(input_bytes, codec, rand, time_type)
        }
        TimeSemanticStrategy::TimezoneRandomOffset => {
            mutate_timezone_random(input_bytes, codec, rand, time_type)
        }
    }
}

// ============================================================================
// Valid Date Arithmetic Mutations (use chrono)
// ============================================================================

/// Add random number of days to the date
fn mutate_increment_day<R: Rand>(
    input_bytes: &[u8],
    codec: Codec,
    rand: &mut R,
    time_type: TimeType,
) -> Result<Vec<u8>, MutationError> {
    // Add 1-365 days
    let days = 1 + (rand.next() % 365) as i64;

    match time_type {
        TimeType::Utc => {
            use chrono::Duration;
            // Decode as UtcTime wrapper to handle Tag 23 correctly
            let wrapper: UtcTime = decode_with_codec(input_bytes, codec)?;
            let dt: DateTime<Utc> = wrapper.into();

            let mutated = dt + Duration::days(days);

            // Encode back using UtcTime wrapper
            encode_with_codec(&UtcTime::from(mutated), codec)
        }
        TimeType::Generalized => {
            use chrono::Duration;
            // Decode as GeneralizedTime wrapper to handle Tag 24 correctly
            let wrapper: GeneralizedTime = decode_with_codec(input_bytes, codec)?;
            let dt: DateTime<FixedOffset> = wrapper.into();

            let mutated = dt + Duration::days(days);

            encode_with_codec(&GeneralizedTime::from(mutated), codec)
        }
        TimeType::Date => {
            use chrono::{Days, NaiveDate};
            let date: NaiveDate = decode_with_codec(input_bytes, codec)?;
            let mutated = date
                .checked_add_days(Days::new(days as u64))
                .ok_or(MutationError::InvalidValue)?;
            encode_with_codec(&mutated, codec)
        }
    }
}

/// Subtract random number of days from the date
fn mutate_decrement_day<R: Rand>(
    input_bytes: &[u8],
    codec: Codec,
    rand: &mut R,
    time_type: TimeType,
) -> Result<Vec<u8>, MutationError> {
    // Subtract 1-365 days
    let days = 1 + (rand.next() % 365) as i64;

    match time_type {
        TimeType::Utc => {
            use chrono::Duration;
            let wrapper: UtcTime = decode_with_codec(input_bytes, codec)?;
            let dt: DateTime<Utc> = wrapper.into();

            let mutated = dt - Duration::days(days);

            encode_with_codec(&UtcTime::from(mutated), codec)
        }
        TimeType::Generalized => {
            use chrono::Duration;
            let wrapper: GeneralizedTime = decode_with_codec(input_bytes, codec)?;
            let dt: DateTime<FixedOffset> = wrapper.into();

            let mutated = dt - Duration::days(days);

            encode_with_codec(&GeneralizedTime::from(mutated), codec)
        }
        TimeType::Date => {
            use chrono::{Days, NaiveDate};
            let date: NaiveDate = decode_with_codec(input_bytes, codec)?;
            let mutated = date
                .checked_sub_days(Days::new(days as u64))
                .ok_or(MutationError::InvalidValue)?;
            encode_with_codec(&mutated, codec)
        }
    }
}

/// Add random number of months to the date
fn mutate_increment_month<R: Rand>(
    input_bytes: &[u8],
    codec: Codec,
    rand: &mut R,
    time_type: TimeType,
) -> Result<Vec<u8>, MutationError> {
    // Add 1-12 months
    let months = 1 + (rand.next() % 12) as i32;

    match time_type {
        TimeType::Utc => {
            let wrapper: UtcTime = decode_with_codec(input_bytes, codec)?;
            let dt: DateTime<Utc> = wrapper.into();

            let mutated = add_months_to_datetime_utc(dt, months)?;

            encode_with_codec(&UtcTime::from(mutated), codec)
        }
        TimeType::Generalized => {
            let wrapper: GeneralizedTime = decode_with_codec(input_bytes, codec)?;
            let dt: DateTime<FixedOffset> = wrapper.into();

            let mutated = add_months_to_datetime_offset(dt, months)?;

            encode_with_codec(&GeneralizedTime::from(mutated), codec)
        }
        TimeType::Date => {
            use chrono::NaiveDate;
            let date: NaiveDate = decode_with_codec(input_bytes, codec)?;
            let mutated = add_months_to_date(date, months)?;
            encode_with_codec(&mutated, codec)
        }
    }
}

/// Helper: Add months to DateTime<Utc>
fn add_months_to_datetime_utc(
    dt: chrono::DateTime<chrono::Utc>,
    months: i32,
) -> Result<chrono::DateTime<chrono::Utc>, MutationError> {
    use chrono::{Datelike, TimeZone, Timelike, Utc};

    let mut year = dt.year();
    let mut month = dt.month() as i32 + months;

    // Handle year rollover
    while month > 12 {
        month -= 12;
        year += 1;
    }
    while month < 1 {
        month += 12;
        year -= 1;
    }

    // Clamp day to valid range for target month
    let max_day = days_in_month(year, month as u32);
    let day = dt.day().min(max_day);

    Utc.with_ymd_and_hms(year, month as u32, day, dt.hour(), dt.minute(), dt.second())
        .single()
        .ok_or(MutationError::InvalidValue)
}

/// Helper: Add months to DateTime<FixedOffset>
fn add_months_to_datetime_offset(
    dt: chrono::DateTime<chrono::FixedOffset>,
    months: i32,
) -> Result<chrono::DateTime<chrono::FixedOffset>, MutationError> {
    use chrono::{Datelike, TimeZone, Timelike};

    let mut year = dt.year();
    let mut month = dt.month() as i32 + months;

    while month > 12 {
        month -= 12;
        year += 1;
    }
    while month < 1 {
        month += 12;
        year -= 1;
    }

    let max_day = days_in_month(year, month as u32);
    let day = dt.day().min(max_day);

    dt.offset()
        .with_ymd_and_hms(year, month as u32, day, dt.hour(), dt.minute(), dt.second())
        .single()
        .ok_or(MutationError::InvalidValue)
}

/// Helper: Add months to NaiveDate
fn add_months_to_date(
    date: chrono::NaiveDate,
    months: i32,
) -> Result<chrono::NaiveDate, MutationError> {
    use chrono::{Datelike, NaiveDate};

    let mut year = date.year();
    let mut month = date.month() as i32 + months;

    while month > 12 {
        month -= 12;
        year += 1;
    }
    while month < 1 {
        month += 12;
        year -= 1;
    }

    let max_day = days_in_month(year, month as u32);
    let day = date.day().min(max_day);

    NaiveDate::from_ymd_opt(year, month as u32, day).ok_or(MutationError::InvalidValue)
}

/// Calculate days in a given month
fn days_in_month(year: i32, month: u32) -> u32 {
    match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 => {
            if is_leap_year(year) {
                29
            } else {
                28
            }
        }
        _ => 30, // Fallback for invalid months
    }
}

/// Check if a year is a leap year
fn is_leap_year(year: i32) -> bool {
    (year % 4 == 0 && year % 100 != 0) || (year % 400 == 0)
}

// ============================================================================
// Invalid Component Mutations (string manipulation)
// ============================================================================

/// Mutate a specific time component to an invalid value
///
/// This bypasses chrono validation by manipulating the string representation
/// directly, allowing us to create syntactically valid but logically invalid
/// dates (e.g., Feb 30, hour 25).
fn mutate_time_component<R: Rand>(
    input_bytes: &[u8],
    codec: Codec,
    time_type: TimeType,
    component: TimeComponent,
    rand: &mut R,
) -> Result<Vec<u8>, MutationError> {
    // First decode to verify it's valid and get the current value
    let time_str = match time_type {
        TimeType::Utc => {
            let wrapper: UtcTime = decode_with_codec(input_bytes, codec)?;
            let dt: DateTime<Utc> = wrapper.into();
            format!("{}", dt.format("%y%m%d%H%M%SZ"))
        }
        TimeType::Generalized => {
            let wrapper: GeneralizedTime = decode_with_codec(input_bytes, codec)?;
            let dt: DateTime<FixedOffset> = wrapper.into();
            // Format without timezone for now (will handle in timezone mutations)
            format!("{}", dt.format("%Y%m%d%H%M%SZ"))
        }
        TimeType::Date => {
            use chrono::NaiveDate;
            let date: NaiveDate = decode_with_codec(input_bytes, codec)?;
            format!("{}", date.format("%Y-%m-%d"))
        }
    };

    // Mutate the specific component
    let mutated_str = match component {
        TimeComponent::Month => {
            let (start, end) = get_component_range(time_type, TimeComponent::Month);
            let invalid = 13 + (rand.next() % 87) as u8; // 13-99
            replace_component(&time_str, start, end, invalid)
        }
        TimeComponent::Day => {
            let (start, end) = get_component_range(time_type, TimeComponent::Day);
            let invalid = 32 + (rand.next() % 68) as u8; // 32-99
            replace_component(&time_str, start, end, invalid)
        }
        TimeComponent::Hour => {
            let (start, end) = get_component_range(time_type, TimeComponent::Hour);
            let invalid = 24 + (rand.next() % 76) as u8; // 24-99
            replace_component(&time_str, start, end, invalid)
        }
        TimeComponent::Minute => {
            let (start, end) = get_component_range(time_type, TimeComponent::Minute);
            let invalid = 60 + (rand.next() % 40) as u8; // 60-99
            replace_component(&time_str, start, end, invalid)
        }
        TimeComponent::Second => {
            let (start, end) = get_component_range(time_type, TimeComponent::Second);
            let invalid = 61 + (rand.next() % 39) as u8; // 61-99
            replace_component(&time_str, start, end, invalid)
        }
    };

    // Encode the mutated string directly
    encode_time_string_directly(&mutated_str, time_type, codec)
}

/// Get the character range for a time component in the string representation
fn get_component_range(time_type: TimeType, component: TimeComponent) -> (usize, usize) {
    match time_type {
        TimeType::Utc => {
            // Format: YYMMDDHHMMSSZ
            // Indices: 0  2 4 6 8 10 12
            match component {
                TimeComponent::Month => (2, 4),
                TimeComponent::Day => (4, 6),
                TimeComponent::Hour => (6, 8),
                TimeComponent::Minute => (8, 10),
                TimeComponent::Second => (10, 12),
            }
        }
        TimeType::Generalized => {
            // Format: YYYYMMDDHHMMSSZ
            // Indices: 0   4 6 8 10 12 14
            match component {
                TimeComponent::Month => (4, 6),
                TimeComponent::Day => (6, 8),
                TimeComponent::Hour => (8, 10),
                TimeComponent::Minute => (10, 12),
                TimeComponent::Second => (12, 14),
            }
        }
        TimeType::Date => {
            // Format: YYYY-MM-DD
            // Indices: 0   4 5  7 8
            match component {
                TimeComponent::Month => (5, 7),
                TimeComponent::Day => (8, 10),
                _ => (0, 0), // Hour/minute/second not applicable
            }
        }
    }
}

/// Replace a component in the time string with an invalid value
fn replace_component(time_str: &str, start: usize, end: usize, value: u8) -> String {
    let mut result = time_str.to_string();
    let replacement = format!("{:02}", value);
    result.replace_range(start..end, &replacement);
    result
}

/// Helper struct to encode raw bytes with a specific tag
/// This bypasses chrono validation and uses rasn's encoder directly
struct RawTime<'a> {
    tag: Tag,
    bytes: &'a [u8],
}

impl<'a> AsnType for RawTime<'a> {
    const TAG: Tag = Tag::EOC; // Dummy, unused because we override in Encode
}

impl<'a> Encode for RawTime<'a> {
    fn encode_with_tag_and_constraints<'b, E: Encoder<'b>>(
        &self,
        encoder: &mut E,
        _tag: Tag, // Ignore the default tag passed by the framework
        constraints: Constraints,
        identifier: Identifier,
    ) -> Result<(), E::Error> {
        // Encode as OctetString but with our specific tag (UTCTime, GeneralizedTime, etc.)
        // This works for BER/DER (Tag+Length+Value) and PER (Length+Value for these types)
        encoder
            .encode_octet_string(self.tag, constraints, self.bytes, identifier)
            .map(drop)
    }
}

/// Encode a time string directly using rasn
///
/// This creates ASN.1 encoded bytes for time strings that may be invalid.
/// It wraps the string bytes in a `RawTime` struct that masquerades as the
/// appropriate time type but encodes the raw bytes directly.
fn encode_time_string_directly(
    time_str: &str,
    time_type: TimeType,
    codec: Codec,
) -> Result<Vec<u8>, MutationError> {
    let tag = match time_type {
        TimeType::Utc => Tag::UTC_TIME,
        TimeType::Generalized => Tag::GENERALIZED_TIME,
        TimeType::Date => Tag::DATE,
    };

    let raw_time = RawTime {
        tag,
        bytes: time_str.as_bytes(),
    };

    encode_with_codec(&raw_time, codec)
}

// ============================================================================
// Timezone Mutations
// ============================================================================

/// Change timezone representation while preserving the represented instant.
fn mutate_timezone_flip<R: Rand>(
    input_bytes: &[u8],
    codec: Codec,
    rand: &mut R,
    time_type: TimeType,
) -> Result<Vec<u8>, MutationError> {
    match time_type {
        TimeType::Utc => {
            let wrapper: UtcTime = decode_with_codec(input_bytes, codec)?;
            let dt: DateTime<Utc> = wrapper.into();
            let suffix = if rand.next() & 1 == 0 {
                "+0000"
            } else {
                "-0000"
            };
            let time_str = format!("{}{}", dt.format("%y%m%d%H%M%S"), suffix);
            encode_time_string_directly(&time_str, TimeType::Utc, codec)
        }
        TimeType::Generalized => {
            let wrapper: GeneralizedTime = decode_with_codec(input_bytes, codec)?;
            let dt: DateTime<FixedOffset> = wrapper.into();
            let utc = dt.with_timezone(&Utc);

            match rand.below(std::num::NonZeroUsize::new(3).unwrap()) {
                0 => encode_with_codec(&GeneralizedTime::from(utc.fixed_offset()), codec),
                1 => {
                    let time_str = format!("{}+0000", utc.format("%Y%m%d%H%M%S"));
                    encode_time_string_directly(&time_str, TimeType::Generalized, codec)
                }
                _ => {
                    let time_str = format!("{}-0000", utc.format("%Y%m%d%H%M%S"));
                    encode_time_string_directly(&time_str, TimeType::Generalized, codec)
                }
            }
        }
        TimeType::Date => Err(MutationError::InvalidValue),
    }
}

/// Change timezone to a random (valid or invalid) offset
fn mutate_timezone_random<R: Rand>(
    input_bytes: &[u8],
    codec: Codec,
    rand: &mut R,
    time_type: TimeType,
) -> Result<Vec<u8>, MutationError> {
    match time_type {
        TimeType::Utc | TimeType::Generalized => {
            use chrono::{DateTime, FixedOffset};

            // Decode with wrappers
            let dt: DateTime<FixedOffset> = match time_type {
                TimeType::Utc => {
                    let wrapper: UtcTime = decode_with_codec(input_bytes, codec)?;
                    let utc: DateTime<Utc> = wrapper.into();
                    utc.fixed_offset()
                }
                TimeType::Generalized => {
                    let wrapper: GeneralizedTime = decode_with_codec(input_bytes, codec)?;
                    wrapper.into()
                }
                _ => unreachable!(),
            };

            // Generate random offset
            // Valid range: -12:00 to +14:00 (some timezones like Kiribati are +14)
            // We'll go beyond for invalid cases: -20 to +20 hours
            let offset_hours = (rand.next() % 41) as i32 - 20; // -20 to +20
            let offset_mins = (rand.next() % 60) as i32;
            let total_seconds = offset_hours * 3600 + offset_mins * 60;

            // Try to create valid offset, or use string manipulation for invalid
            if let Some(new_offset) = FixedOffset::east_opt(total_seconds) {
                let mutated = dt.with_timezone(&new_offset);
                match time_type {
                    TimeType::Utc => encode_with_codec(&UtcTime::from(mutated), codec),
                    TimeType::Generalized => {
                        encode_with_codec(&GeneralizedTime::from(mutated), codec)
                    }
                    _ => unreachable!(),
                }
            } else {
                // Invalid offset - create string manually
                let sign = if offset_hours >= 0 { '+' } else { '-' };
                let offset_str = format!("{}{:02}{:02}", sign, offset_hours.abs(), offset_mins);

                let time_str = match time_type {
                    TimeType::Utc => format!("{}{}", dt.format("%y%m%d%H%M%S"), offset_str),
                    TimeType::Generalized => format!("{}{}", dt.format("%Y%m%d%H%M%S"), offset_str),
                    _ => unreachable!(),
                };

                encode_time_string_directly(&time_str, time_type, codec)
            }
        }
        TimeType::Date => {
            // DATE doesn't have timezone
            Err(MutationError::InvalidValue)
        }
    }
}
