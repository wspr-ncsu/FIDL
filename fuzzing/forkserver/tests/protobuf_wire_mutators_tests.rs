//! Wire-layer mutator tests.
//!
//! These tests exercise the Representation, Structural, and Protocol
//! layer Protobuf mutators directly against a simple encoded message
//! and assert concrete wire-level effects per mutator. All parsing goes
//! through `prost::encoding` via the wrappers in
//! `differential_harness::encodings::protobuf::wire`.

use differential_harness::encodings::protobuf::wire::{
    encode_tag, encode_varint, encode_varint_padded, parse_records, read_tag, read_varint, WireType,
    MAX_VARINT_BYTES,
};
use differential_harness::encodings::protobuf::{
    ProtobufConfig, ProtobufMutator, ProtobufStrategy, ProtocolStrategy, RepresentationStrategy,
    StructuralStrategy,
};
use libafl_bolts::rands::StdRand;
use prost::Message;
use prost_reflect::{DynamicMessage, Value};
use std::path::PathBuf;

fn fixture_path(filename: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("fixtures")
        .join(filename)
}

/// SplitMix64 finalizer. See the note in `protobuf_all_mutators_tests.rs`:
/// seeding a PRNG from small consecutive integers correlates the first few
/// draws, which are the ones a mutator spends selecting its target record.
fn mix(seed: u64) -> u64 {
    let mut z = seed.wrapping_add(0x9E37_79B9_7F4A_7C15);
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

fn make_mutator() -> (ProtobufMutator, Vec<u8>) {
    let config = ProtobufConfig {
        message_name: "test.SimpleMessage".to_string(),
        descriptor_path: fixture_path("simple_message.desc"),
    };
    let mutator = ProtobufMutator::new(config).unwrap();
    let mut msg = DynamicMessage::new(mutator.message_descriptor().clone());
    msg.set_field_by_name("id", Value::I32(42));
    msg.set_field_by_name("name", Value::String("hello".to_string()));
    msg.set_field_by_name("active", Value::Bool(true));
    let bytes = msg.encode_to_vec();
    (mutator, bytes)
}

/// Fixture that exercises every Representation strategy:
///
/// - `id` (varint) covers PadVarint / PadTag / NonCanonicalTag.
/// - `name` (LEN) covers PadLengthPrefix.
/// - `tags = [10, 20]` is an **unpacked** repeated field in proto2, which
///   produces two consecutive wire-type-0 records with the same field
///   number — the exact input TogglePacking needs to pack them.
fn make_mutator_all_reps() -> (ProtobufMutator, Vec<u8>) {
    let config = ProtobufConfig {
        message_name: "p2.RequiredMessage".to_string(),
        descriptor_path: fixture_path("proto2_required.desc"),
    };
    let mutator = ProtobufMutator::new(config).unwrap();
    let mut msg = DynamicMessage::new(mutator.message_descriptor().clone());
    msg.set_field_by_name("id", Value::I32(1));
    msg.set_field_by_name("name", Value::String("r".to_string()));
    msg.set_field_by_name("tags", Value::List(vec![Value::I32(10), Value::I32(20)]));
    let bytes = msg.encode_to_vec();
    (mutator, bytes)
}

// ---------------------------------------------------------------------------
// Wire-layer primitives (varint encode/decode/padding and tag round-trip)
// all delegate to prost via the wire::* wrappers — these tests make that
// integration explicit.
// ---------------------------------------------------------------------------

#[test]
fn padded_varint_preserves_decoded_value() {
    // A padded varint must still decode to the same value via prost.
    for v in [0u64, 1, 127, 128, 300, 1_000_000] {
        let padded = encode_varint_padded(v, 10);
        assert_eq!(padded.len(), 10);
        let (decoded, n) = read_varint(&padded, 0).unwrap();
        assert_eq!(decoded, v);
        assert_eq!(n, 10);
    }
}

#[test]
fn representation_mutations_produce_expected_wire_level_change() {
    // Stronger than "output exists": for every representation strategy,
    // check a concrete wire-level invariant the mutator is supposed to
    // establish.
    let (mut mutator, bytes) = make_mutator_all_reps();
    let orig_records = parse_records(&bytes).unwrap();
    let orig_total = bytes.len();

    for s in RepresentationStrategy::all() {
        let strategy = ProtobufStrategy::Representation(s);
        let mut proof_seen = false;
        for seed in 0..64 {
            let mut r = StdRand::with_seed(mix(seed));
            let Some(mutated) = mutator.mutate_bytes(&bytes, &mut r, &strategy) else {
                continue;
            };
            match s {
                RepresentationStrategy::PadVarint
                | RepresentationStrategy::PadTag
                | RepresentationStrategy::PadLengthPrefix
                | RepresentationStrategy::ConcatMessage
                | RepresentationStrategy::DuplicateRecord => {
                    assert!(mutated.len() > orig_total);
                }
                RepresentationStrategy::ReorderRecords => {
                    assert_eq!(mutated.len(), orig_total);
                    // Field-number multiset preserved.
                    let new = parse_records(&mutated).unwrap();
                    let mut a: Vec<u32> = orig_records.iter().map(|r| r.field_number).collect();
                    let mut b: Vec<u32> = new.iter().map(|r| r.field_number).collect();
                    a.sort();
                    b.sort();
                    assert_eq!(a, b);
                    // But the byte order must differ.
                    assert_ne!(mutated, bytes);
                }
                RepresentationStrategy::TogglePacking => {
                    // For the proto2 fixture the two varint records for
                    // field 3 must have been combined into one LEN
                    // record — or (if unpack chosen) into two varint
                    // records (already the case, so ignore).
                    let new = parse_records(&mutated).unwrap();
                    let f3: Vec<_> = new.iter().filter(|r| r.field_number == 3).collect();
                    assert!(!f3.is_empty(), "field 3 disappeared under TogglePacking");
                    // Either packed (1 record) or unpacked (2 records).
                    assert!(f3.len() == 1 || f3.len() == 2);
                }
            }
            proof_seen = true;
            break;
        }
        assert!(
            proof_seen,
            "representation strategy {:?} never produced a valid output",
            s
        );
    }
}

#[test]
fn structural_mutations_produce_expected_byte_level_change() {
    let (mut mutator, bytes) = make_mutator();
    let orig_records = parse_records(&bytes).unwrap();

    for s in StructuralStrategy::all() {
        if s.is_map_entry() {
            // SimpleMessage declares no map field, so these arms have nothing
            // to reach into. They are covered against the map-bearing wkt
            // fixture in protobuf_ported_mutators_tests.rs.
            continue;
        }
        let strategy = ProtobufStrategy::Structural(s);
        let mut proof_seen = false;
        for seed in 0..64 {
            let mut r = StdRand::with_seed(mix(seed));
            let Some(mutated) = mutator.mutate_bytes(&bytes, &mut r, &strategy) else {
                continue;
            };
            match s {
                StructuralStrategy::Truncate => {
                    assert!(mutated.len() < bytes.len());
                    assert!(bytes.starts_with(&mutated));
                }
                StructuralStrategy::InsertGarbage => {
                    assert!(mutated.len() > bytes.len());
                }
                StructuralStrategy::DeleteRecord => {
                    let new = parse_records(&mutated).unwrap();
                    assert_eq!(new.len(), orig_records.len() - 1);
                }
                StructuralStrategy::FlipPayloadBits => {
                    assert_eq!(mutated.len(), bytes.len());
                    assert_ne!(mutated, bytes);
                }
                StructuralStrategy::SwapRecords => {
                    assert_eq!(mutated.len(), bytes.len());
                    assert_ne!(mutated, bytes);
                }
                StructuralStrategy::EmptyMessage => {
                    // Either a truly empty buffer, or one whose every
                    // remaining record carries its type's zero value.
                    let all_defaults = parse_records(&mutated)
                        .map(|recs| {
                            recs.iter()
                                .all(|r| mutated[r.payload_range()].iter().all(|b| *b == 0))
                        })
                        .unwrap_or(false);
                    assert!(
                        mutated.is_empty() || all_defaults,
                        "EmptyMessage produced a non-default record"
                    );
                    assert!(mutated.len() < bytes.len());
                }
                StructuralStrategy::PayloadAllZeros | StructuralStrategy::PayloadAllOnes => {
                    // The fixture contains no 0x00 or 0xFF byte, so the fill
                    // is directly observable. The result may be unparseable
                    // by design (a run of 0x00 can form a field-number-0
                    // tag), so this checks bytes rather than records.
                    let fill = if matches!(s, StructuralStrategy::PayloadAllZeros) {
                        0x00u8
                    } else {
                        0xFFu8
                    };
                    assert!(!bytes.contains(&fill), "fixture already contains the fill");
                    assert!(
                        mutated.contains(&fill),
                        "{s:?} produced no {fill:#04x} bytes"
                    );
                    assert_ne!(mutated, bytes);
                }
                StructuralStrategy::DuplicatePayload => {
                    assert!(
                        mutated.len() > bytes.len(),
                        "DuplicatePayload did not grow the buffer"
                    );
                }
                StructuralStrategy::FlipWireType => {
                    // Tag is rewritten in place, so each original record
                    // start is still where a tag begins. At least one
                    // wire-type bit-pattern at an original start must
                    // differ from the original record's wire type.
                    let differs = orig_records.iter().any(|r| {
                        let Some((tag, _)) = read_varint(&mutated, r.start) else {
                            return false;
                        };
                        (tag & 0x7) as u8 != r.wire_type as u8
                    });
                    assert!(
                        differs,
                        "FlipWireType produced no observable wire-type change"
                    );
                }
                StructuralStrategy::MutateFieldNumber => {
                    // Tag is rewritten in place; the field number at one
                    // of the original tag start positions must now differ.
                    let differs = orig_records.iter().any(|r| {
                        let Some((tag, _)) = read_varint(&mutated, r.start) else {
                            return false;
                        };
                        (tag >> 3) as u32 != r.field_number
                    });
                    assert!(
                        differs,
                        "MutateFieldNumber produced no observable field-number change"
                    );
                }
                StructuralStrategy::CorruptLength => {
                    // CorruptLength only targets LEN records, splicing a
                    // new length-prefix varint. Either the buffer length
                    // changed (varint widened) or the declared length at
                    // the prefix differs from the original.
                    let len_changed = mutated.len() != bytes.len();
                    let prefix_changed = orig_records.iter().any(|r| {
                        let Some(lp_start) = r.length_prefix_start else {
                            return false;
                        };
                        let lp_end = r.length_prefix_end.unwrap();
                        if mutated.len() < lp_end {
                            return true;
                        }
                        bytes[lp_start..lp_end] != mutated[lp_start..lp_end]
                    });
                    assert!(
                        len_changed || prefix_changed,
                        "CorruptLength left every length prefix and total length intact"
                    );
                }
                StructuralStrategy::RecurseIntoLen => {
                    // Some LEN payload's bytes must have been altered.
                    let payload_changed = orig_records.iter().any(|r| {
                        let Some(_) = r.length_prefix_start else {
                            return false;
                        };
                        let payload = r.payload_range();
                        if mutated.len() < payload.end {
                            return true;
                        }
                        bytes[payload.clone()] != mutated[payload]
                    });
                    // RecurseIntoLen may also widen the payload (insert
                    // garbage), in which case total length will differ.
                    assert!(
                        payload_changed || mutated.len() != bytes.len(),
                        "RecurseIntoLen left every LEN payload byte-for-byte intact"
                    );
                }
                // Skipped above — this fixture has no map field.
                StructuralStrategy::MapDuplicateKey
                | StructuralStrategy::MapMissingKey
                | StructuralStrategy::MapMissingValue
                | StructuralStrategy::MapExtraField => unreachable!(),
            }
            proof_seen = true;
            break;
        }
        assert!(
            proof_seen,
            "structural strategy {:?} never produced a valid output",
            s
        );
    }
}

#[test]
fn protocol_mutations_produce_expected_spec_violation() {
    let (mut mutator, bytes) = make_mutator();

    for s in ProtocolStrategy::all() {
        let strategy = ProtobufStrategy::Protocol(s);
        let mut proof_seen = false;
        for seed in 0..64 {
            let mut r = StdRand::with_seed(mix(seed));
            let Some(mutated) = mutator.mutate_bytes(&bytes, &mut r, &strategy) else {
                continue;
            };
            match s {
                ProtocolStrategy::OverlongVarint => {
                    // Either 11..=14 bytes or exactly 10 bytes with
                    // invalid high-bit pattern; growth ≥ 9 bytes compared
                    // to the original record's varint (simple_message
                    // has 1-byte varints).
                    assert!(mutated.len() > bytes.len() + 8);
                }
                ProtocolStrategy::ReservedWireType => {
                    // Look for a byte whose low 3 bits are 6 or 7 at an
                    // original record start position.
                    let orig = parse_records(&bytes).unwrap();
                    let found = orig.iter().any(|r| {
                        mutated
                            .get(r.start)
                            .map_or(false, |b| b & 0x7 == 6 || b & 0x7 == 7)
                    });
                    assert!(found, "no reserved wire type emitted");
                }
                ProtocolStrategy::FieldNumberZero => {
                    const MAX_LEGAL: u64 = (1u64 << 29) - 1;
                    let orig = parse_records(&bytes).unwrap();
                    let found = orig.iter().any(|r| {
                        let Some((tag, _)) = read_varint(&mutated, r.start) else {
                            return false;
                        };
                        let fn_ = tag >> 3;
                        fn_ == 0 || (19_000..=19_999).contains(&fn_) || fn_ > MAX_LEGAL
                    });
                    assert!(found);
                }
                ProtocolStrategy::InjectGroup => {
                    // Mutation appends to the buffer; tail varint's wire
                    // type must be SGROUP (3).
                    assert!(mutated.starts_with(&bytes));
                    assert!(mutated.len() > bytes.len());
                    let (tag, _) = read_varint(&mutated, bytes.len()).unwrap();
                    assert_eq!(tag & 0x7, 3);
                }
                ProtocolStrategy::CorruptUtf8 => {
                    // At least one originally-valid LEN payload must be
                    // invalid UTF-8 after the mutation.
                    assert_eq!(mutated.len(), bytes.len());
                    let orig = parse_records(&bytes).unwrap();
                    let any_invalid = orig.iter().any(|r| {
                        if r.wire_type != WireType::LengthDelimited {
                            return false;
                        }
                        std::str::from_utf8(&mutated[r.payload_range()]).is_err()
                    });
                    assert!(
                        any_invalid,
                        "CorruptUtf8 left every LEN payload as valid UTF-8"
                    );
                }
                ProtocolStrategy::BreakZigzag => {
                    // The mutator XORs the low bit of a varint payload,
                    // so at least one varint record's decoded value must
                    // have flipped parity relative to the original.
                    let orig = parse_records(&bytes).unwrap();
                    let parity_flipped = orig.iter().any(|r| {
                        if r.wire_type != WireType::Varint {
                            return false;
                        }
                        let Some((old_v, _)) = read_varint(&bytes, r.payload_start) else {
                            return false;
                        };
                        let Some((new_v, _)) = read_varint(&mutated, r.payload_start) else {
                            return false;
                        };
                        (old_v ^ new_v) & 1 == 1
                    });
                    assert!(
                        parity_flipped,
                        "BreakZigzag left every varint's low bit unchanged"
                    );
                }
                ProtocolStrategy::NonCanonicalTag => {
                    // Protocol-layer arm: the tag must be encoded in a form
                    // the spec forbids outright, i.e. past the 10-byte /
                    // 64-bit varint ceiling. The merely-non-minimal (still
                    // legal, <= 10 byte) tag belongs to
                    // `RepresentationStrategy::PadTag`; if this assertion
                    // ever relaxes to `1..=9` again the two arms have
                    // collapsed back into the same operation.
                    assert!(mutated.len() > bytes.len());
                    let grown = mutated.len() - bytes.len();
                    let minimal_tag_len = 1; // single-byte tags in this fixture
                    assert!(
                        grown + minimal_tag_len >= MAX_VARINT_BYTES,
                        "NonCanonicalTag produced a {}-byte tag, which PadTag already covers",
                        grown + minimal_tag_len
                    );
                }
            }
            proof_seen = true;
            break;
        }
        assert!(
            proof_seen,
            "protocol strategy {:?} never produced a valid output",
            s
        );
    }
}

#[test]
fn duplicate_record_preserves_semantic_equivalence_for_scalars() {
    // Duplicating a scalar record is last-one-wins — the decoded value
    // must match the original.
    let (mut mutator, bytes) = make_mutator();
    let original = mutator.message_descriptor().clone();
    let original_msg = DynamicMessage::decode(original.clone(), bytes.as_slice()).unwrap();
    let strategy = ProtobufStrategy::Representation(RepresentationStrategy::DuplicateRecord);

    let mutated = mutator
        .mutate_bytes(&bytes, &mut StdRand::with_seed(7), &strategy)
        .expect("duplicate_record should succeed");
    assert!(mutated.len() > bytes.len());
    let after = DynamicMessage::decode(original.clone(), mutated.as_slice())
        .expect("duplicated message must decode via prost-reflect");
    // The original message must not be at proto3 defaults — otherwise a
    // last-one-wins comparison between identical values would be vacuous.
    assert_eq!(
        original_msg.get_field_by_name("id").unwrap().as_i32(),
        Some(42),
        "original id must be non-default"
    );
    assert_eq!(
        original_msg.get_field_by_name("name").unwrap().as_str(),
        Some("hello"),
        "original name must be non-default"
    );
    assert_eq!(
        original_msg.get_field_by_name("active").unwrap().as_bool(),
        Some(true),
        "original active must be non-default"
    );
    // All scalar fields decode to the same value (last-one-wins on the
    // duplicated record).
    assert_eq!(
        after.get_field_by_name("id"),
        original_msg.get_field_by_name("id")
    );
    assert_eq!(
        after.get_field_by_name("name"),
        original_msg.get_field_by_name("name")
    );
    assert_eq!(
        after.get_field_by_name("active"),
        original_msg.get_field_by_name("active")
    );
}

#[test]
fn reorder_produces_different_bytes_but_same_decoded_message() {
    let (mut mutator, bytes) = make_mutator();
    let desc = mutator.message_descriptor().clone();
    let original_msg = DynamicMessage::decode(desc.clone(), bytes.as_slice()).unwrap();
    let strategy = ProtobufStrategy::Representation(RepresentationStrategy::ReorderRecords);
    for seed in 0..32 {
        let Some(mutated) = mutator.mutate_bytes(&bytes, &mut StdRand::with_seed(mix(seed)), &strategy)
        else {
            continue;
        };
        if mutated == bytes {
            continue;
        }
        let after = DynamicMessage::decode(desc.clone(), mutated.as_slice())
            .expect("reordered message must decode");
        // Same field values, different byte order.
        assert_eq!(
            after.get_field_by_name("id"),
            original_msg.get_field_by_name("id")
        );
        assert_eq!(
            after.get_field_by_name("name"),
            original_msg.get_field_by_name("name")
        );
        assert_eq!(
            after.get_field_by_name("active"),
            original_msg.get_field_by_name("active")
        );
        return;
    }
    panic!("reorder_records must yield a different-but-decodable encoding");
}

#[test]
fn overlong_varint_emits_buffer_longer_than_original() {
    let (mut mutator, bytes) = make_mutator();
    let strategy = ProtobufStrategy::Protocol(ProtocolStrategy::OverlongVarint);
    let mut rand = StdRand::with_seed(11);
    let mutated = mutator
        .mutate_bytes(&bytes, &mut rand, &strategy)
        .expect("overlong_varint should succeed");
    // 10-byte replacement for a 1-byte original: growth ≥ 9.
    assert!(mutated.len() >= bytes.len() + 9);
    // The first record's tag is still parseable.
    let (_fn, _wt, _n) = read_tag(&mutated, 0).expect("tag must still parse");
}

#[test]
fn reserved_wire_type_is_emitted_somewhere() {
    let (mut mutator, bytes) = make_mutator();
    let strategy = ProtobufStrategy::Protocol(ProtocolStrategy::ReservedWireType);
    let orig = parse_records(&bytes).unwrap();
    let mutated = mutator
        .mutate_bytes(&bytes, &mut StdRand::with_seed(13), &strategy)
        .expect("reserved_wire_type should succeed");
    // Look for a byte whose low 3 bits are 6 or 7 at an original record
    // start. This is strictly a byte-level assertion so we don't rely on
    // the full stream still parsing (which prost rejects for reserved
    // wire types, as expected).
    let found_reserved = orig.iter().any(|r| {
        let Some(&b) = mutated.get(r.start) else {
            return false;
        };
        (b & 0x7) == 6 || (b & 0x7) == 7
    });
    assert!(found_reserved);
}

#[test]
fn read_varint_rejects_overlong_10byte_values_via_prost() {
    // 10 bytes where the final byte has bits beyond bit 0 set encodes
    // more than 64 significant bits and must be rejected by prost.
    let bad = [0x80u8, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x02];
    assert!(read_varint(&bad, 0).is_none());

    let bad2 = [0x80u8, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x81];
    assert!(read_varint(&bad2, 0).is_none());

    // A genuine 10-byte encoding of u64::MAX must still decode.
    let max = [0xffu8, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0x01];
    let (v, n) = read_varint(&max, 0).unwrap();
    assert_eq!(v, u64::MAX);
    assert_eq!(n, 10);
}

#[test]
fn pad_varint_with_already_10_byte_value_returns_none() {
    // Encode a message whose only varint is u64::MAX (minimal length = 10).
    let mut buf = Vec::new();
    buf.extend_from_slice(&encode_tag(1, WireType::Varint));
    buf.extend_from_slice(&encode_varint(u64::MAX));
    assert_eq!(encode_varint(u64::MAX).len(), 10);

    let config = ProtobufConfig {
        message_name: "test.SimpleMessage".to_string(),
        descriptor_path: fixture_path("simple_message.desc"),
    };
    let mut mutator = ProtobufMutator::new(config).unwrap();
    let strategy = ProtobufStrategy::Representation(RepresentationStrategy::PadVarint);
    let mut rand = StdRand::with_seed(1);
    let result = mutator.mutate_bytes(&buf, &mut rand, &strategy);
    assert!(result.is_none());
}

#[test]
fn parse_records_handles_all_wire_types_via_prost() {
    // Build a buffer with one record of each primitive wire type and
    // verify parse_records (which delegates to prost) recovers them.
    let mut buf = Vec::new();
    buf.extend_from_slice(&encode_tag(1, WireType::Varint));
    buf.extend_from_slice(&encode_varint(42));
    buf.extend_from_slice(&encode_tag(2, WireType::LengthDelimited));
    buf.extend_from_slice(&encode_varint(2));
    buf.extend_from_slice(&[0xde, 0xad]);
    buf.extend_from_slice(&encode_tag(3, WireType::ThirtyTwoBit));
    buf.extend_from_slice(&[1, 2, 3, 4]);
    buf.extend_from_slice(&encode_tag(4, WireType::SixtyFourBit));
    buf.extend_from_slice(&[1, 2, 3, 4, 5, 6, 7, 8]);

    let recs = parse_records(&buf).expect("parse should succeed via prost");
    assert_eq!(recs.len(), 4);
    assert_eq!(recs[0].wire_type, WireType::Varint);
    assert_eq!(recs[1].wire_type, WireType::LengthDelimited);
    assert_eq!(recs[2].wire_type, WireType::ThirtyTwoBit);
    assert_eq!(recs[3].wire_type, WireType::SixtyFourBit);
    assert!(recs[1].length_prefix_start.is_some());
    assert_eq!(recs[1].payload_range().len(), 2);
}
