//! Canonical map-entry ordering for re-encoded messages.
//!
//! `DynamicMessage` stores `map<K, V>` fields in a `HashMap`, so
//! `encode_to_vec` emits their entries in an arbitrary order that changes
//! between runs — two encodings of the *same* logical message routinely
//! differ byte-wise. That has two costs for a fuzzer:
//!
//! * **Reproducibility.** The same `(input, strategy, seed)` triple would
//!   otherwise produce different bytes on different runs, so replaying a
//!   seed does not reproduce the execution it came from.
//! * **Signal.** Every semantic mutation would ship a random map
//!   permutation on top of whatever it actually changed, which is noise in
//!   crash triage and in the differential comparison.
//!
//! Map ordering *is* a legitimate thing to disagree about, but it should be
//! probed deliberately — that is what the `MapWire` arms and
//! `RepresentationStrategy::ReorderRecords` are for — not leak out of every
//! unrelated mutation.
//!
//! This module re-emits map-entry records in ascending byte order at each
//! position they already occupy, leaving every other record exactly where
//! it was. Entries nested inside a map's *value* are not descended into;
//! that would require interpreting the map-entry sub-message, and a map
//! whose value is itself a map-bearing message is rare enough not to be
//! worth the extra traversal.

use prost_reflect::{Kind, MessageDescriptor};
use std::collections::HashMap;

use super::wire::{encode_varint, parse_records, WireType};

/// Re-emit `bytes` with every map field's entries in a deterministic order.
///
/// Returns `bytes` unchanged when it does not parse as a record stream or
/// the schema declares no map fields.
pub fn canonicalize_map_order(bytes: Vec<u8>, desc: &MessageDescriptor) -> Vec<u8> {
    if !has_map_anywhere(desc, 0) {
        return bytes;
    }
    match rewrite(&bytes, desc, 0) {
        Some(out) => out,
        None => bytes,
    }
}

/// Depth cap for the recursive schema walk, so a self-referential message
/// (`message Node { Node next = 1; }`) cannot loop forever.
const MAX_DEPTH: usize = 8;

fn has_map_anywhere(desc: &MessageDescriptor, depth: usize) -> bool {
    if depth > MAX_DEPTH {
        return false;
    }
    desc.fields().any(|f| {
        f.is_map()
            || match f.kind() {
                Kind::Message(m) => has_map_anywhere(&m, depth + 1),
                _ => false,
            }
    })
}

fn rewrite(bytes: &[u8], desc: &MessageDescriptor, depth: usize) -> Option<Vec<u8>> {
    if depth > MAX_DEPTH {
        return None;
    }
    let records = parse_records(bytes)?;

    // Sorted byte images for each map field, consumed in order as the
    // corresponding positions come up below.
    let mut sorted: HashMap<u32, Vec<Vec<u8>>> = HashMap::new();
    for rec in &records {
        let Some(field) = desc.get_field(rec.field_number) else {
            continue;
        };
        if field.is_map() {
            sorted
                .entry(rec.field_number)
                .or_default()
                .push(bytes[rec.span()].to_vec());
        }
    }
    for images in sorted.values_mut() {
        images.sort_unstable();
    }
    let mut next: HashMap<u32, usize> = HashMap::new();

    let mut out = Vec::with_capacity(bytes.len());
    for rec in &records {
        let field = desc.get_field(rec.field_number);

        // Map entry: emit the next image in sorted order.
        if field.as_ref().is_some_and(|f| f.is_map()) {
            let idx = next.entry(rec.field_number).or_insert(0);
            let images = &sorted[&rec.field_number];
            out.extend_from_slice(&images[*idx]);
            *idx += 1;
            continue;
        }

        // Nested message: recurse so its own maps are ordered too. Only
        // LEN records can hold a sub-message.
        if let Some(f) = field {
            if rec.wire_type == WireType::LengthDelimited {
                if let Kind::Message(sub) = f.kind() {
                    if has_map_anywhere(&sub, depth + 1) {
                        if let Some(inner) = rewrite(&bytes[rec.payload_range()], &sub, depth + 1) {
                            out.extend_from_slice(&bytes[rec.tag_range()]);
                            out.extend_from_slice(&encode_varint(inner.len() as u64));
                            out.extend_from_slice(&inner);
                            continue;
                        }
                    }
                }
            }
        }

        out.extend_from_slice(&bytes[rec.span()]);
    }
    Some(out)
}

/// Whether two encodings represent the same message up to map-entry order.
pub fn eq_modulo_map_order(a: &[u8], b: &[u8], desc: &MessageDescriptor) -> bool {
    canonicalize_map_order(a.to_vec(), desc) == canonicalize_map_order(b.to_vec(), desc)
}
