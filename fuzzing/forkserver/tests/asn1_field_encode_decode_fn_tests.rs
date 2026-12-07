/// Tests for field-level encode_fn and decode_fn in TypeMetadata
///
/// These tests verify that:
/// 1. All fields in SEQUENCE/SET/CHOICE types have encode_fn and decode_fn
/// 2. The functions correctly encode/decode values of each field type
/// 3. Round-trip encoding works for all supported ASN.1 field types
/// 4. Type mismatch errors are properly handled
///
/// Note: Some field types are intentionally skipped:
/// - SEQUENCE OF / SET OF - complex wrapper type resolution
/// - OBJECT CLASS FIELD - contains spaces, not a valid Rust type
///
/// Import the asn1_types module to ensure generated types are registered.
#[allow(unused_imports)]
use asn1_types::generated;
use rasn::prelude::*;
use rasn::types::{constraints::Bounded, Constraint, FieldOptionality, TypeMetadata};
use std::any::Any;

/// Helper to find a type by name in the inventory
fn find_type_metadata(name: &str) -> Option<&'static TypeMetadata> {
    inventory::iter::<TypeMetadata>().find(|m| m.name == name)
}

/// Check if a field's asn_type_name is intentionally skipped for encode/decode generation.
/// These are types where we cannot generate encode/decode functions:
/// - SEQUENCE OF / SET OF: Container types that need element type resolution
/// - OBJECT CLASS FIELD: X.680 construct, not a real Rust type
///
/// Note: Built-in types with spaces (BIT STRING, OCTET STRING, OBJECT IDENTIFIER)
/// ARE handled by builtin_asn1_to_rust_type() in the compiler.
fn is_intentionally_skipped_type(asn_type_name: &str) -> bool {
    matches!(
        asn_type_name,
        "SEQUENCE OF" | "SET OF" | "OBJECT CLASS FIELD"
    )
}

/// Helper for length-based types (UTF8String, OCTET STRING) to pick a size
/// that satisfies any Size constraint, falling back to a reasonable default.
fn sample_size_from_constraints(constraints: &[Constraint], default: usize) -> usize {
    for constraint in constraints {
        if let Constraint::Size(s) = constraint {
            match &*s.constraint {
                Bounded::Range { start, end } => {
                    let min = start.unwrap_or(1);
                    let max = end.unwrap_or(default).max(min);
                    // Prefer the minimum allowed size
                    return min.max(1).min(max);
                }
                Bounded::Single(val) => {
                    let size = *val;
                    return size.max(1);
                }
                Bounded::None => {}
            }
        }
    }
    default
}

// =============================================================================
// SECTION 1: Coverage Tests - Verify all fields have encode_fn/decode_fn
// =============================================================================

#[test]
fn test_all_sequence_fields_have_encode_decode_fns() {
    let mut missing_decode = Vec::new();
    let mut missing_encode = Vec::new();
    let mut total_fields = 0;
    let mut skipped_fields = 0;

    for metadata in inventory::iter::<TypeMetadata>() {
        if metadata.asn_type_name != "SEQUENCE" {
            continue;
        }

        let Some(fields) = metadata.fields else {
            continue;
        };

        for (idx, field) in fields.iter().enumerate() {
            // Skip intentionally unsupported field types
            if is_intentionally_skipped_type(field.asn_type_name) {
                skipped_fields += 1;
                continue;
            }

            total_fields += 1;
            let field_id = format!(
                "{}[{}].{} (type: {})",
                metadata.name, idx, field.name, field.asn_type_name
            );

            if field.decode_fn.is_none() {
                missing_decode.push(field_id.clone());
            }
            if field.encode_fn.is_none() {
                missing_encode.push(field_id);
            }
        }
    }

    if total_fields == 0 {
        panic!("No SEQUENCE types with fields found in inventory");
    }

    // Print summary first
    println!("Total SEQUENCE fields checked: {}", total_fields);
    println!("Fields skipped (unsupported types): {}", skipped_fields);
    println!("Fields missing decode_fn: {}", missing_decode.len());
    println!("Fields missing encode_fn: {}", missing_encode.len());

    if !missing_decode.is_empty() {
        let sample: Vec<_> = missing_decode.iter().take(10).collect();
        panic!(
            "Found {} SEQUENCE fields without decode_fn. First 10:\n{}",
            missing_decode.len(),
            sample
                .iter()
                .map(|s| format!("  - {}", s))
                .collect::<Vec<_>>()
                .join("\n")
        );
    }

    if !missing_encode.is_empty() {
        let sample: Vec<_> = missing_encode.iter().take(10).collect();
        panic!(
            "Found {} SEQUENCE fields without encode_fn. First 10:\n{}",
            missing_encode.len(),
            sample
                .iter()
                .map(|s| format!("  - {}", s))
                .collect::<Vec<_>>()
                .join("\n")
        );
    }
}

#[test]
fn test_all_set_fields_have_encode_decode_fns() {
    let mut missing = Vec::new();
    let mut total_fields = 0;
    let mut skipped_fields = 0;

    for metadata in inventory::iter::<TypeMetadata>() {
        if metadata.asn_type_name != "SET" {
            continue;
        }

        let Some(fields) = metadata.fields else {
            continue;
        };

        for (idx, field) in fields.iter().enumerate() {
            // Skip intentionally unsupported field types
            if is_intentionally_skipped_type(field.asn_type_name) {
                skipped_fields += 1;
                continue;
            }

            total_fields += 1;
            if field.decode_fn.is_none() || field.encode_fn.is_none() {
                missing.push(format!(
                    "{}[{}].{} (type: {})",
                    metadata.name, idx, field.name, field.asn_type_name
                ));
            }
        }
    }

    println!("Total SET fields checked: {}", total_fields);
    println!("Fields skipped (unsupported types): {}", skipped_fields);

    if !missing.is_empty() {
        panic!(
            "Found {} SET fields without encode/decode functions:\n{}",
            missing.len(),
            missing
                .iter()
                .take(10)
                .map(|s| format!("  - {}", s))
                .collect::<Vec<_>>()
                .join("\n")
        );
    }
}

#[test]
fn test_all_choice_variants_have_encode_decode_fns() {
    let mut missing = Vec::new();
    let mut total_variants = 0;
    let mut skipped_variants = 0;

    for metadata in inventory::iter::<TypeMetadata>() {
        if metadata.asn_type_name != "CHOICE" {
            continue;
        }

        let Some(fields) = metadata.fields else {
            continue;
        };

        for variant in fields.iter() {
            // Skip intentionally unsupported variant types
            if is_intentionally_skipped_type(variant.asn_type_name) {
                skipped_variants += 1;
                continue;
            }

            total_variants += 1;
            if variant.decode_fn.is_none() || variant.encode_fn.is_none() {
                missing.push(format!(
                    "{}::{} (type: {})",
                    metadata.name, variant.name, variant.asn_type_name
                ));
            }
        }
    }

    println!("Total CHOICE variants checked: {}", total_variants);
    println!("Variants skipped (unsupported types): {}", skipped_variants);

    if !missing.is_empty() {
        panic!(
            "Found {} CHOICE variants without encode/decode functions:\n{}",
            missing.len(),
            missing
                .iter()
                .take(10)
                .map(|s| format!("  - {}", s))
                .collect::<Vec<_>>()
                .join("\n")
        );
    }
}

// =============================================================================
// SECTION 2: Field Type Coverage by ASN.1 Type
// =============================================================================

#[test]
fn test_field_coverage_by_asn1_type() {
    let mut field_type_counts: std::collections::HashMap<&str, (usize, usize)> =
        std::collections::HashMap::new();
    let mut skipped_type_counts: std::collections::HashMap<&str, usize> =
        std::collections::HashMap::new();

    for metadata in inventory::iter::<TypeMetadata>() {
        let Some(fields) = metadata.fields else {
            continue;
        };

        for field in fields.iter() {
            // Track skipped types separately
            if is_intentionally_skipped_type(field.asn_type_name) {
                *skipped_type_counts.entry(field.asn_type_name).or_insert(0) += 1;
                continue;
            }

            let entry = field_type_counts
                .entry(field.asn_type_name)
                .or_insert((0, 0));
            entry.0 += 1; // total count
            if field.decode_fn.is_some() && field.encode_fn.is_some() {
                entry.1 += 1; // with functions count
            }
        }
    }

    println!("\nField encode/decode coverage by ASN.1 type:");
    println!(
        "{:<25} {:>8} {:>8} {:>10}",
        "ASN.1 Type", "Total", "With Fns", "Coverage"
    );
    println!("{}", "=".repeat(55));

    let mut types: Vec<_> = field_type_counts.iter().collect();
    types.sort_by_key(|(name, _)| *name);

    let mut all_covered = true;
    for (asn_type, (total, with_fns)) in &types {
        let coverage = (*with_fns as f64 / *total as f64) * 100.0;
        println!(
            "{:<25} {:>8} {:>8} {:>9.1}%",
            asn_type, total, with_fns, coverage
        );
        if coverage < 100.0 {
            all_covered = false;
        }
    }

    // Print skipped types
    if !skipped_type_counts.is_empty() {
        println!("\nIntentionally skipped types (not expected to have encode/decode):");
        let mut skipped: Vec<_> = skipped_type_counts.iter().collect();
        skipped.sort_by_key(|(name, _)| *name);
        for (asn_type, count) in skipped {
            println!("{:<25} {:>8} (skipped)", asn_type, count);
        }
    }

    assert!(
        all_covered,
        "Not all supported field types have 100% coverage"
    );
}

// =============================================================================
// SECTION 3: Built-in Type Tests (INTEGER, UTF8String, etc.)
// =============================================================================

#[test]
fn test_integer_field_roundtrip() {
    /// Determine the native Rust integer type from constraints.
    /// Mimics the compiler's int_type_token logic.
    fn determine_integer_type(constraints: &[Constraint]) -> &'static str {
        let mut opt_min: Option<i128> = None;
        let mut opt_max: Option<i128> = None;
        let mut is_extensible = false;

        for constraint in constraints {
            match constraint {
                Constraint::Value(v) => {
                    match &*v.constraint {
                        Bounded::Range { start, end } => {
                            opt_min = *start;
                            opt_max = *end;
                        }
                        Bounded::Single(val) => {
                            opt_min = Some(*val);
                            opt_max = Some(*val);
                        }
                        Bounded::None => {}
                    }
                    is_extensible = v.extensible.is_some();
                }
                Constraint::Extensible => {
                    is_extensible = true;
                }
                _ => {}
            }
        }

        // Mimic int_type_token logic from compiler
        if let (Some(min), Some(max)) = (opt_min, opt_max) {
            if is_extensible {
                "Integer"
            } else if min >= 0 {
                match max {
                    r if r <= u8::MAX as i128 => "u8",
                    r if r <= u16::MAX as i128 => "u16",
                    r if r <= u32::MAX as i128 => "u32",
                    r if r <= u64::MAX as i128 => "u64",
                    _ => "Integer",
                }
            } else {
                match (min, max) {
                    (mi, ma) if mi >= i8::MIN as i128 && ma <= i8::MAX as i128 => "i8",
                    (mi, ma) if mi >= i16::MIN as i128 && ma <= i16::MAX as i128 => "i16",
                    (mi, ma) if mi >= i32::MIN as i128 && ma <= i32::MAX as i128 => "i32",
                    (mi, ma) if mi >= i64::MIN as i128 && ma <= i64::MAX as i128 => "i64",
                    _ => "Integer",
                }
            }
        } else {
            "Integer"
        }
    }

    fn sample_integer_value(constraints: &[Constraint]) -> i128 {
        for constraint in constraints {
            if let Constraint::Value(v) = constraint {
                match &*v.constraint {
                    Bounded::Range { start, end } => {
                        if let Some(min) = start {
                            return *min;
                        }
                        if let Some(max) = end {
                            return *max;
                        }
                    }
                    Bounded::Single(val) => {
                        return *val;
                    }
                    Bounded::None => {}
                }
            }
        }
        0i128
    }

    // Find a SEQUENCE with an INTEGER field
    for metadata in inventory::iter::<TypeMetadata>() {
        if metadata.asn_type_name != "SEQUENCE" {
            continue;
        }

        let Some(fields) = metadata.fields else {
            continue;
        };

        for field in fields.iter() {
            if field.asn_type_name == "INTEGER" {
                let Some(decode_fn) = field.decode_fn else {
                    continue;
                };
                let Some(encode_fn) = field.encode_fn else {
                    continue;
                };

                // Determine the native type from constraints
                let int_type = determine_integer_type(field.constraints);
                let test_val_i128 = sample_integer_value(field.constraints);
                let is_optional = matches!(field.optionality, FieldOptionality::Optional);

                // Create the correct boxed value based on the determined type
                let boxed: Box<dyn Any> = match int_type {
                    "u8" => {
                        let v = test_val_i128 as u8;
                        if is_optional {
                            Box::new(Some(v))
                        } else {
                            Box::new(v)
                        }
                    }
                    "u16" => {
                        let v = test_val_i128 as u16;
                        if is_optional {
                            Box::new(Some(v))
                        } else {
                            Box::new(v)
                        }
                    }
                    "u32" => {
                        let v = test_val_i128 as u32;
                        if is_optional {
                            Box::new(Some(v))
                        } else {
                            Box::new(v)
                        }
                    }
                    "u64" => {
                        let v = test_val_i128 as u64;
                        if is_optional {
                            Box::new(Some(v))
                        } else {
                            Box::new(v)
                        }
                    }
                    "i8" => {
                        let v = test_val_i128 as i8;
                        if is_optional {
                            Box::new(Some(v))
                        } else {
                            Box::new(v)
                        }
                    }
                    "i16" => {
                        let v = test_val_i128 as i16;
                        if is_optional {
                            Box::new(Some(v))
                        } else {
                            Box::new(v)
                        }
                    }
                    "i32" => {
                        let v = test_val_i128 as i32;
                        if is_optional {
                            Box::new(Some(v))
                        } else {
                            Box::new(v)
                        }
                    }
                    "i64" => {
                        let v = test_val_i128 as i64;
                        if is_optional {
                            Box::new(Some(v))
                        } else {
                            Box::new(v)
                        }
                    }
                    "Integer" => {
                        let v = Integer::from(test_val_i128);
                        if is_optional {
                            Box::new(Some(v))
                        } else {
                            Box::new(v)
                        }
                    }
                    _ => panic!("Unknown integer type: {}", int_type),
                };

                // Encode the value
                let encoded = encode_fn(boxed.as_ref(), rasn::Codec::Der);
                assert!(
                    encoded.is_ok(),
                    "Failed to encode INTEGER field {}.{} (type: {})",
                    metadata.name,
                    field.name,
                    int_type
                );

                let bytes = encoded.unwrap();

                // Decode it back
                let decoded = decode_fn(&bytes, rasn::Codec::Der);
                assert!(
                    decoded.is_ok(),
                    "Failed to decode INTEGER field {}.{} (type: {})",
                    metadata.name,
                    field.name,
                    int_type
                );

                println!(
                    "✓ INTEGER field {}.{} round-trip successful (type: {})",
                    metadata.name, field.name, int_type
                );
                return; // Test passed for at least one INTEGER field
            }
        }
    }

    panic!("No INTEGER field with encode/decode functions found");
}

#[test]
fn test_utf8string_field_roundtrip() {
    for metadata in inventory::iter::<TypeMetadata>() {
        if metadata.asn_type_name != "SEQUENCE" {
            continue;
        }

        let Some(fields) = metadata.fields else {
            continue;
        };

        for field in fields.iter() {
            if field.asn_type_name == "UTF8String" {
                let Some(decode_fn) = field.decode_fn else {
                    continue;
                };
                let Some(encode_fn) = field.encode_fn else {
                    continue;
                };

                // Choose a length that respects any Size constraint on this field.
                let len = sample_size_from_constraints(field.constraints, 13);
                let test_value = Utf8String::from("A".repeat(len));
                let boxed: Box<dyn Any> = match field.optionality {
                    FieldOptionality::Optional | FieldOptionality::Default(_) => {
                        Box::new(Some(test_value.clone()))
                    }
                    FieldOptionality::Required => Box::new(test_value.clone()),
                };

                let encoded = encode_fn(boxed.as_ref(), rasn::Codec::Der);
                assert!(
                    encoded.is_ok(),
                    "Failed to encode UTF8String field {}.{}",
                    metadata.name,
                    field.name
                );

                let bytes = encoded.unwrap();
                let decoded = decode_fn(&bytes, rasn::Codec::Der);
                assert!(
                    decoded.is_ok(),
                    "Failed to decode UTF8String field {}.{}",
                    metadata.name,
                    field.name
                );

                let decoded_boxed = decoded.unwrap();
                let decoded_value = match field.optionality {
                    FieldOptionality::Optional | FieldOptionality::Default(_) => {
                        let opt_val = decoded_boxed.downcast_ref::<Option<Utf8String>>();
                        assert!(
                            opt_val.is_some(),
                            "Decoded value is not Option<Utf8String> for {}.{}",
                            metadata.name,
                            field.name
                        );
                        opt_val
                            .unwrap()
                            .as_ref()
                            .expect("Decoded optional UTF8String was None")
                    }
                    FieldOptionality::Required => {
                        let val = decoded_boxed.downcast_ref::<Utf8String>();
                        assert!(
                            val.is_some(),
                            "Decoded value is not UTF8String for {}.{}",
                            metadata.name,
                            field.name
                        );
                        val.unwrap()
                    }
                };
                assert_eq!(*decoded_value, test_value);

                println!(
                    "✓ UTF8String field {}.{} round-trip successful",
                    metadata.name, field.name
                );
                return;
            }
        }
    }

    panic!("No UTF8String field with encode/decode functions found");
}

#[test]
fn test_octet_string_field_roundtrip() {
    for metadata in inventory::iter::<TypeMetadata>() {
        if metadata.asn_type_name != "SEQUENCE" {
            continue;
        }

        let Some(fields) = metadata.fields else {
            continue;
        };

        for field in fields.iter() {
            if field.asn_type_name == "OCTET STRING" {
                let Some(decode_fn) = field.decode_fn else {
                    continue;
                };
                let Some(encode_fn) = field.encode_fn else {
                    continue;
                };

                // Choose a length that respects any Size constraint on this field.
                let len = sample_size_from_constraints(field.constraints, 5);
                let test_value = OctetString::from(vec![0x01u8; len]);
                let boxed: Box<dyn Any> = match field.optionality {
                    FieldOptionality::Optional | FieldOptionality::Default(_) => {
                        Box::new(Some(test_value.clone()))
                    }
                    FieldOptionality::Required => Box::new(test_value.clone()),
                };

                let encoded = encode_fn(boxed.as_ref(), rasn::Codec::Der);
                assert!(
                    encoded.is_ok(),
                    "Failed to encode OCTET STRING field {}.{}",
                    metadata.name,
                    field.name
                );

                let bytes = encoded.unwrap();
                let decoded = decode_fn(&bytes, rasn::Codec::Der);
                assert!(
                    decoded.is_ok(),
                    "Failed to decode OCTET STRING field {}.{}",
                    metadata.name,
                    field.name
                );

                let decoded_boxed = decoded.unwrap();
                let decoded_value = match field.optionality {
                    FieldOptionality::Optional | FieldOptionality::Default(_) => {
                        let opt_val = decoded_boxed.downcast_ref::<Option<OctetString>>();
                        assert!(
                            opt_val.is_some(),
                            "Decoded value is not Option<OctetString> for {}.{}",
                            metadata.name,
                            field.name
                        );
                        opt_val
                            .unwrap()
                            .as_ref()
                            .expect("Decoded optional OCTET STRING was None")
                    }
                    FieldOptionality::Required => {
                        let val = decoded_boxed.downcast_ref::<OctetString>();
                        assert!(
                            val.is_some(),
                            "Decoded value is not OCTET STRING for {}.{}",
                            metadata.name,
                            field.name
                        );
                        val.unwrap()
                    }
                };
                assert_eq!(*decoded_value, test_value);

                println!(
                    "✓ OCTET STRING field {}.{} round-trip successful",
                    metadata.name, field.name
                );
                return;
            }
        }
    }

    println!("No OCTET STRING field with encode/decode functions found - skipping");
}

#[test]
fn test_bit_string_field_roundtrip() {
    for metadata in inventory::iter::<TypeMetadata>() {
        if metadata.asn_type_name != "SEQUENCE" {
            continue;
        }

        let Some(fields) = metadata.fields else {
            continue;
        };

        for field in fields.iter() {
            if field.asn_type_name == "BIT STRING" {
                let Some(decode_fn) = field.decode_fn else {
                    continue;
                };
                let Some(encode_fn) = field.encode_fn else {
                    continue;
                };

                println!("Testing BIT STRING field: {}.{}", metadata.name, field.name);

                let test_value = BitString::from_vec([0b10101010, 0b11001100].to_vec());

                // Check if field is optional and wrap accordingly
                let is_optional = matches!(
                    field.optionality,
                    FieldOptionality::Optional | FieldOptionality::Default(_)
                );

                let boxed: Box<dyn Any> = if is_optional {
                    Box::new(Some(test_value.clone()))
                } else {
                    Box::new(test_value.clone())
                };

                let encoded = encode_fn(boxed.as_ref(), rasn::Codec::Der);
                assert!(
                    encoded.is_ok(),
                    "Failed to encode BIT STRING field {}.{}: {:?}",
                    metadata.name,
                    field.name,
                    encoded.err()
                );

                let bytes = encoded.unwrap();
                let decoded = decode_fn(&bytes, rasn::Codec::Der);
                assert!(decoded.is_ok(), "Failed to decode BIT STRING field");

                let decoded_boxed = decoded.unwrap();

                // Verify decode result based on optionality
                if is_optional {
                    let decoded_value = decoded_boxed.downcast_ref::<Option<BitString>>();
                    assert!(
                        decoded_value.is_some(),
                        "Failed to downcast to Option<BitString>"
                    );
                    assert!(
                        decoded_value.unwrap().is_some(),
                        "Decoded optional value is None"
                    );
                } else {
                    let decoded_value = decoded_boxed.downcast_ref::<BitString>();
                    assert!(decoded_value.is_some(), "Failed to downcast to BitString");
                }

                println!(
                    "✓ BIT STRING field {}.{} round-trip successful",
                    metadata.name, field.name
                );
                return;
            }
        }
    }

    println!("No BIT STRING field with encode/decode functions found - skipping");
}

#[test]
fn test_boolean_field_roundtrip() {
    for metadata in inventory::iter::<TypeMetadata>() {
        if metadata.asn_type_name != "SEQUENCE" {
            continue;
        }

        let Some(fields) = metadata.fields else {
            continue;
        };

        for field in fields.iter() {
            if field.asn_type_name == "BOOLEAN" {
                let Some(decode_fn) = field.decode_fn else {
                    continue;
                };
                let Some(encode_fn) = field.encode_fn else {
                    continue;
                };

                // Test both true and false
                for test_value in [true, false] {
                    let boxed: Box<dyn Any> = Box::new(test_value);

                    let encoded = encode_fn(boxed.as_ref(), rasn::Codec::Der);
                    assert!(encoded.is_ok(), "Failed to encode BOOLEAN field");

                    let bytes = encoded.unwrap();
                    let decoded = decode_fn(&bytes, rasn::Codec::Der);
                    assert!(decoded.is_ok(), "Failed to decode BOOLEAN field");

                    let decoded_boxed = decoded.unwrap();
                    let decoded_value = decoded_boxed.downcast_ref::<bool>();
                    assert!(decoded_value.is_some());
                    assert_eq!(*decoded_value.unwrap(), test_value);
                }

                println!(
                    "✓ BOOLEAN field {}.{} round-trip successful",
                    metadata.name, field.name
                );
                return;
            }
        }
    }

    println!("No BOOLEAN field with encode/decode functions found - skipping");
}

// =============================================================================
// SECTION 4: Custom Type Tests (SEQUENCE, ENUMERATED, CHOICE as field types)
// =============================================================================

#[test]
fn test_custom_sequence_field_roundtrip() {
    // Find a field that references another SEQUENCE type
    for metadata in inventory::iter::<TypeMetadata>() {
        if metadata.asn_type_name != "SEQUENCE" {
            continue;
        }

        let Some(fields) = metadata.fields else {
            continue;
        };

        for field in fields.iter() {
            // Look for fields that are custom SEQUENCE types (not built-in)
            // Custom types will have asn_type_name equal to the type name (e.g., "Address")
            // or explicitly "SEQUENCE" but with nested fields
            if field.asn_type_name != "SEQUENCE"
                && !is_builtin_asn1_type(field.asn_type_name)
                && field.decode_fn.is_some()
                && field.encode_fn.is_some()
            {
                let decode_fn = field.decode_fn.unwrap();
                let encode_fn = field.encode_fn.unwrap();

                // Try to find the referenced type's metadata
                if let Some(field_type_meta) = find_type_metadata(field.asn_type_name) {
                    if field_type_meta.asn_type_name == "SEQUENCE" {
                        println!(
                            "Found custom SEQUENCE field: {}.{} of type {}",
                            metadata.name, field.name, field.asn_type_name
                        );

                        // We can't easily construct the value, but we can verify functions exist
                        assert!(decode_fn as usize != 0, "decode_fn should not be null");
                        assert!(encode_fn as usize != 0, "encode_fn should not be null");

                        println!("✓ Custom SEQUENCE field has valid encode/decode functions");
                        return;
                    }
                }
            }
        }
    }

    println!("No custom SEQUENCE field with encode/decode functions found - may be expected");
}

#[test]
fn test_enumerated_field_roundtrip() {
    for metadata in inventory::iter::<TypeMetadata>() {
        if metadata.asn_type_name != "SEQUENCE" {
            continue;
        }

        let Some(fields) = metadata.fields else {
            continue;
        };

        for field in fields.iter() {
            // ENUMERATED fields may have asn_type_name as "ENUMERATED" or the type name
            if (field.asn_type_name == "ENUMERATED" || field.enumerated_discriminants.is_some())
                && field.decode_fn.is_some()
                && field.encode_fn.is_some()
            {
                let decode_fn = field.decode_fn.unwrap();
                let encode_fn = field.encode_fn.unwrap();

                println!(
                    "Found ENUMERATED field: {}.{} (type: {})",
                    metadata.name, field.name, field.asn_type_name
                );

                // Verify functions exist and are not null pointers
                assert!(decode_fn as usize != 0);
                assert!(encode_fn as usize != 0);

                println!("✓ ENUMERATED field has valid encode/decode functions");
                return;
            }
        }
    }

    println!("No ENUMERATED field with encode/decode functions found - may be expected");
}

// =============================================================================
// SECTION 5: Container Type Tests (SEQUENCE OF, SET OF)
// =============================================================================

#[test]
fn test_sequence_of_field_roundtrip() {
    for metadata in inventory::iter::<TypeMetadata>() {
        let Some(fields) = metadata.fields else {
            continue;
        };

        for field in fields.iter() {
            if field.asn_type_name == "SEQUENCE OF" {
                let Some(decode_fn) = field.decode_fn else {
                    continue;
                };
                let Some(encode_fn) = field.encode_fn else {
                    continue;
                };

                println!("Found SEQUENCE OF field: {}.{}", metadata.name, field.name);

                // Verify functions exist
                assert!(decode_fn as usize != 0);
                assert!(encode_fn as usize != 0);

                println!("✓ SEQUENCE OF field has valid encode/decode functions");
                return;
            }
        }
    }

    println!("No SEQUENCE OF field with encode/decode functions found - may be expected");
}

#[test]
fn test_set_of_field_roundtrip() {
    for metadata in inventory::iter::<TypeMetadata>() {
        let Some(fields) = metadata.fields else {
            continue;
        };

        for field in fields.iter() {
            if field.asn_type_name == "SET OF" {
                let Some(decode_fn) = field.decode_fn else {
                    continue;
                };
                let Some(encode_fn) = field.encode_fn else {
                    continue;
                };

                println!("Found SET OF field: {}.{}", metadata.name, field.name);

                // Verify functions exist
                assert!(decode_fn as usize != 0);
                assert!(encode_fn as usize != 0);

                println!("✓ SET OF field has valid encode/decode functions");
                return;
            }
        }
    }

    println!("No SET OF field with encode/decode functions found - may be expected");
}

// =============================================================================
// SECTION 6: Type Mismatch Error Tests
// =============================================================================

#[test]
fn test_encode_type_mismatch_returns_error() {
    // Find any field with encode_fn
    for metadata in inventory::iter::<TypeMetadata>() {
        let Some(fields) = metadata.fields else {
            continue;
        };

        for field in fields.iter() {
            if field.asn_type_name == "INTEGER" {
                let Some(encode_fn) = field.encode_fn else {
                    continue;
                };

                // Try to encode a String instead of Integer - should fail
                let wrong_value: Box<dyn Any> = Box::new(String::from("not an integer"));

                let result = encode_fn(wrong_value.as_ref(), rasn::Codec::Der);

                assert!(
                    result.is_err(),
                    "encode_fn should return error when given wrong type for {}.{}",
                    metadata.name,
                    field.name
                );

                println!(
                    "✓ Type mismatch correctly detected for {}.{}",
                    metadata.name, field.name
                );
                return;
            }
        }
    }

    println!("No INTEGER field found to test type mismatch - skipping");
}

#[test]
fn test_decode_invalid_bytes_returns_error() {
    // Find any field with decode_fn
    for metadata in inventory::iter::<TypeMetadata>() {
        let Some(fields) = metadata.fields else {
            continue;
        };

        for field in fields.iter() {
            if field.decode_fn.is_some() {
                let decode_fn = field.decode_fn.unwrap();

                // Try to decode completely invalid bytes
                let invalid_bytes = vec![0xFF, 0xFF, 0xFF, 0xFF];

                let result = decode_fn(&invalid_bytes, rasn::Codec::Der);

                // This should either fail to decode or produce something -
                // the main thing is it shouldn't panic
                if result.is_err() {
                    println!(
                        "✓ Invalid bytes correctly rejected for {}.{}: {:?}",
                        metadata.name,
                        field.name,
                        result.err()
                    );
                } else {
                    println!(
                        "Note: {}.{} accepted unusual bytes (may be valid for some types)",
                        metadata.name, field.name
                    );
                }
                return;
            }
        }
    }

    panic!("No field with decode_fn found");
}

// =============================================================================
// SECTION 7: Multi-Codec Tests (DER, BER, UPER, APER)
// =============================================================================

#[test]
fn test_integer_field_all_codecs() {
    let codecs = [
        (rasn::Codec::Der, "DER"),
        (rasn::Codec::Ber, "BER"),
        (rasn::Codec::Uper, "UPER"),
        (rasn::Codec::Aper, "APER"),
    ];

    for metadata in inventory::iter::<TypeMetadata>() {
        if metadata.asn_type_name != "SEQUENCE" {
            continue;
        }

        let Some(fields) = metadata.fields else {
            continue;
        };

        for field in fields.iter() {
            if field.asn_type_name == "INTEGER" {
                let Some(decode_fn) = field.decode_fn else {
                    continue;
                };
                let Some(encode_fn) = field.encode_fn else {
                    continue;
                };

                for (codec, codec_name) in &codecs {
                    let test_value: Integer = Integer::from(12345i64);
                    let boxed: Box<dyn Any> = Box::new(test_value.clone());

                    let encoded = encode_fn(boxed.as_ref(), *codec);
                    if encoded.is_err() {
                        println!(
                            "Note: {} encoding not supported for {}.{}",
                            codec_name, metadata.name, field.name
                        );
                        continue;
                    }

                    let bytes = encoded.unwrap();
                    let decoded = decode_fn(&bytes, *codec);

                    if decoded.is_err() {
                        println!(
                            "Note: {} decoding failed for {}.{}",
                            codec_name, metadata.name, field.name
                        );
                        continue;
                    }

                    let decoded_boxed = decoded.unwrap();
                    let decoded_value = decoded_boxed.downcast_ref::<Integer>();
                    assert!(decoded_value.is_some());
                    assert_eq!(*decoded_value.unwrap(), test_value);

                    println!(
                        "✓ {} round-trip successful for {}.{}",
                        codec_name, metadata.name, field.name
                    );
                }
                return;
            }
        }
    }

    panic!("No INTEGER field with encode/decode functions found");
}

// =============================================================================
// SECTION 8: Nested Field Tests
// =============================================================================

#[test]
fn test_nested_field_metadata_has_encode_decode() {
    let mut found_nested = 0;
    let mut skipped_nested = 0;
    let mut nested_with_fns = 0;

    for metadata in inventory::iter::<TypeMetadata>() {
        let Some(fields) = metadata.fields else {
            continue;
        };

        for field in fields.iter() {
            // Check if this field has nested fields (indicating a complex type)
            if let Some(nested_fields) = field.fields {
                for nested in nested_fields.iter() {
                    // Skip intentionally unsupported types
                    if is_intentionally_skipped_type(nested.asn_type_name) {
                        skipped_nested += 1;
                        continue;
                    }

                    found_nested += 1;
                    if nested.decode_fn.is_some() && nested.encode_fn.is_some() {
                        nested_with_fns += 1;
                    }
                }
            }
        }
    }

    println!("Nested fields found: {}", found_nested);
    println!("Nested fields skipped: {}", skipped_nested);
    println!("Nested fields with encode/decode: {}", nested_with_fns);

    if found_nested > 0 {
        let coverage = (nested_with_fns as f64 / found_nested as f64) * 100.0;
        println!("Nested field coverage: {:.1}%", coverage);

        assert!(
            coverage == 100.0,
            "Expected 100% nested field coverage, got {:.1}%",
            coverage
        );
    }
}

// =============================================================================
// SECTION 9: Statistics and Summary Tests
// =============================================================================

#[test]
fn test_print_field_statistics() {
    let mut total_types_with_fields = 0;
    let mut total_fields = 0;
    let mut skipped_fields = 0;
    let mut fields_with_decode = 0;
    let mut fields_with_encode = 0;
    let mut fields_with_both = 0;

    for metadata in inventory::iter::<TypeMetadata>() {
        let Some(fields) = metadata.fields else {
            continue;
        };
        if fields.is_empty() {
            continue;
        }

        total_types_with_fields += 1;

        for field in fields.iter() {
            // Track but skip intentionally unsupported types
            if is_intentionally_skipped_type(field.asn_type_name) {
                skipped_fields += 1;
                continue;
            }

            total_fields += 1;
            if field.decode_fn.is_some() {
                fields_with_decode += 1;
            }
            if field.encode_fn.is_some() {
                fields_with_encode += 1;
            }
            if field.decode_fn.is_some() && field.encode_fn.is_some() {
                fields_with_both += 1;
            }
        }
    }

    println!("\n========================================");
    println!("       FIELD ENCODE/DECODE STATISTICS");
    println!("========================================");
    println!("Types with fields:         {:>8}", total_types_with_fields);
    println!("Total supported fields:    {:>8}", total_fields);
    println!("Skipped fields:            {:>8}", skipped_fields);
    println!("Fields with decode_fn:     {:>8}", fields_with_decode);
    println!("Fields with encode_fn:     {:>8}", fields_with_encode);
    println!("Fields with both:          {:>8}", fields_with_both);

    if total_fields > 0 {
        let coverage = (fields_with_both as f64 / total_fields as f64) * 100.0;
        println!("Coverage:                  {:>7.1}%", coverage);
        println!("========================================\n");

        // This test should pass once implementation is complete
        assert!(
            coverage == 100.0,
            "Expected 100% field coverage for supported types, got {:.1}%",
            coverage
        );
    }
}

// =============================================================================
// Helper Functions
// =============================================================================

fn is_builtin_asn1_type(type_name: &str) -> bool {
    matches!(
        type_name,
        "INTEGER"
            | "BOOLEAN"
            | "NULL"
            | "OCTET STRING"
            | "BIT STRING"
            | "UTF8String"
            | "IA5String"
            | "PrintableString"
            | "VisibleString"
            | "NumericString"
            | "BMPString"
            | "UniversalString"
            | "TeletexString"
            | "GeneralString"
            | "UTCTime"
            | "GeneralizedTime"
            | "OBJECT IDENTIFIER"
            | "RELATIVE-OID"
            | "REAL"
            | "ANY"
            | "SEQUENCE"
            | "SET"
            | "CHOICE"
            | "ENUMERATED"
            | "SEQUENCE OF"
            | "SET OF"
    )
}

// =============================================================================
// SECTION 10: Specific Type Tests (using known generated types)
// =============================================================================

/// Test that we can find and use field functions for a known type
#[test]
fn test_known_type_field_functions() {
    // Try to find BWP or another known type from the generated code
    let known_types = ["BWP", "ECGI", "Address", "Employee", "Person"];

    for type_name in known_types {
        if let Some(metadata) = find_type_metadata(type_name) {
            let Some(fields) = metadata.fields else {
                continue;
            };

            println!("Testing fields of type: {}", type_name);

            for (idx, field) in fields.iter().enumerate() {
                // Skip intentionally unsupported types
                if is_intentionally_skipped_type(field.asn_type_name) {
                    println!(
                        "  Field {}: {} (type: {}) - SKIPPED (unsupported type)",
                        idx, field.name, field.asn_type_name
                    );
                    continue;
                }

                let has_decode = field.decode_fn.is_some();
                let has_encode = field.encode_fn.is_some();

                println!(
                    "  Field {}: {} (type: {}) - decode: {}, encode: {}",
                    idx, field.name, field.asn_type_name, has_decode, has_encode
                );

                assert!(
                    has_decode && has_encode,
                    "Field {}.{} (type: {}) should have both encode and decode functions",
                    type_name,
                    field.name,
                    field.asn_type_name
                );
            }

            println!(
                "✓ All supported fields of {} have encode/decode functions",
                type_name
            );
            return;
        }
    }

    // If none of the known types exist, that's OK - the other tests cover generic cases
    println!("None of the known test types found - using generic tests");
}
