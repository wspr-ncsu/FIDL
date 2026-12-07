//! Tests for the mutation strategies ported from the ASN.1 layers.
//!
//! The first test is the important one: it drives *every* strategy across many
//! seeds and fails any that returns the same bytes every time. A strategy that
//! hardcodes its output cannot pass it.

use differential_harness::encodings::protobuf::wire::{parse_records, WireType};
use differential_harness::encodings::protobuf::{
    FloatStrategy, MapStrategy, ProtobufConfig, ProtobufMutator, ProtobufStrategy, RepeatedStrategy,
    ScalarStrategy, SchemaStrategy, SemanticStrategy, StringStrategy, StructuralStrategy,
    WellKnownStrategy,
};
use libafl_bolts::rands::{Rand, StdRand};
use prost::Message;
use prost_reflect::{DynamicMessage, MapKey, ReflectMessage, Value};
use std::collections::HashSet;
use std::path::PathBuf;

fn fixture_path(filename: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("fixtures")
        .join(filename)
}

/// Message exercising every field shape: narrow/wide ints, fixed-width ints,
/// float/double, string, bytes, enum, repeated, map, nested message, oneof and
/// the four well-known types.
fn wkt_mutator() -> ProtobufMutator {
    let config = ProtobufConfig {
        message_name: "wkt.WktMessage".to_string(),
        descriptor_path: fixture_path("wkt_schema.desc"),
    };
    ProtobufMutator::new(config).unwrap()
}

fn wkt_message(mutator: &ProtobufMutator) -> Vec<u8> {
    let desc = mutator.message_descriptor().clone();
    let mut msg = DynamicMessage::new(desc.clone());
    msg.set_field_by_name("id", Value::I32(42));
    msg.set_field_by_name("big", Value::I64(1 << 40));
    msg.set_field_by_name("count", Value::U32(7));
    msg.set_field_by_name("fixed_val", Value::U32(0x1122_3344));
    msg.set_field_by_name("ratio32", Value::F32(1.5));
    msg.set_field_by_name("ratio64", Value::F64(2.25));
    msg.set_field_by_name("flag", Value::Bool(true));
    msg.set_field_by_name("name", Value::String("hello world".to_string()));
    msg.set_field_by_name("blob", Value::Bytes(vec![1, 2, 3, 4].into()));
    msg.set_field_by_name("shade", Value::EnumNumber(1));
    msg.set_field_by_name(
        "scores",
        Value::List(vec![Value::I32(1), Value::I32(2), Value::I32(3)]),
    );

    let mut counts = std::collections::HashMap::new();
    counts.insert(MapKey::String("a".to_string()), Value::I32(1));
    counts.insert(MapKey::String("b".to_string()), Value::I32(2));
    msg.set_field_by_name("counts", Value::Map(counts));

    set_sub(&mut msg, "nested", |sub| {
        sub.set_field_by_name("value", Value::I32(5));
        sub.set_field_by_name("ratio", Value::F64(0.5));
        sub.set_field_by_name("label", Value::String("inner".to_string()));
    });
    set_sub(&mut msg, "created_at", |sub| {
        sub.set_field_by_name("seconds", Value::I64(1_700_000_000));
        sub.set_field_by_name("nanos", Value::I32(500));
    });
    set_sub(&mut msg, "ttl", |sub| {
        sub.set_field_by_name("seconds", Value::I64(60));
        sub.set_field_by_name("nanos", Value::I32(0));
    });
    set_sub(&mut msg, "mask", |sub| {
        sub.set_field_by_name("paths", Value::List(vec![Value::String("id".to_string())]));
    });
    set_sub(&mut msg, "payload", |sub| {
        sub.set_field_by_name(
            "type_url",
            Value::String("type.googleapis.com/wkt.Nested".to_string()),
        );
        sub.set_field_by_name("value", Value::Bytes(vec![8, 5].into()));
    });
    msg.set_field_by_name("text_choice", Value::String("pick".to_string()));

    msg.encode_to_vec()
}

fn set_sub<F>(msg: &mut DynamicMessage, field_name: &str, build: F)
where
    F: FnOnce(&mut DynamicMessage),
{
    let field = msg.descriptor().get_field_by_name(field_name).unwrap();
    let sub_desc = match field.kind() {
        prost_reflect::Kind::Message(m) => m,
        _ => panic!("{field_name} is not a message field"),
    };
    let mut sub = DynamicMessage::new(sub_desc);
    build(&mut sub);
    msg.set_field(&field, Value::Message(sub));
}

/// SplitMix64 finalizer.
///
/// These tests iterate `seed` over small consecutive integers. Seeding a
/// PRNG directly from those correlates the first few draws — exactly the
/// draws a mutator spends picking its target field or record — so a
/// sequential-seed sweep can systematically miss branches. Measured case:
/// `Map(Clear)` on a 17-field message appeared to clear the map 0 times in
/// 200 sequential seeds, versus ~29% of draws on one continuous stream.
/// Mixing the counter decorrelates the seeds and keeps tests reproducible.
fn mix(seed: u64) -> u64 {
    let mut z = seed.wrapping_add(0x9E37_79B9_7F4A_7C15);
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

fn run(
    mutator: &mut ProtobufMutator,
    input: &[u8],
    strategy: ProtobufStrategy,
    seed: u64,
) -> Option<Vec<u8>> {
    let mut rand = StdRand::with_seed(mix(seed));
    mutator.mutate_bytes(input, &mut rand, &strategy)
}

/// The arms the bandit can actually pick for this message, after pruning.
fn registered_strategies(mutator: &ProtobufMutator) -> Vec<ProtobufStrategy> {
    (0..mutator.num_strategies())
        .filter_map(|i| mutator.get_strategy(i).copied())
        .collect()
}

/// Collect the distinct outputs a strategy produces across `seeds` seeds.
fn distinct_outputs(
    mutator: &mut ProtobufMutator,
    input: &[u8],
    strategy: ProtobufStrategy,
    seeds: u64,
) -> (usize, HashSet<Vec<u8>>) {
    let mut successes = 0;
    let mut set = HashSet::new();
    for seed in 0..seeds {
        if let Some(out) = run(mutator, input, strategy, seed) {
            successes += 1;
            set.insert(out);
        }
    }
    (successes, set)
}

// ---------------------------------------------------------------------------
// Randomness
// ---------------------------------------------------------------------------

/// Arms whose output is a pure function of the input, so a single distinct
/// output is correct rather than a missing-randomness bug.
///
/// "Remove the only collection of this shape" has exactly one result: the
/// wkt fixture declares one repeated field (`scores`) and one map field
/// (`counts`), so `Clear` on either can only produce one buffer. These
/// arms previously appeared random only because `DynamicMessage` stores
/// map entries in a `HashMap` and re-encoded them in an arbitrary order,
/// which the semantic path used to count as a successful mutation.
///
/// Listing them explicitly — and asserting they really do collapse to one
/// output — pins that property, so if map-permutation noise ever leaks
/// back into the encoder this test fails again.
fn deterministic_by_construction(strategy: &ProtobufStrategy) -> bool {
    matches!(
        strategy,
        ProtobufStrategy::Semantic(SemanticStrategy::Map(MapStrategy::Clear))
            | ProtobufStrategy::Semantic(SemanticStrategy::Repeated(RepeatedStrategy::Clear))
    )
}

#[test]
fn every_strategy_is_non_deterministic() {
    let mut mutator = wkt_mutator();
    let input = wkt_message(&mutator);

    let mut deterministic = Vec::new();
    let mut never_fired = Vec::new();
    let mut unexpectedly_random = Vec::new();

    for strategy in registered_strategies(&mutator) {
        let (successes, outputs) = distinct_outputs(&mut mutator, &input, strategy, 64);

        if successes == 0 {
            never_fired.push(format!("{strategy:?}"));
            continue;
        }

        if deterministic_by_construction(&strategy) {
            if outputs.len() != 1 {
                unexpectedly_random.push(format!(
                    "{strategy:?} should collapse to exactly 1 output, got {}",
                    outputs.len()
                ));
            }
            continue;
        }

        // Two or more successful applications must not all agree.
        if successes >= 2 && outputs.len() < 2 {
            deterministic.push(format!(
                "{strategy:?} produced {successes} successes but only {} distinct output(s)",
                outputs.len()
            ));
        }
    }

    assert!(
        deterministic.is_empty(),
        "strategies with no randomness:\n{}",
        deterministic.join("\n")
    );
    assert!(
        unexpectedly_random.is_empty(),
        "deterministic-by-construction strategies produced varying output \
         (map-entry ordering leaking into the encoder?):\n{}",
        unexpectedly_random.join("\n")
    );
    assert!(
        never_fired.is_empty(),
        "strategies that never fired against the full-coverage fixture:\n{}",
        never_fired.join("\n")
    );
}

#[test]
fn every_strategy_changes_the_input() {
    let mut mutator = wkt_mutator();
    let input = wkt_message(&mutator);

    for strategy in registered_strategies(&mutator) {
        for seed in 0..32 {
            if let Some(out) = run(&mut mutator, &input, strategy, seed) {
                assert_ne!(
                    out, input,
                    "{strategy:?} returned the input unchanged (seed {seed})"
                );
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Scalar arithmetic ports
// ---------------------------------------------------------------------------

fn decode(mutator: &ProtobufMutator, bytes: &[u8]) -> Option<DynamicMessage> {
    DynamicMessage::decode(mutator.message_descriptor().clone(), bytes).ok()
}

fn field_i32(msg: &DynamicMessage, name: &str) -> i32 {
    msg.get_field_by_name(name).unwrap().as_i32().unwrap()
}

#[test]
fn add_small_delta_moves_by_more_than_one() {
    let mut mutator = wkt_mutator();
    let input = wkt_message(&mutator);
    let mut saw_multi_step = false;

    for seed in 0..64 {
        let Some(out) = run(
            &mut mutator,
            &input,
            ProtobufStrategy::Semantic(SemanticStrategy::Scalar(ScalarStrategy::AddSmallDelta)),
            seed,
        ) else {
            continue;
        };
        let Some(msg) = decode(&mutator, &out) else {
            continue;
        };
        let delta = (field_i32(&msg, "id") - 42).abs();
        if delta > 1 {
            saw_multi_step = true;
        }
        // Small deltas stay small.
        assert!(delta <= 17 || field_i32(&msg, "id") == 42);
    }
    assert!(saw_multi_step, "AddSmallDelta never moved by more than 1");
}

#[test]
fn double_and_halve_scale_by_powers_of_two() {
    let mut mutator = wkt_mutator();
    let input = wkt_message(&mutator);

    let mut doubled = HashSet::new();
    for seed in 0..64 {
        if let Some(out) = run(
            &mut mutator,
            &input,
            ProtobufStrategy::Semantic(SemanticStrategy::Scalar(ScalarStrategy::Double)),
            seed,
        ) {
            if let Some(msg) = decode(&mutator, &out) {
                let v = field_i32(&msg, "id");
                if v != 42 {
                    doubled.insert(v);
                }
            }
        }
    }
    assert!(
        doubled.len() > 1,
        "Double produced {} distinct values",
        doubled.len()
    );
    // Every non-trivial result is 42 shifted left by some amount.
    for v in &doubled {
        let ok = (1..=30).any(|s| 42i32.wrapping_shl(s) == *v);
        assert!(ok, "Double produced {v}, not a power-of-two multiple of 42");
    }
}

#[test]
fn swap_adjacent_bytes_preserves_the_byte_multiset() {
    let mut mutator = wkt_mutator();
    let input = wkt_message(&mutator);

    // The semantic loop targets whichever field changes first, so check both
    // the varint field and the fixed-width one.
    let originals: [(&str, u32); 2] = [("id", 42), ("fixed_val", 0x1122_3344)];

    let mut seen = HashSet::new();
    for seed in 0..128 {
        let Some(out) = run(
            &mut mutator,
            &input,
            ProtobufStrategy::Semantic(SemanticStrategy::Scalar(ScalarStrategy::SwapAdjacentBytes)),
            seed,
        ) else {
            continue;
        };
        let Some(msg) = decode(&mutator, &out) else {
            continue;
        };
        for (name, original) in originals {
            let v = match name {
                "id" => field_i32(&msg, name) as u32,
                _ => msg.get_field_by_name(name).unwrap().as_u32().unwrap(),
            };
            if v != original {
                let mut a = original.to_le_bytes();
                let mut b = v.to_le_bytes();
                a.sort_unstable();
                b.sort_unstable();
                assert_eq!(a, b, "swap changed the byte multiset of {name}");
                seen.insert((name, v));
            }
        }
    }
    assert!(
        seen.len() > 1,
        "SwapAdjacentBytes only ever produced {} distinct result(s)",
        seen.len()
    );
}

#[test]
fn bitwise_xor_flips_more_bits_than_bitflip() {
    let mut mutator = wkt_mutator();
    let input = wkt_message(&mutator);
    let mut saw_multi_bit = false;

    for seed in 0..64 {
        let Some(out) = run(
            &mut mutator,
            &input,
            ProtobufStrategy::Semantic(SemanticStrategy::Scalar(ScalarStrategy::BitwiseXor)),
            seed,
        ) else {
            continue;
        };
        let Some(msg) = decode(&mutator, &out) else {
            continue;
        };
        let changed = (field_i32(&msg, "id") ^ 42).count_ones();
        if changed > 1 {
            saw_multi_bit = true;
        }
    }
    assert!(saw_multi_bit, "BitwiseXor never flipped more than one bit");
}

#[test]
fn walk_to_max_approaches_without_always_reaching() {
    let mut mutator = wkt_mutator();
    let input = wkt_message(&mutator);

    let mut values = HashSet::new();
    for seed in 0..64 {
        if let Some(out) = run(
            &mut mutator,
            &input,
            ProtobufStrategy::Semantic(SemanticStrategy::Scalar(ScalarStrategy::WalkToMax)),
            seed,
        ) {
            if let Some(msg) = decode(&mutator, &out) {
                values.insert(field_i32(&msg, "id"));
            }
        }
    }
    assert!(values.len() > 1, "WalkToMax produced a single value");
    assert!(
        values.iter().any(|v| *v != i32::MAX),
        "WalkToMax only ever jumped straight to i32::MAX"
    );
    assert!(
        values.iter().all(|v| *v >= 42),
        "WalkToMax moved away from the maximum"
    );
}

// ---------------------------------------------------------------------------
// Float layer
// ---------------------------------------------------------------------------

fn collect_floats(
    mutator: &mut ProtobufMutator,
    input: &[u8],
    strategy: FloatStrategy,
    seeds: u64,
) -> Vec<f64> {
    let mut out = Vec::new();
    for seed in 0..seeds {
        let Some(bytes) = run(mutator, input, ProtobufStrategy::Semantic(SemanticStrategy::Float(strategy)), seed) else {
            continue;
        };
        let Some(msg) = decode(mutator, &bytes) else {
            continue;
        };
        let f32_val = msg.get_field_by_name("ratio32").unwrap().as_f32().unwrap();
        let f64_val = msg.get_field_by_name("ratio64").unwrap().as_f64().unwrap();
        if f32_val != 1.5 {
            out.push(f32_val as f64);
        }
        if f64_val != 2.25 {
            out.push(f64_val);
        }
    }
    out
}

#[test]
fn float_infinity_produces_both_signs() {
    let mut mutator = wkt_mutator();
    let input = wkt_message(&mutator);
    let values = collect_floats(&mut mutator, &input, FloatStrategy::Infinity, 64);

    assert!(!values.is_empty(), "Infinity never fired");
    assert!(values.iter().all(|v| v.is_infinite()));
    assert!(
        values.iter().any(|v| v.is_sign_positive()) && values.iter().any(|v| v.is_sign_negative()),
        "Infinity only ever produced one sign"
    );
}

#[test]
fn float_signed_zero_reaches_negative_zero() {
    let mut mutator = wkt_mutator();
    let input = wkt_message(&mutator);
    let values = collect_floats(&mut mutator, &input, FloatStrategy::SignedZero, 64);

    assert!(!values.is_empty(), "SignedZero never fired");
    assert!(values.iter().all(|v| *v == 0.0));
    assert!(
        values.iter().any(|v| v.is_sign_negative()),
        "SignedZero never produced -0.0"
    );
}

#[test]
fn float_nans_carry_varying_payloads() {
    let mut mutator = wkt_mutator();
    let input = wkt_message(&mutator);

    for strategy in [FloatStrategy::QuietNan, FloatStrategy::SignalingNan] {
        let mut bit_patterns = HashSet::new();
        let mut fired = 0;
        for seed in 0..64 {
            let Some(bytes) = run(&mut mutator, &input, ProtobufStrategy::Semantic(SemanticStrategy::Float(strategy)), seed)
            else {
                continue;
            };
            let Some(msg) = decode(&mutator, &bytes) else {
                continue;
            };
            let f32_val = msg.get_field_by_name("ratio32").unwrap().as_f32().unwrap();
            let f64_val = msg.get_field_by_name("ratio64").unwrap().as_f64().unwrap();
            if f32_val != 1.5 {
                fired += 1;
                assert!(f32_val.is_nan(), "{strategy:?} produced non-NaN {f32_val}");
                bit_patterns.insert(f32_val.to_bits() as u64);
            }
            if f64_val != 2.25 {
                fired += 1;
                assert!(f64_val.is_nan(), "{strategy:?} produced non-NaN {f64_val}");
                bit_patterns.insert(f64_val.to_bits());
            }
        }
        assert!(fired > 0, "{strategy:?} never fired");
        assert!(
            bit_patterns.len() > 1,
            "{strategy:?} produced {} distinct NaN bit pattern(s)",
            bit_patterns.len()
        );
    }
}

#[test]
fn float_denormal_is_subnormal_and_varies() {
    let mut mutator = wkt_mutator();
    let input = wkt_message(&mutator);

    let mut seen = HashSet::new();
    for seed in 0..64 {
        let Some(bytes) = run(
            &mut mutator,
            &input,
            ProtobufStrategy::Semantic(SemanticStrategy::Float(FloatStrategy::Denormal)),
            seed,
        ) else {
            continue;
        };
        let Some(msg) = decode(&mutator, &bytes) else {
            continue;
        };
        let f32_val = msg.get_field_by_name("ratio32").unwrap().as_f32().unwrap();
        let f64_val = msg.get_field_by_name("ratio64").unwrap().as_f64().unwrap();
        if f32_val != 1.5 {
            assert!(
                f32_val.is_subnormal(),
                "Denormal produced non-subnormal {f32_val:e}"
            );
            seen.insert(f32_val.to_bits() as u64);
        }
        if f64_val != 2.25 {
            assert!(
                f64_val.is_subnormal(),
                "Denormal produced non-subnormal {f64_val:e}"
            );
            seen.insert(f64_val.to_bits());
        }
    }
    assert!(seen.len() > 1, "Denormal produced a single bit pattern");
}

// ---------------------------------------------------------------------------
// String layer
// ---------------------------------------------------------------------------

/// Pull the `name` field's raw payload out of the wire bytes without decoding,
/// so invalid UTF-8 survives inspection.
fn raw_field_payload(mutator: &ProtobufMutator, bytes: &[u8], field_name: &str) -> Option<Vec<u8>> {
    let number = mutator
        .message_descriptor()
        .get_field_by_name(field_name)?
        .number();
    let records = parse_records(bytes)?;
    records
        .iter()
        .find(|r| r.field_number == number && r.wire_type == WireType::LengthDelimited)
        .map(|r| bytes[r.payload_range()].to_vec())
}

fn string_outputs(
    mutator: &mut ProtobufMutator,
    input: &[u8],
    strategy: StringStrategy,
    seeds: u64,
) -> Vec<Vec<u8>> {
    let mut out = Vec::new();
    for seed in 0..seeds {
        let Some(bytes) = run(mutator, input, ProtobufStrategy::Semantic(SemanticStrategy::String(strategy)), seed) else {
            continue;
        };
        // The string layer may target `name` or `blob`; keep whichever changed.
        for field in ["name", "blob"] {
            if let Some(payload) = raw_field_payload(mutator, &bytes, field) {
                let original = raw_field_payload(mutator, input, field).unwrap_or_default();
                if payload != original {
                    out.push(payload);
                }
            }
        }
    }
    out
}

#[test]
fn control_char_null_embeds_nul_bytes() {
    let mut mutator = wkt_mutator();
    let input = wkt_message(&mutator);
    let outputs = string_outputs(&mut mutator, &input, StringStrategy::ControlCharNull, 32);

    assert!(!outputs.is_empty(), "ControlCharNull never fired");
    assert!(outputs.iter().all(|p| p.contains(&0x00)));
    let distinct: HashSet<_> = outputs.iter().collect();
    assert!(distinct.len() > 1, "ControlCharNull was deterministic");
}

#[test]
fn control_char_prefix_and_suffix_land_at_the_right_end() {
    let mut mutator = wkt_mutator();
    let input = wkt_message(&mutator);

    let prefixed = string_outputs(&mut mutator, &input, StringStrategy::ControlCharPrefix, 32);
    assert!(!prefixed.is_empty());
    for p in &prefixed {
        assert!(p[0] < 0x20 || p[0] == 0x7F, "prefix byte was not a control");
    }

    let suffixed = string_outputs(&mut mutator, &input, StringStrategy::ControlCharSuffix, 32);
    assert!(!suffixed.is_empty());
    for p in &suffixed {
        let last = *p.last().unwrap();
        assert!(last < 0x20 || last == 0x7F, "suffix byte was not a control");
    }
}

#[test]
fn utf8_breaking_strategies_produce_invalid_utf8() {
    let mut mutator = wkt_mutator();
    let input = wkt_message(&mutator);

    for strategy in [
        StringStrategy::InsertSurrogate,
        StringStrategy::InsertBeyondUnicode,
        StringStrategy::OverlongUtf8,
    ] {
        let mut invalid = 0;
        let mut total = 0;
        for seed in 0..48 {
            let Some(bytes) = run(&mut mutator, &input, ProtobufStrategy::Semantic(SemanticStrategy::String(strategy)), seed)
            else {
                continue;
            };
            let Some(payload) = raw_field_payload(&mutator, &bytes, "name") else {
                continue;
            };
            if payload == b"hello world" {
                continue;
            }
            total += 1;
            if std::str::from_utf8(&payload).is_err() {
                invalid += 1;
            }
        }
        assert!(total > 0, "{strategy:?} never targeted the string field");
        assert_eq!(
            invalid, total,
            "{strategy:?} produced valid UTF-8 in {} of {total} cases",
            total - invalid
        );
    }
}

#[test]
fn valid_unicode_strategies_stay_valid_utf8() {
    let mut mutator = wkt_mutator();
    let input = wkt_message(&mutator);

    for strategy in [
        StringStrategy::InsertInterestingUnicode,
        StringStrategy::InsertRtlOverride,
        StringStrategy::InsertNoncharacter,
    ] {
        let mut checked = 0;
        for seed in 0..48 {
            let Some(bytes) = run(&mut mutator, &input, ProtobufStrategy::Semantic(SemanticStrategy::String(strategy)), seed)
            else {
                continue;
            };
            let Some(payload) = raw_field_payload(&mutator, &bytes, "name") else {
                continue;
            };
            if payload == b"hello world" {
                continue;
            }
            checked += 1;
            assert!(
                std::str::from_utf8(&payload).is_ok(),
                "{strategy:?} broke UTF-8 (seed {seed})"
            );
        }
        assert!(checked > 0, "{strategy:?} never targeted the string field");
    }
}

#[test]
fn size_large_grows_the_payload_past_the_old_ceiling() {
    let mut mutator = wkt_mutator();
    let input = wkt_message(&mutator);
    let outputs = string_outputs(&mut mutator, &input, StringStrategy::SizeLarge, 16);

    assert!(!outputs.is_empty(), "SizeLarge never fired");
    let lengths: HashSet<usize> = outputs.iter().map(|p| p.len()).collect();
    assert!(
        lengths.iter().all(|l| *l >= 8_192),
        "SizeLarge produced a small payload"
    );
    assert!(lengths.len() > 1, "SizeLarge always produced one length");
}

#[test]
fn length_prefix_boundary_lands_on_varint_width_edges() {
    let mut mutator = wkt_mutator();
    let input = wkt_message(&mutator);
    let outputs = string_outputs(
        &mut mutator,
        &input,
        StringStrategy::LengthPrefixBoundary,
        48,
    );

    assert!(!outputs.is_empty(), "LengthPrefixBoundary never fired");
    let lengths: HashSet<usize> = outputs.iter().map(|p| p.len()).collect();
    for len in &lengths {
        let near = [127usize, 128, 16_383, 16_384]
            .iter()
            .any(|b| (*len as isize - *b as isize).abs() <= 1);
        assert!(near, "length {len} is not adjacent to a varint boundary");
    }
    assert!(
        lengths.len() > 1,
        "LengthPrefixBoundary always produced one length"
    );
}

#[test]
fn string_mutations_keep_the_message_parseable() {
    let mut mutator = wkt_mutator();
    let input = wkt_message(&mutator);

    for strategy in StringStrategy::all() {
        for seed in 0..16 {
            if let Some(bytes) = run(&mut mutator, &input, ProtobufStrategy::Semantic(SemanticStrategy::String(strategy)), seed)
            {
                assert!(
                    parse_records(&bytes).is_some(),
                    "{strategy:?} produced an unparseable record stream (seed {seed})"
                );
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Well-known types
// ---------------------------------------------------------------------------

fn sub_i64(msg: &DynamicMessage, field: &str, sub_field: &str) -> i64 {
    msg.get_field_by_name(field)
        .unwrap()
        .as_message()
        .unwrap()
        .get_field_by_name(sub_field)
        .unwrap()
        .as_i64()
        .unwrap()
}

fn sub_i32(msg: &DynamicMessage, field: &str, sub_field: &str) -> i32 {
    msg.get_field_by_name(field)
        .unwrap()
        .as_message()
        .unwrap()
        .get_field_by_name(sub_field)
        .unwrap()
        .as_i32()
        .unwrap()
}

#[test]
fn timestamp_seconds_leaves_the_legal_range() {
    const MIN: i64 = -62_135_596_800;
    const MAX: i64 = 253_402_300_799;

    let mut mutator = wkt_mutator();
    let input = wkt_message(&mutator);

    let mut values = HashSet::new();
    for seed in 0..64 {
        let Some(bytes) = run(
            &mut mutator,
            &input,
            ProtobufStrategy::Semantic(SemanticStrategy::WellKnown(WellKnownStrategy::TimestampSecondsOutOfRange)),
            seed,
        ) else {
            continue;
        };
        let msg = decode(&mutator, &bytes).unwrap();
        let seconds = sub_i64(&msg, "created_at", "seconds");
        assert!(
            seconds > MAX || seconds < MIN,
            "seconds {seconds} is inside the legal range"
        );
        values.insert(seconds);
    }
    assert!(values.len() > 1, "TimestampSecondsOutOfRange was fixed");
    assert!(
        values.iter().any(|v| *v > MAX) && values.iter().any(|v| *v < MIN),
        "TimestampSecondsOutOfRange only violated one bound"
    );
}

#[test]
fn timestamp_nanos_leaves_the_legal_range() {
    let mut mutator = wkt_mutator();
    let input = wkt_message(&mutator);

    let mut values = HashSet::new();
    for seed in 0..64 {
        let Some(bytes) = run(
            &mut mutator,
            &input,
            ProtobufStrategy::Semantic(SemanticStrategy::WellKnown(WellKnownStrategy::TimestampNanosOutOfRange)),
            seed,
        ) else {
            continue;
        };
        let msg = decode(&mutator, &bytes).unwrap();
        let nanos = sub_i32(&msg, "created_at", "nanos");
        assert!(
            !(0..1_000_000_000).contains(&nanos),
            "nanos {nanos} is inside the legal range"
        );
        values.insert(nanos);
    }
    assert!(values.len() > 1, "TimestampNanosOutOfRange was fixed");
    assert!(
        values.iter().any(|v| *v < 0) && values.iter().any(|v| *v >= 1_000_000_000),
        "TimestampNanosOutOfRange only violated one side"
    );
}

#[test]
fn duration_sign_mismatch_opposes_seconds_and_nanos() {
    let mut mutator = wkt_mutator();
    let input = wkt_message(&mutator);

    let mut pairs = HashSet::new();
    for seed in 0..64 {
        let Some(bytes) = run(
            &mut mutator,
            &input,
            ProtobufStrategy::Semantic(SemanticStrategy::WellKnown(WellKnownStrategy::DurationSignMismatch)),
            seed,
        ) else {
            continue;
        };
        let msg = decode(&mutator, &bytes).unwrap();
        let seconds = sub_i64(&msg, "ttl", "seconds");
        let nanos = sub_i32(&msg, "ttl", "nanos");
        assert!(
            seconds.signum() as i32 != nanos.signum(),
            "seconds {seconds} and nanos {nanos} share a sign"
        );
        pairs.insert((seconds, nanos));
    }
    assert!(pairs.len() > 1, "DurationSignMismatch was fixed");
}

#[test]
fn duration_out_of_range_exceeds_the_limit() {
    const LIMIT: i64 = 315_576_000_000;

    let mut mutator = wkt_mutator();
    let input = wkt_message(&mutator);

    let mut values = HashSet::new();
    for seed in 0..64 {
        let Some(bytes) = run(
            &mut mutator,
            &input,
            ProtobufStrategy::Semantic(SemanticStrategy::WellKnown(WellKnownStrategy::DurationOutOfRange)),
            seed,
        ) else {
            continue;
        };
        let msg = decode(&mutator, &bytes).unwrap();
        let seconds = sub_i64(&msg, "ttl", "seconds");
        assert!(seconds.abs() > LIMIT, "seconds {seconds} is within range");
        values.insert(seconds);
    }
    assert!(values.len() > 1, "DurationOutOfRange was fixed");
}

#[test]
fn field_mask_and_any_produce_varying_invalid_values() {
    let mut mutator = wkt_mutator();
    let input = wkt_message(&mutator);

    let mut paths = HashSet::new();
    for seed in 0..48 {
        let Some(bytes) = run(
            &mut mutator,
            &input,
            ProtobufStrategy::Semantic(SemanticStrategy::WellKnown(WellKnownStrategy::FieldMaskInvalidPath)),
            seed,
        ) else {
            continue;
        };
        let msg = decode(&mutator, &bytes).unwrap();
        let list = msg.get_field_by_name("mask").unwrap();
        let list = list.as_message().unwrap();
        let entries = list.get_field_by_name("paths").unwrap();
        for v in entries.as_list().unwrap() {
            paths.insert(v.as_str().unwrap().to_string());
        }
    }
    assert!(paths.len() > 2, "FieldMaskInvalidPath produced {paths:?}");
    assert!(
        paths.iter().any(|p| p.contains("..")
            || p.starts_with('.')
            || p.ends_with('.')
            || p.contains(' ')
            || p.chars().any(|c| c.is_ascii_uppercase())),
        "FieldMaskInvalidPath never produced an invalid path: {paths:?}"
    );

    let mut urls = HashSet::new();
    for seed in 0..48 {
        let Some(bytes) = run(
            &mut mutator,
            &input,
            ProtobufStrategy::Semantic(SemanticStrategy::WellKnown(WellKnownStrategy::AnyInvalidTypeUrl)),
            seed,
        ) else {
            continue;
        };
        let msg = decode(&mutator, &bytes).unwrap();
        let any = msg.get_field_by_name("payload").unwrap();
        let url = any
            .as_message()
            .unwrap()
            .get_field_by_name("type_url")
            .unwrap()
            .as_str()
            .unwrap()
            .to_string();
        urls.insert(url);
    }
    assert!(urls.len() > 2, "AnyInvalidTypeUrl produced {urls:?}");
}

// ---------------------------------------------------------------------------
// Map wire layer
// ---------------------------------------------------------------------------

fn map_entry_records(mutator: &ProtobufMutator, bytes: &[u8]) -> Vec<Vec<u8>> {
    let number = mutator
        .message_descriptor()
        .get_field_by_name("counts")
        .unwrap()
        .number();
    let Some(records) = parse_records(bytes) else {
        return Vec::new();
    };
    records
        .iter()
        .filter(|r| r.field_number == number && r.wire_type == WireType::LengthDelimited)
        .map(|r| bytes[r.payload_range()].to_vec())
        .collect()
}

#[test]
fn duplicate_key_adds_an_entry_without_removing_one() {
    let mut mutator = wkt_mutator();
    let input = wkt_message(&mutator);
    let before = map_entry_records(&mutator, &input).len();

    let mut fired = 0;
    let mut distinct = HashSet::new();
    for seed in 0..32 {
        let Some(bytes) = run(
            &mut mutator,
            &input,
            ProtobufStrategy::Structural(StructuralStrategy::MapDuplicateKey),
            seed,
        ) else {
            continue;
        };
        fired += 1;
        let entries = map_entry_records(&mutator, &bytes);
        assert_eq!(entries.len(), before + 1, "expected exactly one extra entry");
        distinct.insert(bytes);
    }
    assert!(fired > 0, "DuplicateKey never fired");
    assert!(distinct.len() > 1, "DuplicateKey was deterministic");
}

#[test]
fn missing_key_and_value_drop_the_named_sub_record() {
    let mut mutator = wkt_mutator();
    let input = wkt_message(&mutator);

    for (strategy, dropped) in [
        (StructuralStrategy::MapMissingKey, 1u32),
        (StructuralStrategy::MapMissingValue, 2u32),
    ] {
        let mut fired = 0;
        for seed in 0..32 {
            let Some(bytes) = run(
                &mut mutator,
                &input,
                ProtobufStrategy::Structural(strategy),
                seed,
            ) else {
                continue;
            };
            fired += 1;
            let entries = map_entry_records(&mutator, &bytes);
            let missing = entries.iter().any(|payload| {
                parse_records(payload)
                    .map(|subs| !subs.iter().any(|s| s.field_number == dropped))
                    .unwrap_or(false)
            });
            assert!(missing, "{strategy:?} left every entry intact (seed {seed})");
        }
        assert!(fired > 0, "{strategy:?} never fired");
    }
}

#[test]
fn map_extra_field_injects_an_unknown_sub_record() {
    let mut mutator = wkt_mutator();
    let input = wkt_message(&mutator);

    let mut fired = 0;
    for seed in 0..32 {
        let Some(bytes) = run(
            &mut mutator,
            &input,
            ProtobufStrategy::Structural(StructuralStrategy::MapExtraField),
            seed,
        ) else {
            continue;
        };
        fired += 1;
        let has_extra = map_entry_records(&mutator, &bytes).iter().any(|payload| {
            parse_records(payload)
                .map(|subs| subs.iter().any(|s| s.field_number > 2))
                .unwrap_or(false)
        });
        assert!(has_extra, "ExtraField added nothing (seed {seed})");
    }
    assert!(fired > 0, "ExtraField never fired");
}

// ---------------------------------------------------------------------------
// Structural payload ports
// ---------------------------------------------------------------------------

#[test]
fn payload_fills_use_the_requested_byte() {
    let mut mutator = wkt_mutator();
    let input = wkt_message(&mutator);

    for (strategy, fill) in [
        (StructuralStrategy::PayloadAllZeros, 0x00u8),
        (StructuralStrategy::PayloadAllOnes, 0xFFu8),
    ] {
        let mut lengths = HashSet::new();
        let mut fired = 0;
        for seed in 0..48 {
            let Some(bytes) = run(
                &mut mutator,
                &input,
                ProtobufStrategy::Structural(strategy),
                seed,
            ) else {
                continue;
            };
            fired += 1;
            // Some record in the output must now be a run of `fill`.
            let found = parse_records(&bytes)
                .map(|records| {
                    records.iter().any(|r| {
                        let p = &bytes[r.payload_range()];
                        !p.is_empty() && p.iter().all(|b| *b == fill)
                    })
                })
                .unwrap_or(false);
            if found {
                lengths.insert(bytes.len());
            }
        }
        assert!(fired > 0, "{strategy:?} never fired");
        assert!(
            lengths.len() > 1,
            "{strategy:?} always produced the same length"
        );
    }
}

#[test]
fn duplicate_payload_repeats_the_original_bytes() {
    let mut mutator = wkt_mutator();
    let input = wkt_message(&mutator);

    let mut sizes = HashSet::new();
    for seed in 0..48 {
        if let Some(bytes) = run(
            &mut mutator,
            &input,
            ProtobufStrategy::Structural(StructuralStrategy::DuplicatePayload),
            seed,
        ) {
            assert!(bytes.len() > input.len(), "DuplicatePayload did not grow");
            sizes.insert(bytes.len());
        }
    }
    assert!(sizes.len() > 1, "DuplicatePayload always grew by the same");
}

// ---------------------------------------------------------------------------
// Schema layer ports
// ---------------------------------------------------------------------------

#[test]
fn inject_unknown_field_preserves_every_original_record() {
    let mut mutator = wkt_mutator();
    let input = wkt_message(&mutator);
    let known: HashSet<u32> = mutator
        .message_descriptor()
        .fields()
        .map(|f| f.number())
        .collect();
    let original: Vec<(u32, WireType)> = parse_records(&input)
        .unwrap()
        .iter()
        .map(|r| (r.field_number, r.wire_type))
        .collect();

    let mut injected_numbers = HashSet::new();
    for seed in 0..48 {
        let Some(bytes) = run(
            &mut mutator,
            &input,
            ProtobufStrategy::Semantic(SemanticStrategy::Schema(SchemaStrategy::InjectUnknownField)),
            seed,
        ) else {
            continue;
        };
        let records = parse_records(&bytes).expect("injected message must still parse");
        let seen: Vec<(u32, WireType)> = records
            .iter()
            .map(|r| (r.field_number, r.wire_type))
            .collect();

        for entry in &original {
            assert!(
                seen.contains(entry),
                "injection dropped original record {entry:?}"
            );
        }
        let unknown: Vec<u32> = records
            .iter()
            .map(|r| r.field_number)
            .filter(|n| !known.contains(n))
            .collect();
        assert!(!unknown.is_empty(), "no unknown field was added");
        injected_numbers.extend(unknown);
    }
    assert!(
        injected_numbers.len() > 1,
        "InjectUnknownField always used the same field number"
    );
}

#[test]
fn nested_semantic_mutate_keeps_the_message_decodable() {
    let mut mutator = wkt_mutator();
    let input = wkt_message(&mutator);

    let mut changed_nested = 0;
    let mut outputs = HashSet::new();
    for seed in 0..64 {
        let Some(bytes) = run(
            &mut mutator,
            &input,
            ProtobufStrategy::Semantic(SemanticStrategy::Schema(SchemaStrategy::NestedSemanticMutate)),
            seed,
        ) else {
            continue;
        };
        let msg = decode(&mutator, &bytes).expect("nested semantic output must decode");
        outputs.insert(bytes);

        let nested = msg.get_field_by_name("nested").unwrap();
        let nested = nested.as_message().unwrap();
        let value = nested.get_field_by_name("value").unwrap().as_i32().unwrap();
        let ratio = nested.get_field_by_name("ratio").unwrap().as_f64().unwrap();
        let label = nested.get_field_by_name("label").unwrap();
        if value != 5 || ratio != 0.5 || label.as_str().unwrap() != "inner" {
            changed_nested += 1;
        }
    }
    assert!(
        changed_nested > 0,
        "NestedSemanticMutate never changed a nested value"
    );
    assert!(outputs.len() > 1, "NestedSemanticMutate was deterministic");
}

// ---------------------------------------------------------------------------
// Arm pruning
// ---------------------------------------------------------------------------

#[test]
fn strategies_are_pruned_to_the_schema() {
    let simple = ProtobufMutator::new(ProtobufConfig {
        message_name: "test.SimpleMessage".to_string(),
        descriptor_path: fixture_path("simple_message.desc"),
    })
    .unwrap();

    assert!(
        simple.num_strategies() < ProtobufStrategy::COUNT,
        "no arms were pruned for a message with no maps, lists, floats or WKTs"
    );

    let names: Vec<String> = (0..simple.num_strategies())
        .filter_map(|i| simple.get_strategy(i).map(|s| format!("{s:?}")))
        .collect();
    // Names are nested now (`Semantic(Map(Clear))`), so match anywhere in the
    // string rather than at the start.
    for dead in [
        "Map(",
        "Repeated(",
        "Float(",
        "WellKnown(",
        "MapDuplicateKey",
        "MapMissingKey",
        "MapMissingValue",
        "MapExtraField",
    ] {
        assert!(
            !names.iter().any(|n| n.contains(dead)),
            "{dead} arms survived pruning for SimpleMessage"
        );
    }

    // The full proto3 fixture keeps every arm except the proto2-only one.
    let rich = wkt_mutator();
    let rich_names: Vec<String> = (0..rich.num_strategies())
        .filter_map(|i| rich.get_strategy(i).map(|s| format!("{s:?}")))
        .collect();
    assert!(
        !rich_names
            .iter()
            .any(|n| n.contains("RequiredFieldViolation")),
        "RequiredFieldViolation survived pruning for a proto3 message"
    );
    assert_eq!(rich.num_strategies(), ProtobufStrategy::COUNT - 1);

    // The proto2 fixture keeps it.
    let proto2 = ProtobufMutator::new(ProtobufConfig {
        message_name: "p2.RequiredMessage".to_string(),
        descriptor_path: fixture_path("proto2_required.desc"),
    })
    .unwrap();
    let proto2_names: Vec<String> = (0..proto2.num_strategies())
        .filter_map(|i| proto2.get_strategy(i).map(|s| format!("{s:?}")))
        .collect();
    assert!(proto2_names
        .iter()
        .any(|n| n.contains("RequiredFieldViolation")));
}

#[test]
fn pruning_never_empties_the_arm_set() {
    let mutator = ProtobufMutator::new(ProtobufConfig {
        message_name: "test.SimpleMessage".to_string(),
        descriptor_path: fixture_path("simple_message.desc"),
    })
    .unwrap();
    assert!(mutator.num_strategies() > 0);
    for i in 0..mutator.num_strategies() {
        assert!(mutator.get_strategy(i).is_some());
    }
}

#[test]
fn mutators_never_panic_on_degenerate_input() {
    let mut mutator = wkt_mutator();
    let mut rand = StdRand::with_seed(7);

    let inputs: Vec<Vec<u8>> = vec![
        Vec::new(),
        vec![0x00],
        vec![0xFF; 16],
        vec![0x08],
        vec![0x12, 0x7F],
        (0..64).map(|_| rand.next() as u8).collect(),
    ];

    for input in &inputs {
        for strategy in ProtobufStrategy::all() {
            for seed in 0..4 {
                let mut r = StdRand::with_seed(mix(seed));
                let _ = mutator.mutate_bytes(input, &mut r, &strategy);
            }
        }
    }
}
