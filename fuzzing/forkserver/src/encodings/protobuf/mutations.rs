//! Type-specific mutation functions for Protobuf fields
//!
//! This module contains mutation strategies for all Protobuf field types:
//!
//! - **Scalar types**: int32, int64, uint32, uint64, sint32, sint64, fixed32, fixed64, sfixed32,
//!   sfixed64, float, double, bool, string, bytes
//! - **Complex types**: message (nested), enum
//! - **Collection types**: repeated fields, map fields
//!
//! # Mutation Strategies
//!
//! Each mutation function implements a specific strategy:
//!
//! | Function | Strategy | Example |
//! |----------|----------|---------|
//! | `set_zero_value` | Set to type's zero value | 0, "", false, [] |
//! | `set_boundary_value` | Set to min/max for type | INT32_MIN, INT32_MAX |
//! | `mutate_field_value` | Set to random value | Random int, random string |
//! | `mutate_repeated_field` | Add/remove/mutate list elements | [1,2,3] → [1,99,3] |
//! | `mutate_map_field` | Add/remove/mutate map entries | {a:1, b:2} → {a:1, b:99, c:3} |
//!
//! # Usage
//!
//! These functions are called by `ProtobufMutator::mutate_field()` based on field type:
//!
//! ```ignore
//! if field.is_list() {
//!     mutate_repeated_field(msg, field, rand);
//! } else if field.is_map() {
//!     mutate_map_field(msg, field, rand);
//! } else {
//!     // Scalar/enum/message field
//!     match strategy {
//!         0 => msg.clear_field(field),
//!         1 => set_zero_value(msg, field),
//!         2 => set_boundary_value(msg, field, rand),
//!         3 => mutate_field_value(msg, field, rand),
//!         _ => unreachable!(),
//!     }
//! }
//! ```

use libafl_bolts::rands::Rand;
use prost_reflect::{DynamicMessage, FieldDescriptor, Kind, MapKey, Value};
use std::num::NonZeroUsize;

/// Set a field to its zero/default value
///
/// For proto3, zero values are the implicit default (0, "", false, etc.).
/// This mutation tests how implementations handle default values.
///
/// # Zero Values by Type
///
/// - Numeric: 0
/// - String: ""
/// - Bytes: []
/// - Bool: false
/// - Enum: first value (usually 0)
/// - Message: skipped (no zero value for nested messages)
pub fn set_zero_value(msg: &mut DynamicMessage, field: &FieldDescriptor) {
    let zero_value = match field.kind() {
        Kind::Double => Value::F64(0.0),
        Kind::Float => Value::F32(0.0),
        Kind::Int32 | Kind::Sint32 | Kind::Sfixed32 => Value::I32(0),
        Kind::Int64 | Kind::Sint64 | Kind::Sfixed64 => Value::I64(0),
        Kind::Uint32 | Kind::Fixed32 => Value::U32(0),
        Kind::Uint64 | Kind::Fixed64 => Value::U64(0),
        Kind::Bool => Value::Bool(false),
        Kind::String => Value::String(String::new()),
        Kind::Bytes => Value::Bytes(Vec::new().into()),
        Kind::Message(_) => return, // Can't set message to zero, skip
        Kind::Enum(enum_desc) => {
            // Set to first enum value (typically 0)
            if let Some(first_value) = enum_desc.values().next() {
                Value::EnumNumber(first_value.number())
            } else {
                return;
            }
        }
    };

    msg.set_field(field, zero_value);
}

/// Set a field to a boundary value (min/max)
pub fn set_boundary_value<R: Rand>(
    msg: &mut DynamicMessage,
    field: &FieldDescriptor,
    rand: &mut R,
) {
    let boundary_value = match field.kind() {
        Kind::Double => {
            let values = [f64::MIN, f64::MAX, 0.0, -1.0, 1.0];
            let idx = rand.below(NonZeroUsize::new(values.len()).unwrap());
            Value::F64(values[idx])
        }
        Kind::Float => {
            let values = [f32::MIN, f32::MAX, 0.0, -1.0, 1.0];
            let idx = rand.below(NonZeroUsize::new(values.len()).unwrap());
            Value::F32(values[idx])
        }
        Kind::Int32 | Kind::Sint32 | Kind::Sfixed32 => {
            let values = [i32::MIN, i32::MAX, 0, -1, 1, 127, 128, -128];
            let idx = rand.below(NonZeroUsize::new(values.len()).unwrap());
            Value::I32(values[idx])
        }
        Kind::Int64 | Kind::Sint64 | Kind::Sfixed64 => {
            let values = [i64::MIN, i64::MAX, 0, -1, 1, 127, 128, -128];
            let idx = rand.below(NonZeroUsize::new(values.len()).unwrap());
            Value::I64(values[idx])
        }
        Kind::Uint32 | Kind::Fixed32 => {
            let values = [0u32, 1, 127, 128, 255, 256, u32::MAX];
            let idx = rand.below(NonZeroUsize::new(values.len()).unwrap());
            Value::U32(values[idx])
        }
        Kind::Uint64 | Kind::Fixed64 => {
            let values = [0u64, 1, 127, 128, 255, 256, u64::MAX];
            let idx = rand.below(NonZeroUsize::new(values.len()).unwrap());
            Value::U64(values[idx])
        }
        Kind::Bool => {
            let val = rand.below(NonZeroUsize::new(2).unwrap()) == 0;
            Value::Bool(val)
        }
        Kind::String => {
            // Boundary string lengths: empty, 1 char, long string
            let lengths = [0, 1, 1000];
            let idx = rand.below(NonZeroUsize::new(lengths.len()).unwrap());
            let len = lengths[idx];
            Value::String("A".repeat(len))
        }
        Kind::Bytes => {
            // Boundary byte lengths
            let lengths = [0, 1, 255, 1000];
            let idx = rand.below(NonZeroUsize::new(lengths.len()).unwrap());
            let len = lengths[idx];
            Value::Bytes(vec![0x41; len].into())
        }
        Kind::Message(_) => return, // Skip messages
        Kind::Enum(enum_desc) => {
            // Pick first, last, or random valid enum value
            let values: Vec<_> = enum_desc.values().collect();
            if values.is_empty() {
                return;
            }
            let idx = rand.below(NonZeroUsize::new(values.len()).unwrap());
            Value::EnumNumber(values[idx].number())
        }
    };

    msg.set_field(field, boundary_value);
}

/// Flip a single random bit of a scalar field's current value.
///
/// Only applies to numeric, bool, and enum kinds. For strings/bytes we flip
/// a single byte (1-bit change) inside the existing content to preserve
/// length. Skips empty strings/bytes and nested messages.
pub fn bit_flip_field<R: Rand>(msg: &mut DynamicMessage, field: &FieldDescriptor, rand: &mut R) {
    let val = msg.get_field(field);
    let new_val = match field.kind() {
        Kind::Int32 | Kind::Sint32 | Kind::Sfixed32 => {
            let v = val.as_i32().unwrap_or(0);
            let bit = (rand.next() as u32) % 32;
            Value::I32(v ^ (1i32 << bit))
        }
        Kind::Int64 | Kind::Sint64 | Kind::Sfixed64 => {
            let v = val.as_i64().unwrap_or(0);
            let bit = (rand.next() as u32) % 64;
            Value::I64(v ^ (1i64 << bit))
        }
        Kind::Uint32 | Kind::Fixed32 => {
            let v = val.as_u32().unwrap_or(0);
            let bit = (rand.next() as u32) % 32;
            Value::U32(v ^ (1u32 << bit))
        }
        Kind::Uint64 | Kind::Fixed64 => {
            let v = val.as_u64().unwrap_or(0);
            let bit = (rand.next() as u32) % 64;
            Value::U64(v ^ (1u64 << bit))
        }
        Kind::Float => {
            let v = val.as_f32().unwrap_or(0.0).to_bits();
            let bit = (rand.next() as u32) % 32;
            Value::F32(f32::from_bits(v ^ (1u32 << bit)))
        }
        Kind::Double => {
            let v = val.as_f64().unwrap_or(0.0).to_bits();
            let bit = (rand.next() as u32) % 64;
            Value::F64(f64::from_bits(v ^ (1u64 << bit)))
        }
        Kind::Bool => Value::Bool(!val.as_bool().unwrap_or(false)),
        Kind::Enum(_) => {
            let v = val.as_enum_number().unwrap_or(0);
            let bit = (rand.next() as u32) % 32;
            Value::EnumNumber(v ^ (1i32 << bit))
        }
        Kind::String => {
            let s = val.as_str().unwrap_or("");
            if s.is_empty() {
                return;
            }
            let bytes = s.as_bytes();
            let idx = (rand.next() as usize) % bytes.len();
            let mut out = bytes.to_vec();
            let bit = (rand.next() as u8) & 0x7;
            out[idx] ^= 1 << bit;
            match String::from_utf8(out) {
                Ok(s) => Value::String(s),
                Err(_) => return,
            }
        }
        Kind::Bytes => {
            let b = val.as_bytes().cloned().unwrap_or_default();
            if b.is_empty() {
                return;
            }
            let idx = (rand.next() as usize) % b.len();
            let bit = (rand.next() as u8) & 0x7;
            let mut out = b.to_vec();
            out[idx] ^= 1 << bit;
            Value::Bytes(out.into())
        }
        Kind::Message(_) => return,
    };
    msg.set_field(field, new_val);
}

/// Add a delta (+1 or -1) to a numeric scalar field.
///
/// For strings, appends or trims one character. For bytes, appends or trims
/// one byte. Wraps on overflow. Skips bool / nested messages / enums (enums
/// have their own schema-aware mutator).
pub fn delta_field<R: Rand>(
    msg: &mut DynamicMessage,
    field: &FieldDescriptor,
    rand: &mut R,
    positive: bool,
) {
    let val = msg.get_field(field);
    let new_val = match field.kind() {
        Kind::Int32 | Kind::Sint32 | Kind::Sfixed32 => {
            let v = val.as_i32().unwrap_or(0);
            Value::I32(if positive {
                v.wrapping_add(1)
            } else {
                v.wrapping_sub(1)
            })
        }
        Kind::Int64 | Kind::Sint64 | Kind::Sfixed64 => {
            let v = val.as_i64().unwrap_or(0);
            Value::I64(if positive {
                v.wrapping_add(1)
            } else {
                v.wrapping_sub(1)
            })
        }
        Kind::Uint32 | Kind::Fixed32 => {
            let v = val.as_u32().unwrap_or(0);
            Value::U32(if positive {
                v.wrapping_add(1)
            } else {
                v.wrapping_sub(1)
            })
        }
        Kind::Uint64 | Kind::Fixed64 => {
            let v = val.as_u64().unwrap_or(0);
            Value::U64(if positive {
                v.wrapping_add(1)
            } else {
                v.wrapping_sub(1)
            })
        }
        Kind::Float => {
            let v = val.as_f32().unwrap_or(0.0);
            Value::F32(if positive { v + 1.0 } else { v - 1.0 })
        }
        Kind::Double => {
            let v = val.as_f64().unwrap_or(0.0);
            Value::F64(if positive { v + 1.0 } else { v - 1.0 })
        }
        Kind::Enum(_) => {
            let v = val.as_enum_number().unwrap_or(0);
            Value::EnumNumber(if positive {
                v.wrapping_add(1)
            } else {
                v.wrapping_sub(1)
            })
        }
        Kind::String => {
            let s = val.as_str().unwrap_or("").to_string();
            if positive {
                // Append a random printable ASCII char so the string
                // stays UTF-8. Range 0x20..=0x7e covers space..~.
                let c = 0x20u8 + (rand.next() as u8 % 0x5f);
                Value::String(format!("{}{}", s, c as char))
            } else if s.is_empty() {
                return;
            } else {
                let mut s2 = s;
                s2.pop();
                Value::String(s2)
            }
        }
        Kind::Bytes => {
            let b = val.as_bytes().cloned().unwrap_or_default().to_vec();
            if positive {
                let mut b2 = b;
                b2.push(rand.next() as u8);
                Value::Bytes(b2.into())
            } else if b.is_empty() {
                return;
            } else {
                let mut b2 = b;
                b2.pop();
                Value::Bytes(b2.into())
            }
        }
        _ => return,
    };
    msg.set_field(field, new_val);
}

/// Reflection-path approximation of an out-of-range value, used when
/// recursing into nested messages.
///
/// A `DynamicMessage` cannot hold a value outside its field's declared
/// width — `Value::I32` is an `i32` — so the genuine "wider than the
/// declared type" mutation is delivered at the wire level by
/// [`super::narrow::out_of_range`], which is what
/// `ScalarStrategy::OutOfRange` dispatches to. What this function can do
/// is write values *at* the edges of the declared width, where truncation,
/// sign-extension and wrap-around bugs surface. Writing a uniformly random
/// value here would make the arm indistinguishable from
/// `ScalarStrategy::Random`.
pub fn out_of_range_field<R: Rand>(
    msg: &mut DynamicMessage,
    field: &FieldDescriptor,
    rand: &mut R,
) {
    /// Values within one small step of a signed 32-bit boundary.
    fn edge_i32<R: Rand>(rand: &mut R) -> i32 {
        let step = (rand.next() % 4) as i32;
        match rand.next() % 4 {
            0 => i32::MAX - step,
            1 => i32::MIN + step,
            2 => (i16::MAX as i32) + step,
            _ => (i16::MIN as i32) - step,
        }
    }

    match field.kind() {
        Kind::Int32 | Kind::Sint32 | Kind::Sfixed32 => {
            msg.set_field(field, Value::I32(edge_i32(rand)));
        }
        Kind::Uint32 | Kind::Fixed32 => {
            let step = (rand.next() % 4) as u32;
            let v = match rand.next() % 3 {
                0 => u32::MAX - step,
                1 => (u16::MAX as u32) + step,
                _ => (i32::MAX as u32) + step,
            };
            msg.set_field(field, Value::U32(v));
        }
        Kind::Bool => {
            // Only 0 and 1 are representable through reflection; the
            // out-of-range varint encoding is a wire-level mutation.
            let cur = msg.get_field(field).as_bool().unwrap_or(false);
            msg.set_field(field, Value::Bool(!cur));
        }
        Kind::Enum(_) => {
            // Enum is i32 on the wire; land outside the declared range so
            // parsers that coerce unknown numbers to the zero variant
            // disagree with those that preserve them.
            msg.set_field(field, Value::EnumNumber(edge_i32(rand)));
        }
        Kind::Float => {
            // Floats are fixed 32 bits on the wire; stuff in an exact
            // Inf/NaN/subnormal pattern.
            let pats = [
                f32::INFINITY.to_bits(),
                f32::NEG_INFINITY.to_bits(),
                f32::NAN.to_bits(),
                f32::MIN_POSITIVE.to_bits(),
                0x7F7F_FFFFu32, // largest normal
            ];
            let idx = (rand.next() as usize) % pats.len();
            msg.set_field(field, Value::F32(f32::from_bits(pats[idx])));
        }
        Kind::Double => {
            let pats = [
                f64::INFINITY.to_bits(),
                f64::NEG_INFINITY.to_bits(),
                f64::NAN.to_bits(),
                f64::MIN_POSITIVE.to_bits(),
                0x7FEF_FFFF_FFFF_FFFFu64,
            ];
            let idx = (rand.next() as usize) % pats.len();
            msg.set_field(field, Value::F64(f64::from_bits(pats[idx])));
        }
        Kind::String
        | Kind::Bytes
        | Kind::Int64
        | Kind::Sint64
        | Kind::Sfixed64
        | Kind::Uint64
        | Kind::Fixed64
        | Kind::Message(_) => {
            // No narrower representation to overflow.
        }
    }
}

/// Negate a numeric scalar field (sign-flip on signed / floats, bitwise NOT
/// on unsigned, logical NOT on bool). Skips nested messages; enum gets
/// treated as i32.
pub fn negate_field(msg: &mut DynamicMessage, field: &FieldDescriptor) {
    let val = msg.get_field(field);
    let new_val = match field.kind() {
        Kind::Int32 | Kind::Sint32 | Kind::Sfixed32 => {
            let v = val.as_i32().unwrap_or(0);
            Value::I32(v.wrapping_neg())
        }
        Kind::Int64 | Kind::Sint64 | Kind::Sfixed64 => {
            let v = val.as_i64().unwrap_or(0);
            Value::I64(v.wrapping_neg())
        }
        Kind::Uint32 | Kind::Fixed32 => {
            let v = val.as_u32().unwrap_or(0);
            Value::U32(!v)
        }
        Kind::Uint64 | Kind::Fixed64 => {
            let v = val.as_u64().unwrap_or(0);
            Value::U64(!v)
        }
        Kind::Float => Value::F32(-val.as_f32().unwrap_or(0.0)),
        Kind::Double => Value::F64(-val.as_f64().unwrap_or(0.0)),
        Kind::Bool => Value::Bool(!val.as_bool().unwrap_or(false)),
        Kind::Enum(_) => {
            let v = val.as_enum_number().unwrap_or(0);
            Value::EnumNumber(v.wrapping_neg())
        }
        _ => return,
    };
    msg.set_field(field, new_val);
}

/// A scalar field's current value, tagged with its declared width.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Num {
    I32(i32),
    I64(i64),
    U32(u32),
    U64(u64),
    Enum(i32),
    F32(f32),
    F64(f64),
}

impl Num {
    fn as_i128(self) -> Option<i128> {
        match self {
            Self::I32(v) => Some(v as i128),
            Self::I64(v) => Some(v as i128),
            Self::U32(v) => Some(v as i128),
            Self::U64(v) => Some(v as i128),
            Self::Enum(v) => Some(v as i128),
            Self::F32(_) | Self::F64(_) => None,
        }
    }

    fn with_i128(self, v: i128) -> Self {
        match self {
            Self::I32(_) => Self::I32(v as i32),
            Self::I64(_) => Self::I64(v as i64),
            Self::U32(_) => Self::U32(v as u32),
            Self::U64(_) => Self::U64(v as u64),
            Self::Enum(_) => Self::Enum(v as i32),
            other => other,
        }
    }

    fn int_bounds(self) -> Option<(i128, i128)> {
        match self {
            Self::I32(_) | Self::Enum(_) => Some((i32::MIN as i128, i32::MAX as i128)),
            Self::I64(_) => Some((i64::MIN as i128, i64::MAX as i128)),
            Self::U32(_) => Some((0, u32::MAX as i128)),
            Self::U64(_) => Some((0, u64::MAX as i128)),
            Self::F32(_) | Self::F64(_) => None,
        }
    }

    fn to_le_bytes(self) -> Vec<u8> {
        match self {
            Self::I32(v) => v.to_le_bytes().to_vec(),
            Self::I64(v) => v.to_le_bytes().to_vec(),
            Self::U32(v) => v.to_le_bytes().to_vec(),
            Self::U64(v) => v.to_le_bytes().to_vec(),
            Self::Enum(v) => v.to_le_bytes().to_vec(),
            Self::F32(v) => v.to_le_bytes().to_vec(),
            Self::F64(v) => v.to_le_bytes().to_vec(),
        }
    }

    fn from_le_bytes(self, b: &[u8]) -> Self {
        match self {
            Self::I32(_) => Self::I32(i32::from_le_bytes(b[..4].try_into().unwrap())),
            Self::I64(_) => Self::I64(i64::from_le_bytes(b[..8].try_into().unwrap())),
            Self::U32(_) => Self::U32(u32::from_le_bytes(b[..4].try_into().unwrap())),
            Self::U64(_) => Self::U64(u64::from_le_bytes(b[..8].try_into().unwrap())),
            Self::Enum(_) => Self::Enum(i32::from_le_bytes(b[..4].try_into().unwrap())),
            Self::F32(_) => Self::F32(f32::from_le_bytes(b[..4].try_into().unwrap())),
            Self::F64(_) => Self::F64(f64::from_le_bytes(b[..8].try_into().unwrap())),
        }
    }

    fn into_value(self) -> Value {
        match self {
            Self::I32(v) => Value::I32(v),
            Self::I64(v) => Value::I64(v),
            Self::U32(v) => Value::U32(v),
            Self::U64(v) => Value::U64(v),
            Self::Enum(v) => Value::EnumNumber(v),
            Self::F32(v) => Value::F32(v),
            Self::F64(v) => Value::F64(v),
        }
    }
}

fn read_num(msg: &DynamicMessage, field: &FieldDescriptor) -> Option<Num> {
    let val = msg.get_field(field);
    Some(match field.kind() {
        Kind::Int32 | Kind::Sint32 | Kind::Sfixed32 => Num::I32(val.as_i32().unwrap_or(0)),
        Kind::Int64 | Kind::Sint64 | Kind::Sfixed64 => Num::I64(val.as_i64().unwrap_or(0)),
        Kind::Uint32 | Kind::Fixed32 => Num::U32(val.as_u32().unwrap_or(0)),
        Kind::Uint64 | Kind::Fixed64 => Num::U64(val.as_u64().unwrap_or(0)),
        Kind::Enum(_) => Num::Enum(val.as_enum_number().unwrap_or(0)),
        Kind::Float => Num::F32(val.as_f32().unwrap_or(0.0)),
        Kind::Double => Num::F64(val.as_f64().unwrap_or(0.0)),
        _ => return None,
    })
}

fn rand_magnitude<R: Rand>(rand: &mut R, max: u64) -> u64 {
    1 + (rand.next() % max.max(1))
}

fn rand_scale<R: Rand>(rand: &mut R) -> f64 {
    let mantissa = (rand.next() % 1000) as f64 + 1.0;
    let exp = (rand.next() % 31) as i32;
    mantissa * 10f64.powi(exp)
}

pub fn add_delta_field<R: Rand>(
    msg: &mut DynamicMessage,
    field: &FieldDescriptor,
    rand: &mut R,
    large: bool,
) {
    let Some(num) = read_num(msg, field) else {
        return;
    };
    let negative = rand.next() & 1 == 0;

    let new = match num {
        Num::F32(v) => {
            let mag = if large {
                rand_scale(rand) as f32
            } else {
                rand_magnitude(rand, 15) as f32 + 1.0
            };
            Num::F32(if negative { v - mag } else { v + mag })
        }
        Num::F64(v) => {
            let mag = if large {
                rand_scale(rand)
            } else {
                rand_magnitude(rand, 15) as f64 + 1.0
            };
            Num::F64(if negative { v - mag } else { v + mag })
        }
        n => {
            let cur = n.as_i128().unwrap_or(0);
            let mag = if large {
                let width = 1 + rand.next() % 64;
                let draw = ((rand.next() as u128) << 64) | rand.next() as u128;
                (draw & ((1u128 << width) - 1)).max(1) as i128
            } else {
                (rand_magnitude(rand, 15) + 1) as i128
            };
            n.with_i128(if negative {
                cur.wrapping_sub(mag)
            } else {
                cur.wrapping_add(mag)
            })
        }
    };
    msg.set_field(field, new.into_value());
}

pub fn scale_field<R: Rand>(
    msg: &mut DynamicMessage,
    field: &FieldDescriptor,
    rand: &mut R,
    double: bool,
) {
    let Some(num) = read_num(msg, field) else {
        return;
    };
    let max_shift = match num {
        Num::I64(_) | Num::U64(_) | Num::F64(_) => 62,
        _ => 30,
    };
    let shift = 1 + (rand.next() % max_shift) as u32;

    let new = match num {
        Num::F32(v) => {
            let factor = (1u64 << shift) as f32;
            Num::F32(if double { v * factor } else { v / factor })
        }
        Num::F64(v) => {
            let factor = (1u64 << shift) as f64;
            Num::F64(if double { v * factor } else { v / factor })
        }
        n => {
            let cur = n.as_i128().unwrap_or(0);
            n.with_i128(if double {
                cur.wrapping_shl(shift)
            } else {
                cur >> shift.min(127)
            })
        }
    };
    msg.set_field(field, new.into_value());
}

pub fn swap_adjacent_bytes_field<R: Rand>(
    msg: &mut DynamicMessage,
    field: &FieldDescriptor,
    rand: &mut R,
) {
    let Some(num) = read_num(msg, field) else {
        return;
    };
    let mut bytes = num.to_le_bytes();
    if bytes.len() < 2 {
        return;
    }
    let i = (rand.next() as usize) % (bytes.len() - 1);
    bytes.swap(i, i + 1);
    let mut new = num.from_le_bytes(&bytes);
    if new == num {
        let last = bytes.len() - 1;
        bytes.swap(0, last);
        new = num.from_le_bytes(&bytes);
        if new == num {
            return;
        }
    }
    msg.set_field(field, new.into_value());
}

pub fn xor_field<R: Rand>(msg: &mut DynamicMessage, field: &FieldDescriptor, rand: &mut R) {
    let Some(num) = read_num(msg, field) else {
        return;
    };
    let mut bytes = num.to_le_bytes();
    let total_bits = bytes.len() * 8;
    let bit_count = 2 + (rand.next() as usize % 7);
    for _ in 0..bit_count {
        let bit = rand.next() as usize % total_bits;
        bytes[bit / 8] ^= 1 << (bit % 8);
    }
    let new = num.from_le_bytes(&bytes);
    if new == num {
        return;
    }
    msg.set_field(field, new.into_value());
}

pub fn walk_toward_bound_field<R: Rand>(
    msg: &mut DynamicMessage,
    field: &FieldDescriptor,
    rand: &mut R,
    toward_max: bool,
) {
    let Some(num) = read_num(msg, field) else {
        return;
    };

    let new = match num {
        Num::F32(v) => {
            let bound = if toward_max { f32::MAX } else { f32::MIN };
            let frac = (rand.next() % 1_000_001) as f32 / 1_000_000.0;
            let stepped = v + (bound - v) * frac;
            Num::F32(if stepped == v { bound } else { stepped })
        }
        Num::F64(v) => {
            let bound = if toward_max { f64::MAX } else { f64::MIN };
            let frac = (rand.next() % 1_000_001) as f64 / 1_000_000.0;
            let stepped = v + (bound - v) * frac;
            Num::F64(if stepped == v { bound } else { stepped })
        }
        n => {
            let cur = n.as_i128().unwrap_or(0);
            let (lo, hi) = n.int_bounds().unwrap_or((i128::MIN, i128::MAX));
            let target = if toward_max { hi } else { lo };
            let distance = (target - cur).unsigned_abs();
            if distance == 0 {
                let over = rand_magnitude(rand, 1024) as i128;
                n.with_i128(if toward_max {
                    cur.wrapping_add(over)
                } else {
                    cur.wrapping_sub(over)
                })
            } else {
                let draw = ((rand.next() as u128) << 64) | rand.next() as u128;
                let mut step = (draw % (distance + 1)) as i128;
                if step == 0 {
                    step = 1;
                }
                n.with_i128(if toward_max { cur + step } else { cur - step })
            }
        }
    };
    msg.set_field(field, new.into_value());
}

/// Draw the bit pattern for an IEEE-754 class, randomising every free bit.
pub fn random_f32_bits<R: Rand>(rand: &mut R, strategy: super::FloatStrategy) -> u32 {
    use super::FloatStrategy as F;
    let sign: u32 = if rand.next() & 1 == 0 { 0x8000_0000 } else { 0 };
    match strategy {
        F::Infinity => sign | 0x7F80_0000,
        F::SignedZero => sign,
        F::QuietNan => sign | 0x7FC0_0000 | (rand.next() as u32 & 0x003F_FFFF),
        F::SignalingNan => sign | 0x7F80_0000 | (rand.next() as u32 & 0x003F_FFFF).max(1),
        F::Denormal => sign | (rand.next() as u32 & 0x007F_FFFF).max(1),
        F::ExtremeNormal => {
            let exponent: u32 = if rand.next() & 1 == 0 { 1 } else { 254 };
            sign | (exponent << 23) | (rand.next() as u32 & 0x007F_FFFF)
        }
    }
}

pub fn random_f64_bits<R: Rand>(rand: &mut R, strategy: super::FloatStrategy) -> u64 {
    use super::FloatStrategy as F;
    let sign: u64 = if rand.next() & 1 == 0 { 1u64 << 63 } else { 0 };
    match strategy {
        F::Infinity => sign | 0x7FF0_0000_0000_0000,
        F::SignedZero => sign,
        F::QuietNan => sign | 0x7FF8_0000_0000_0000 | (rand.next() & 0x0007_FFFF_FFFF_FFFF),
        F::SignalingNan => {
            sign | 0x7FF0_0000_0000_0000 | (rand.next() & 0x0007_FFFF_FFFF_FFFF).max(1)
        }
        F::Denormal => sign | (rand.next() & 0x000F_FFFF_FFFF_FFFF).max(1),
        F::ExtremeNormal => {
            let exponent: u64 = if rand.next() & 1 == 0 { 1 } else { 2046 };
            sign | (exponent << 52) | (rand.next() & 0x000F_FFFF_FFFF_FFFF)
        }
    }
}

/// Reflection-path float mutation, used when recursing into nested messages.
/// See `floats::mutate_float` for the wire-level path.
pub fn set_float_special<R: Rand>(
    msg: &mut DynamicMessage,
    field: &FieldDescriptor,
    rand: &mut R,
    strategy: super::FloatStrategy,
) {
    match field.kind() {
        Kind::Float => {
            let bits = random_f32_bits(rand, strategy);
            msg.set_field(field, Value::F32(f32::from_bits(bits)));
        }
        Kind::Double => {
            let bits = random_f64_bits(rand, strategy);
            msg.set_field(field, Value::F64(f64::from_bits(bits)));
        }
        _ => (),
    }
}

/// Apply a randomly-chosen value-level mutation to a single scalar field, for
/// the recursive nested-message mutator.
pub fn apply_random_value_mutation<R: Rand>(
    msg: &mut DynamicMessage,
    field: &FieldDescriptor,
    rand: &mut R,
) {
    if matches!(field.kind(), Kind::Float | Kind::Double) && rand.next() % 3 == 0 {
        let id = rand.next() as usize % super::FloatStrategy::COUNT;
        if let Some(strategy) = super::FloatStrategy::from_id(id) {
            set_float_special(msg, field, rand, strategy);
            return;
        }
    }

    match rand.next() % 14 {
        0 => set_zero_value(msg, field),
        1 => set_boundary_value(msg, field, rand),
        2 => mutate_field_value(msg, field, rand),
        3 => bit_flip_field(msg, field, rand),
        4 => delta_field(msg, field, rand, true),
        5 => delta_field(msg, field, rand, false),
        6 => negate_field(msg, field),
        7 => out_of_range_field(msg, field, rand),
        8 => {
            let large = rand.next() & 1 == 0;
            add_delta_field(msg, field, rand, large)
        }
        9 => {
            let double = rand.next() & 1 == 0;
            scale_field(msg, field, rand, double)
        }
        10 => swap_adjacent_bytes_field(msg, field, rand),
        11 => xor_field(msg, field, rand),
        12 => {
            let toward_max = rand.next() & 1 == 0;
            walk_toward_bound_field(msg, field, rand, toward_max)
        }
        _ => msg.clear_field(field),
    }
}

/// Mutate a field to a random value
pub fn mutate_field_value<R: Rand>(
    msg: &mut DynamicMessage,
    field: &FieldDescriptor,
    rand: &mut R,
) {
    let random_value = match field.kind() {
        Kind::Double => Value::F64(rand.next() as f64),
        Kind::Float => Value::F32(rand.next() as f32),
        Kind::Int32 | Kind::Sint32 | Kind::Sfixed32 => Value::I32(rand.next() as i32),
        Kind::Int64 | Kind::Sint64 | Kind::Sfixed64 => Value::I64(rand.next() as i64),
        Kind::Uint32 | Kind::Fixed32 => Value::U32(rand.next() as u32),
        Kind::Uint64 | Kind::Fixed64 => Value::U64(rand.next()),
        Kind::Bool => {
            let val = rand.below(NonZeroUsize::new(2).unwrap()) == 0;
            Value::Bool(val)
        }
        Kind::String => {
            // Random length string (1-100 chars)
            let len = 1 + (rand.next() as usize % 100);
            let s: String = (0..len)
                .map(|_| (65 + (rand.next() as u8 % 26)) as char)
                .collect();
            Value::String(s)
        }
        Kind::Bytes => {
            // Random length bytes (1-100 bytes)
            let len = 1 + (rand.next() as usize % 100);
            let bytes: Vec<u8> = (0..len).map(|_| rand.next() as u8).collect();
            Value::Bytes(bytes.into())
        }
        Kind::Message(_) => return, // Skip messages for now
        Kind::Enum(enum_desc) => {
            // Pick random valid enum value
            let values: Vec<_> = enum_desc.values().collect();
            if values.is_empty() {
                return;
            }
            let idx = rand.below(NonZeroUsize::new(values.len()).unwrap());
            Value::EnumNumber(values[idx].number())
        }
    };

    msg.set_field(field, random_value);
}

/// Mutate a repeated field using explicit strategy
pub fn mutate_repeated_field_with_strategy<R: Rand>(
    msg: &mut DynamicMessage,
    field: &FieldDescriptor,
    rand: &mut R,
    strategy: super::RepeatedStrategy,
) {
    use super::RepeatedStrategy;

    // Get current list
    let current_list = msg.get_field(field).as_list().map(|list| list.to_vec());

    // Apply explicit mutation strategy
    match strategy {
        RepeatedStrategy::Clear => {
            // Clear all elements
            msg.clear_field(field);
        }
        RepeatedStrategy::AddOne => {
            // Add one random element
            if let Some(mut list) = current_list {
                let new_element = generate_random_value_for_kind(field.kind(), rand);
                if let Some(val) = new_element {
                    list.push(val);
                    msg.set_field(field, Value::List(list));
                }
            }
        }
        RepeatedStrategy::RemoveOne => {
            // Remove one random element
            if let Some(mut list) = current_list {
                if !list.is_empty() {
                    let idx = rand.below(NonZeroUsize::new(list.len()).unwrap());
                    list.remove(idx);
                    msg.set_field(field, Value::List(list));
                }
            }
        }
        RepeatedStrategy::MutateElement => {
            // Mutate one random element
            if let Some(mut list) = current_list {
                if !list.is_empty() {
                    let idx = rand.below(NonZeroUsize::new(list.len()).unwrap());
                    if let Some(new_val) = generate_random_value_for_kind(field.kind(), rand) {
                        list[idx] = new_val;
                        msg.set_field(field, Value::List(list));
                    }
                }
            }
        }
        RepeatedStrategy::AddMany => {
            // Add many elements (stress test)
            if let Some(mut list) = current_list {
                let count = 1 + (rand.next() as usize % 10);
                for _ in 0..count {
                    if let Some(val) = generate_random_value_for_kind(field.kind(), rand) {
                        list.push(val);
                    }
                }
                msg.set_field(field, Value::List(list));
            }
        }
    }
}

/// Mutate a repeated field (add/remove elements) - legacy version with random selection
pub fn mutate_repeated_field<R: Rand>(
    msg: &mut DynamicMessage,
    field: &FieldDescriptor,
    rand: &mut R,
) {
    // Get current list
    let current_list = msg.get_field(field).as_list().map(|list| list.to_vec());

    // Select mutation strategy
    let strategy = rand.below(NonZeroUsize::new(5).unwrap());

    match strategy {
        0 => {
            // Clear all elements
            msg.clear_field(field);
        }
        1 => {
            // Add one random element
            if let Some(mut list) = current_list {
                let new_element = generate_random_value_for_kind(field.kind(), rand);
                if let Some(val) = new_element {
                    list.push(val);
                    msg.set_field(field, Value::List(list));
                }
            }
        }
        2 => {
            // Remove one random element
            if let Some(mut list) = current_list {
                if !list.is_empty() {
                    let idx = rand.below(NonZeroUsize::new(list.len()).unwrap());
                    list.remove(idx);
                    msg.set_field(field, Value::List(list));
                }
            }
        }
        3 => {
            // Mutate one random element
            if let Some(mut list) = current_list {
                if !list.is_empty() {
                    let idx = rand.below(NonZeroUsize::new(list.len()).unwrap());
                    if let Some(new_val) = generate_random_value_for_kind(field.kind(), rand) {
                        list[idx] = new_val;
                        msg.set_field(field, Value::List(list));
                    }
                }
            }
        }
        4 => {
            // Add many elements (stress test)
            if let Some(mut list) = current_list {
                let count = 1 + (rand.next() as usize % 10);
                for _ in 0..count {
                    if let Some(val) = generate_random_value_for_kind(field.kind(), rand) {
                        list.push(val);
                    }
                }
                msg.set_field(field, Value::List(list));
            }
        }
        _ => unreachable!(),
    }
}

/// Mutate a map field using explicit strategy
pub fn mutate_map_field_with_strategy<R: Rand>(
    msg: &mut DynamicMessage,
    field: &FieldDescriptor,
    rand: &mut R,
    strategy: super::MapStrategy,
) {
    use super::MapStrategy;

    // Get current map
    let current_map = msg.get_field(field).as_map().cloned();

    let Some(mut map) = current_map else {
        return;
    };

    // Apply explicit mutation strategy
    match strategy {
        MapStrategy::Clear => {
            // Clear all entries
            map.clear();
            msg.set_field(field, Value::Map(map));
        }
        MapStrategy::AddOne => {
            // Add one random entry
            if let Some(value_kind) = get_map_value_kind(field) {
                if let (Some(key), Some(value)) = (
                    generate_random_map_key(field, rand),
                    generate_random_value_for_kind(value_kind, rand),
                ) {
                    map.insert(key, value);
                    msg.set_field(field, Value::Map(map));
                }
            }
        }
        MapStrategy::RemoveOne => {
            // Remove one random entry
            if !map.is_empty() {
                let keys: Vec<_> = map.keys().cloned().collect();
                let idx = rand.below(NonZeroUsize::new(keys.len()).unwrap());
                map.remove(&keys[idx]);
                msg.set_field(field, Value::Map(map));
            }
        }
        MapStrategy::MutateValue => {
            // Mutate one random value
            if !map.is_empty() {
                if let Some(value_kind) = get_map_value_kind(field) {
                    let keys: Vec<_> = map.keys().cloned().collect();
                    let idx = rand.below(NonZeroUsize::new(keys.len()).unwrap());
                    let key = keys[idx].clone();
                    if let Some(new_value) = generate_random_value_for_kind(value_kind, rand) {
                        map.insert(key, new_value);
                        msg.set_field(field, Value::Map(map));
                    }
                }
            }
        }
        MapStrategy::AddMany => {
            // Add many entries (stress test)
            if let Some(value_kind) = get_map_value_kind(field) {
                let count = 1 + (rand.next() as usize % 10);
                for _ in 0..count {
                    if let (Some(key), Some(value)) = (
                        generate_random_map_key(field, rand),
                        generate_random_value_for_kind(value_kind.clone(), rand),
                    ) {
                        map.insert(key, value);
                    }
                }
                msg.set_field(field, Value::Map(map));
            }
        }
    }
}

/// Mutate a map field (add/remove/modify entries) - legacy version with random selection
pub fn mutate_map_field<R: Rand>(msg: &mut DynamicMessage, field: &FieldDescriptor, rand: &mut R) {
    // Get current map
    let current_map = msg.get_field(field).as_map().cloned();

    let Some(mut map) = current_map else {
        return;
    };

    // Select mutation strategy
    let strategy = rand.below(NonZeroUsize::new(5).unwrap());

    match strategy {
        0 => {
            // Clear all entries
            map.clear();
            msg.set_field(field, Value::Map(map));
        }
        1 => {
            // Add one random entry
            if let Some(value_kind) = get_map_value_kind(field) {
                if let (Some(key), Some(value)) = (
                    generate_random_map_key(field, rand),
                    generate_random_value_for_kind(value_kind, rand),
                ) {
                    map.insert(key, value);
                    msg.set_field(field, Value::Map(map));
                }
            }
        }
        2 => {
            // Remove one random entry
            if !map.is_empty() {
                let keys: Vec<_> = map.keys().cloned().collect();
                let idx = rand.below(NonZeroUsize::new(keys.len()).unwrap());
                map.remove(&keys[idx]);
                msg.set_field(field, Value::Map(map));
            }
        }
        3 => {
            // Mutate one random value
            if !map.is_empty() {
                if let Some(value_kind) = get_map_value_kind(field) {
                    let keys: Vec<_> = map.keys().cloned().collect();
                    let idx = rand.below(NonZeroUsize::new(keys.len()).unwrap());
                    let key = keys[idx].clone();
                    if let Some(new_value) = generate_random_value_for_kind(value_kind, rand) {
                        map.insert(key, new_value);
                        msg.set_field(field, Value::Map(map));
                    }
                }
            }
        }
        4 => {
            // Add many entries (stress test)
            if let Some(value_kind) = get_map_value_kind(field) {
                let count = 1 + (rand.next() as usize % 10);
                for _ in 0..count {
                    if let (Some(key), Some(value)) = (
                        generate_random_map_key(field, rand),
                        generate_random_value_for_kind(value_kind.clone(), rand),
                    ) {
                        map.insert(key, value);
                    }
                }
                msg.set_field(field, Value::Map(map));
            }
        }
        _ => unreachable!(),
    }
}

/// Generate a random value for a given field kind.
///
/// `Kind::Message` yields a freshly built sub-message with a random subset
/// of its own scalar fields populated. It deliberately does **not** recurse
/// into nested message fields: a self-referential schema (`message Node {
/// Node next = 1; }`) would otherwise generate forever. Returning `None`
/// here — as this used to — made `Repeated::{AddOne, AddMany,
/// MutateElement}` and `Map::{AddOne, AddMany, MutateValue}` silent no-ops
/// on every repeated-message and map-with-message-value field.
fn generate_random_value_for_kind<R: Rand>(kind: Kind, rand: &mut R) -> Option<Value> {
    match kind {
        Kind::Double => Some(Value::F64(rand.next() as f64)),
        Kind::Float => Some(Value::F32(rand.next() as f32)),
        Kind::Int32 | Kind::Sint32 | Kind::Sfixed32 => Some(Value::I32(rand.next() as i32)),
        Kind::Int64 | Kind::Sint64 | Kind::Sfixed64 => Some(Value::I64(rand.next() as i64)),
        Kind::Uint32 | Kind::Fixed32 => Some(Value::U32(rand.next() as u32)),
        Kind::Uint64 | Kind::Fixed64 => Some(Value::U64(rand.next())),
        Kind::Bool => {
            let val = rand.below(NonZeroUsize::new(2).unwrap()) == 0;
            Some(Value::Bool(val))
        }
        Kind::String => {
            let len = 1 + (rand.next() as usize % 20);
            let s: String = (0..len)
                .map(|_| (65 + (rand.next() as u8 % 26)) as char)
                .collect();
            Some(Value::String(s))
        }
        Kind::Bytes => {
            let len = 1 + (rand.next() as usize % 20);
            let bytes: Vec<u8> = (0..len).map(|_| rand.next() as u8).collect();
            Some(Value::Bytes(bytes.into()))
        }
        Kind::Enum(enum_desc) => {
            let values: Vec<_> = enum_desc.values().collect();
            if values.is_empty() {
                return None;
            }
            let idx = rand.below(NonZeroUsize::new(values.len()).unwrap());
            Some(Value::EnumNumber(values[idx].number()))
        }
        Kind::Message(md) => {
            let mut inner = DynamicMessage::new(md.clone());
            // Only non-message, non-collection fields, so this cannot recurse.
            let scalars: Vec<FieldDescriptor> = md
                .fields()
                .filter(|f| {
                    !f.is_map() && !f.is_list() && !matches!(f.kind(), Kind::Message(_))
                })
                .collect();
            if !scalars.is_empty() {
                let count = 1 + (rand.next() as usize % scalars.len());
                for _ in 0..count {
                    let idx = rand.below(NonZeroUsize::new(scalars.len()).unwrap());
                    mutate_field_value(&mut inner, &scalars[idx], rand);
                }
            }
            Some(Value::Message(inner))
        }
    }
}

/// Helper function to extract the value field Kind from a map field
/// For map fields, field.kind() returns Kind::Message(map entry descriptor)
/// We need to extract the value field (field 2) to get the actual value type
fn get_map_value_kind(field: &FieldDescriptor) -> Option<Kind> {
    let message_desc = match field.kind() {
        Kind::Message(msg) => msg,
        _ => return None, // Not a map field
    };

    // Get the value field descriptor (field number 2 in the map entry message)
    let value_field = message_desc.get_field(2)?;
    Some(value_field.kind())
}

/// Generate a random map key based on the field's actual key type
fn generate_random_map_key<R: Rand>(field: &FieldDescriptor, rand: &mut R) -> Option<MapKey> {
    // For map fields, the field kind is Message with a special map entry structure
    // The map entry message has two fields: "key" (field 1) and "value" (field 2)
    let message_desc = match field.kind() {
        Kind::Message(msg) => msg,
        _ => return None, // Not a map field
    };

    // Get the key field descriptor (field number 1 in the map entry message)
    let key_field = message_desc.get_field(1)?;

    // Generate a key based on the actual key type
    match key_field.kind() {
        Kind::Int32 | Kind::Sint32 | Kind::Sfixed32 => Some(MapKey::I32(rand.next() as i32)),
        Kind::Int64 | Kind::Sint64 | Kind::Sfixed64 => Some(MapKey::I64(rand.next() as i64)),
        Kind::Uint32 | Kind::Fixed32 => Some(MapKey::U32(rand.next() as u32)),
        Kind::Uint64 | Kind::Fixed64 => Some(MapKey::U64(rand.next())),
        Kind::Bool => Some(MapKey::Bool(rand.below(NonZeroUsize::new(2).unwrap()) == 0)),
        Kind::String => {
            let len = 1 + (rand.next() as usize % 10);
            let s: String = (0..len)
                .map(|_| (65 + (rand.next() as u8 % 26)) as char)
                .collect();
            Some(MapKey::String(s))
        }
        _ => {
            // Invalid key type (only integral types, bool, and string are allowed)
            // Fall back to a simple string key
            let s: String = (0..5)
                .map(|_| (65 + (rand.next() as u8 % 26)) as char)
                .collect();
            Some(MapKey::String(s))
        }
    }
}
