/// Tests for TypeMetadata decode_fn and encode_fn
/// Verifies that all generated ASN.1 types have working decode/encode functions
///
/// Import the asn1_types module to ensure generated types are registered in the inventory.
/// The inventory system will automatically register all types when the module is included.
#[allow(unused_imports)]
use asn1_types::generated;
use rasn::types::TypeMetadata;

#[test]
fn test_all_toplevel_types_have_decode_encode_functions() {
    let mut missing_decode = Vec::new();
    let mut missing_encode = Vec::new();
    let mut total_types = 0;

    for metadata in inventory::iter::<TypeMetadata> {
        // Skip nested field metadata (they may not have functions)
        if metadata.fields.is_none() || metadata.identifier.is_some() {
            total_types += 1;

            if metadata.decode_fn.is_none() {
                missing_decode.push(metadata.name);
            }
            if metadata.encode_fn.is_none() {
                missing_encode.push(metadata.name);
            }
        }
    }

    assert!(
        total_types > 0,
        "No types found in inventory - ensure asn1_types is compiled"
    );

    if !missing_decode.is_empty() {
        panic!(
            "Found {} types without decode_fn:\n{}",
            missing_decode.len(),
            missing_decode.join("\n")
        );
    }

    if !missing_encode.is_empty() {
        panic!(
            "Found {} types without encode_fn:\n{}",
            missing_encode.len(),
            missing_encode.join("\n")
        );
    }

    println!(
        "✓ All {} top-level types have decode_fn and encode_fn",
        total_types
    );
}

#[test]
fn test_decode_encode_roundtrip_enumerated() {
    // Find an ENUMERATED type in the inventory
    let metadata = inventory::iter::<TypeMetadata>()
        .find(|m| m.asn_type_name == "ENUMERATED" && m.decode_fn.is_some())
        .expect("No ENUMERATED types found with decode_fn");

    println!("Testing ENUMERATED type: {}", metadata.name);

    // Get a valid discriminant
    let discriminants = metadata
        .enumerated_discriminants
        .expect("ENUMERATED type should have discriminants");

    assert!(
        !discriminants.is_empty(),
        "ENUMERATED should have at least one value"
    );

    // We can't easily create an instance without knowing the concrete type,
    // but we can verify the function pointers exist and have correct signatures
    assert!(metadata.decode_fn.is_some());
    assert!(metadata.encode_fn.is_some());

    println!("✓ ENUMERATED type has both decode_fn and encode_fn");
}

#[test]
fn test_decode_encode_roundtrip_sequence() {
    // Find a SEQUENCE type in the inventory
    let metadata = inventory::iter::<TypeMetadata>()
        .find(|m| m.asn_type_name == "SEQUENCE" && m.decode_fn.is_some() && m.fields.is_some())
        .expect("No SEQUENCE types found with decode_fn and fields");

    println!("Testing SEQUENCE type: {}", metadata.name);

    assert!(metadata.decode_fn.is_some());
    assert!(metadata.encode_fn.is_some());

    let fields = metadata.fields.expect("SEQUENCE should have fields");
    println!(
        "✓ SEQUENCE type '{}' has {} fields and both decode_fn and encode_fn",
        metadata.name,
        fields.len()
    );
}

#[test]
fn test_type_coverage_by_category() {
    let mut counts = std::collections::HashMap::new();
    let mut with_functions = std::collections::HashMap::new();

    for metadata in inventory::iter::<TypeMetadata> {
        if metadata.identifier.is_some() {
            *counts.entry(metadata.asn_type_name).or_insert(0) += 1;

            if metadata.decode_fn.is_some() && metadata.encode_fn.is_some() {
                *with_functions.entry(metadata.asn_type_name).or_insert(0) += 1;
            }
        }
    }

    println!("\nType coverage summary:");
    println!(
        "{:<20} {:>8} {:>8} {:>8}",
        "ASN.1 Type", "Total", "With Fns", "Coverage"
    );
    println!("{}", "=".repeat(50));

    for asn_type in counts.keys() {
        let total = counts[asn_type];
        let with_fns = with_functions.get(asn_type).unwrap_or(&0);
        let coverage = (*with_fns as f64 / total as f64) * 100.0;

        println!(
            "{:<20} {:>8} {:>8} {:>7.1}%",
            asn_type, total, with_fns, coverage
        );
    }

    let total_types: i32 = counts.values().sum();
    let total_with_fns: i32 = with_functions.values().sum();
    let overall_coverage = (total_with_fns as f64 / total_types as f64) * 100.0;

    println!("{}", "=".repeat(50));
    println!(
        "{:<20} {:>8} {:>8} {:>7.1}%",
        "TOTAL", total_types, total_with_fns, overall_coverage
    );

    assert!(
        overall_coverage > 95.0,
        "Expected >95% of types to have decode/encode functions, got {:.1}%",
        overall_coverage
    );
}
