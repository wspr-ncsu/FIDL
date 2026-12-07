//! Degenerate `map<K, V>` entries, built at the wire level.
//!
//! A map entry is a sub-message with `key` = field 1 and `value` = field 2.
//! `MapStrategy` goes through `prost-reflect` and can only produce well-formed
//! entries; these shapes are reachable by a peer implementation but not by the
//! reflection API. They corrupt the entry's record framing, so they are
//! structural-layer arms of `StructuralStrategy`.

use libafl_bolts::rands::Rand;
use prost_reflect::MessageDescriptor;
use std::collections::HashSet;
use std::num::NonZeroUsize;

use super::strategies::StructuralStrategy;
use super::wire::{
    encode_tag, encode_varint, parse_records, random_record, random_wire_type, splice, Record,
    WireType,
};
use super::ProtobufMutationError;

const KEY_FIELD: u32 = 1;
const VALUE_FIELD: u32 = 2;

/// Apply one of the `StructuralStrategy::Map*` arms.
///
/// Returns `InvalidValue` for any other strategy; the caller routes only the
/// map-entry arms here.
pub fn mutate_map_wire<R: Rand>(
    input: &[u8],
    descriptor: &MessageDescriptor,
    rand: &mut R,
    strategy: StructuralStrategy,
) -> Result<Vec<u8>, ProtobufMutationError> {
    if !strategy.is_map_entry() {
        return Err(ProtobufMutationError::InvalidValue);
    }

    let map_fields: HashSet<u32> = descriptor
        .fields()
        .filter(|f| f.is_map())
        .map(|f| f.number())
        .collect();
    if map_fields.is_empty() {
        return Err(ProtobufMutationError::InvalidValue);
    }

    let records = parse_records(input).ok_or(ProtobufMutationError::DecodeError)?;
    let candidates: Vec<&Record> = records
        .iter()
        .filter(|r| {
            r.wire_type == WireType::LengthDelimited && map_fields.contains(&r.field_number)
        })
        .collect();
    if candidates.is_empty() {
        return Err(ProtobufMutationError::InvalidValue);
    }

    let entry = candidates[rand.below(NonZeroUsize::new(candidates.len()).unwrap())];
    let payload = &input[entry.payload_range()];
    let sub_records = parse_records(payload).ok_or(ProtobufMutationError::DecodeError)?;

    match strategy {
        StructuralStrategy::MapDuplicateKey => {
            let value_rec = sub_records
                .iter()
                .find(|r| r.field_number == VALUE_FIELD)
                .ok_or(ProtobufMutationError::InvalidValue)?;
            let replacement = random_record(VALUE_FIELD, value_rec.wire_type, rand);
            let new_payload = splice(payload, value_rec.span(), &replacement);
            let new_entry = build_entry(entry.field_number, &new_payload);
            let insert_at = if rand.next() & 1 == 0 {
                entry.end
            } else {
                entry.start
            };
            Ok(splice(input, insert_at..insert_at, &new_entry))
        }
        StructuralStrategy::MapMissingKey | StructuralStrategy::MapMissingValue => {
            let target = if matches!(strategy, StructuralStrategy::MapMissingKey) {
                KEY_FIELD
            } else {
                VALUE_FIELD
            };
            let victims: Vec<&Record> = sub_records
                .iter()
                .filter(|r| r.field_number == target)
                .collect();
            if victims.is_empty() {
                return Err(ProtobufMutationError::InvalidValue);
            }
            let victim = victims[rand.below(NonZeroUsize::new(victims.len()).unwrap())];
            let new_payload = splice(payload, victim.span(), &[]);
            let new_entry = build_entry(entry.field_number, &new_payload);
            Ok(splice(input, entry.span(), &new_entry))
        }
        StructuralStrategy::MapExtraField => {
            let field_number = 3 + (rand.next() as u32 % 1000);
            let wire_type = random_wire_type(rand);
            let extra = random_record(field_number, wire_type, rand);
            let insert_at = if sub_records.is_empty() || rand.next() & 1 == 0 {
                payload.len()
            } else {
                let idx = rand.below(NonZeroUsize::new(sub_records.len()).unwrap());
                sub_records[idx].start
            };
            let new_payload = splice(payload, insert_at..insert_at, &extra);
            let new_entry = build_entry(entry.field_number, &new_payload);
            Ok(splice(input, entry.span(), &new_entry))
        }
        // Rejected by the `is_map_entry` guard above.
        _ => Err(ProtobufMutationError::InvalidValue),
    }
}

fn build_entry(field_number: u32, payload: &[u8]) -> Vec<u8> {
    let mut out = encode_tag(field_number, WireType::LengthDelimited);
    out.extend_from_slice(&encode_varint(payload.len() as u64));
    out.extend_from_slice(payload);
    out
}
