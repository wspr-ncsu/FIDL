//! String/bytes content mutations, applied at the wire level.
//!
//! Port of the ASN.1 string semantic layers.

use libafl_bolts::rands::Rand;
use prost_reflect::{Kind, MessageDescriptor};
use std::collections::HashSet;
use std::num::NonZeroUsize;

use super::strategies::StringStrategy;
use super::wire::{encode_varint, parse_records, Record, WireType};
use super::ProtobufMutationError;

pub fn mutate_string<R: Rand>(
    input: &[u8],
    descriptor: &MessageDescriptor,
    rand: &mut R,
    strategy: StringStrategy,
) -> Result<Vec<u8>, ProtobufMutationError> {
    // The UTF-8-violating arms must land on a `string` field: proto3
    // requires UTF-8 validation there and imposes nothing on `bytes`, so
    // aiming them at a `bytes` field tests nothing. The content arms
    // (control characters, size, length-prefix boundaries) apply to both.
    let utf8_only = strategy.breaks_utf8();
    let targets: HashSet<u32> = descriptor
        .fields()
        .filter(|f| !f.is_map())
        .filter(|f| match f.kind() {
            Kind::String => true,
            Kind::Bytes => !utf8_only,
            _ => false,
        })
        .map(|f| f.number())
        .collect();
    if targets.is_empty() {
        return Err(ProtobufMutationError::InvalidValue);
    }

    let records = parse_records(input).ok_or(ProtobufMutationError::DecodeError)?;
    let candidates: Vec<&Record> = records
        .iter()
        .filter(|r| r.wire_type == WireType::LengthDelimited && targets.contains(&r.field_number))
        .collect();
    if candidates.is_empty() {
        return Err(ProtobufMutationError::InvalidValue);
    }

    let rec = candidates[rand.below(NonZeroUsize::new(candidates.len()).unwrap())];
    let payload = &input[rec.payload_range()];
    let mutated = apply(payload, rand, strategy);
    if mutated == payload {
        return Err(ProtobufMutationError::InvalidValue);
    }

    let lp_start = rec
        .length_prefix_start
        .ok_or(ProtobufMutationError::InvalidValue)?;
    let mut out = Vec::with_capacity(input.len() + mutated.len());
    out.extend_from_slice(&input[..lp_start]);
    out.extend_from_slice(&encode_varint(mutated.len() as u64));
    out.extend_from_slice(&mutated);
    out.extend_from_slice(&input[rec.end..]);
    Ok(out)
}

fn apply<R: Rand>(payload: &[u8], rand: &mut R, strategy: StringStrategy) -> Vec<u8> {
    use StringStrategy as S;
    match strategy {
        S::ControlCharNull => {
            let count = 1 + (rand.next() as usize % 3);
            insert_sequences(payload, rand, count, |_| vec![0x00])
        }
        S::ControlCharRandom => {
            let count = 1 + (rand.next() as usize % 4);
            insert_sequences(payload, rand, count, |r| vec![random_control_byte(r)])
        }
        S::ControlCharPrefix => {
            let count = 1 + (rand.next() as usize % 4);
            let mut out: Vec<u8> = (0..count).map(|_| random_control_byte(rand)).collect();
            out.extend_from_slice(payload);
            out
        }
        S::ControlCharSuffix => {
            let count = 1 + (rand.next() as usize % 4);
            let mut out = payload.to_vec();
            for _ in 0..count {
                out.push(random_control_byte(rand));
            }
            out
        }
        S::InsertInterestingUnicode => {
            let count = 1 + (rand.next() as usize % 4);
            insert_sequences(payload, rand, count, |r| {
                encode_utf8(random_interesting_code_point(r))
            })
        }
        S::InsertRtlOverride => {
            let count = 1 + (rand.next() as usize % 3);
            insert_sequences(payload, rand, count, |r| encode_utf8(random_bidi_control(r)))
        }
        S::InsertSurrogate => {
            let count = 1 + (rand.next() as usize % 2);
            insert_sequences(payload, rand, count, |r| {
                let cp = 0xD800 + (r.next() as u32 % 0x800);
                encode_utf8_raw(cp, 3)
            })
        }
        S::InsertNoncharacter => {
            let count = 1 + (rand.next() as usize % 3);
            insert_sequences(payload, rand, count, |r| {
                encode_utf8(random_noncharacter(r))
            })
        }
        S::InsertBeyondUnicode => {
            let count = 1 + (rand.next() as usize % 2);
            insert_sequences(payload, rand, count, |r| {
                if r.next() & 1 == 0 {
                    let cp = 0x11_0000 + (r.next() as u32 % 0x10_0000);
                    encode_utf8_raw(cp, 4)
                } else {
                    let cp = 0x20_0000 + (r.next() as u32 % 0x3E0_0000);
                    encode_utf8_raw(cp, 5)
                }
            })
        }
        S::InsertHighBytes => {
            let count = 1 + (rand.next() as usize % 4);
            let mut out = payload.to_vec();
            for _ in 0..count {
                let pos = rand.next() as usize % (out.len() + 1);
                out.insert(pos, 0x80 + (rand.next() as u8 % 0x80));
            }
            out
        }
        S::OverlongUtf8 => {
            let width = 2 + (rand.next() as usize % 3);
            let ascii_positions: Vec<usize> = payload
                .iter()
                .enumerate()
                .filter(|(_, b)| **b < 0x80)
                .map(|(i, _)| i)
                .collect();
            if ascii_positions.is_empty() {
                let cp = 0x20 + (rand.next() as u32 % 0x5F);
                insert_sequences(payload, rand, 1, |_| encode_utf8_raw(cp, width))
            } else {
                let idx =
                    ascii_positions[rand.below(NonZeroUsize::new(ascii_positions.len()).unwrap())];
                let mut out = Vec::with_capacity(payload.len() + width);
                out.extend_from_slice(&payload[..idx]);
                out.extend_from_slice(&encode_utf8_raw(payload[idx] as u32, width));
                out.extend_from_slice(&payload[idx + 1..]);
                out
            }
        }
        S::SizeLarge => {
            let target = 8_192 + (rand.next() as usize % 57_344);
            let repeat_source = !payload.is_empty() && rand.next() & 1 == 0;
            let mut out = Vec::with_capacity(target);
            while out.len() < target {
                if repeat_source {
                    out.extend_from_slice(payload);
                } else {
                    out.push(rand.next() as u8);
                }
            }
            out.truncate(target);
            out
        }
        S::LengthPrefixBoundary => {
            let boundaries = [127usize, 128, 16_383, 16_384];
            let base = boundaries[rand.below(NonZeroUsize::new(boundaries.len()).unwrap())];
            let jitter = (rand.next() as usize % 3) as isize - 1;
            let target = (base as isize + jitter).max(0) as usize;
            let mut out = payload.to_vec();
            out.resize_with(target, || rand.next() as u8);
            out
        }
    }
}

fn insert_sequences<R: Rand, F>(
    payload: &[u8],
    rand: &mut R,
    count: usize,
    mut generate: F,
) -> Vec<u8>
where
    F: FnMut(&mut R) -> Vec<u8>,
{
    let mut out = payload.to_vec();
    for _ in 0..count {
        let seq = generate(rand);
        let positions = char_boundaries(&out);
        let pos = positions[rand.below(NonZeroUsize::new(positions.len()).unwrap())];
        out.splice(pos..pos, seq);
    }
    out
}

fn char_boundaries(bytes: &[u8]) -> Vec<usize> {
    match std::str::from_utf8(bytes) {
        Ok(s) => {
            let mut v: Vec<usize> = s.char_indices().map(|(i, _)| i).collect();
            v.push(bytes.len());
            v
        }
        Err(_) => (0..=bytes.len()).collect(),
    }
}

fn random_control_byte<R: Rand>(rand: &mut R) -> u8 {
    if rand.next() % 32 == 0 {
        0x7F
    } else {
        (rand.next() % 0x20) as u8
    }
}

fn random_interesting_code_point<R: Rand>(rand: &mut R) -> u32 {
    match rand.next() % 6 {
        0 => 0x1F600 + (rand.next() as u32 % 0x50),
        1 => 0x1F300 + (rand.next() as u32 % 0x300),
        2 => 0x0300 + (rand.next() as u32 % 0x70),
        3 => {
            let zero_width = [0x200B, 0x200C, 0x200D, 0xFEFF, 0x2060, 0x180E];
            zero_width[rand.next() as usize % zero_width.len()]
        }
        4 => 0xE000 + (rand.next() as u32 % 0x1900),
        _ => 0x1F900 + (rand.next() as u32 % 0x100),
    }
}

fn random_bidi_control<R: Rand>(rand: &mut R) -> u32 {
    let controls = [
        0x202A, 0x202B, 0x202C, 0x202D, 0x202E, 0x2066, 0x2067, 0x2068, 0x2069, 0x200E, 0x200F,
    ];
    controls[rand.next() as usize % controls.len()]
}

fn random_noncharacter<R: Rand>(rand: &mut R) -> u32 {
    if rand.next() & 1 == 0 {
        0xFDD0 + (rand.next() as u32 % 0x20)
    } else {
        let plane = rand.next() as u32 % 17;
        (plane << 16) | 0xFFFE | (rand.next() as u32 & 1)
    }
}

fn encode_utf8(cp: u32) -> Vec<u8> {
    match char::from_u32(cp) {
        Some(c) => {
            let mut buf = [0u8; 4];
            c.encode_utf8(&mut buf).as_bytes().to_vec()
        }
        None => encode_utf8_raw(cp, 3),
    }
}

fn encode_utf8_raw(cp: u32, width: usize) -> Vec<u8> {
    match width {
        1 => vec![(cp & 0x7F) as u8],
        2 => vec![
            0xC0 | ((cp >> 6) & 0x1F) as u8,
            0x80 | (cp & 0x3F) as u8,
        ],
        3 => vec![
            0xE0 | ((cp >> 12) & 0x0F) as u8,
            0x80 | ((cp >> 6) & 0x3F) as u8,
            0x80 | (cp & 0x3F) as u8,
        ],
        4 => vec![
            0xF0 | ((cp >> 18) & 0x07) as u8,
            0x80 | ((cp >> 12) & 0x3F) as u8,
            0x80 | ((cp >> 6) & 0x3F) as u8,
            0x80 | (cp & 0x3F) as u8,
        ],
        _ => vec![
            0xF8 | ((cp >> 24) & 0x03) as u8,
            0x80 | ((cp >> 18) & 0x3F) as u8,
            0x80 | ((cp >> 12) & 0x3F) as u8,
            0x80 | ((cp >> 6) & 0x3F) as u8,
            0x80 | (cp & 0x3F) as u8,
        ],
    }
}
