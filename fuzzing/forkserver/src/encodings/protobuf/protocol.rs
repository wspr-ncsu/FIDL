//! Protocol Layer - Wire-format rule violations
//!
//! This layer targets the subset of mutations that violate explicit rules
//! in the Protobuf wire format specification. The intent is to expose
//! implementations that are more lenient than the spec demands.
//!
//! Key rules exercised:
//!
//! * Varints must fit in 64 bits (at most 10 bytes, 64 significant bits).
//!   An 11th byte or a 10th byte with high bits set is a spec violation.
//! * Reserved wire-types 6 and 7 must be rejected.
//! * Groups (wire types 3 and 4) are deprecated; their use in proto3 messages
//!   is invalid.
//! * Field number 0 is reserved; tags with field number 0 must be rejected.
//! * Zig-zag decoding is specific to sint32/sint64. A sint field encoded
//!   without zig-zag is still accepted by lenient parsers but produces
//!   different values, exposing semantic divergence.
//! * UTF-8 validation is required for `string` fields in proto3 but
//!   optional in proto2. Inserting invalid UTF-8 exposes that discrepancy.

use libafl_bolts::rands::Rand;
use std::num::NonZeroUsize;

use super::wire::{
    encode_tag, encode_varint, parse_records, read_varint, splice, Record, WireType,
};
use super::ProtobufMutationError;

/// Inject an over-long varint payload, more than the spec allows.
///
/// The wire-format spec (<https://protobuf.dev/programming-guides/encoding/#varints>)
/// limits a varint to 10 bytes / 64 significant bits. This mutation
/// chooses one of two invalidity modes at random:
///
///  * **Too many bytes** (11–14 bytes): all-continuation prefix followed
///    by a terminator with a random last byte that still has at least one
///    bit set.
///  * **64-bit overflow** (exactly 10 bytes): first 9 bytes continuation,
///    final byte randomised so that bits 1..=7 are non-zero (only bit 0
///    would be legal — see the read_varint docstring in wire.rs).
///
/// The byte pattern is randomised rather than hardcoded so the fuzzer
/// exercises more varint-decoding edge cases.
pub fn overlong_varint<R: Rand>(
    input: &[u8],
    rand: &mut R,
) -> Result<Vec<u8>, ProtobufMutationError> {
    let records = parse_records(input).ok_or(ProtobufMutationError::DecodeError)?;
    let candidates: Vec<&Record> = records
        .iter()
        .filter(|r| r.wire_type == WireType::Varint)
        .collect();
    if candidates.is_empty() {
        return Err(ProtobufMutationError::InvalidValue);
    }
    let idx = rand.below(NonZeroUsize::new(candidates.len()).unwrap());
    let rec = candidates[idx];

    let mode = rand.next() as u8 & 1;
    let bad: Vec<u8> = if mode == 0 {
        // 11..=14 bytes, randomised prefix, non-zero terminator.
        let n = 11 + (rand.next() as usize % 4);
        let mut v: Vec<u8> = (0..n - 1)
            .map(|_| 0x80 | (rand.next() as u8 & 0x7f))
            .collect();
        let mut tail = rand.next() as u8 & 0x7f;
        if tail == 0 {
            tail = 0x7f;
        }
        v.push(tail);
        v
    } else {
        // Exactly 10 bytes, but with bits 1..=7 of the final byte non-zero
        // so the encoded value would need 65+ significant bits.
        let mut v: Vec<u8> = (0..9).map(|_| 0x80 | (rand.next() as u8 & 0x7f)).collect();
        let mut tail = rand.next() as u8 & 0x7f;
        tail |= 0x02; // force at least one invalid bit on
        v.push(tail);
        v
    };
    Ok(splice(input, rec.payload_range(), &bad))
}

/// Write a tag whose wire type is 6 or 7.
///
/// The wire-type field is **exactly three bits** of the tag varint
/// (spec: `tag = (field_number << 3) | wire_type`), so the only possible
/// values are 0..=7 and only 6 and 7 are reserved/invalid. The other
/// reserved ranges live in the field-number space and are exercised by
/// `field_number_zero` / `field_number_reserved` below.
pub fn reserved_wire_type<R: Rand>(
    input: &[u8],
    rand: &mut R,
) -> Result<Vec<u8>, ProtobufMutationError> {
    let records = parse_records(input).ok_or(ProtobufMutationError::DecodeError)?;
    if records.is_empty() {
        return Err(ProtobufMutationError::InvalidValue);
    }
    let idx = rand.below(NonZeroUsize::new(records.len()).unwrap());
    let rec = &records[idx];
    let bad_wt = if rand.next() & 1 == 0 { 6u64 } else { 7u64 };
    let bad_tag = encode_varint(((rec.field_number as u64) << 3) | bad_wt);
    Ok(splice(input, rec.tag_range(), &bad_tag))
}

/// Rewrite a record's tag to use an invalid field number.
///
/// Protobuf spec (<https://protobuf.dev/programming-guides/proto3/#assigning>)
/// defines three invalid-or-reserved field-number ranges that this
/// mutation targets at random:
///
///  * **0** — reserved sentinel, must be rejected.
///  * **19000..=19999** — reserved for the protobuf implementation
///    (`FieldDescriptorProto.RESERVED_FIELD_NUMBER_RANGE`).
///  * **`> 2^29 - 1`** (>536_870_911) — above the maximum legal field
///    number; the encoding is still a legal varint but the value is
///    out of range.
///
/// Picking one of those regions at random surfaces parsers that accept
/// some but not all invalid ranges.
pub fn field_number_zero<R: Rand>(
    input: &[u8],
    rand: &mut R,
) -> Result<Vec<u8>, ProtobufMutationError> {
    let records = parse_records(input).ok_or(ProtobufMutationError::DecodeError)?;
    if records.is_empty() {
        return Err(ProtobufMutationError::InvalidValue);
    }
    let idx = rand.below(NonZeroUsize::new(records.len()).unwrap());
    let rec = &records[idx];
    // Max legal field number is 2^29 - 1 = 536_870_911.
    const MAX_LEGAL: u64 = (1u64 << 29) - 1;
    let choice = rand.next() % 3;
    let bad_fn: u64 = match choice {
        0 => 0,                                                     // reserved sentinel
        1 => 19_000 + (rand.next() % 1000),                         // reserved range
        _ => MAX_LEGAL + 1 + (rand.next() & 0x0000_ffff_ffff_ffff), // above max
    };
    let bad_tag = encode_varint((bad_fn << 3) | (rec.wire_type as u64 & 0x7));
    Ok(splice(input, rec.tag_range(), &bad_tag))
}

/// Inject a deprecated group-start (SGROUP, wire-type 3) record, unmatched
/// by a closing EGROUP. Forbidden in proto3 and in most modern parsers.
pub fn inject_group<R: Rand>(input: &[u8], rand: &mut R) -> Result<Vec<u8>, ProtobufMutationError> {
    let records = parse_records(input).ok_or(ProtobufMutationError::DecodeError)?;
    let field_number = if records.is_empty() {
        1 + (rand.next() as u32 % 32)
    } else {
        let idx = rand.below(NonZeroUsize::new(records.len()).unwrap());
        records[idx].field_number
    };
    // Just emit an SGROUP tag at the end of the buffer with no matching EGROUP.
    let tag = encode_tag(field_number, WireType::StartGroup);
    let mut out = input.to_vec();
    out.extend_from_slice(&tag);
    Ok(out)
}

/// Insert invalid UTF-8 bytes into a LEN payload. proto3 mandates UTF-8
/// for `string` fields, but many parsers skip the check. This mutation
/// exposes that specific discrepancy; for `bytes` fields it is a no-op from
/// a correctness standpoint and simply tests parser behaviour.
pub fn corrupt_utf8<R: Rand>(input: &[u8], rand: &mut R) -> Result<Vec<u8>, ProtobufMutationError> {
    let records = parse_records(input).ok_or(ProtobufMutationError::DecodeError)?;
    let candidates: Vec<&Record> = records
        .iter()
        .filter(|r| r.wire_type == WireType::LengthDelimited && r.payload_end > r.payload_start)
        .collect();
    if candidates.is_empty() {
        return Err(ProtobufMutationError::InvalidValue);
    }
    let idx = rand.below(NonZeroUsize::new(candidates.len()).unwrap());
    let rec = candidates[idx];
    let mut out = input.to_vec();
    // Categories of invalid UTF-8 leading bytes / misplaced continuation
    // bytes (Unicode 15, Table 3-7). Each category is a contiguous range;
    // we pick a random byte from inside the chosen range so the fuzzer
    // exercises the full invalid-byte space rather than only its endpoints.
    //
    //  * 0xC0..=0xC1 — overlong 2-byte forms
    //  * 0xF5..=0xF7 — 4-byte forms encoding > U+10FFFF
    //  * 0xF8..=0xFB — 5-byte forms (not in Unicode)
    //  * 0xFC..=0xFD — 6-byte forms (not in Unicode)
    //  * 0xFE..=0xFF — never valid
    //  * 0x80..=0xBF — continuation bytes in a leading position
    const INVALID_RANGES: [(u8, u8); 6] = [
        (0xC0, 0xC1),
        (0xF5, 0xF7),
        (0xF8, 0xFB),
        (0xFC, 0xFD),
        (0xFE, 0xFF),
        (0x80, 0xBF),
    ];
    let num = 1 + (rand.next() as usize % 4);
    for _ in 0..num {
        let off =
            rec.payload_start + (rand.next() as usize % (rec.payload_end - rec.payload_start));
        let (lo, hi) = INVALID_RANGES[rand.next() as usize % INVALID_RANGES.len()];
        let span = (hi - lo) as u32 + 1;
        let pat = lo + (rand.next() as u32 % span) as u8;
        out[off] = pat;
    }
    Ok(out)
}

/// Corrupt zig-zag encoding for signed varints by flipping only the sign bit
/// of a varint payload. For sint32/sint64 fields this converts N into
/// -(N+1)/roughly-symmetrical negative value; decoders that incorrectly use
/// plain two's-complement on a sint field will disagree.
pub fn break_zigzag<R: Rand>(input: &[u8], rand: &mut R) -> Result<Vec<u8>, ProtobufMutationError> {
    let records = parse_records(input).ok_or(ProtobufMutationError::DecodeError)?;
    let candidates: Vec<&Record> = records
        .iter()
        .filter(|r| r.wire_type == WireType::Varint)
        .collect();
    if candidates.is_empty() {
        return Err(ProtobufMutationError::InvalidValue);
    }
    let idx = rand.below(NonZeroUsize::new(candidates.len()).unwrap());
    let rec = candidates[idx];
    let (value, _) =
        read_varint(input, rec.payload_start).ok_or(ProtobufMutationError::DecodeError)?;
    // Flip the low bit (zig-zag sign bit). For a non-zigzag int this flips
    // between value and value^1 (odd/even). For a zigzag sint this flips
    // the sign.
    let new_value = value ^ 1;
    let encoded = encode_varint(new_value);
    Ok(splice(input, rec.payload_range(), &encoded))
}

/// Encode a tag varint in a form the spec forbids outright.
///
/// This is deliberately **not** the same operation as
/// [`super::representation::pad_tag`]. That one widens the tag to some
/// width in `(minimal, 10]`: still a legal varint that decodes to the same
/// `(field_number, wire_type)`, merely non-minimal — a representation
/// question, and the layer it belongs in. Previously this function did
/// exactly that too, so the two arms were indistinguishable and split one
/// reward signal between them.
///
/// A protocol-layer violation has to be something no conforming parser may
/// accept, so this emits a tag varint that breaks the 10-byte / 64-bit
/// ceiling (<https://protobuf.dev/programming-guides/encoding/#varints>),
/// in one of two randomly chosen modes:
///
///  * **Too many bytes** (11–14): the original tag value, padded past the
///    legal ceiling with continuation bytes. A lenient parser recovers the
///    original field number and wire type; a conforming one must reject.
///  * **65+ significant bits** (exactly 10 bytes): the final byte carries
///    bits above bit 0, so the value cannot fit in 64 bits at all.
pub fn non_canonical_tag<R: Rand>(
    input: &[u8],
    rand: &mut R,
) -> Result<Vec<u8>, ProtobufMutationError> {
    let records = parse_records(input).ok_or(ProtobufMutationError::DecodeError)?;
    if records.is_empty() {
        return Err(ProtobufMutationError::InvalidValue);
    }
    let idx = rand.below(NonZeroUsize::new(records.len()).unwrap());
    let rec = &records[idx];
    let tag_val = ((rec.field_number as u64) << 3) | (rec.wire_type as u64 & 0x7);

    let encoded: Vec<u8> = if rand.next() & 1 == 0 {
        // Value-preserving, but wider than the 10-byte ceiling.
        let target_width = super::wire::MAX_VARINT_BYTES + 1 + (rand.next() as usize % 4);
        let mut out = encode_varint(tag_val);
        let last = out.len() - 1;
        out[last] |= 0x80;
        while out.len() < target_width - 1 {
            out.push(0x80);
        }
        out.push(0x00);
        out
    } else {
        // Exactly 10 bytes, but needing 65+ significant bits: keep the low
        // 7 bits of the real tag so the field number is still recoverable
        // by a parser that ignores the overflow, then force an invalid
        // high bit in the terminator.
        let mut out: Vec<u8> = Vec::with_capacity(super::wire::MAX_VARINT_BYTES);
        out.push(0x80 | (tag_val as u8 & 0x7f));
        for _ in 1..9 {
            out.push(0x80 | (rand.next() as u8 & 0x7f));
        }
        out.push((rand.next() as u8 & 0x7f) | 0x02);
        out
    };
    Ok(splice(input, rec.tag_range(), &encoded))
}
