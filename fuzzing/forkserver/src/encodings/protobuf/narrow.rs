//! Wire-level "value wider than the declared field type" mutations.
//!
//! A VARINT record carries up to 64 significant bits regardless of the
//! width the schema declares for the field. A parser decoding a 64-bit
//! varint into an `int32` field is required to truncate the high bits,
//! but implementations historically disagree on whether to reject,
//! sign-extend, or silently wrap.
//!
//! This has to be done at the wire level: `prost-reflect`'s `Value::I32`
//! cannot hold a value outside `i32`, so the reflection path physically
//! cannot put an over-wide value on the wire — it can only write a
//! truncated one, which is indistinguishable from `ScalarStrategy::Random`.
//! The reflection-path helper `mutations::out_of_range_field` is retained
//! for the nested-message recursion, where it writes boundary-adjacent
//! values instead.

use libafl_bolts::rands::Rand;
use prost_reflect::{Kind, MessageDescriptor};
use std::num::NonZeroUsize;

use super::wire::{encode_tag, encode_varint, parse_records, splice, Record, WireType};
use super::ProtobufMutationError;

/// Declared width of a varint-encoded field, in significant bits.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum NarrowKind {
    /// `int32` / `sint32` / `enum`: 32-bit signed on decode.
    Signed32,
    /// `uint32`: 32-bit unsigned on decode.
    Unsigned32,
    /// `bool`: only 0 and 1 are meaningful.
    Bool,
}

/// Field numbers whose declared type is narrower than the 64 bits a
/// VARINT record can carry. `int64`/`uint64`/`sint64` are excluded: a
/// legal varint has no representation wider than they accept, so there is
/// nothing to overflow (`ProtocolStrategy::OverlongVarint` covers the
/// illegal-width case for those). Fixed-width records (`fixed32`,
/// `sfixed32`, `float`) are excluded for the same reason — their payload
/// is exactly 4 or 8 bytes by definition.
fn narrow_varint_fields(desc: &MessageDescriptor) -> Vec<(u32, NarrowKind)> {
    desc.fields()
        .filter(|f| !f.is_map())
        .filter_map(|f| {
            let kind = match f.kind() {
                Kind::Int32 | Kind::Sint32 | Kind::Enum(_) => NarrowKind::Signed32,
                Kind::Uint32 => NarrowKind::Unsigned32,
                Kind::Bool => NarrowKind::Bool,
                _ => return None,
            };
            Some((f.number(), kind))
        })
        .collect()
}

/// True when this message has a field an over-wide varint can target.
pub(crate) fn has_narrow_varint_field(desc: &MessageDescriptor) -> bool {
    !narrow_varint_fields(desc).is_empty()
}

/// Draw a varint value that overflows `kind`'s declared width while
/// staying a legal 64-bit varint.
fn over_wide_value<R: Rand>(rand: &mut R, kind: NarrowKind) -> u64 {
    match kind {
        NarrowKind::Signed32 | NarrowKind::Unsigned32 => match rand.next() % 4 {
            // Exactly one bit above the declared width — the minimal overflow.
            0 => 1u64 << (32 + rand.next() % 32),
            // The sign-extended encoding a conforming encoder emits for a
            // negative int32: ten bytes, high 32 bits all ones.
            1 => 0xffff_ffff_0000_0000 | (rand.next() & 0x0000_0000_ffff_ffff),
            // Saturated: every bit set.
            2 => u64::MAX - (rand.next() % 4),
            // Anywhere above the declared width.
            _ => {
                ((rand.next() | 1) << 32) | (rand.next() & 0x0000_0000_ffff_ffff)
            }
        },
        // Booleans are 0 or 1; anything else is out of range. Parsers
        // disagree on whether a non-{0,1} varint is `true` or an error.
        NarrowKind::Bool => match rand.next() % 3 {
            0 => 2 + (rand.next() % 0xff),
            1 => u64::MAX - (rand.next() % 4),
            _ => 1u64 << (1 + rand.next() % 63),
        },
    }
}

/// Stuff a value wider than the field's declared type into one of the
/// message's narrow varint fields.
///
/// If the field already has a record on the wire its payload is replaced;
/// otherwise (a proto3 implicit-presence default) a record is inserted at
/// a random position. Mirrors `floats::mutate_float`.
pub fn out_of_range<R: Rand>(
    input: &[u8],
    descriptor: &MessageDescriptor,
    rand: &mut R,
) -> Result<Vec<u8>, ProtobufMutationError> {
    let candidates = narrow_varint_fields(descriptor);
    if candidates.is_empty() {
        return Err(ProtobufMutationError::InvalidValue);
    }
    let (field_number, kind) =
        candidates[rand.below(NonZeroUsize::new(candidates.len()).unwrap())];

    let value = over_wide_value(rand, kind);
    let encoded = encode_varint(value);

    let records = parse_records(input).ok_or(ProtobufMutationError::DecodeError)?;
    let existing: Vec<&Record> = records
        .iter()
        .filter(|r| r.field_number == field_number && r.wire_type == WireType::Varint)
        .collect();

    if !existing.is_empty() {
        let rec = existing[rand.below(NonZeroUsize::new(existing.len()).unwrap())];
        let out = splice(input, rec.payload_range(), &encoded);
        if out == input {
            return Err(ProtobufMutationError::InvalidValue);
        }
        return Ok(out);
    }

    let mut record = encode_tag(field_number, WireType::Varint);
    record.extend_from_slice(&encoded);
    let insert_at = if records.is_empty() || rand.next() & 1 == 0 {
        input.len()
    } else {
        records[rand.below(NonZeroUsize::new(records.len()).unwrap())].start
    };
    Ok(splice(input, insert_at..insert_at, &record))
}
