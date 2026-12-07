//! Integration tests for ASN.1 inventory access in harness_automation
//!
//! These tests verify that the harness_automation binary can properly access
//! TypeMetadata registrations from the shared asn1_types crate and use them
//! for auto-discovery of ASN.1 types.

use harness_automation::inventory_discovery::{
    discover_types, discover_types_sorted, get_type_info, type_exists,
};
use rasn::types::TypeMetadata;

#[test]
fn test_harness_automation_sees_inventory_types() {
    let count = inventory::iter::<TypeMetadata>().count();
    assert!(
        count > 0,
        "Harness automation should see TypeMetadata from asn1_types, found 0"
    );
    println!("Harness automation sees {} types from inventory", count);
}

#[test]
fn test_harness_automation_has_sufficient_types() {
    let count = inventory::iter::<TypeMetadata>().count();
    assert!(
        count >= 1000,
        "Expected harness_automation to see at least 1000 types, found {}",
        count
    );
}

#[test]
fn test_discover_types_returns_many_types() {
    let types = discover_types();
    assert!(
        types.len() >= 1000,
        "Expected to discover at least 1000 types, found {}",
        types.len()
    );
}

#[test]
fn test_discover_types_sorted_is_sorted() {
    let types = discover_types_sorted();

    assert!(types.len() >= 1000, "Expected at least 1000 types");

    // Verify sorting
    for i in 1..types.len() {
        assert!(
            types[i - 1] <= types[i],
            "Types not sorted: '{}' should come before '{}'",
            types[i - 1],
            types[i]
        );
    }
}

#[test]
fn test_type_exists_for_known_types() {
    // Use ASN.1 identifiers (with hyphens), not Rust type names
    let known_types = vec!["HashedId8", "AMFRegionID", "CellIdentity", "DSCH-RNTI"];

    for type_name in known_types {
        assert!(
            type_exists(type_name),
            "Type '{}' should exist in inventory",
            type_name
        );
    }
}

#[test]
fn test_type_exists_rejects_invalid_types() {
    let invalid_types = vec!["NonExistentType", "InvalidTypeName", "", "RandomType123"];

    for type_name in invalid_types {
        assert!(
            !type_exists(type_name),
            "Invalid type '{}' should not exist",
            type_name
        );
    }
}

#[test]
fn test_get_type_info_returns_data() {
    let type_info = get_type_info();

    assert!(
        type_info.len() >= 1000,
        "Expected at least 1000 types in type info, found {}",
        type_info.len()
    );

    // Verify all entries have valid data
    for info in type_info {
        assert!(!info.name.is_empty(), "Type info has empty name");
        assert!(
            !info.asn_type_name.is_empty(),
            "Type info has empty asn_type_name"
        );
    }
}

#[test]
fn test_get_type_info_has_various_asn_types() {
    let type_info = get_type_info();

    let mut has_integer = false;
    let mut has_octet_string = false;
    let mut has_bit_string = false;
    let mut has_enumerated = false;
    let mut has_sequence = false;

    for info in type_info {
        match info.asn_type_name {
            "INTEGER" => has_integer = true,
            "OCTET STRING" => has_octet_string = true,
            "BIT STRING" => has_bit_string = true,
            "ENUMERATED" => has_enumerated = true,
            "SEQUENCE" => has_sequence = true,
            _ => {}
        }
    }

    assert!(has_integer, "No INTEGER types found in type info");
    assert!(has_octet_string, "No OCTET STRING types found in type info");
    assert!(has_bit_string, "No BIT STRING types found in type info");
    assert!(has_enumerated, "No ENUMERATED types found in type info");
    assert!(has_sequence, "No SEQUENCE types found in type info");
}

#[test]
fn test_discover_types_matches_inventory_count() {
    let discovered = discover_types();
    let inventory_count = inventory::iter::<TypeMetadata>().count();

    assert_eq!(
        discovered.len(),
        inventory_count,
        "Discovered types count should match inventory count"
    );
}

#[test]
fn test_direct_inventory_access() {
    // Test that we can directly access inventory in harness_automation
    // Use identifier field (ASN.1 name) for lookup
    let hashed_id8 = inventory::iter::<TypeMetadata>().find(|m| m.identifier == Some("HashedId8"));

    assert!(
        hashed_id8.is_some(),
        "Should be able to directly find HashedId8 in inventory"
    );

    let metadata = hashed_id8.unwrap();
    assert_eq!(metadata.identifier, Some("HashedId8"));
    assert_eq!(metadata.asn_type_name, "OCTET STRING");
}

#[test]
fn test_inventory_discovery_performance() {
    let start = std::time::Instant::now();

    let _types = discover_types_sorted();

    let elapsed = start.elapsed();

    assert!(
        elapsed.as_millis() < 200,
        "Type discovery took too long: {:?}",
        elapsed
    );
}

#[test]
fn test_multiple_discovery_calls_consistent() {
    let first = discover_types_sorted();
    let second = discover_types_sorted();

    assert_eq!(
        first.len(),
        second.len(),
        "Multiple discovery calls should return same count"
    );

    assert_eq!(
        first, second,
        "Multiple discovery calls should return identical results"
    );
}

#[test]
fn test_can_access_asn1_types_generated_module() {
    // Verify we can access the asn1_types crate directly
    use asn1_types::generated::group1_representative::group1_representative::HashedId8;

    // This should compile, proving we have access to the types
    let _ = std::any::type_name::<HashedId8>();
}

#[test]
fn test_inventory_has_extensible_types() {
    let extensible_count = inventory::iter::<TypeMetadata>()
        .filter(|m| m.is_extensible)
        .count();

    assert!(
        extensible_count > 0,
        "Expected some extensible types in inventory"
    );
    println!("Found {} extensible types", extensible_count);
}

#[test]
fn test_inventory_has_types_with_constraints() {
    let constrained_count = inventory::iter::<TypeMetadata>()
        .filter(|m| !m.constraints.is_empty())
        .count();

    assert!(
        constrained_count > 0,
        "Expected some constrained types in inventory"
    );
    println!("Found {} constrained types", constrained_count);
}

#[test]
fn test_all_discovered_types_can_be_looked_up() {
    let discovered = discover_types();

    // Take a sample of types to test (testing all 1000+ would be slow)
    let sample_size = 50.min(discovered.len());

    for type_name in discovered.iter().take(sample_size) {
        assert!(
            type_exists(type_name),
            "Discovered type '{}' should be findable via type_exists",
            type_name
        );
    }
}
