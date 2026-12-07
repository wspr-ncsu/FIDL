//! Representation Layer - Wire-format mutations that preserve semantic value
//!
//! The Protobuf wire format admits several representations for the same
//! semantic value. These mutations exercise non-canonical (but spec-legal
//! or borderline-legal) encodings that parsers must handle consistently.
//!
//! The strategies implemented here target specific Protobuf wire-level
//! encoding variations that implementations are known to disagree on:
//!
//! * Non-minimal varints (redundant continuation bytes)
//! * Duplicate field occurrences (last-one-wins for scalars, concat for strings,
//!   merge for messages)
//! * Non-packed encoding of a packed field (and vice versa)
//! * Alternate tag/field-number varint widths
//! * Overlong LEN-length prefix (padding the length varint of a LEN record)
//!
//! The constant [`MAX_VARINT_BYTES`] (= 10) is the wire-format ceiling on
//! a varint's byte length — it comes from the spec:
//! <https://protobuf.dev/programming-guides/encoding/#varints>. Any
//! encoded varint larger than 10 bytes is unambiguously malformed and
//! covered by the Protocol-layer `OverlongVarint` strategy instead.

use libafl_bolts::rands::Rand;
use std::num::NonZeroUsize;

use super::wire::{
    encode_tag, encode_varint, encode_varint_padded, parse_records, read_varint, splice, Record,
    WireType, MAX_VARINT_BYTES,
};
use super::ProtobufMutationError;

/// Mutate a Varint payload by padding it with redundant continuation bytes.
/// Decoded value is unchanged, but many parsers will either reject or
/// misinterpret the extra bytes.
pub fn pad_varint<R: Rand>(input: &[u8], rand: &mut R) -> Result<Vec<u8>, ProtobufMutationError> {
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
    let minimal_len = encode_varint(value).len();
    // Already at the maximum legal varint width — nothing to pad with.
    if minimal_len >= MAX_VARINT_BYTES {
        return Err(ProtobufMutationError::InvalidValue);
    }
    // Pick any width strictly larger than the minimal encoding, up to
    // MAX_VARINT_BYTES. The result is still a decode-to-same-value
    // "overlong" varint on the wire.
    let extra = 1 + (rand.next() as usize % (MAX_VARINT_BYTES - minimal_len));
    let target_width = (minimal_len + extra).min(MAX_VARINT_BYTES);
    let padded = encode_varint_padded(value, target_width);
    Ok(splice(input, rec.payload_range(), &padded))
}

/// Duplicate a random record. Per the spec, the merge semantics apply:
///  - Scalar fields: last value wins.
///  - repeated fields: values concatenate.
///  - message fields: fields are merged.
///  - Packed repeated: multiple length-delimited records concatenate.
///
/// This exercises merge semantics and tests whether a decoder applies them
/// consistently across implementations.
pub fn duplicate_record<R: Rand>(
    input: &[u8],
    rand: &mut R,
) -> Result<Vec<u8>, ProtobufMutationError> {
    let records = parse_records(input).ok_or(ProtobufMutationError::DecodeError)?;
    if records.is_empty() {
        return Err(ProtobufMutationError::InvalidValue);
    }
    let idx = rand.below(NonZeroUsize::new(records.len()).unwrap());
    let rec = &records[idx];
    let rec_bytes = &input[rec.start..rec.end];
    let mut out = Vec::with_capacity(input.len() + rec_bytes.len());
    out.extend_from_slice(&input[..rec.end]);
    out.extend_from_slice(rec_bytes);
    out.extend_from_slice(&input[rec.end..]);
    Ok(out)
}

/// Reorder the records in the message. Protobuf explicitly allows fields to
/// appear in any order on the wire. Reordering should produce a semantically
/// equivalent message, but some parsers assume or optimize for a particular
/// ordering.
pub fn reorder_records<R: Rand>(
    input: &[u8],
    rand: &mut R,
) -> Result<Vec<u8>, ProtobufMutationError> {
    let records = parse_records(input).ok_or(ProtobufMutationError::DecodeError)?;
    if records.len() < 2 {
        return Err(ProtobufMutationError::InvalidValue);
    }
    let mut indices: Vec<usize> = (0..records.len()).collect();
    // Fisher-Yates shuffle using the provided RNG.
    for i in (1..indices.len()).rev() {
        let j = rand.below(NonZeroUsize::new(i + 1).unwrap());
        indices.swap(i, j);
    }
    // If shuffle produced the identity permutation, force one swap.
    if indices.iter().enumerate().all(|(i, &v)| i == v) {
        indices.swap(0, 1);
    }
    let mut out = Vec::with_capacity(input.len());
    for i in indices {
        let r = &records[i];
        out.extend_from_slice(&input[r.start..r.end]);
    }
    Ok(out)
}

/// Widen the tag varint so the tag uses more bytes than strictly necessary.
/// Decoded (field_number, wire_type) is preserved, but many parsers reject
/// non-minimal tags.
pub fn pad_tag<R: Rand>(input: &[u8], rand: &mut R) -> Result<Vec<u8>, ProtobufMutationError> {
    let records = parse_records(input).ok_or(ProtobufMutationError::DecodeError)?;
    if records.is_empty() {
        return Err(ProtobufMutationError::InvalidValue);
    }
    let idx = rand.below(NonZeroUsize::new(records.len()).unwrap());
    let rec = &records[idx];
    let (tag, tag_len) = read_varint(input, rec.start).ok_or(ProtobufMutationError::DecodeError)?;
    if tag_len >= MAX_VARINT_BYTES {
        return Err(ProtobufMutationError::InvalidValue);
    }
    let extra = 1 + (rand.next() as usize % (MAX_VARINT_BYTES - tag_len));
    let target_width = (tag_len + extra).min(MAX_VARINT_BYTES);
    let padded_tag = encode_varint_padded(tag, target_width);
    Ok(splice(input, rec.tag_range(), &padded_tag))
}

/// Pad the length-prefix varint of a LEN record with redundant continuation
/// bytes. The declared length is unchanged; only its encoding widens. Strict
/// parsers should reject, but many libraries accept overlong varints silently.
pub fn pad_length_prefix<R: Rand>(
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
    let (lp_start, lp_end) = (
        rec.length_prefix_start.unwrap(),
        rec.length_prefix_end.unwrap(),
    );
    let (length, sz) = read_varint(input, lp_start).ok_or(ProtobufMutationError::DecodeError)?;
    if sz >= MAX_VARINT_BYTES {
        return Err(ProtobufMutationError::InvalidValue);
    }
    let extra = 1 + (rand.next() as usize % (MAX_VARINT_BYTES - sz));
    let target_width = (sz + extra).min(MAX_VARINT_BYTES);
    let padded = encode_varint_padded(length, target_width);
    Ok(splice(input, lp_start..lp_end, &padded))
}

/// Concatenate the message with a mutated copy of itself to exercise
/// merge semantics.
///
/// Per the Protobuf wire spec, concatenating two encoded messages is
/// equivalent to merging them: scalar fields take the last value,
/// repeated fields concatenate, and sub-messages merge recursively. If
/// we just appended the message to itself verbatim the "last value" for
/// every scalar would equal the original, and the merge would be a
/// no-op — any parser that simply ignored the second copy would look
/// correct.
///
/// Instead we mutate one byte inside one record's payload in the
/// duplicated half before concatenating, so the decoded result depends
/// on merge semantics being applied correctly:
///
///  * Scalar fields: last-one-wins, so the mutated value should appear
///    in the decoded message.
///  * Repeated / sub-message fields: both copies should end up in the
///    decoded result.
///
/// Any parser that silently drops the second copy, swaps the order, or
/// fails to merge will decode to something different.
pub fn concat_message<R: Rand>(
    input: &[u8],
    rand: &mut R,
) -> Result<Vec<u8>, ProtobufMutationError> {
    if input.is_empty() {
        return Err(ProtobufMutationError::InvalidValue);
    }
    let records = parse_records(input).ok_or(ProtobufMutationError::DecodeError)?;
    if records.is_empty() {
        return Err(ProtobufMutationError::InvalidValue);
    }
    // Pick one record whose payload is at least 1 byte and flip a bit
    // inside a copy of the input. That copy becomes the merged half.
    let candidates: Vec<usize> = records
        .iter()
        .enumerate()
        .filter(|(_, r)| r.payload_end > r.payload_start)
        .map(|(i, _)| i)
        .collect();
    if candidates.is_empty() {
        return Err(ProtobufMutationError::InvalidValue);
    }
    let pick = candidates[rand.below(NonZeroUsize::new(candidates.len()).unwrap())];
    let rec = &records[pick];
    let mut second_half = input.to_vec();
    let payload = rec.payload_range();
    let off = payload.start + (rand.next() as usize % (payload.end - payload.start));
    let bit = rand.next() as u8 & 0x7;
    second_half[off] ^= 1 << bit;

    let mut out = Vec::with_capacity(input.len() + second_half.len());
    out.extend_from_slice(input);
    out.extend_from_slice(&second_half);
    Ok(out)
}

/// Flip a repeated scalar field between packed and unpacked encoding.
///
/// Packed: single LEN record containing the concatenated varint/i32/i64
/// payloads. Unpacked: one record per element. proto3 defaults to packed
/// for scalar repeated fields, proto2 defaults to unpacked. Parsers are
/// required to accept both forms regardless of the declared default, and
/// this mutation explicitly exercises that path.
///
/// Two directions are supported:
///
///  * **Pack (unpacked → packed)**: group consecutive same-field
///    varint/i32/i64 records into a single LEN record. Schema-free
///    because wire type alone tells us everything we need.
///  * **Unpack (packed → unpacked)**: take a LEN record whose schema
///    declares a repeated numeric field, parse its payload as a packed
///    sequence of fixed-width values, and emit one record per element.
///    **Requires** the descriptor because otherwise a `string` or
///    sub-message LEN would be mis-interpreted as packed varints. The
///    descriptor is accessed through the optional `schema` argument.
pub fn toggle_packing<R: Rand>(
    input: &[u8],
    rand: &mut R,
    schema: Option<&prost_reflect::MessageDescriptor>,
) -> Result<Vec<u8>, ProtobufMutationError> {
    let records = parse_records(input).ok_or(ProtobufMutationError::DecodeError)?;
    if records.is_empty() {
        return Err(ProtobufMutationError::InvalidValue);
    }

    // --- PACK direction (unpacked -> packed) -------------------------------
    //
    // Walk the records looking for consecutive runs of the same
    // (field_number, wire_type) where the wire_type is varint/i32/i64.
    let mut groups: Vec<Vec<usize>> = Vec::new();
    let mut current: Vec<usize> = Vec::new();
    let mut current_field: Option<(u32, WireType)> = None;
    for (i, r) in records.iter().enumerate() {
        if !matches!(
            r.wire_type,
            WireType::Varint | WireType::ThirtyTwoBit | WireType::SixtyFourBit
        ) {
            if current.len() > 1 {
                groups.push(std::mem::take(&mut current));
            } else {
                current.clear();
            }
            current_field = None;
            continue;
        }
        match current_field {
            Some((fn_, wt)) if fn_ == r.field_number && wt == r.wire_type => {
                current.push(i);
            }
            _ => {
                if current.len() > 1 {
                    groups.push(std::mem::take(&mut current));
                } else {
                    current.clear();
                }
                current_field = Some((r.field_number, r.wire_type));
                current.push(i);
            }
        }
    }
    if current.len() > 1 {
        groups.push(current);
    }

    // --- UNPACK direction (packed -> unpacked) -----------------------------
    //
    // Only safe when the schema tells us the LEN record holds a packed
    // repeated numeric field.
    let mut unpack_candidates: Vec<(usize, WireType)> = Vec::new();
    if let Some(desc) = schema {
        use prost_reflect::Kind;
        for (i, r) in records.iter().enumerate() {
            if r.wire_type != WireType::LengthDelimited {
                continue;
            }
            if r.payload_end == r.payload_start {
                continue;
            }
            let Some(field) = desc.get_field(r.field_number) else {
                continue;
            };
            if !field.is_list() {
                continue;
            }
            let element_wt = match field.kind() {
                Kind::Int32
                | Kind::Int64
                | Kind::Uint32
                | Kind::Uint64
                | Kind::Sint32
                | Kind::Sint64
                | Kind::Bool
                | Kind::Enum(_) => WireType::Varint,
                Kind::Fixed32 | Kind::Sfixed32 | Kind::Float => WireType::ThirtyTwoBit,
                Kind::Fixed64 | Kind::Sfixed64 | Kind::Double => WireType::SixtyFourBit,
                _ => continue, // string, bytes, message → skip
            };
            unpack_candidates.push((i, element_wt));
        }
    }

    // If both directions are available, pick one at random; otherwise pick
    // whichever is non-empty.
    let direction = if !groups.is_empty() && !unpack_candidates.is_empty() {
        (rand.next() & 1) as u8
    } else if !groups.is_empty() {
        0
    } else if !unpack_candidates.is_empty() {
        1
    } else {
        return Err(ProtobufMutationError::InvalidValue);
    };

    if direction == 0 {
        let g_idx = rand.below(NonZeroUsize::new(groups.len()).unwrap());
        let group = &groups[g_idx];

        // Pack a random sub-run: a partially-packed field is a legal encoding
        // parsers must merge, and it keeps this arm from being a fixed rewrite.
        let len = group.len();
        let take = (2 + (rand.next() as usize % (len - 1).max(1))).min(len);
        let start_idx = rand.next() as usize % (len - take + 1);
        let group = &group[start_idx..start_idx + take];

        let first_rec = &records[group[0]];
        let last_rec = &records[*group.last().unwrap()];

        let mut packed_payload = Vec::new();
        for &i in group {
            let r = &records[i];
            packed_payload.extend_from_slice(&input[r.payload_range()]);
        }

        let mut replacement = Vec::new();
        replacement.extend_from_slice(&encode_tag(
            first_rec.field_number,
            WireType::LengthDelimited,
        ));
        replacement.extend_from_slice(&encode_varint(packed_payload.len() as u64));
        replacement.extend_from_slice(&packed_payload);

        return Ok(splice(input, first_rec.start..last_rec.end, &replacement));
    }

    // direction == 1: schema-guided unpack.
    let pick = rand.below(NonZeroUsize::new(unpack_candidates.len()).unwrap());
    let (rec_idx, element_wt) = unpack_candidates[pick];
    let rec = &records[rec_idx];
    let payload = &input[rec.payload_range()];

    // Split the packed run at a random element short of the end: earlier
    // elements stay packed, the rest become individual records.
    let mut bounds: Vec<usize> = vec![0];
    let mut p = 0;
    while p < payload.len() {
        let n = match element_wt {
            WireType::Varint => {
                read_varint(payload, p)
                    .ok_or(ProtobufMutationError::DecodeError)?
                    .1
            }
            WireType::ThirtyTwoBit => 4,
            WireType::SixtyFourBit => 8,
            _ => unreachable!("filtered in candidate collection"),
        };
        if p + n > payload.len() {
            return Err(ProtobufMutationError::DecodeError);
        }
        p += n;
        bounds.push(p);
    }
    let element_count = bounds.len() - 1;
    if element_count == 0 {
        return Err(ProtobufMutationError::InvalidValue);
    }
    let split = rand.next() as usize % element_count;
    let keep_end = bounds[split];

    let mut replacement = Vec::new();
    if keep_end > 0 {
        replacement.extend_from_slice(&encode_tag(rec.field_number, WireType::LengthDelimited));
        replacement.extend_from_slice(&encode_varint(keep_end as u64));
        replacement.extend_from_slice(&payload[..keep_end]);
    }
    let mut p = keep_end;
    while p < payload.len() {
        replacement.extend_from_slice(&encode_tag(rec.field_number, element_wt));
        match element_wt {
            WireType::Varint => {
                let (v, n) = read_varint(payload, p).ok_or(ProtobufMutationError::DecodeError)?;
                replacement.extend_from_slice(&encode_varint(v));
                p += n;
            }
            WireType::ThirtyTwoBit => {
                if p + 4 > payload.len() {
                    return Err(ProtobufMutationError::DecodeError);
                }
                replacement.extend_from_slice(&payload[p..p + 4]);
                p += 4;
            }
            WireType::SixtyFourBit => {
                if p + 8 > payload.len() {
                    return Err(ProtobufMutationError::DecodeError);
                }
                replacement.extend_from_slice(&payload[p..p + 8]);
                p += 8;
            }
            _ => unreachable!("filtered in candidate collection"),
        }
    }
    Ok(splice(input, rec.start..rec.end, &replacement))
}
