//! Schema-aware mutators that inspect the `MessageDescriptor`
//!
//! Unlike the semantic / representation / structural / protocol layers which
//! treat the message as a generic record stream, these mutators consult the
//! Protobuf schema at runtime (via `prost-reflect`'s `MessageDescriptor`) to
//! generate mutations that require type information.
//!
//! The schema is obtained at mutator construction time from the `.desc`
//! descriptor files produced by the `protobuf_types` crate (see
//! `protobuf_types::inventory::load_descriptor_pool`). Each strategy below
//! uses specific descriptor APIs:
//!
//! | Strategy                | Descriptor APIs used |
//! |-------------------------|----------------------|
//! | `EnumOutOfRange`        | `FieldDescriptor::kind() → Kind::Enum(EnumDescriptor)`, `EnumDescriptor::values()` |
//! | `OneofSwitch`           | `FieldDescriptor::containing_oneof()`, `OneofDescriptor::fields()` |
//! | `NestedMessageMutate`   | `FieldDescriptor::kind() → Kind::Message(MessageDescriptor)` |
//! | `RequiredFieldViolation`| `FieldDescriptor::cardinality() == Cardinality::Required` |
//! | `FieldTypeConfusion`    | `MessageDescriptor::fields()` + `FieldDescriptor::number()` / `kind()` |
//! | `NestedSemanticMutate`  | nested `MessageDescriptor` + `DynamicMessage::set_field` |
//! | `InjectUnknownField`    | `MessageDescriptor::fields()` → unused field numbers |

use libafl_bolts::rands::Rand;
use prost::Message;
use prost_reflect::{
    Cardinality, DynamicMessage, FieldDescriptor, Kind, MessageDescriptor, ReflectMessage, Value,
};
use std::num::NonZeroUsize;

use super::wire::{
    encode_tag, parse_records, random_record, random_wire_type, read_varint, splice, WireType,
};
use super::mutations::{apply_random_value_mutation, mutate_field_value, set_boundary_value};
use super::canonical::canonicalize_map_order;
use super::{structural, ProtobufMutationError};

/// Pick a field whose kind is `Enum`, compute a value outside the declared
/// range and set it. This exercises:
///
/// - proto2 closed enums: the encoded value is invalid and should go into
///   the unknown-field set; parsers that accept it regardless have a bug.
/// - proto3 open enums: the value is technically legal and must round-trip
///   unchanged. Parsers that coerce invalid numbers to the first variant
///   (zero) disagree with spec behavior.
pub fn enum_out_of_range<R: Rand>(
    input: &[u8],
    descriptor: &MessageDescriptor,
    rand: &mut R,
) -> Result<Vec<u8>, ProtobufMutationError> {
    let mut msg = DynamicMessage::decode(descriptor.clone(), input)
        .map_err(|_| ProtobufMutationError::DecodeError)?;

    let enum_fields: Vec<FieldDescriptor> = descriptor
        .fields()
        .filter(|f| matches!(f.kind(), Kind::Enum(_)) && !f.is_list() && !f.is_map())
        .collect();
    if enum_fields.is_empty() {
        return Err(ProtobufMutationError::InvalidValue);
    }
    let idx = rand.below(NonZeroUsize::new(enum_fields.len()).unwrap());
    let field = &enum_fields[idx];
    let enum_desc = match field.kind() {
        Kind::Enum(e) => e,
        _ => unreachable!(),
    };
    let max = enum_desc.values().map(|v| v.number()).max().unwrap_or(0);
    // Pick a value beyond the declared maximum. Choose one of: max+1,
    // max+random small offset, a large positive, and a negative number.
    let choice = rand.next() % 4;
    let new_value = match choice {
        0 => max.saturating_add(1),
        1 => max.saturating_add(1 + (rand.next() as i32 & 0xff)),
        2 => i32::MAX - (rand.next() as i32 & 0xff),
        _ => -(1 + (rand.next() as i32 & 0xff)),
    };
    msg.set_field(field, Value::EnumNumber(new_value));
    Ok(canonicalize_map_order(msg.encode_to_vec(), descriptor))
}

/// Pick a field that is a member of a `oneof` group, clear it, and set a
/// different member of the same group. The encoded message now has a
/// different "active" variant for that oneof. Exercises oneof tracking,
/// which is notoriously buggy in hand-written parsers.
pub fn oneof_switch<R: Rand>(
    input: &[u8],
    descriptor: &MessageDescriptor,
    rand: &mut R,
) -> Result<Vec<u8>, ProtobufMutationError> {
    let mut msg = DynamicMessage::decode(descriptor.clone(), input)
        .map_err(|_| ProtobufMutationError::DecodeError)?;

    // Gather oneof groups that currently have an active field and at least one
    // different member we can switch to.
    let candidates: Vec<(Vec<FieldDescriptor>, usize)> = descriptor
        .oneofs()
        .filter_map(|oneof| {
            let fields: Vec<FieldDescriptor> = oneof.fields().collect();
            if fields.len() < 2 {
                return None;
            }
            let active_idx = fields.iter().position(|f| msg.has_field(f))?;
            Some((fields, active_idx))
        })
        .collect();
    if candidates.is_empty() {
        return Err(ProtobufMutationError::InvalidValue);
    }

    let oidx = rand.below(NonZeroUsize::new(candidates.len()).unwrap());
    let (fields, active_idx) = &candidates[oidx];

    // Choose a target that is guaranteed to differ from the currently-active
    // member so this mutation always performs an actual oneof switch.
    let choices: Vec<usize> = (0..fields.len())
        .filter(|idx| *idx != *active_idx)
        .collect();
    if choices.is_empty() {
        return Err(ProtobufMutationError::InvalidValue);
    }
    let cidx = rand.below(NonZeroUsize::new(choices.len()).unwrap());
    let target = &fields[choices[cidx]];

    for f in fields {
        msg.clear_field(f);
    }
    // Make the chosen member present...
    msg.set_field(target, default_value_for_kind(target));
    // ...then randomise what it holds. Always writing the zero value made
    // this arm emit exactly one output per (message, oneof) pair, so the
    // bandit kept re-selecting an arm that could not produce anything new.
    // The zero value stays in the mix because "switched, and the new
    // member is default" is itself worth testing under proto3's explicit
    // presence rules for oneof members. `set_boundary_value` and
    // `mutate_field_value` both skip message-typed fields, which leaves
    // the empty sub-message the switch already installed.
    match rand.next() % 3 {
        0 => {}
        1 => set_boundary_value(&mut msg, target, rand),
        _ => mutate_field_value(&mut msg, target, rand),
    }
    Ok(canonicalize_map_order(msg.encode_to_vec(), descriptor))
}

/// Pick a `Kind::Message(_)` field and apply a structural mutation inside its
/// encoded sub-message. Works even without recursive schema traversal since
/// the sub-message is just a LEN payload. Uses `recurse_into_len` from the
/// structural layer so the behaviour stays consistent.
pub fn nested_message_mutate<R: Rand>(
    input: &[u8],
    descriptor: &MessageDescriptor,
    rand: &mut R,
) -> Result<Vec<u8>, ProtobufMutationError> {
    // Find a field whose kind is Message (and not a map entry).
    let msg_fields: Vec<FieldDescriptor> = descriptor
        .fields()
        .filter(|f| matches!(f.kind(), Kind::Message(_)) && !f.is_map())
        .collect();
    if msg_fields.is_empty() {
        return Err(ProtobufMutationError::InvalidValue);
    }
    // Parse records in the outer message, pick one whose field number
    // matches one of the schema's message-typed fields.
    let records = parse_records(input).ok_or(ProtobufMutationError::DecodeError)?;
    let target_numbers: std::collections::HashSet<u32> =
        msg_fields.iter().map(|f| f.number()).collect();
    let candidates: Vec<usize> = records
        .iter()
        .enumerate()
        .filter(|(_, r)| {
            r.wire_type == WireType::LengthDelimited && target_numbers.contains(&r.field_number)
        })
        .map(|(i, _)| i)
        .collect();
    if candidates.is_empty() {
        return Err(ProtobufMutationError::InvalidValue);
    }
    let pick = candidates[rand.below(NonZeroUsize::new(candidates.len()).unwrap())];
    let rec = &records[pick];
    let inner = &input[rec.payload_range()];

    // Delegate to a structural mutation on the inner payload.
    let mutated = structural::flip_payload_bits(inner, rand)
        .or_else(|_| structural::insert_garbage(inner, rand))?;

    let lp_start = rec.length_prefix_start.unwrap();
    let new_len_varint = super::wire::encode_varint(mutated.len() as u64);
    let mut out = Vec::with_capacity(input.len() + mutated.len());
    out.extend_from_slice(&input[..lp_start]);
    out.extend_from_slice(&new_len_varint);
    out.extend_from_slice(&mutated);
    out.extend_from_slice(&input[rec.end..]);
    Ok(out)
}

/// Clear a proto2 `required` field, producing a schema-valid-looking wire
/// form that must be rejected by any conforming proto2 parser. Returns
/// `InvalidValue` if no required field exists (proto3 messages or proto2
/// messages whose required fields are already absent).
pub fn required_field_violation<R: Rand>(
    input: &[u8],
    descriptor: &MessageDescriptor,
    rand: &mut R,
) -> Result<Vec<u8>, ProtobufMutationError> {
    let required_fields: Vec<FieldDescriptor> = descriptor
        .fields()
        .filter(|f| matches!(f.cardinality(), Cardinality::Required))
        .collect();
    if required_fields.is_empty() {
        return Err(ProtobufMutationError::InvalidValue);
    }
    let idx = rand.below(NonZeroUsize::new(required_fields.len()).unwrap());
    let target = &required_fields[idx];

    // Find the first record in the wire stream whose field number matches
    // this required field, and strip it out. If the field is already
    // absent, there is nothing to clear -> InvalidValue so the bandit can
    // avoid this arm for this corpus entry.
    let records = parse_records(input).ok_or(ProtobufMutationError::DecodeError)?;
    let hit = records.iter().find(|r| r.field_number == target.number());
    let Some(rec) = hit else {
        return Err(ProtobufMutationError::InvalidValue);
    };
    Ok(splice(input, rec.start..rec.end, &[]))
}

/// Pick a record whose field number/wire-type match schema field A, and
/// rewrite its tag to target schema field B (a different field number) so
/// the payload is interpreted as belonging to a different field. If B's
/// expected wire type differs from A's, also update the tag's wire type so
/// the record stays parseable. This produces a schema-valid but
/// semantically-disagreeing message.
pub fn field_type_confusion<R: Rand>(
    input: &[u8],
    descriptor: &MessageDescriptor,
    rand: &mut R,
) -> Result<Vec<u8>, ProtobufMutationError> {
    let schema_fields: Vec<FieldDescriptor> = descriptor.fields().collect();
    if schema_fields.len() < 2 {
        return Err(ProtobufMutationError::InvalidValue);
    }
    let records = parse_records(input).ok_or(ProtobufMutationError::DecodeError)?;
    if records.is_empty() {
        return Err(ProtobufMutationError::InvalidValue);
    }
    let ridx = rand.below(NonZeroUsize::new(records.len()).unwrap());
    let rec = &records[ridx];
    let (_tag, _tag_len) =
        read_varint(input, rec.start).ok_or(ProtobufMutationError::DecodeError)?;

    // Pick a different schema field.
    let target = {
        let mut tries = 0;
        loop {
            let fi = rand.below(NonZeroUsize::new(schema_fields.len()).unwrap());
            let candidate = &schema_fields[fi];
            if candidate.number() != rec.field_number {
                break candidate.clone();
            }
            tries += 1;
            if tries > 10 {
                return Err(ProtobufMutationError::InvalidValue);
            }
        }
    };

    // Use the ORIGINAL record's wire type so the payload length still
    // parses correctly. This intentionally causes a type-vs-field mismatch.
    let new_tag = encode_tag(target.number(), rec.wire_type);
    Ok(splice(input, rec.tag_range(), &new_tag))
}

/// Pick a non-message default value suitable for a given field. Kept simple
/// on purpose — its only job is to make the chosen oneof member present.
fn default_value_for_kind(field: &FieldDescriptor) -> Value {
    match field.kind() {
        Kind::Double => Value::F64(0.0),
        Kind::Float => Value::F32(0.0),
        Kind::Int32 | Kind::Sint32 | Kind::Sfixed32 => Value::I32(0),
        Kind::Int64 | Kind::Sint64 | Kind::Sfixed64 => Value::I64(0),
        Kind::Uint32 | Kind::Fixed32 => Value::U32(0),
        Kind::Uint64 | Kind::Fixed64 => Value::U64(0),
        Kind::Bool => Value::Bool(false),
        Kind::String => Value::String(String::new()),
        Kind::Bytes => Value::Bytes(Vec::new().into()),
        Kind::Enum(e) => {
            let num = e.values().next().map(|v| v.number()).unwrap_or(0);
            Value::EnumNumber(num)
        }
        Kind::Message(m) => Value::Message(DynamicMessage::new(m)),
    }
}

/// Descend into a nested message field and apply a typed value-level mutation
/// there, using the nested `MessageDescriptor`.
///
/// Port of the ASN.1 `CompositeSemanticStrategy::FieldRecursion`. Unlike
/// `nested_message_mutate`, which corrupts the nested payload's bytes, this
/// keeps the sub-message schema-valid and changes a value inside it.
pub fn nested_semantic_mutate<R: Rand>(
    input: &[u8],
    descriptor: &MessageDescriptor,
    rand: &mut R,
) -> Result<Vec<u8>, ProtobufMutationError> {
    let msg_fields: Vec<FieldDescriptor> = descriptor
        .fields()
        .filter(|f| !f.is_map() && !f.is_list() && matches!(f.kind(), Kind::Message(_)))
        .collect();
    if msg_fields.is_empty() {
        return Err(ProtobufMutationError::InvalidValue);
    }

    let mut msg = DynamicMessage::decode(descriptor.clone(), input)
        .map_err(|_| ProtobufMutationError::DecodeError)?;

    let field = &msg_fields[rand.below(NonZeroUsize::new(msg_fields.len()).unwrap())];
    let mut inner = msg
        .get_field(field)
        .as_message()
        .cloned()
        .ok_or(ProtobufMutationError::InvalidValue)?;

    let depth = rand.next() as usize % 3;
    if !descend_and_mutate(&mut inner, rand, depth) {
        return Err(ProtobufMutationError::InvalidValue);
    }
    msg.set_field(field, Value::Message(inner));

    let encoded = canonicalize_map_order(msg.encode_to_vec(), descriptor);
    if encoded == input {
        return Err(ProtobufMutationError::InvalidValue);
    }
    Ok(encoded)
}

fn descend_and_mutate<R: Rand>(msg: &mut DynamicMessage, rand: &mut R, depth: usize) -> bool {
    let desc = msg.descriptor();
    let message_fields: Vec<FieldDescriptor> = desc
        .fields()
        .filter(|f| !f.is_map() && !f.is_list() && matches!(f.kind(), Kind::Message(_)))
        .collect();
    let value_fields: Vec<FieldDescriptor> = desc
        .fields()
        .filter(|f| !f.is_map() && !f.is_list() && !matches!(f.kind(), Kind::Message(_)))
        .collect();

    let descend =
        depth > 0 && !message_fields.is_empty() && (value_fields.is_empty() || rand.next() & 1 == 0);
    if descend {
        let field = &message_fields[rand.below(NonZeroUsize::new(message_fields.len()).unwrap())];
        if let Some(mut inner) = msg.get_field(field).as_message().cloned() {
            if descend_and_mutate(&mut inner, rand, depth - 1) {
                msg.set_field(field, Value::Message(inner));
                return true;
            }
        }
    }

    if value_fields.is_empty() {
        return false;
    }
    let field = &value_fields[rand.below(NonZeroUsize::new(value_fields.len()).unwrap())];
    apply_random_value_mutation(msg, field, rand);
    true
}

/// Append a well-formed record whose field number is absent from the schema,
/// leaving every existing record intact.
///
/// Port of the ASN.1 `CompositeSemanticStrategy::MoreThanOneType`. Unlike
/// `structural::mutate_field_number`, which rewrites (and so destroys) an
/// existing record, this tests unknown-field preservation across the
/// decode/re-encode round trip the harness compares.
pub fn inject_unknown_field<R: Rand>(
    input: &[u8],
    descriptor: &MessageDescriptor,
    rand: &mut R,
) -> Result<Vec<u8>, ProtobufMutationError> {
    const MAX_LEGAL: u32 = (1 << 29) - 1;
    const RESERVED: std::ops::RangeInclusive<u32> = 19_000..=19_999;

    let used: std::collections::HashSet<u32> = descriptor.fields().map(|f| f.number()).collect();
    let mut field_number = None;
    for _ in 0..16 {
        let candidate = 1 + (rand.next() as u32 % MAX_LEGAL);
        if !used.contains(&candidate) && !RESERVED.contains(&candidate) {
            field_number = Some(candidate);
            break;
        }
    }
    let Some(field_number) = field_number else {
        return Err(ProtobufMutationError::InvalidValue);
    };

    let wire_type = random_wire_type(rand);
    let record = random_record(field_number, wire_type, rand);

    let records = parse_records(input).ok_or(ProtobufMutationError::DecodeError)?;
    let insert_at = if records.is_empty() || rand.next() & 1 == 0 {
        input.len()
    } else {
        records[rand.below(NonZeroUsize::new(records.len()).unwrap())].start
    };
    Ok(splice(input, insert_at..insert_at, &record))
}
