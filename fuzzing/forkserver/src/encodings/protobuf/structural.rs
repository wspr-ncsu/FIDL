//! Structural Layer - Byte-level wire-format corruptions
//!
//! These mutations operate directly on the wire-format TLV-like structure
//! (tag + payload). They do not preserve semantic value or even validity;
//! the goal is to stress-test parsers against malformed wire records.

use libafl_bolts::rands::Rand;
use std::num::NonZeroUsize;

use super::wire::{encode_tag, encode_varint, parse_records, splice, Record, WireType};
use super::ProtobufMutationError;

/// Flip the wire-type of a random record to a different (usually
/// incompatible) wire type while keeping the payload bytes.
///
/// Because each wire type has a different implicit length, this
/// typically creates a decoding mismatch. The full wire-type space
/// (Varint, I32, I64, LEN, SGroup, EGroup) is considered — groups are
/// intentionally included so the fuzzer explores the deprecated group
/// code paths, which are still implemented by many parsers for
/// backwards compatibility and are a historical source of bugs. The
/// Protocol-layer `ReservedWireType` strategy covers the reserved
/// values 6 and 7.
pub fn flip_wire_type<R: Rand>(
    input: &[u8],
    rand: &mut R,
) -> Result<Vec<u8>, ProtobufMutationError> {
    let records = parse_records(input).ok_or(ProtobufMutationError::DecodeError)?;
    if records.is_empty() {
        return Err(ProtobufMutationError::InvalidValue);
    }
    let idx = rand.below(NonZeroUsize::new(records.len()).unwrap());
    let rec = &records[idx];

    // All six legal wire-type values. 6 and 7 are reserved by the spec
    // and are exercised by `protocol::reserved_wire_type` instead.
    let candidates = [
        WireType::Varint,
        WireType::SixtyFourBit,
        WireType::LengthDelimited,
        WireType::StartGroup,
        WireType::EndGroup,
        WireType::ThirtyTwoBit,
    ];
    let mut new_wt = candidates[rand.below(NonZeroUsize::new(candidates.len()).unwrap())];
    while new_wt == rec.wire_type {
        new_wt = candidates[rand.below(NonZeroUsize::new(candidates.len()).unwrap())];
    }

    let new_tag = encode_tag(rec.field_number, new_wt);
    Ok(splice(input, rec.tag_range(), &new_tag))
}

/// Move a record to a different but **legal** field number.
///
/// The new number may point at an unknown field (tests "unknown field"
/// handling) or collide with an existing field of a different type (tests
/// type confusion). The choice space stays inside `[1, 2^29-1]`:
///
///  * **Neighbouring numbers**: +1 and -1 (tests off-by-one schema lookups).
///  * **Another record's number**: forces two records to claim the same
///    field, exercising merge / last-one-wins handling.
///  * **Random in [1, 2^29-1]**: anywhere in the legal space; this usually
///    becomes an unknown field.
///
/// Field number 0, the 19000–19999 reserved range, and numbers above
/// `2^29-1` are *illegal*, not merely different, and belong to
/// [`super::protocol::field_number_zero`]. They used to be drawn here as
/// well, which meant two bandit arms in different layers were producing
/// the same spec violations.
pub fn mutate_field_number<R: Rand>(
    input: &[u8],
    rand: &mut R,
) -> Result<Vec<u8>, ProtobufMutationError> {
    let records = parse_records(input).ok_or(ProtobufMutationError::DecodeError)?;
    if records.is_empty() {
        return Err(ProtobufMutationError::InvalidValue);
    }
    let idx = rand.below(NonZeroUsize::new(records.len()).unwrap());
    let rec = &records[idx];

    // Per google/protobuf descriptor.proto, field numbers 19000-19999 are
    // reserved for the protocol buffers implementation itself; skip them
    // so this arm only ever emits legal numbers.
    const RESERVED: std::ops::RangeInclusive<u32> = 19_000..=19_999;
    const MAX_LEGAL: u32 = (1 << 29) - 1;

    // Loop until the candidate actually differs from the record's existing
    // field number; otherwise the splice would produce an identical buffer
    // and the strategy would be a wire-level no-op.
    let mut new_field_number = None;
    for _ in 0..32 {
        let candidate = match rand.next() as u32 % 4 {
            0 => rec.field_number.saturating_add(1).min(MAX_LEGAL),
            1 => rec.field_number.saturating_sub(1).max(1),
            2 => {
                let other = rand.below(NonZeroUsize::new(records.len()).unwrap());
                records[other].field_number
            }
            _ => 1 + (rand.next() as u32 % MAX_LEGAL),
        };
        if candidate != rec.field_number && !RESERVED.contains(&candidate) {
            new_field_number = Some(candidate);
            break;
        }
    }
    let Some(new_field_number) = new_field_number else {
        return Err(ProtobufMutationError::InvalidValue);
    };

    let new_tag = encode_tag(new_field_number, rec.wire_type);
    Ok(splice(input, rec.tag_range(), &new_tag))
}

/// Corrupt the declared length of a LEN record so it no longer matches the
/// actual number of payload bytes present in the buffer.
pub fn corrupt_length<R: Rand>(
    input: &[u8],
    rand: &mut R,
) -> Result<Vec<u8>, ProtobufMutationError> {
    let records = parse_records(input).ok_or(ProtobufMutationError::DecodeError)?;
    let candidates: Vec<&Record> = records
        .iter()
        .filter(|r| r.wire_type == WireType::LengthDelimited)
        .collect();
    if candidates.is_empty() {
        return Err(ProtobufMutationError::InvalidValue);
    }
    let idx = rand.below(NonZeroUsize::new(candidates.len()).unwrap());
    let rec = candidates[idx];
    let actual_len = rec.payload_end - rec.payload_start;

    let choice = rand.next() as u32 % 5;
    let new_len = match choice {
        0 => (actual_len as u64).saturating_add(1 + rand.next() % 32),
        1 => (actual_len as u64).saturating_sub(1),
        2 => 0u64,
        3 => u32::MAX as u64,
        _ => rand.next(),
    };

    let (lp_start, lp_end) = (
        rec.length_prefix_start.unwrap(),
        rec.length_prefix_end.unwrap(),
    );
    let new_varint = encode_varint(new_len);
    Ok(splice(input, lp_start..lp_end, &new_varint))
}

/// Truncate the message by dropping the final N bytes. Implementations
/// should reject, but some parsers tolerate tail truncation.
pub fn truncate<R: Rand>(input: &[u8], rand: &mut R) -> Result<Vec<u8>, ProtobufMutationError> {
    if input.len() < 2 {
        return Err(ProtobufMutationError::InvalidValue);
    }
    let drop = 1 + (rand.next() as usize % (input.len() / 2).max(1));
    let new_len = input.len().saturating_sub(drop);
    Ok(input[..new_len].to_vec())
}

/// Inject garbage bytes at a random position in the wire stream. Typically
/// desyncs record boundaries and causes different parsers to resynchronize
/// in different ways.
pub fn insert_garbage<R: Rand>(
    input: &[u8],
    rand: &mut R,
) -> Result<Vec<u8>, ProtobufMutationError> {
    let pos = rand.next() as usize % (input.len() + 1);
    let count = 1 + (rand.next() as usize % 8);
    let mut junk = Vec::with_capacity(count);
    for _ in 0..count {
        junk.push(rand.next() as u8);
    }
    Ok(splice(input, pos..pos, &junk))
}

/// Delete a random record entirely (tag + payload). If the deleted field was
/// required in proto2, parsers should reject; for other fields the decoded
/// message should still be valid.
pub fn delete_record<R: Rand>(
    input: &[u8],
    rand: &mut R,
) -> Result<Vec<u8>, ProtobufMutationError> {
    let records = parse_records(input).ok_or(ProtobufMutationError::DecodeError)?;
    if records.is_empty() {
        return Err(ProtobufMutationError::InvalidValue);
    }
    let idx = rand.below(NonZeroUsize::new(records.len()).unwrap());
    let rec = &records[idx];
    Ok(splice(input, rec.start..rec.end, &[]))
}

/// Flip random bits inside the payload of a randomly-selected record. Bit
/// flips of varints can trigger zig-zag sign flips; flips inside LEN payloads
/// corrupt UTF-8 strings or sub-message contents.
pub fn flip_payload_bits<R: Rand>(
    input: &[u8],
    rand: &mut R,
) -> Result<Vec<u8>, ProtobufMutationError> {
    let records = parse_records(input).ok_or(ProtobufMutationError::DecodeError)?;
    if records.is_empty() {
        return Err(ProtobufMutationError::InvalidValue);
    }
    let idx = rand.below(NonZeroUsize::new(records.len()).unwrap());
    let rec = &records[idx];
    let range = rec.payload_range();
    if range.is_empty() {
        return Err(ProtobufMutationError::InvalidValue);
    }
    let mut out = input.to_vec();
    let num_flips = 1 + (rand.next() as usize % 4);
    for _ in 0..num_flips {
        let byte_idx = range.start + (rand.next() as usize % range.len());
        let bit = rand.next() as u8 & 0x07;
        out[byte_idx] ^= 1 << bit;
    }
    // An even number of identical flips on the same byte/bit cancels
    // out, leaving the buffer unchanged. Force a final flip so the
    // mutator never returns a no-op output.
    if out == input {
        let byte_idx = range.start + (rand.next() as usize % range.len());
        let bit = rand.next() as u8 & 0x07;
        out[byte_idx] ^= 1 << bit;
    }
    Ok(out)
}

/// Swap two distinct records. Unlike a full shuffle, a single swap
/// exercises "record A appears before B" state machines in parsers. If
/// there are fewer than two records this returns InvalidValue.
pub fn swap_records<R: Rand>(input: &[u8], rand: &mut R) -> Result<Vec<u8>, ProtobufMutationError> {
    let records = parse_records(input).ok_or(ProtobufMutationError::DecodeError)?;
    if records.len() < 2 {
        return Err(ProtobufMutationError::InvalidValue);
    }
    let i = rand.below(NonZeroUsize::new(records.len()).unwrap());
    let mut j = rand.below(NonZeroUsize::new(records.len()).unwrap());
    while j == i {
        j = rand.below(NonZeroUsize::new(records.len()).unwrap());
    }
    let (a, b) = if i < j { (i, j) } else { (j, i) };
    let ra = &records[a];
    let rb = &records[b];

    let mut out = Vec::with_capacity(input.len());
    out.extend_from_slice(&input[..ra.start]);
    out.extend_from_slice(&input[rb.start..rb.end]);
    out.extend_from_slice(&input[ra.end..rb.start]);
    out.extend_from_slice(&input[ra.start..ra.end]);
    out.extend_from_slice(&input[rb.end..]);
    Ok(out)
}

/// Reduce the message to one that decodes to all-defaults: randomly either a
/// truly empty buffer, or records for a random subset of the original fields
/// each holding its type's zero value. The second form distinguishes
/// implementations that conflate "absent" with "explicitly default".
pub fn empty_message<R: Rand>(
    input: &[u8],
    rand: &mut R,
) -> Result<Vec<u8>, ProtobufMutationError> {
    let records = match parse_records(input) {
        Some(r) if !r.is_empty() => r,
        _ => return Ok(Vec::new()),
    };

    if rand.next() % 4 == 0 {
        return Ok(Vec::new());
    }

    let mut out = Vec::new();
    for rec in &records {
        if rand.next() & 1 == 0 {
            continue;
        }
        match rec.wire_type {
            WireType::Varint => {
                out.extend_from_slice(&input[rec.tag_range()]);
                out.push(0x00);
            }
            WireType::ThirtyTwoBit => {
                out.extend_from_slice(&input[rec.tag_range()]);
                out.extend_from_slice(&[0u8; 4]);
            }
            WireType::SixtyFourBit => {
                out.extend_from_slice(&input[rec.tag_range()]);
                out.extend_from_slice(&[0u8; 8]);
            }
            WireType::LengthDelimited => {
                out.extend_from_slice(&input[rec.tag_range()]);
                out.push(0x00);
            }
            WireType::StartGroup | WireType::EndGroup => {}
        }
    }
    if out == input {
        return Ok(Vec::new());
    }
    Ok(out)
}

/// Overwrite a random record's payload with a run of `fill`.
///
/// Port of the ASN.1 `ValueAllZeros` / `ValueAllOnes` structural arms.
pub fn fill_payload<R: Rand>(
    input: &[u8],
    rand: &mut R,
    fill: u8,
) -> Result<Vec<u8>, ProtobufMutationError> {
    let records = parse_records(input).ok_or(ProtobufMutationError::DecodeError)?;
    if records.is_empty() {
        return Err(ProtobufMutationError::InvalidValue);
    }
    let idx = rand.below(NonZeroUsize::new(records.len()).unwrap());
    let rec = &records[idx];
    let current_len = rec.payload_end - rec.payload_start;

    match rec.wire_type {
        WireType::LengthDelimited => {
            let new_len = if rand.next() & 1 == 0 && current_len > 0 {
                current_len
            } else {
                1 + (rand.next() as usize % (current_len * 2 + 8))
            };
            let lp_start = rec
                .length_prefix_start
                .ok_or(ProtobufMutationError::InvalidValue)?;
            let mut replacement = encode_varint(new_len as u64);
            replacement.extend(std::iter::repeat(fill).take(new_len));
            Ok(splice(input, lp_start..rec.payload_end, &replacement))
        }
        WireType::Varint => {
            let new_len = 1 + (rand.next() as usize % 9);
            let replacement: Vec<u8> = std::iter::repeat(fill).take(new_len).collect();
            Ok(splice(input, rec.payload_range(), &replacement))
        }
        WireType::ThirtyTwoBit | WireType::SixtyFourBit => {
            let replacement: Vec<u8> = std::iter::repeat(fill).take(current_len).collect();
            if replacement == input[rec.payload_range()] {
                return Err(ProtobufMutationError::InvalidValue);
            }
            Ok(splice(input, rec.payload_range(), &replacement))
        }
        WireType::StartGroup | WireType::EndGroup => Err(ProtobufMutationError::InvalidValue),
    }
}

/// Repeat a random record's payload in place, randomly rewriting the LEN
/// length prefix to match or leaving it stale.
///
/// Port of the ASN.1 `ValueDuplicate` structural arm.
pub fn duplicate_payload<R: Rand>(
    input: &[u8],
    rand: &mut R,
) -> Result<Vec<u8>, ProtobufMutationError> {
    let records = parse_records(input).ok_or(ProtobufMutationError::DecodeError)?;
    let candidates: Vec<&Record> = records
        .iter()
        .filter(|r| r.payload_end > r.payload_start)
        .collect();
    if candidates.is_empty() {
        return Err(ProtobufMutationError::InvalidValue);
    }
    let rec = candidates[rand.below(NonZeroUsize::new(candidates.len()).unwrap())];
    let payload = &input[rec.payload_range()];
    let repeats = 2 + (rand.next() as usize % 3);

    let mut repeated = Vec::with_capacity(payload.len() * repeats);
    for _ in 0..repeats {
        repeated.extend_from_slice(payload);
    }

    match (rec.wire_type, rec.length_prefix_start) {
        (WireType::LengthDelimited, Some(lp_start)) if rand.next() & 1 == 0 => {
            let mut replacement = encode_varint(repeated.len() as u64);
            replacement.extend_from_slice(&repeated);
            Ok(splice(input, lp_start..rec.payload_end, &replacement))
        }
        _ => Ok(splice(input, rec.payload_range(), &repeated)),
    }
}

/// Pick a LEN record, treat its payload as a nested message, and recursively
/// apply a structural mutation (bit flip / insert garbage / truncate /
/// delete record) inside that payload. The outer length prefix is updated.
pub fn recurse_into_len<R: Rand>(
    input: &[u8],
    rand: &mut R,
) -> Result<Vec<u8>, ProtobufMutationError> {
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
    let inner = &input[rec.payload_range()];

    // Only attempt recursion when the inner payload itself parses as a
    // sub-message, otherwise just flip a bit inside it as a fallback.
    let mutated_inner = if parse_records(inner).is_some() {
        // Apply one of several structural mutations recursively.
        let pick = rand.next() as u32 % 4;
        let result = match pick {
            0 => flip_payload_bits(inner, rand),
            1 => insert_garbage(inner, rand),
            2 => truncate(inner, rand),
            _ => delete_record(inner, rand),
        };
        match result {
            Ok(v) => v,
            Err(_) => {
                // Fall back to a single-byte flip.
                let mut v = inner.to_vec();
                if !v.is_empty() {
                    let pos = rand.next() as usize % v.len();
                    v[pos] ^= 1;
                }
                v
            }
        }
    } else {
        let mut v = inner.to_vec();
        if !v.is_empty() {
            let pos = rand.next() as usize % v.len();
            v[pos] ^= 1;
        }
        v
    };

    // Rebuild: original prefix + tag + new-length varint + mutated payload +
    // original suffix after this record.
    let lp_start = rec.length_prefix_start.unwrap();
    let new_len_varint = encode_varint(mutated_inner.len() as u64);
    let mut out = Vec::with_capacity(input.len() + mutated_inner.len());
    out.extend_from_slice(&input[..lp_start]);
    out.extend_from_slice(&new_len_varint);
    out.extend_from_slice(&mutated_inner);
    out.extend_from_slice(&input[rec.end..]);
    Ok(out)
}
