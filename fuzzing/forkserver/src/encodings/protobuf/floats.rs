//! IEEE-754 mutations for `float` / `double` fields, applied at the wire level.
//!
//! Port of the ASN.1 `RealSemanticStrategy` layer. Wire level rather than
//! reflection because a proto3 implicit-presence field set to a zero value is
//! dropped during serialization and `-0.0 == 0.0`, so the reflection path can
//! never put `-0.0` on the wire.

use libafl_bolts::rands::Rand;
use prost_reflect::{Kind, MessageDescriptor};
use std::num::NonZeroUsize;

use super::mutations::{random_f32_bits, random_f64_bits};
use super::strategies::FloatStrategy;
use super::wire::{encode_tag, parse_records, splice, Record, WireType};
use super::ProtobufMutationError;

pub fn mutate_float<R: Rand>(
    input: &[u8],
    descriptor: &MessageDescriptor,
    rand: &mut R,
    strategy: FloatStrategy,
) -> Result<Vec<u8>, ProtobufMutationError> {
    let candidates: Vec<(u32, bool, bool)> = descriptor
        .fields()
        .filter(|f| !f.is_map())
        .filter_map(|f| match f.kind() {
            Kind::Float => Some((f.number(), true, f.is_list())),
            Kind::Double => Some((f.number(), false, f.is_list())),
            _ => None,
        })
        .collect();
    if candidates.is_empty() {
        return Err(ProtobufMutationError::InvalidValue);
    }

    let (field_number, is_f32, is_list) =
        candidates[rand.below(NonZeroUsize::new(candidates.len()).unwrap())];
    let width = if is_f32 { 4 } else { 8 };
    let element_wt = if is_f32 {
        WireType::ThirtyTwoBit
    } else {
        WireType::SixtyFourBit
    };
    let bytes: Vec<u8> = if is_f32 {
        random_f32_bits(rand, strategy).to_le_bytes().to_vec()
    } else {
        random_f64_bits(rand, strategy).to_le_bytes().to_vec()
    };

    let records = parse_records(input).ok_or(ProtobufMutationError::DecodeError)?;

    let unpacked: Vec<&Record> = records
        .iter()
        .filter(|r| r.field_number == field_number && r.wire_type == element_wt)
        .collect();
    if !unpacked.is_empty() {
        let rec = unpacked[rand.below(NonZeroUsize::new(unpacked.len()).unwrap())];
        return Ok(splice(input, rec.payload_range(), &bytes));
    }

    if is_list {
        let packed: Vec<&Record> = records
            .iter()
            .filter(|r| {
                r.field_number == field_number
                    && r.wire_type == WireType::LengthDelimited
                    && (r.payload_end - r.payload_start) >= width
            })
            .collect();
        if !packed.is_empty() {
            let rec = packed[rand.below(NonZeroUsize::new(packed.len()).unwrap())];
            let payload = rec.payload_range();
            let element_count = (payload.end - payload.start) / width;
            let idx = rand.next() as usize % element_count;
            let start = payload.start + idx * width;
            return Ok(splice(input, start..start + width, &bytes));
        }
    }

    // Field absent from the wire (a proto3 default): append a record for it.
    let mut record = encode_tag(field_number, element_wt);
    record.extend_from_slice(&bytes);
    let insert_at = if records.is_empty() || rand.next() & 1 == 0 {
        input.len()
    } else {
        records[rand.below(NonZeroUsize::new(records.len()).unwrap())].start
    };
    Ok(splice(input, insert_at..insert_at, &record))
}
