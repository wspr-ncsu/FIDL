//! Semantic mutations for well-known types that carry validation rules.
//!
//! Port of the ASN.1 TIME semantic layer.

use libafl_bolts::rands::Rand;
use prost::Message;
use prost_reflect::{
    DynamicMessage, FieldDescriptor, Kind, MessageDescriptor, ReflectMessage, Value,
};
use std::num::NonZeroUsize;

use super::canonical::canonicalize_map_order;
use super::strategies::WellKnownStrategy;
use super::ProtobufMutationError;

const TIMESTAMP_MIN_SECONDS: i64 = -62_135_596_800;
const TIMESTAMP_MAX_SECONDS: i64 = 253_402_300_799;
const DURATION_MAX_SECONDS: i64 = 315_576_000_000;
const NANOS_PER_SECOND: i32 = 1_000_000_000;

pub fn mutate_well_known<R: Rand>(
    input: &[u8],
    descriptor: &MessageDescriptor,
    rand: &mut R,
    strategy: WellKnownStrategy,
) -> Result<Vec<u8>, ProtobufMutationError> {
    let target = strategy.target_type();
    let candidates: Vec<FieldDescriptor> = descriptor
        .fields()
        .filter(|f| !f.is_list() && !f.is_map())
        .filter(|f| matches!(f.kind(), Kind::Message(m) if m.full_name() == target))
        .collect();
    if candidates.is_empty() {
        return Err(ProtobufMutationError::InvalidValue);
    }

    let mut msg = DynamicMessage::decode(descriptor.clone(), input)
        .map_err(|_| ProtobufMutationError::DecodeError)?;
    let field = &candidates[rand.below(NonZeroUsize::new(candidates.len()).unwrap())];

    let mut inner = msg
        .get_field(field)
        .as_message()
        .cloned()
        .ok_or(ProtobufMutationError::InvalidValue)?;

    match strategy {
        WellKnownStrategy::TimestampSecondsOutOfRange => {
            let overshoot = rand_overshoot(rand);
            let seconds = if rand.next() & 1 == 0 {
                TIMESTAMP_MAX_SECONDS.saturating_add(overshoot)
            } else {
                TIMESTAMP_MIN_SECONDS.saturating_sub(overshoot)
            };
            set_i64(&mut inner, "seconds", seconds);
        }
        WellKnownStrategy::TimestampNanosOutOfRange => {
            let nanos = match rand.next() % 3 {
                0 => -(1 + (rand.next() % NANOS_PER_SECOND as u64) as i32),
                1 => NANOS_PER_SECOND.saturating_add(1 + (rand.next() % 1_000_000) as i32),
                _ => i32::MAX - (rand.next() % 1_000_000) as i32,
            };
            set_i32(&mut inner, "nanos", nanos);
        }
        WellKnownStrategy::TimestampBoundaryWalk => {
            let anchor = match rand.next() % 4 {
                0 => TIMESTAMP_MIN_SECONDS,
                1 => TIMESTAMP_MAX_SECONDS,
                2 => 0,
                _ => get_i64(&inner, "seconds"),
            };
            let span = 1 + (rand.next() % 1000) as i64;
            let delta = (rand.next() % (2 * span as u64 + 1)) as i64 - span;
            set_i64(&mut inner, "seconds", anchor.saturating_add(delta));
            if rand.next() & 1 == 0 {
                let nanos = (rand.next() % NANOS_PER_SECOND as u64) as i32;
                set_i32(&mut inner, "nanos", nanos);
            }
        }
        WellKnownStrategy::DurationSignMismatch => {
            let seconds_positive = rand.next() & 1 == 0;
            let seconds = 1 + (rand.next() % 1_000_000) as i64;
            let nanos = 1 + (rand.next() % (NANOS_PER_SECOND as u64 - 1)) as i32;
            set_i64(
                &mut inner,
                "seconds",
                if seconds_positive { seconds } else { -seconds },
            );
            set_i32(
                &mut inner,
                "nanos",
                if seconds_positive { -nanos } else { nanos },
            );
        }
        WellKnownStrategy::DurationOutOfRange => {
            let overshoot = rand_overshoot(rand);
            let seconds = DURATION_MAX_SECONDS.saturating_add(overshoot);
            set_i64(
                &mut inner,
                "seconds",
                if rand.next() & 1 == 0 { seconds } else { -seconds },
            );
        }
        WellKnownStrategy::FieldMaskInvalidPath => {
            let Some(paths_field) = inner.descriptor().get_field_by_name("paths") else {
                return Err(ProtobufMutationError::InvalidValue);
            };
            let mut paths: Vec<Value> = inner
                .get_field(&paths_field)
                .as_list()
                .map(|l| l.to_vec())
                .unwrap_or_default();
            let bad = Value::String(random_invalid_path(rand));
            if paths.is_empty() || rand.next() & 1 == 0 {
                paths.push(bad);
            } else {
                let idx = rand.below(NonZeroUsize::new(paths.len()).unwrap());
                paths[idx] = bad;
            }
            inner.set_field(&paths_field, Value::List(paths));
        }
        WellKnownStrategy::AnyInvalidTypeUrl => {
            set_string(&mut inner, "type_url", random_invalid_type_url(rand));
            if rand.next() & 1 == 0 {
                let len = rand.next() as usize % 32;
                let bytes: Vec<u8> = (0..len).map(|_| rand.next() as u8).collect();
                if let Some(f) = inner.descriptor().get_field_by_name("value") {
                    inner.set_field(&f, Value::Bytes(bytes.into()));
                }
            }
        }
    }

    msg.set_field(field, Value::Message(inner));
    let encoded = canonicalize_map_order(msg.encode_to_vec(), descriptor);
    if encoded == input {
        return Err(ProtobufMutationError::InvalidValue);
    }
    Ok(encoded)
}

fn rand_overshoot<R: Rand>(rand: &mut R) -> i64 {
    let exponent = rand.next() % 40;
    let base = 1i64 << exponent;
    base.saturating_add((rand.next() % base.unsigned_abs().max(1)) as i64)
}

fn get_i64(msg: &DynamicMessage, name: &str) -> i64 {
    msg.descriptor()
        .get_field_by_name(name)
        .map(|f| msg.get_field(&f).as_i64().unwrap_or(0))
        .unwrap_or(0)
}

fn set_i64(msg: &mut DynamicMessage, name: &str, value: i64) {
    if let Some(f) = msg.descriptor().get_field_by_name(name) {
        msg.set_field(&f, Value::I64(value));
    }
}

fn set_i32(msg: &mut DynamicMessage, name: &str, value: i32) {
    if let Some(f) = msg.descriptor().get_field_by_name(name) {
        msg.set_field(&f, Value::I32(value));
    }
}

fn set_string(msg: &mut DynamicMessage, name: &str, value: String) {
    if let Some(f) = msg.descriptor().get_field_by_name(name) {
        msg.set_field(&f, Value::String(value));
    }
}

fn random_segment<R: Rand>(rand: &mut R, upper: bool) -> String {
    let len = 1 + (rand.next() as usize % 8);
    (0..len)
        .map(|_| {
            let base = if upper { b'A' } else { b'a' };
            (base + (rand.next() as u8 % 26)) as char
        })
        .collect()
}

fn random_invalid_path<R: Rand>(rand: &mut R) -> String {
    match rand.next() % 6 {
        0 => random_segment(rand, true),
        1 => format!("{}.", random_segment(rand, false)),
        2 => format!(".{}", random_segment(rand, false)),
        3 => format!(
            "{}..{}",
            random_segment(rand, false),
            random_segment(rand, false)
        ),
        4 => format!(
            "{} {}",
            random_segment(rand, false),
            random_segment(rand, false)
        ),
        _ => {
            let depth = 2 + (rand.next() as usize % 16);
            (0..depth)
                .map(|_| random_segment(rand, false))
                .collect::<Vec<_>>()
                .join(".")
        }
    }
}

fn random_invalid_type_url<R: Rand>(rand: &mut R) -> String {
    match rand.next() % 5 {
        0 => String::new(),
        1 => random_segment(rand, false),
        2 => format!("type.googleapis.com/{}", random_segment(rand, false)),
        3 => format!("{}/", random_segment(rand, false)),
        _ => format!(
            "{}/{}.{}",
            random_segment(rand, false),
            random_segment(rand, false),
            random_segment(rand, true)
        ),
    }
}
