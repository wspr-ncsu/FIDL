//! Exhaustive unit tests for every Protobuf mutator.
//!
//! Every mutator has at least one test that asserts the concrete effect
//! of the mutation (which field changed, how the structure grew/shrank,
//! which wire type appeared) rather than only "something came back".
//!
//! Wire-level parsing in the tests goes through `prost::encoding` (via
//! the thin wrappers in `differential_harness::encodings::protobuf::wire`)
//! rather than rolling its own bit-twiddling.

use differential_harness::encodings::protobuf::wire::{
    encode_tag, encode_varint, parse_records, read_tag, read_varint, WireType, MAX_VARINT_BYTES,
};
use differential_harness::encodings::protobuf::{
    MapStrategy, ProtobufConfig, ProtobufMutator, ProtobufStrategy, ProtocolStrategy,
    RepeatedStrategy, RepresentationStrategy, ScalarStrategy, SchemaStrategy, SemanticStrategy,
    StructuralStrategy,
};
use libafl_bolts::rands::StdRand;
use prost::Message;
use prost_reflect::{DynamicMessage, MapKey, MessageDescriptor, Value};
use std::path::PathBuf;

fn fixture_path(filename: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("fixtures")
        .join(filename)
}

/// SplitMix64 finalizer.
///
/// These tests sweep `s` over small consecutive integers. Seeding a PRNG
/// directly from those correlates the first few draws — exactly the draws
/// a mutator spends picking its target field or record — so a sequential
/// sweep can systematically miss branches. Measured case: `Map(Clear)` on
/// a 17-field message appeared to clear the map 0 times in 200 sequential
/// seeds, versus ~29% of draws on one continuous stream. Mixing the
/// counter decorrelates the seeds and keeps tests reproducible.
fn mix(seed: u64) -> u64 {
    let mut z = seed.wrapping_add(0x9E37_79B9_7F4A_7C15);
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

// ---------------------------------------------------------------------------
// Fixture helpers
// ---------------------------------------------------------------------------

fn simple_mutator() -> (ProtobufMutator, Vec<u8>) {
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

fn rich_mutator() -> (ProtobufMutator, Vec<u8>) {
    let config = ProtobufConfig {
        message_name: "rich.RichMessage".to_string(),
        descriptor_path: fixture_path("rich_schema.desc"),
    };
    let mutator = ProtobufMutator::new(config).unwrap();
    let mut msg = DynamicMessage::new(mutator.message_descriptor().clone());
    msg.set_field_by_name("id", Value::I32(7));
    msg.set_field_by_name("name", Value::String("rich".to_string()));
    msg.set_field_by_name("color", Value::EnumNumber(1)); // COLOR_RED

    msg.set_field_by_name(
        "scores",
        Value::List(vec![Value::I32(1), Value::I32(2), Value::I32(3)]),
    );

    let mut map = std::collections::HashMap::new();
    map.insert(MapKey::String("a".to_string()), Value::I32(1));
    msg.set_field_by_name("counts", Value::Map(map));

    let inner_desc = match mutator
        .message_descriptor()
        .get_field_by_name("inner")
        .unwrap()
        .kind()
    {
        prost_reflect::Kind::Message(m) => m,
        _ => unreachable!(),
    };
    let mut inner = DynamicMessage::new(inner_desc);
    inner.set_field_by_name("value", Value::I32(5));
    inner.set_field_by_name("label", Value::String("x".to_string()));
    msg.set_field_by_name("inner", Value::Message(inner));

    msg.set_field_by_name("text_payload", Value::String("ping".to_string()));

    let bytes = msg.encode_to_vec();
    (mutator, bytes)
}

fn proto2_required_mutator() -> (ProtobufMutator, Vec<u8>) {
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
// Helpers that decode via prost-reflect and compare decoded fields, so the
// tests can assert concrete mutation effects rather than byte-level diffs.
// ---------------------------------------------------------------------------

fn decode(m: &ProtobufMutator, bytes: &[u8]) -> DynamicMessage {
    DynamicMessage::decode(m.message_descriptor().clone(), bytes)
        .expect("message must decode via prost-reflect")
}

/// Try one of `seeds` 0..N, apply `strategy` to `bytes`, and return the
/// first (seed, mutated_bytes) pair where the decoded message differs
/// from the original in the specific field named `target_field`. Returns
/// None if no seed triggered a change on that field.
fn find_mutation_on_field(
    mutator: &mut ProtobufMutator,
    bytes: &[u8],
    strategy: &ProtobufStrategy,
    target_field: &str,
    seeds: u64,
) -> Option<(u64, Vec<u8>, DynamicMessage)> {
    let desc = mutator.message_descriptor().clone();
    let original = DynamicMessage::decode(desc.clone(), bytes).unwrap();
    let field = desc.get_field_by_name(target_field)?;
    for s in 0..seeds {
        let mut r = StdRand::with_seed(mix(s));
        let Some(mutated) = mutator.mutate_bytes(bytes, &mut r, strategy) else {
            continue;
        };
        let Ok(decoded) = DynamicMessage::decode(desc.clone(), mutated.as_slice()) else {
            continue;
        };
        if decoded.get_field(&field) != original.get_field(&field) {
            return Some((s, mutated, decoded));
        }
    }
    None
}

fn original_field_value(bytes: &[u8], desc: &MessageDescriptor, field: &str) -> Value {
    let original = DynamicMessage::decode(desc.clone(), bytes).unwrap();
    let f = desc.get_field_by_name(field).unwrap();
    original.get_field(&f).into_owned()
}

fn field_value(msg: &DynamicMessage, desc: &MessageDescriptor, field: &str) -> Value {
    let f = desc.get_field_by_name(field).unwrap();
    msg.get_field(&f).into_owned()
}

// ===========================================================================
// SEMANTIC / Scalar
// ===========================================================================

#[test]
fn scalar_clear_clears_at_least_one_non_default_field_on_every_call() {
    // Every Clear call must produce a buffer that decodes to at least
    // one field at its proto3 default value (id==0, name=="", or
    // active==false). The dispatcher retries fields if the first pick
    // was already at default, so every applied seed must land a clear.
    let (mut m, bytes) = simple_mutator();
    let strategy = ProtobufStrategy::Semantic(SemanticStrategy::Scalar(ScalarStrategy::Clear));
    let desc = m.message_descriptor().clone();
    let mut applied = 0usize;
    for s in 0..128 {
        let Some(mutated) = m.mutate_bytes(&bytes, &mut StdRand::with_seed(mix(s)), &strategy) else {
            panic!("seed {s}: Clear must succeed");
        };
        applied += 1;
        assert_ne!(mutated, bytes, "seed {s}: Clear returned input unchanged");
        let dec = DynamicMessage::decode(desc.clone(), mutated.as_slice()).unwrap();
        let id = dec.get_field_by_name("id").unwrap().as_i32().unwrap();
        let name = dec
            .get_field_by_name("name")
            .unwrap()
            .as_str()
            .unwrap()
            .to_string();
        let active = dec.get_field_by_name("active").unwrap().as_bool().unwrap();
        assert!(
            id == 0 || name.is_empty() || !active,
            "seed {s}: Clear must reset at least one field to its proto3 default"
        );
    }
    assert_eq!(applied, 128);
}

#[test]
fn scalar_zero_sets_at_least_one_field_to_zero_on_every_call() {
    let (mut m, bytes) = simple_mutator();
    let strategy = ProtobufStrategy::Semantic(SemanticStrategy::Scalar(ScalarStrategy::Zero));
    let desc = m.message_descriptor().clone();
    let mut applied = 0usize;
    for s in 0..128 {
        let Some(mutated) = m.mutate_bytes(&bytes, &mut StdRand::with_seed(mix(s)), &strategy) else {
            panic!("seed {s}: Zero must succeed");
        };
        applied += 1;
        assert_ne!(mutated, bytes, "seed {s}: Zero returned input unchanged");
        let dec = DynamicMessage::decode(desc.clone(), mutated.as_slice()).unwrap();
        let id = dec.get_field_by_name("id").unwrap().as_i32().unwrap();
        let name = dec
            .get_field_by_name("name")
            .unwrap()
            .as_str()
            .unwrap()
            .to_string();
        let active = dec.get_field_by_name("active").unwrap().as_bool().unwrap();
        assert!(
            id == 0 || name.is_empty() || !active,
            "seed {s}: Zero must set at least one field to its zero value"
        );
    }
    assert_eq!(applied, 128);
}

#[test]
fn scalar_boundary_sets_an_extreme_numeric_value_on_id() {
    // Boundary picks from i32::{MIN, MAX, 0, -1, 1, 127, 128, -128}
    // for the id field. We look across seeds for one that targets id
    // (other seeds may target name/active) and assert the value is one
    // of the documented extremes. Every applied call must change the
    // buffer.
    let (mut m, bytes) = simple_mutator();
    let strategy = ProtobufStrategy::Semantic(SemanticStrategy::Scalar(ScalarStrategy::Boundary));
    let desc = m.message_descriptor().clone();
    let allowed_extremes: [i32; 8] = [i32::MIN, i32::MAX, 0, -1, 1, 127, 128, -128];
    let mut applied = 0usize;
    let mut saw_id_extreme = false;
    for s in 0..256 {
        let Some(mutated) = m.mutate_bytes(&bytes, &mut StdRand::with_seed(mix(s)), &strategy) else {
            panic!("seed {s}: Boundary must succeed");
        };
        applied += 1;
        assert_ne!(
            mutated, bytes,
            "seed {s}: Boundary returned input unchanged"
        );
        let dec = DynamicMessage::decode(desc.clone(), mutated.as_slice()).unwrap();
        let id = dec.get_field_by_name("id").unwrap().as_i32().unwrap();
        if id != 42 {
            assert!(
                allowed_extremes.contains(&id),
                "seed {s}: Boundary must set id to a documented extreme, got {id}"
            );
            saw_id_extreme = true;
        }
    }
    assert_eq!(applied, 256);
    assert!(saw_id_extreme, "Boundary must eventually target id");
}

#[test]
fn scalar_random_changes_a_field_on_every_call_and_eventually_each_one() {
    let (mut m, bytes) = simple_mutator();
    let strategy = ProtobufStrategy::Semantic(SemanticStrategy::Scalar(ScalarStrategy::Random));
    let desc = m.message_descriptor().clone();
    let mut applied = 0usize;
    let mut changed_id = false;
    let mut changed_name = false;
    let mut changed_active = false;
    for s in 0..1024 {
        let Some(mutated) = m.mutate_bytes(&bytes, &mut StdRand::with_seed(mix(s)), &strategy) else {
            panic!("seed {s}: Random must succeed");
        };
        applied += 1;
        assert_ne!(mutated, bytes, "seed {s}: Random returned input unchanged");
        let dec = DynamicMessage::decode(desc.clone(), mutated.as_slice()).unwrap();
        if dec.get_field_by_name("id").unwrap().as_i32() != Some(42) {
            changed_id = true;
        }
        if dec.get_field_by_name("name").unwrap().as_str() != Some("hello") {
            changed_name = true;
        }
        if dec.get_field_by_name("active").unwrap().as_bool() != Some(true) {
            changed_active = true;
        }
    }
    assert_eq!(applied, 1024);
    assert!(changed_id, "Random should have eventually mutated id");
    assert!(changed_name, "Random should have eventually mutated name");
    assert!(
        changed_active,
        "Random should have eventually mutated active"
    );
}

#[test]
fn scalar_bitflip_always_produces_a_single_bit_equivalent_change() {
    // Every successful BitFlip call must produce a single-bit-
    // equivalent change in exactly one of the scalar fields. Because
    // mutate_bytes never returns a buffer equal to its input, every
    // applied call (mutate_bytes returned Some) must observably mutate
    // exactly one field with the right shape:
    //   * id:     (id ^ 42).count_ones() == 1
    //   * name:   same length, popcount(byte-wise XOR) == 1
    //   * active: toggled (true -> false)
    let (mut m, bytes) = simple_mutator();
    let strategy = ProtobufStrategy::Semantic(SemanticStrategy::Scalar(ScalarStrategy::BitFlip));
    let desc = m.message_descriptor().clone();
    let mut saw_id_flip = false;
    let mut saw_name_flip = false;
    let mut saw_active_flip = false;
    let mut applied = 0usize;
    for s in 0..256 {
        let Some(mutated) = m.mutate_bytes(&bytes, &mut StdRand::with_seed(mix(s)), &strategy) else {
            continue;
        };
        applied += 1;
        assert_ne!(
            mutated, bytes,
            "seed {s}: BitFlip returned Some but the buffer is unchanged"
        );
        let dec = DynamicMessage::decode(desc.clone(), mutated.as_slice()).unwrap();
        let id = dec.get_field_by_name("id").unwrap().as_i32().unwrap();
        let name = dec
            .get_field_by_name("name")
            .unwrap()
            .as_str()
            .unwrap()
            .to_string();
        let active = dec.get_field_by_name("active").unwrap().as_bool().unwrap();

        let id_changed = id != 42;
        let name_changed = name != "hello";
        let active_changed = active != true;

        let changes = [id_changed, name_changed, active_changed]
            .iter()
            .filter(|c| **c)
            .count();
        assert_eq!(
            changes, 1,
            "seed {s}: BitFlip must change exactly one field (id_changed={id_changed}, \
             name_changed={name_changed}, active_changed={active_changed})"
        );

        if id_changed {
            assert_eq!(
                (id ^ 42i32).count_ones(),
                1,
                "seed {s}: BitFlip on id must be a single-bit delta (was {} -> {})",
                42,
                id
            );
            saw_id_flip = true;
        }
        if name_changed {
            assert_eq!(
                name.len(),
                "hello".len(),
                "seed {s}: BitFlip on string must preserve length"
            );
            let diff_bits: u32 = name
                .as_bytes()
                .iter()
                .zip("hello".as_bytes())
                .map(|(a, b)| (a ^ b).count_ones())
                .sum();
            assert_eq!(
                diff_bits, 1,
                "seed {s}: BitFlip on string must flip exactly one bit (was \"hello\" -> {:?})",
                name
            );
            saw_name_flip = true;
        }
        if active_changed {
            assert!(!active, "seed {s}: BitFlip on bool must toggle");
            saw_active_flip = true;
        }
    }
    assert_eq!(applied, 256, "BitFlip must succeed on every seed");
    assert!(
        saw_id_flip,
        "BitFlip should have eventually targeted the id field"
    );
    assert!(
        saw_name_flip || saw_active_flip,
        "BitFlip should have eventually targeted name or active"
    );
}

#[test]
fn scalar_increment_then_decrement_returns_original_on_id() {
    let (mut m, bytes) = simple_mutator();
    let inc = ProtobufStrategy::Semantic(SemanticStrategy::Scalar(ScalarStrategy::Increment));
    let dec = ProtobufStrategy::Semantic(SemanticStrategy::Scalar(ScalarStrategy::Decrement));
    let desc = m.message_descriptor().clone();
    // Find a seed for `inc` that changes specifically `id` by +1.
    let (s_inc, inc_bytes, _) = find_mutation_on_field(&mut m, &bytes, &inc, "id", 512)
        .expect("increment must change id at some seed");
    let after_inc = DynamicMessage::decode(desc.clone(), inc_bytes.as_slice()).unwrap();
    assert_eq!(
        after_inc.get_field_by_name("id").unwrap().as_i32(),
        Some(43),
        "increment(42) must equal 43 (seed {} selected id)",
        s_inc
    );

    // Now decrement `inc_bytes`; find a seed where id specifically is
    // decremented.
    let (_, dec_bytes, _) = find_mutation_on_field(&mut m, &inc_bytes, &dec, "id", 512)
        .expect("decrement must change id at some seed");
    let after_dec = DynamicMessage::decode(desc.clone(), dec_bytes.as_slice()).unwrap();
    assert_eq!(
        after_dec.get_field_by_name("id").unwrap().as_i32(),
        Some(42),
        "decrement(43) must equal 42"
    );
}

#[test]
fn scalar_negate_changes_a_field_on_every_call_and_eventually_flips_id_sign() {
    let (mut m, bytes) = simple_mutator();
    let strategy = ProtobufStrategy::Semantic(SemanticStrategy::Scalar(ScalarStrategy::Negate));
    let desc = m.message_descriptor().clone();
    let mut applied = 0usize;
    let mut saw_neg_id = false;
    for s in 0..256 {
        let Some(mutated) = m.mutate_bytes(&bytes, &mut StdRand::with_seed(mix(s)), &strategy) else {
            panic!("seed {s}: Negate must succeed");
        };
        applied += 1;
        assert_ne!(mutated, bytes, "seed {s}: Negate returned input unchanged");
        let dec = DynamicMessage::decode(desc.clone(), mutated.as_slice()).unwrap();
        let id = dec.get_field_by_name("id").unwrap().as_i32().unwrap();
        let active = dec.get_field_by_name("active").unwrap().as_bool().unwrap();
        // Negate is a no-op on string fields, so the dispatcher must
        // have landed on either id (42 -> -42) or active (true -> false).
        assert!(
            id == -42 || !active,
            "seed {s}: Negate must flip id sign or toggle active (id={id}, active={active})"
        );
        if id == -42 {
            saw_neg_id = true;
        }
    }
    assert_eq!(applied, 256);
    assert!(
        saw_neg_id,
        "Negate should eventually pick id and produce -42"
    );
}

#[test]
fn scalar_out_of_range_puts_an_over_wide_varint_on_the_wire() {
    // OutOfRange is dispatched to the wire-level `narrow::out_of_range`,
    // not through prost-reflect: `Value::I32` cannot hold a value outside
    // `i32`, so the reflection path could only ever write a truncated
    // value — indistinguishable from `ScalarStrategy::Random`.
    //
    // The contract is therefore about the *wire*, not the decoded value:
    // the record for a narrow field must carry a varint whose value does
    // not fit the field's declared width. The simple fixture has id
    // (int32), name (string, not a varint target) and active (bool).
    let (mut m, bytes) = simple_mutator();
    let strategy = ProtobufStrategy::Semantic(SemanticStrategy::Scalar(ScalarStrategy::OutOfRange));
    let desc = m.message_descriptor().clone();
    let id_number = desc.get_field_by_name("id").unwrap().number();
    let active_number = desc.get_field_by_name("active").unwrap().number();
    let name_number = desc.get_field_by_name("name").unwrap().number();

    let mut applied = 0usize;
    let mut saw_id = false;
    let mut saw_bool = false;
    for s in 0..256 {
        let Some(mutated) = m.mutate_bytes(&bytes, &mut StdRand::with_seed(mix(s)), &strategy) else {
            panic!("seed {s}: OutOfRange must produce output on every seed");
        };
        applied += 1;
        assert_ne!(
            mutated, bytes,
            "seed {s}: OutOfRange returned Some but the buffer is unchanged"
        );

        let records = parse_records(&mutated)
            .unwrap_or_else(|| panic!("seed {s}: output must stay a parseable record stream"));

        // Whichever narrow field it picked, that record now holds a varint
        // outside the field's declared range.
        let mut found = false;
        for r in &records {
            if r.wire_type != WireType::Varint {
                continue;
            }
            let (v, _) = read_varint(&mutated, r.payload_start).unwrap();
            if r.field_number == id_number && v > i32::MAX as u64 {
                found = true;
                saw_id = true;
            } else if r.field_number == active_number && v > 1 {
                found = true;
                saw_bool = true;
            }
        }
        assert!(
            found,
            "seed {s}: no narrow field carries an out-of-range varint"
        );

        // The string field is not a varint target and must be untouched.
        let name_rec = records.iter().find(|r| r.field_number == name_number);
        if let Some(r) = name_rec {
            assert_eq!(
                &mutated[r.payload_range()],
                b"hello",
                "seed {s}: OutOfRange must never alter the string field"
            );
        }
    }
    assert_eq!(applied, 256, "OutOfRange must succeed on every seed");
    assert!(saw_id, "never targeted the int32 field");
    assert!(saw_bool, "never targeted the bool field");
}

// ===========================================================================
// SEMANTIC / Repeated
// ===========================================================================

fn scores_list(dec: &DynamicMessage) -> Vec<i32> {
    match dec.get_field_by_name("scores").unwrap().as_ref() {
        Value::List(xs) => xs.iter().map(|v| v.as_i32().unwrap()).collect(),
        _ => panic!("scores is not a list"),
    }
}

#[test]
fn repeated_clear_empties_scores_list() {
    let (mut m, bytes) = rich_mutator();
    let strategy = ProtobufStrategy::Semantic(SemanticStrategy::Repeated(RepeatedStrategy::Clear));
    let (_, _, decoded) = find_mutation_on_field(&mut m, &bytes, &strategy, "scores", 256)
        .expect("some seed must target the scores list");
    assert!(
        scores_list(&decoded).is_empty(),
        "Clear must empty the list"
    );
}

#[test]
fn repeated_add_one_grows_scores_list_by_one() {
    let (mut m, bytes) = rich_mutator();
    let strategy = ProtobufStrategy::Semantic(SemanticStrategy::Repeated(RepeatedStrategy::AddOne));
    let (_, _, decoded) = find_mutation_on_field(&mut m, &bytes, &strategy, "scores", 256)
        .expect("some seed must grow the scores list by one");
    let new_len = scores_list(&decoded).len();
    assert_eq!(new_len, 4, "scores.len() must grow from 3 to 4");
}

#[test]
fn repeated_remove_one_shrinks_scores_list_by_one() {
    let (mut m, bytes) = rich_mutator();
    let strategy = ProtobufStrategy::Semantic(SemanticStrategy::Repeated(RepeatedStrategy::RemoveOne));
    let (_, _, decoded) = find_mutation_on_field(&mut m, &bytes, &strategy, "scores", 256)
        .expect("some seed must shrink the scores list");
    let new_len = scores_list(&decoded).len();
    assert_eq!(new_len, 2, "scores.len() must shrink from 3 to 2");
}

#[test]
fn repeated_mutate_element_changes_one_value_keeps_length() {
    let (mut m, bytes) = rich_mutator();
    let strategy = ProtobufStrategy::Semantic(SemanticStrategy::Repeated(RepeatedStrategy::MutateElement));
    let (_, _, decoded) = find_mutation_on_field(&mut m, &bytes, &strategy, "scores", 256)
        .expect("some seed must mutate an element of scores");
    let new = scores_list(&decoded);
    assert_eq!(new.len(), 3, "length must be preserved");
    assert_ne!(new, vec![1, 2, 3], "at least one element changed");
}

#[test]
fn repeated_add_many_grows_scores_list_by_more_than_one() {
    let (mut m, bytes) = rich_mutator();
    let strategy = ProtobufStrategy::Semantic(SemanticStrategy::Repeated(RepeatedStrategy::AddMany));
    let (_, _, decoded) = find_mutation_on_field(&mut m, &bytes, &strategy, "scores", 256)
        .expect("some seed must grow the scores list");
    let new_len = scores_list(&decoded).len();
    assert!(new_len > 3, "scores must grow, was 3, got {}", new_len);
}

// ===========================================================================
// SEMANTIC / Map
// ===========================================================================

fn counts_map(dec: &DynamicMessage) -> std::collections::HashMap<String, i32> {
    match dec.get_field_by_name("counts").unwrap().as_ref() {
        Value::Map(m) => m
            .iter()
            .map(|(k, v)| {
                let key = match k {
                    MapKey::String(s) => s.clone(),
                    _ => panic!("counts key not a string"),
                };
                (key, v.as_i32().unwrap())
            })
            .collect(),
        _ => panic!("counts is not a map"),
    }
}

#[test]
fn map_clear_empties_counts_map() {
    let (mut m, bytes) = rich_mutator();
    let strategy = ProtobufStrategy::Semantic(SemanticStrategy::Map(MapStrategy::Clear));
    let (_, _, decoded) = find_mutation_on_field(&mut m, &bytes, &strategy, "counts", 256)
        .expect("some seed must clear the counts map");
    assert!(counts_map(&decoded).is_empty());
}

#[test]
fn map_add_one_grows_counts_map_by_one() {
    let (mut m, bytes) = rich_mutator();
    let strategy = ProtobufStrategy::Semantic(SemanticStrategy::Map(MapStrategy::AddOne));
    let (_, _, decoded) = find_mutation_on_field(&mut m, &bytes, &strategy, "counts", 256)
        .expect("some seed must add to counts");
    assert_eq!(counts_map(&decoded).len(), 2);
}

#[test]
fn map_remove_one_empties_counts_map() {
    let (mut m, bytes) = rich_mutator();
    let strategy = ProtobufStrategy::Semantic(SemanticStrategy::Map(MapStrategy::RemoveOne));
    let (_, _, decoded) = find_mutation_on_field(&mut m, &bytes, &strategy, "counts", 256)
        .expect("some seed must remove the single entry");
    assert!(counts_map(&decoded).is_empty());
}

#[test]
fn map_mutate_value_changes_a_value_keeps_size() {
    let (mut m, bytes) = rich_mutator();
    let strategy = ProtobufStrategy::Semantic(SemanticStrategy::Map(MapStrategy::MutateValue));
    let (_, _, decoded) = find_mutation_on_field(&mut m, &bytes, &strategy, "counts", 256)
        .expect("some seed must mutate the map value");
    let map = counts_map(&decoded);
    assert_eq!(map.len(), 1);
    assert_ne!(map.get("a"), Some(&1), "the value for 'a' should change");
}

#[test]
fn map_add_many_grows_counts_map_by_more_than_one() {
    let (mut m, bytes) = rich_mutator();
    let strategy = ProtobufStrategy::Semantic(SemanticStrategy::Map(MapStrategy::AddMany));
    let (_, _, decoded) = find_mutation_on_field(&mut m, &bytes, &strategy, "counts", 256)
        .expect("some seed must add to counts");
    assert!(counts_map(&decoded).len() > 1);
}

// ===========================================================================
// REPRESENTATION
// ===========================================================================

#[test]
fn repr_pad_varint_keeps_decoded_values_identical() {
    let (mut m, bytes) = simple_mutator();
    let strategy = ProtobufStrategy::Representation(RepresentationStrategy::PadVarint);
    let desc = m.message_descriptor().clone();
    let original = decode(&m, &bytes);
    let mut applied = 0usize;
    for s in 0..128 {
        let Some(mutated) = m.mutate_bytes(&bytes, &mut StdRand::with_seed(mix(s)), &strategy) else {
            panic!("seed {s}: PadVarint must succeed");
        };
        applied += 1;
        assert_ne!(
            mutated, bytes,
            "seed {s}: PadVarint returned input unchanged"
        );
        assert!(
            mutated.len() > bytes.len(),
            "seed {s}: PadVarint must grow buffer"
        );
        let after = DynamicMessage::decode(desc.clone(), mutated.as_slice())
            .expect("padded varint must still decode");
        // Value-preserving: every field decodes to the same value.
        assert_eq!(
            after.get_field_by_name("id"),
            original.get_field_by_name("id")
        );
        assert_eq!(
            after.get_field_by_name("name"),
            original.get_field_by_name("name")
        );
        assert_eq!(
            after.get_field_by_name("active"),
            original.get_field_by_name("active")
        );
    }
    assert_eq!(applied, 128);
}

#[test]
fn repr_duplicate_record_adds_one_more_record_of_the_same_field_number() {
    let (mut m, bytes) = simple_mutator();
    let strategy = ProtobufStrategy::Representation(RepresentationStrategy::DuplicateRecord);
    let orig_records = parse_records(&bytes).unwrap();
    let mut applied = 0usize;
    for s in 0..64 {
        let Some(mutated) = m.mutate_bytes(&bytes, &mut StdRand::with_seed(mix(s)), &strategy) else {
            panic!("seed {s}: DuplicateRecord must succeed");
        };
        applied += 1;
        assert_ne!(
            mutated, bytes,
            "seed {s}: DuplicateRecord returned input unchanged"
        );
        let new_records = parse_records(&mutated).unwrap();
        assert_eq!(new_records.len(), orig_records.len() + 1);
        let mut counts = std::collections::HashMap::new();
        for r in &new_records {
            *counts.entry(r.field_number).or_insert(0) += 1;
        }
        assert!(counts.values().any(|&c| c >= 2));
    }
    assert_eq!(applied, 64);
}

#[test]
fn repr_reorder_produces_same_record_multiset_but_different_byte_order() {
    let (mut m, bytes) = simple_mutator();
    let strategy = ProtobufStrategy::Representation(RepresentationStrategy::ReorderRecords);
    let orig = parse_records(&bytes).unwrap();
    let mut applied = 0usize;
    for s in 0..32 {
        let Some(mutated) = m.mutate_bytes(&bytes, &mut StdRand::with_seed(mix(s)), &strategy) else {
            panic!("seed {s}: ReorderRecords must succeed");
        };
        applied += 1;
        assert_ne!(
            mutated, bytes,
            "seed {s}: ReorderRecords returned input unchanged"
        );
        let new = parse_records(&mutated).unwrap();
        let mut orig_numbers: Vec<u32> = orig.iter().map(|r| r.field_number).collect();
        let mut new_numbers: Vec<u32> = new.iter().map(|r| r.field_number).collect();
        orig_numbers.sort();
        new_numbers.sort();
        assert_eq!(orig_numbers, new_numbers);
    }
    assert_eq!(applied, 32);
}

#[test]
fn repr_pad_tag_lengthens_exactly_one_tag_but_keeps_record_count() {
    let (mut m, bytes) = simple_mutator();
    let strategy = ProtobufStrategy::Representation(RepresentationStrategy::PadTag);
    let orig_records = parse_records(&bytes).unwrap();
    let mut applied = 0usize;
    for s in 0..64 {
        let Some(mutated) = m.mutate_bytes(&bytes, &mut StdRand::with_seed(mix(s)), &strategy) else {
            panic!("seed {s}: PadTag must succeed");
        };
        applied += 1;
        assert_ne!(mutated, bytes, "seed {s}: PadTag returned input unchanged");
        let new_records = parse_records(&mutated).unwrap();
        assert_eq!(new_records.len(), orig_records.len());
        assert!(
            mutated.len() > bytes.len(),
            "seed {s}: PadTag must grow buffer"
        );
    }
    assert_eq!(applied, 64);
}

#[test]
fn repr_pad_length_prefix_keeps_payload_but_widens_len_prefix() {
    let (mut m, bytes) = simple_mutator();
    let strategy = ProtobufStrategy::Representation(RepresentationStrategy::PadLengthPrefix);
    let desc = m.message_descriptor().clone();
    let original = decode(&m, &bytes);
    let mut applied = 0usize;
    for s in 0..64 {
        let Some(mutated) = m.mutate_bytes(&bytes, &mut StdRand::with_seed(mix(s)), &strategy) else {
            panic!("seed {s}: PadLengthPrefix must succeed");
        };
        applied += 1;
        assert_ne!(
            mutated, bytes,
            "seed {s}: PadLengthPrefix returned input unchanged"
        );
        assert!(
            mutated.len() > bytes.len(),
            "seed {s}: PadLengthPrefix must grow buffer"
        );
        let after = DynamicMessage::decode(desc.clone(), mutated.as_slice())
            .expect("padded length prefix must still decode");
        assert_eq!(
            after.get_field_by_name("name"),
            original.get_field_by_name("name"),
            "seed {s}: PadLengthPrefix must preserve string payload"
        );
    }
    assert_eq!(applied, 64);
}

#[test]
fn repr_toggle_packing_packs_unpacked_repeated_into_one_len_record() {
    let (mut m, bytes) = proto2_required_mutator();
    let strategy = ProtobufStrategy::Representation(RepresentationStrategy::TogglePacking);
    // proto2 tags = [10, 20] is two consecutive varint records with
    // field number 3. After packing, field 3 should appear exactly once
    // as a LEN record containing the two varints.
    let mut applied = 0usize;
    for s in 0..64 {
        let Some(mutated) = m.mutate_bytes(&bytes, &mut StdRand::with_seed(mix(s)), &strategy) else {
            panic!("seed {s}: TogglePacking must succeed");
        };
        applied += 1;
        assert_ne!(
            mutated, bytes,
            "seed {s}: TogglePacking returned input unchanged"
        );
        let recs = parse_records(&mutated).unwrap();
        let field3: Vec<_> = recs.iter().filter(|r| r.field_number == 3).collect();
        assert_eq!(
            field3.len(),
            1,
            "seed {s}: packing should reduce field 3 to one record"
        );
        assert_eq!(field3[0].wire_type, WireType::LengthDelimited);
        let decoded = decode(&m, &mutated);
        match decoded.get_field_by_name("tags").unwrap().as_ref() {
            Value::List(xs) => {
                let vs: Vec<i32> = xs.iter().map(|v| v.as_i32().unwrap()).collect();
                assert_eq!(vs, vec![10, 20]);
            }
            _ => panic!("tags is not a list"),
        }
    }
    assert_eq!(applied, 64);
}

#[test]
fn repr_toggle_packing_reshapes_scores_without_changing_the_value() {
    // Rich proto3 fixture encodes `scores = [1,2,3]` as a packed LEN record.
    // TogglePacking splits the run at a random element, so the result can be
    // fully unpacked, fully repacked, or a legal mix of one LEN record
    // followed by individual varints. Whatever the shape, the decoded list
    // must still be [1, 2, 3].
    let (mut m, bytes) = rich_mutator();
    let strategy = ProtobufStrategy::Representation(RepresentationStrategy::TogglePacking);
    let mut applied = 0usize;
    let mut shapes = std::collections::HashSet::new();

    for s in 0..64 {
        let Some(mutated) = m.mutate_bytes(&bytes, &mut StdRand::with_seed(mix(s)), &strategy) else {
            panic!("seed {s}: TogglePacking must succeed");
        };
        applied += 1;
        assert_ne!(
            mutated, bytes,
            "seed {s}: TogglePacking returned input unchanged"
        );

        let recs = parse_records(&mutated).unwrap();
        let field4: Vec<_> = recs.iter().filter(|r| r.field_number == 4).collect();
        assert!(!field4.is_empty(), "seed {s}: scores disappeared");
        assert!(
            field4
                .iter()
                .all(|r| matches!(r.wire_type, WireType::Varint | WireType::LengthDelimited)),
            "seed {s}: unexpected wire type for scores"
        );

        let decoded = decode(&m, &mutated);
        match decoded.get_field_by_name("scores").unwrap().as_ref() {
            Value::List(xs) => {
                let vs: Vec<i32> = xs.iter().map(|v| v.as_i32().unwrap()).collect();
                assert_eq!(vs, vec![1, 2, 3], "seed {s}: repacking changed the value");
            }
            _ => panic!("scores is not a list"),
        }

        shapes.insert(
            field4
                .iter()
                .map(|r| r.wire_type as u8)
                .collect::<Vec<u8>>(),
        );
    }
    assert_eq!(applied, 64);
    assert!(
        shapes.len() > 1,
        "TogglePacking always produced the same shape: {shapes:?}"
    );
}

#[test]
fn repr_concat_message_mutates_one_copy_and_merges_deterministically() {
    // The mutator bit-flips one byte inside one record of the second
    // copy. For scalar fields the decoded result follows last-one-wins,
    // so every applied call must (a) double the buffer length and
    // (b) cause at least one scalar field to differ from the original
    // when re-decoded.
    let (mut m, bytes) = simple_mutator();
    let strategy = ProtobufStrategy::Representation(RepresentationStrategy::ConcatMessage);
    let desc = m.message_descriptor().clone();
    let original = decode(&m, &bytes);
    let mut applied = 0usize;
    let mut merged_diff_seen = 0usize;
    for s in 0..32 {
        let Some(mutated) = m.mutate_bytes(&bytes, &mut StdRand::with_seed(mix(s)), &strategy) else {
            panic!("seed {s}: ConcatMessage must succeed");
        };
        applied += 1;
        assert_ne!(
            mutated, bytes,
            "seed {s}: ConcatMessage returned input unchanged"
        );
        assert_eq!(
            mutated.len(),
            bytes.len() * 2,
            "seed {s}: ConcatMessage must double the buffer length"
        );
        // Decode-level effects depend on which record the bit-flip
        // landed in: flipping a bit on a bool's varint payload (other
        // than bit 0) still decodes as `true` because protobuf treats
        // any non-zero varint as true, so last-one-wins doesn't
        // necessarily change the scalar. We track how often a scalar
        // does differ and require it at least once across the seeds —
        // the per-iteration guarantee is the wire-level inequality
        // asserted above.
        if let Ok(after) = DynamicMessage::decode(desc.clone(), mutated.as_slice()) {
            if after.get_field_by_name("id") != original.get_field_by_name("id")
                || after.get_field_by_name("name") != original.get_field_by_name("name")
                || after.get_field_by_name("active") != original.get_field_by_name("active")
            {
                merged_diff_seen += 1;
            }
        }
    }
    assert_eq!(applied, 32);
    assert!(
        merged_diff_seen > 0,
        "ConcatMessage must produce at least one decoded-scalar diff across 32 seeds"
    );
}

// ===========================================================================
// STRUCTURAL
// ===========================================================================

#[test]
fn struct_flip_wire_type_always_produces_a_different_wire_type() {
    // Every FlipWireType call must rewrite the wire-type bits of at
    // least one record. We tally the number of seeds where a wire-type
    // difference was observed and require that count to equal the
    // number of applied seeds: a single mismatch implies a mutator bug.
    let (mut m, bytes) = simple_mutator();
    let strategy = ProtobufStrategy::Structural(StructuralStrategy::FlipWireType);
    let orig = parse_records(&bytes).unwrap();
    let mut applied = 0usize;
    let mut found_diff = 0usize;
    for s in 0..64 {
        let Some(mutated) = m.mutate_bytes(&bytes, &mut StdRand::with_seed(mix(s)), &strategy) else {
            panic!("seed {s}: FlipWireType must produce output on every seed");
        };
        applied += 1;
        // The mutator rewrites a single tag varint; original record
        // starts still mark tag boundaries in the mutated buffer.
        let differs = orig.iter().any(|r| match read_varint(&mutated, r.start) {
            Some((tag, _)) => (tag & 0x7) as u8 != r.wire_type as u8,
            None => false,
        });
        assert!(
            differs,
            "seed {s}: FlipWireType produced output but no wire-type changed"
        );
        found_diff += 1;
    }
    assert_eq!(applied, 64, "FlipWireType must succeed on every seed");
    assert_eq!(
        found_diff, applied,
        "FlipWireType must change a wire type on every seed"
    );
}

#[test]
fn struct_mutate_field_number_always_changes_a_field_number() {
    // Every MutateFieldNumber call must rewrite at least one tag's
    // field number. The mutator loops internally until it picks a
    // value that differs from the original, so an unchanged buffer
    // would indicate a regression in that loop.
    let (mut m, bytes) = simple_mutator();
    let strategy = ProtobufStrategy::Structural(StructuralStrategy::MutateFieldNumber);
    let orig = parse_records(&bytes).unwrap();
    let mut applied = 0usize;
    let mut found_diff = 0usize;
    for s in 0..64 {
        let Some(mutated) = m.mutate_bytes(&bytes, &mut StdRand::with_seed(mix(s)), &strategy) else {
            panic!("seed {s}: MutateFieldNumber must produce output on every seed");
        };
        applied += 1;
        assert_ne!(
            mutated, bytes,
            "seed {s}: MutateFieldNumber returned an identical buffer; the \
             mutator must always pick a different field number"
        );
        let differs = orig.iter().any(|r| match read_varint(&mutated, r.start) {
            Some((tag, _)) => (tag >> 3) as u32 != r.field_number,
            None => false,
        });
        assert!(
            differs,
            "seed {s}: MutateFieldNumber rewrote bytes but no original tag's \
             field number changed"
        );
        found_diff += 1;
    }
    assert_eq!(applied, 64, "MutateFieldNumber must succeed on every seed");
    assert_eq!(found_diff, applied);
}

#[test]
fn struct_corrupt_length_always_changes_len_prefix_or_buffer_size() {
    // Every successful CorruptLength call must rewrite the length-prefix
    // varint of some LEN record. Either the prefix bytes themselves
    // change in place, or the prefix widens / narrows (changing buffer
    // length). A no-op output would mean the strategy missed.
    let (mut m, bytes) = simple_mutator();
    let strategy = ProtobufStrategy::Structural(StructuralStrategy::CorruptLength);
    let orig = parse_records(&bytes).unwrap();
    assert!(
        orig.iter().any(|r| r.length_prefix_start.is_some()),
        "fixture must have a LEN record"
    );
    let mut applied = 0usize;
    for s in 0..64 {
        let Some(mutated) = m.mutate_bytes(&bytes, &mut StdRand::with_seed(mix(s)), &strategy) else {
            continue;
        };
        applied += 1;
        let len_changed = mutated.len() != bytes.len();
        let prefix_changed = orig.iter().any(|r| {
            let Some(lp_start) = r.length_prefix_start else {
                return false;
            };
            let lp_end = r.length_prefix_end.unwrap();
            mutated.len() < lp_end || bytes[lp_start..lp_end] != mutated[lp_start..lp_end]
        });
        assert!(
            len_changed || prefix_changed,
            "seed {s}: CorruptLength left buffer length and every LEN prefix unchanged"
        );
    }
    assert!(applied > 0, "CorruptLength never produced output");
}

#[test]
fn struct_truncate_always_shrinks_message_to_a_prefix() {
    let (mut m, bytes) = simple_mutator();
    let strategy = ProtobufStrategy::Structural(StructuralStrategy::Truncate);
    let mut applied = 0usize;
    for s in 0..32 {
        let Some(mutated) = m.mutate_bytes(&bytes, &mut StdRand::with_seed(mix(s)), &strategy) else {
            continue;
        };
        applied += 1;
        assert!(mutated.len() < bytes.len(), "seed {s}: must shrink");
        assert!(bytes.starts_with(&mutated), "seed {s}: must be a prefix");
    }
    assert!(applied > 0, "Truncate never produced output");
}

#[test]
fn struct_insert_garbage_always_grows_message_by_one_to_eight_bytes() {
    let (mut m, bytes) = simple_mutator();
    let strategy = ProtobufStrategy::Structural(StructuralStrategy::InsertGarbage);
    let mut applied = 0usize;
    for s in 0..32 {
        let Some(mutated) = m.mutate_bytes(&bytes, &mut StdRand::with_seed(mix(s)), &strategy) else {
            continue;
        };
        applied += 1;
        assert!(mutated.len() > bytes.len(), "seed {s}: must grow");
        let inserted = mutated.len() - bytes.len();
        assert!(
            (1..=8).contains(&inserted),
            "seed {s}: inserted {inserted} bytes, must be in 1..=8"
        );
    }
    assert!(applied > 0, "InsertGarbage never produced output");
}

#[test]
fn struct_delete_record_always_removes_exactly_one_record() {
    let (mut m, bytes) = simple_mutator();
    let strategy = ProtobufStrategy::Structural(StructuralStrategy::DeleteRecord);
    let orig_records = parse_records(&bytes).unwrap();
    let mut applied = 0usize;
    for s in 0..32 {
        let Some(mutated) = m.mutate_bytes(&bytes, &mut StdRand::with_seed(mix(s)), &strategy) else {
            continue;
        };
        applied += 1;
        let new_records = parse_records(&mutated).unwrap();
        assert_eq!(
            new_records.len(),
            orig_records.len() - 1,
            "seed {s}: DeleteRecord must drop exactly one record"
        );
    }
    assert!(applied > 0, "DeleteRecord never produced output");
}

#[test]
fn struct_flip_payload_bits_keeps_length_and_structure_but_mutates_payload() {
    let (mut m, bytes) = simple_mutator();
    let strategy = ProtobufStrategy::Structural(StructuralStrategy::FlipPayloadBits);
    let orig_records = parse_records(&bytes).unwrap();
    let mut applied = 0usize;
    for s in 0..64 {
        let Some(mutated) = m.mutate_bytes(&bytes, &mut StdRand::with_seed(mix(s)), &strategy) else {
            panic!("seed {s}: FlipPayloadBits must succeed");
        };
        applied += 1;
        assert_eq!(
            mutated.len(),
            bytes.len(),
            "seed {s}: length must be preserved"
        );
        assert_ne!(
            mutated, bytes,
            "seed {s}: FlipPayloadBits returned input unchanged"
        );
        if let Some(new_records) = parse_records(&mutated) {
            assert_eq!(new_records.len(), orig_records.len());
            for (n, o) in new_records.iter().zip(orig_records.iter()) {
                assert_eq!(n.field_number, o.field_number);
                assert_eq!(n.wire_type, o.wire_type);
            }
        }
    }
    assert_eq!(applied, 64);
}

#[test]
fn struct_swap_records_swaps_two_records_keeping_multiset_and_length() {
    let (mut m, bytes) = simple_mutator();
    let strategy = ProtobufStrategy::Structural(StructuralStrategy::SwapRecords);
    let orig = parse_records(&bytes).unwrap();
    let mut applied = 0usize;
    for s in 0..32 {
        let Some(mutated) = m.mutate_bytes(&bytes, &mut StdRand::with_seed(mix(s)), &strategy) else {
            panic!("seed {s}: SwapRecords must succeed");
        };
        applied += 1;
        assert_eq!(
            mutated.len(),
            bytes.len(),
            "seed {s}: length must be preserved"
        );
        assert_ne!(
            mutated, bytes,
            "seed {s}: SwapRecords returned input unchanged"
        );
        let new = parse_records(&mutated).unwrap();
        let mut orig_nums: Vec<u32> = orig.iter().map(|r| r.field_number).collect();
        let mut new_nums: Vec<u32> = new.iter().map(|r| r.field_number).collect();
        orig_nums.sort();
        new_nums.sort();
        assert_eq!(orig_nums, new_nums);
    }
    assert_eq!(applied, 32);
}

#[test]
fn struct_empty_message_yields_an_all_defaults_message() {
    // EmptyMessage randomly emits either a truly empty buffer or one that
    // still carries records holding their type's zero value. Both decode to
    // the same all-defaults message.
    let (mut m, bytes) = simple_mutator();
    let strategy = ProtobufStrategy::Structural(StructuralStrategy::EmptyMessage);

    let mut saw_empty = false;
    let mut saw_explicit_defaults = false;

    for s in 0..64 {
        let Some(mutated) = m.mutate_bytes(&bytes, &mut StdRand::with_seed(mix(s)), &strategy) else {
            continue;
        };
        if mutated.is_empty() {
            saw_empty = true;
        } else {
            saw_explicit_defaults = true;
            assert!(mutated.len() < bytes.len());
        }

        let decoded = decode(&m, &mutated);
        // proto3 all-defaults: id=0, name="", active=false.
        assert_eq!(decoded.get_field_by_name("id").unwrap().as_i32(), Some(0));
        assert_eq!(
            decoded.get_field_by_name("name").unwrap().as_str(),
            Some("")
        );
        assert_eq!(
            decoded.get_field_by_name("active").unwrap().as_bool(),
            Some(false)
        );
    }

    assert!(saw_empty, "EmptyMessage never produced an empty buffer");
    assert!(
        saw_explicit_defaults,
        "EmptyMessage never produced explicit zero-valued records"
    );
}

#[test]
fn struct_recurse_into_len_mutates_a_sub_message_payload() {
    // RecurseIntoLen flips bits inside a LEN payload. Every applied
    // call must change the wire-level buffer; whether the change
    // survives re-decode in a normalised form depends on the random
    // bit positions, so we only require buffer inequality here.
    let (mut m, bytes) = rich_mutator();
    let strategy = ProtobufStrategy::Structural(StructuralStrategy::RecurseIntoLen);
    let mut applied = 0usize;
    for s in 0..64 {
        let Some(mutated) = m.mutate_bytes(&bytes, &mut StdRand::with_seed(mix(s)), &strategy) else {
            panic!("seed {s}: RecurseIntoLen must succeed");
        };
        applied += 1;
        assert_ne!(
            mutated, bytes,
            "seed {s}: RecurseIntoLen returned input unchanged"
        );
    }
    assert_eq!(applied, 64);
}

// ===========================================================================
// PROTOCOL
// ===========================================================================

#[test]
fn proto_overlong_varint_produces_gt_10_byte_varint_somewhere() {
    let (mut m, bytes) = simple_mutator();
    let strategy = ProtobufStrategy::Protocol(ProtocolStrategy::OverlongVarint);
    let mut applied = 0usize;
    for s in 0..32 {
        let Some(mutated) = m.mutate_bytes(&bytes, &mut StdRand::with_seed(mix(s)), &strategy) else {
            panic!("seed {s}: OverlongVarint must succeed");
        };
        applied += 1;
        assert_ne!(
            mutated, bytes,
            "seed {s}: OverlongVarint returned input unchanged"
        );
        // 10-byte (overflow) or 11..=14-byte (overlong) replacement of a
        // 1-byte varint payload — buffer grows by at least 9.
        assert!(
            mutated.len() > bytes.len() + 8,
            "seed {s}: OverlongVarint must inject ≥9 extra bytes"
        );
    }
    assert_eq!(applied, 32);
}

#[test]
fn proto_reserved_wire_type_produces_wire_type_6_or_7() {
    let (mut m, bytes) = simple_mutator();
    let strategy = ProtobufStrategy::Protocol(ProtocolStrategy::ReservedWireType);
    let orig = parse_records(&bytes).unwrap();
    let mut applied = 0usize;
    for s in 0..32 {
        let Some(mutated) = m.mutate_bytes(&bytes, &mut StdRand::with_seed(mix(s)), &strategy) else {
            panic!("seed {s}: ReservedWireType must succeed");
        };
        applied += 1;
        assert_ne!(
            mutated, bytes,
            "seed {s}: ReservedWireType returned input unchanged"
        );
        let found = orig.iter().any(|r| {
            mutated
                .get(r.start)
                .map_or(false, |b| b & 0x7 == 6 || b & 0x7 == 7)
        });
        assert!(
            found,
            "seed {s}: ReservedWireType produced no wire type 6/7 at any original tag start"
        );
    }
    assert_eq!(applied, 32);
}

#[test]
fn proto_field_number_zero_targets_an_invalid_field_number() {
    let (mut m, bytes) = simple_mutator();
    let strategy = ProtobufStrategy::Protocol(ProtocolStrategy::FieldNumberZero);
    let mut applied = 0usize;
    for s in 0..32 {
        let Some(mutated) = m.mutate_bytes(&bytes, &mut StdRand::with_seed(mix(s)), &strategy) else {
            panic!("seed {s}: FieldNumberZero must succeed");
        };
        applied += 1;
        // The mutator targets {0, 19000..=19999, >2^29-1}. prost's
        // decode_key refuses to decode field numbers below the legal
        // minimum (1) or above the legal max; either way the resulting
        // tag at some position is distinguishable from the original.
        assert_ne!(
            mutated, bytes,
            "seed {s}: FieldNumberZero returned input unchanged"
        );
        // Confirm at least one tag position now either has fn == 0, fn
        // in the reserved range, or fn > 2^29-1.
        const MAX_LEGAL: u64 = (1u64 << 29) - 1;
        let orig = parse_records(&bytes).unwrap();
        let mut found_invalid = false;
        for r in &orig {
            let Some((tag, _)) = read_varint(&mutated, r.start) else {
                continue;
            };
            let fn_ = tag >> 3;
            if fn_ == 0 || (19_000..=19_999).contains(&fn_) || fn_ > MAX_LEGAL {
                found_invalid = true;
                break;
            }
        }
        assert!(
            found_invalid,
            "seed {s}: FieldNumberZero must produce an invalid field number"
        );
    }
    assert_eq!(applied, 32);
}

#[test]
fn proto_inject_group_appends_a_start_group_tag() {
    let (mut m, bytes) = simple_mutator();
    let strategy = ProtobufStrategy::Protocol(ProtocolStrategy::InjectGroup);
    let mut applied = 0usize;
    for s in 0..32 {
        let Some(mutated) = m.mutate_bytes(&bytes, &mut StdRand::with_seed(mix(s)), &strategy) else {
            panic!("seed {s}: InjectGroup must succeed");
        };
        applied += 1;
        assert_ne!(
            mutated, bytes,
            "seed {s}: InjectGroup returned input unchanged"
        );
        assert!(
            mutated.len() > bytes.len(),
            "seed {s}: InjectGroup must grow buffer"
        );
        assert!(mutated.starts_with(&bytes));
        let (tag, _) = read_varint(&mutated, bytes.len())
            .expect("seed: appended SGROUP tag must be a well-formed varint");
        assert_eq!(tag & 0x7, 3, "seed {s}: tail wire type must be SGROUP (3)");
    }
    assert_eq!(applied, 32);
}

#[test]
fn proto_corrupt_utf8_makes_a_len_payload_invalid_utf8() {
    // Strong post-condition: every successful CorruptUtf8 call must turn
    // some originally-valid LEN payload into one that is *no longer*
    // valid UTF-8 (per `std::str::from_utf8`). Enumerating an "invalid
    // byte set" by hand is fragile (a byte like 0xE0 can be valid as a
    // 3-byte leader followed by valid continuation bytes but invalid in
    // isolation), so we use the canonical UTF-8 decoder as the oracle.
    let (mut m, bytes) = simple_mutator();
    let strategy = ProtobufStrategy::Protocol(ProtocolStrategy::CorruptUtf8);
    let orig = parse_records(&bytes).unwrap();
    // Sanity: the fixture's LEN payload starts as valid UTF-8.
    let orig_len_payloads: Vec<&[u8]> = orig
        .iter()
        .filter(|r| r.wire_type == WireType::LengthDelimited)
        .map(|r| &bytes[r.payload_range()])
        .collect();
    assert!(
        orig_len_payloads
            .iter()
            .any(|b| std::str::from_utf8(b).is_ok()),
        "fixture must have a valid-UTF-8 LEN payload"
    );

    let mut applied = 0usize;
    for s in 0..64 {
        let Some(mutated) = m.mutate_bytes(&bytes, &mut StdRand::with_seed(mix(s)), &strategy) else {
            panic!("seed {s}: CorruptUtf8 must succeed");
        };
        applied += 1;
        assert_ne!(
            mutated, bytes,
            "seed {s}: CorruptUtf8 returned input unchanged"
        );
        assert_eq!(
            mutated.len(),
            bytes.len(),
            "seed {s}: length must be preserved"
        );
        let any_invalid = orig.iter().any(|r| {
            r.wire_type == WireType::LengthDelimited
                && std::str::from_utf8(&mutated[r.payload_range()]).is_err()
        });
        assert!(
            any_invalid,
            "seed {s}: CorruptUtf8 produced output but no LEN payload became invalid UTF-8"
        );
    }
    assert_eq!(applied, 64);
}

#[test]
fn proto_break_zigzag_flips_low_bit_of_a_varint_payload() {
    // BreakZigzag XORs the low bit of a varint payload, so on every
    // applied call the parity of at least one varint record's decoded
    // value must flip.
    let (mut m, bytes) = simple_mutator();
    let strategy = ProtobufStrategy::Protocol(ProtocolStrategy::BreakZigzag);
    let orig = parse_records(&bytes).unwrap();
    let mut applied = 0usize;
    for s in 0..64 {
        let Some(mutated) = m.mutate_bytes(&bytes, &mut StdRand::with_seed(mix(s)), &strategy) else {
            panic!("seed {s}: BreakZigzag must succeed");
        };
        applied += 1;
        assert_ne!(
            mutated, bytes,
            "seed {s}: BreakZigzag returned input unchanged"
        );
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
            "seed {s}: BreakZigzag did not flip a varint's low bit"
        );
    }
    assert_eq!(applied, 64);
}

#[test]
fn proto_non_canonical_tag_emits_a_tag_varint_the_spec_forbids() {
    let (mut m, bytes) = simple_mutator();
    let strategy = ProtobufStrategy::Protocol(ProtocolStrategy::NonCanonicalTag);
    let mut applied = 0usize;
    let mut saw_too_many_bytes = false;
    let mut saw_overflow = false;
    for s in 0..64 {
        let Some(mutated) = m.mutate_bytes(&bytes, &mut StdRand::with_seed(mix(s)), &strategy) else {
            panic!("seed {s}: NonCanonicalTag must succeed");
        };
        applied += 1;
        assert_ne!(
            mutated, bytes,
            "seed {s}: NonCanonicalTag returned input unchanged"
        );

        // This is the *protocol* layer, so the emitted tag must be one no
        // conforming parser may accept. `Representation::PadTag` owns the
        // merely-non-minimal (still legal, <= 10 byte) form; the two arms
        // must not collapse back into the same operation.
        //
        // The arm rewrites a randomly chosen record's tag, so locate the
        // oversized varint rather than assuming it sits at offset 0. The
        // fixture's own varints are single-byte, so the longest run of
        // continuation bytes unambiguously identifies the injected tag.
        let mut run_start = 0usize;
        let mut best = (0usize, 0usize); // (len, start)
        let mut i = 0usize;
        while i < mutated.len() {
            if mutated[i] & 0x80 != 0 {
                if best.0 == 0 || i == run_start + best.0 {
                    // extending the current run
                } else {
                    run_start = i;
                }
                let mut j = i;
                while j < mutated.len() && mutated[j] & 0x80 != 0 {
                    j += 1;
                }
                if j - i > best.0 {
                    best = (j - i, i);
                }
                i = j;
            } else {
                i += 1;
            }
        }
        let (cont_len, tag_start) = best;
        let tag_len = cont_len + 1;
        assert!(
            tag_len >= MAX_VARINT_BYTES,
            "seed {s}: tag varint is {tag_len} bytes, which PadTag already covers"
        );
        if tag_len > MAX_VARINT_BYTES {
            saw_too_many_bytes = true;
        } else {
            // Exactly 10 bytes: the terminator must carry bits above bit 0,
            // i.e. the value needs more than 64 significant bits.
            assert!(
                mutated[tag_start + MAX_VARINT_BYTES - 1] & 0xfe != 0,
                "seed {s}: 10-byte tag must overflow 64 bits to be illegal"
            );
            saw_overflow = true;
        }

        // prost must refuse to decode the tag either way.
        assert!(
            read_tag(&mutated, tag_start).is_none(),
            "seed {s}: prost accepted a tag that violates the varint ceiling"
        );
    }
    assert_eq!(applied, 64);
    assert!(saw_too_many_bytes, "never exercised the >10-byte mode");
    assert!(saw_overflow, "never exercised the 65-bit-overflow mode");
}

// ===========================================================================
// SCHEMA-AWARE
// ===========================================================================

#[test]
fn schema_enum_out_of_range_sets_color_outside_declared_range() {
    let (mut m, bytes) = rich_mutator();
    let strategy = ProtobufStrategy::Semantic(SemanticStrategy::Schema(SchemaStrategy::EnumOutOfRange));
    let desc = m.message_descriptor().clone();
    let color_values: Vec<i32> = match desc.get_field_by_name("color").unwrap().kind() {
        prost_reflect::Kind::Enum(e) => e.values().map(|v| v.number()).collect(),
        _ => panic!("color not enum"),
    };
    let declared_max = *color_values.iter().max().unwrap();
    let mut applied = 0usize;
    for s in 0..128 {
        let Some(mutated) = m.mutate_bytes(&bytes, &mut StdRand::with_seed(mix(s)), &strategy) else {
            panic!("seed {s}: EnumOutOfRange must succeed");
        };
        applied += 1;
        assert_ne!(
            mutated, bytes,
            "seed {s}: EnumOutOfRange returned input unchanged"
        );
        let decoded = decode(&m, &mutated);
        let v = decoded
            .get_field_by_name("color")
            .unwrap()
            .as_enum_number()
            .unwrap();
        assert!(
            v < 0 || v > declared_max,
            "seed {s}: EnumOutOfRange must set color < 0 or > {} (got {v})",
            declared_max
        );
    }
    assert_eq!(applied, 128);
}

#[test]
fn schema_oneof_switch_always_switches_to_a_different_member() {
    // The original fixture sets `text_payload` (field 7) as the active
    // oneof member. The mutator's contract is that it never re-selects
    // the currently-active member, so every successful call must result
    // in exactly one member being active and that member must NOT be
    // `text_payload`.
    let (mut m, bytes) = rich_mutator();
    let strategy = ProtobufStrategy::Semantic(SemanticStrategy::Schema(SchemaStrategy::OneofSwitch));
    let desc = m.message_descriptor().clone();
    let mut applied = 0usize;
    let mut saw_numeric = false;
    let mut saw_flag = false;
    for s in 0..128 {
        let Some(mutated) = m.mutate_bytes(&bytes, &mut StdRand::with_seed(mix(s)), &strategy) else {
            panic!("seed {s}: OneofSwitch must succeed");
        };
        applied += 1;
        assert_ne!(
            mutated, bytes,
            "seed {s}: OneofSwitch returned input unchanged"
        );
        let decoded = decode(&m, &mutated);
        let active: Vec<&str> = ["text_payload", "numeric_payload", "flag_payload"]
            .into_iter()
            .filter(|fname| {
                let f = desc.get_field_by_name(fname).unwrap();
                decoded.has_field(&f)
            })
            .collect();
        assert_eq!(
            active.len(),
            1,
            "seed {s}: exactly one oneof member must be active, got {active:?}"
        );
        assert_ne!(
            active[0], "text_payload",
            "seed {s}: OneofSwitch must move away from the originally-active member"
        );
        match active[0] {
            "numeric_payload" => saw_numeric = true,
            "flag_payload" => saw_flag = true,
            other => panic!("seed {s}: unexpected oneof variant {other}"),
        }
    }
    assert_eq!(applied, 128);
    assert!(
        saw_numeric && saw_flag,
        "OneofSwitch should reach every alternative variant (numeric_payload={saw_numeric}, \
         flag_payload={saw_flag})"
    );
}

#[test]
fn schema_nested_message_mutate_changes_inner_sub_message_on_every_applied_call() {
    // Every call that produces an output must rewrite the wire-level
    // bytes of the `inner` LEN payload. We compare the raw payload
    // bytes pre- and post-mutation rather than the re-encoded decoded
    // value, because a bit flip inside an unknown field gets silently
    // re-canonicalised by `DynamicMessage::encode_to_vec` even though
    // the wire bytes really did change.
    let (mut m, bytes) = rich_mutator();
    let strategy = ProtobufStrategy::Semantic(SemanticStrategy::Schema(SchemaStrategy::NestedMessageMutate));
    let inner_field_num = m
        .message_descriptor()
        .get_field_by_name("inner")
        .unwrap()
        .number();
    let orig_records = parse_records(&bytes).unwrap();
    let orig_inner_rec = orig_records
        .iter()
        .find(|r| r.field_number == inner_field_num && r.wire_type == WireType::LengthDelimited)
        .expect("fixture must have an `inner` LEN record");
    let orig_inner_payload = bytes[orig_inner_rec.payload_range()].to_vec();

    let mut applied = 0usize;
    for s in 0..64 {
        let Some(mutated) = m.mutate_bytes(&bytes, &mut StdRand::with_seed(mix(s)), &strategy) else {
            panic!("seed {s}: NestedMessageMutate must succeed");
        };
        applied += 1;
        assert_ne!(
            mutated, bytes,
            "seed {s}: NestedMessageMutate returned input unchanged"
        );
        // Locate the inner record in the mutated buffer. The mutator may
        // have widened or shrunk its length prefix, so re-parse.
        let Some(new_records) = parse_records(&mutated) else {
            // Decode-desync means the LEN payload was clobbered enough
            // to break stream re-parse — still a valid wire-level mutation.
            continue;
        };
        let Some(new_inner_rec) = new_records.iter().find(|r| {
            r.field_number == inner_field_num && r.wire_type == WireType::LengthDelimited
        }) else {
            // Inner record missing entirely — clearly mutated.
            continue;
        };
        let new_inner_payload = &mutated[new_inner_rec.payload_range()];
        assert_ne!(
            new_inner_payload,
            orig_inner_payload.as_slice(),
            "seed {s}: NestedMessageMutate rewrote bytes but left the `inner` LEN payload \
             byte-for-byte unchanged"
        );
    }
    assert_eq!(applied, 64);
}

#[test]
fn schema_required_field_violation_actually_strips_the_required_field() {
    let (mut m, bytes) = proto2_required_mutator();
    let strategy = ProtobufStrategy::Semantic(SemanticStrategy::Schema(SchemaStrategy::RequiredFieldViolation));
    let mut applied = 0usize;
    for s in 0..32 {
        let Some(mutated) = m.mutate_bytes(&bytes, &mut StdRand::with_seed(mix(s)), &strategy) else {
            panic!("seed {s}: RequiredFieldViolation must succeed");
        };
        applied += 1;
        assert_ne!(
            mutated, bytes,
            "seed {s}: RequiredFieldViolation returned input unchanged"
        );
        let records = parse_records(&mutated).unwrap();
        assert!(
            records.iter().all(|r| r.field_number != 1),
            "seed {s}: RequiredFieldViolation must remove field 1"
        );
    }
    assert_eq!(applied, 32);
}

#[test]
fn schema_field_type_confusion_retargets_a_tag_to_a_different_schema_field() {
    let (mut m, bytes) = rich_mutator();
    let strategy = ProtobufStrategy::Semantic(SemanticStrategy::Schema(SchemaStrategy::FieldTypeConfusion));
    let orig = parse_records(&bytes).unwrap();
    let orig_nums: Vec<u32> = orig.iter().map(|r| r.field_number).collect();
    let mut applied = 0usize;
    for s in 0..64 {
        let Some(mutated) = m.mutate_bytes(&bytes, &mut StdRand::with_seed(mix(s)), &strategy) else {
            panic!("seed {s}: FieldTypeConfusion must succeed");
        };
        applied += 1;
        assert_ne!(
            mutated, bytes,
            "seed {s}: FieldTypeConfusion returned input unchanged"
        );
        let Some(new) = parse_records(&mutated) else {
            // Re-parse failed because the rewritten wire type/length
            // combination desynced the stream — still a valid wire-level
            // mutation.
            continue;
        };
        let new_nums: Vec<u32> = new.iter().map(|r| r.field_number).collect();
        let diffs: usize = orig_nums
            .iter()
            .zip(new_nums.iter())
            .filter(|(a, b)| a != b)
            .count();
        assert!(
            diffs >= 1,
            "seed {s}: FieldTypeConfusion must change at least one field number"
        );
    }
    assert_eq!(applied, 64);
}

// ===========================================================================
// Meta
// ===========================================================================

#[test]
fn every_strategy_is_addressable_by_from_id_round_trip() {
    for id in 0..ProtobufStrategy::COUNT {
        let s = ProtobufStrategy::from_id(id).expect("from_id in range");
        assert_eq!(s.to_id(), id);
    }
    assert!(ProtobufStrategy::from_id(ProtobufStrategy::COUNT).is_none());
}

#[test]
fn every_strategy_variant_appears_in_all_iterator_once() {
    let all: Vec<_> = ProtobufStrategy::all().collect();
    assert_eq!(all.len(), ProtobufStrategy::COUNT);
    let mut ids: Vec<usize> = all.iter().map(|s| s.to_id()).collect();
    ids.sort();
    ids.dedup();
    assert_eq!(ids.len(), ProtobufStrategy::COUNT);
}

#[test]
fn encode_tag_and_parse_records_interoperate_via_prost() {
    let mut buf = Vec::new();
    buf.extend_from_slice(&encode_tag(7, WireType::Varint));
    buf.extend_from_slice(&encode_varint(123));
    let recs = parse_records(&buf).unwrap();
    assert_eq!(recs.len(), 1);
    assert_eq!(recs[0].field_number, 7);
    assert_eq!(recs[0].wire_type, WireType::Varint);
    // Re-parse the tag directly via the prost-backed wrapper to make
    // sure round-tripping works end to end.
    let (fn_, wt, _) = read_tag(&buf, 0).unwrap();
    assert_eq!(fn_, 7);
    assert_eq!(wt, WireType::Varint);
}

#[test]
fn original_and_field_value_helpers_return_expected_values() {
    // Safety net — helpers must be consistent with prost-reflect's
    // direct API so the assertions above are meaningful.
    let (m, bytes) = simple_mutator();
    let desc = m.message_descriptor();
    assert_eq!(original_field_value(&bytes, desc, "id"), Value::I32(42));
    let decoded = decode(&m, &bytes);
    assert_eq!(
        field_value(&decoded, desc, "name"),
        Value::String("hello".to_string())
    );
}
