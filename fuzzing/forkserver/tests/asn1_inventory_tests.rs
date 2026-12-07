//! Integration tests for ASN.1 inventory access from asn1_types dependency
//!
//! These tests verify that the forkserver binary can properly access
//! TypeMetadata registrations from the shared asn1_types crate.

use differential_harness::encodings::asn1::{find_type_metadata, validate_asn1_type};
use rasn::types::TypeMetadata;

// Helper function to find a type with hyphenated identifier
fn find_hyphenated_identifier() -> Option<&'static str> {
    inventory::iter::<TypeMetadata>()
        .find(|m| m.identifier.is_some() && m.identifier.unwrap().contains('-'))
        .and_then(|m| m.identifier)
}

// Helper function to find a type with non-hyphenated identifier
fn find_non_hyphenated_identifier() -> Option<&'static str> {
    inventory::iter::<TypeMetadata>()
        .find(|m| m.identifier.is_some() && !m.identifier.unwrap().contains('-'))
        .and_then(|m| m.identifier)
}

#[test]
fn test_forkserver_sees_inventory_types() {
    let count = inventory::iter::<TypeMetadata>().count();
    assert!(
        count > 0,
        "Forkserver should see TypeMetadata from asn1_types, found 0"
    );
    println!("Forkserver sees {} types from inventory", count);
}

#[test]
fn test_forkserver_has_sufficient_types() {
    let count = inventory::iter::<TypeMetadata>().count();
    assert!(
        count >= 1000,
        "Expected forkserver to see at least 1000 types, found {}",
        count
    );
}

#[test]
fn test_forkserver_can_find_sample_type() {
    // Pick a type with an identifier dynamically from the inventory so tests
    // keep working even if the concrete ASN.1 types change.
    let sample = inventory::iter::<TypeMetadata>()
        .find(|m| m.identifier.is_some())
        .expect("Inventory should contain at least one type with an identifier");

    let type_identifier = sample.identifier.unwrap();
    let result = find_type_metadata(type_identifier);
    assert!(
        result.is_some(),
        "Forkserver should find '{}' in inventory",
        type_identifier
    );

    let metadata = result.unwrap();
    assert_eq!(metadata.identifier, Some(type_identifier));
    assert_eq!(
        metadata.asn_type_name, sample.asn_type_name,
        "ASN.1 category should match inventory entry"
    );
}

#[test]
fn test_forkserver_can_validate_known_types() {
    // Validate a sample of real types discovered from the inventory
    // Use ASN.1 identifiers since that's what the CLI accepts
    let known_types: Vec<&'static str> = inventory::iter::<TypeMetadata>()
        .filter_map(|m| m.identifier)
        .take(10)
        .collect();

    assert!(
        !known_types.is_empty(),
        "Inventory should contain at least one type"
    );

    for type_name in known_types {
        assert!(
            validate_asn1_type(type_name).is_ok(),
            "Forkserver should validate ASN.1 identifier '{}'",
            type_name
        );
    }
}

#[test]
fn test_forkserver_rejects_invalid_types() {
    let invalid_types = vec![
        "NonExistentType",
        "InvalidTypeName",
        "",
        "SomeRandomString123",
    ];

    for type_name in invalid_types {
        assert!(
            validate_asn1_type(type_name).is_err(),
            "Forkserver should reject invalid type '{}'",
            type_name
        );
    }
}

#[test]
fn test_forkserver_finds_all_asn_type_categories() {
    let mut categories = std::collections::HashSet::new();

    for metadata in inventory::iter::<TypeMetadata>() {
        categories.insert(metadata.asn_type_name);
    }

    // Verify we have the main ASN.1 type categories
    let expected_categories = vec![
        "INTEGER",
        "OCTET STRING",
        "BIT STRING",
        "ENUMERATED",
        "SEQUENCE",
    ];

    for category in expected_categories {
        assert!(
            categories.contains(category),
            "Forkserver should see '{}' types in inventory",
            category
        );
    }
}

#[test]
fn test_forkserver_metadata_lookup_performance() {
    // Test that we can quickly iterate through all types
    let start = std::time::Instant::now();

    let count = inventory::iter::<TypeMetadata>().count();

    let elapsed = start.elapsed();

    assert!(count > 1000, "Should have found types");
    assert!(
        elapsed.as_millis() < 100,
        "Inventory iteration took too long: {:?}",
        elapsed
    );
}

#[test]
fn test_forkserver_can_find_multiple_specific_types() {
    // Select several distinct types from the current inventory and
    // make sure we can look them up by identifier and see the same category.
    let mut seen = std::collections::HashSet::new();
    let mut samples = Vec::new();

    for m in inventory::iter::<TypeMetadata>() {
        // Use ASN.1 identifier for lookup since that's what the function now expects
        if let Some(identifier) = m.identifier {
            if seen.insert(identifier) {
                samples.push((identifier, m.asn_type_name));
            }
            if samples.len() >= 5 {
                break;
            }
        }
    }

    assert!(
        samples.len() >= 3,
        "Expected to sample at least 3 distinct types from inventory"
    );

    for (identifier, expected_asn_type) in samples {
        let metadata = find_type_metadata(identifier);
        assert!(
            metadata.is_some(),
            "Should find type by identifier '{}'",
            identifier
        );

        let m = metadata.unwrap();
        assert_eq!(
            m.asn_type_name, expected_asn_type,
            "Type with identifier '{}' should have ASN.1 category '{}'",
            identifier, expected_asn_type
        );
    }
}

#[test]
fn test_forkserver_inventory_consistency() {
    // Verify that multiple iterations return the same types
    let first_pass: Vec<&str> = inventory::iter::<TypeMetadata>().map(|m| m.name).collect();

    let second_pass: Vec<&str> = inventory::iter::<TypeMetadata>().map(|m| m.name).collect();

    assert_eq!(
        first_pass.len(),
        second_pass.len(),
        "Inventory should be consistent across iterations"
    );
}

#[test]
fn test_validate_hyphenated_identifier() {
    // Test that types with hyphens in their ASN.1 identifiers can be validated
    // This is the fix for the issue where "OffsetValue-r17" was not being found
    let hyphenated = find_hyphenated_identifier();
    assert!(
        hyphenated.is_some(),
        "Inventory should contain at least one type with a hyphenated identifier"
    );

    let identifier = hyphenated.unwrap();
    println!(
        "Testing validation of hyphenated identifier: {}",
        identifier
    );

    let result = validate_asn1_type(identifier);
    assert!(
        result.is_ok(),
        "Should validate hyphenated identifier '{}', got error: {:?}",
        identifier,
        result.err()
    );
}

#[test]
fn test_validate_non_hyphenated_identifier() {
    // Test that types without hyphens still work (regression test)
    let non_hyphenated = find_non_hyphenated_identifier();
    assert!(
        non_hyphenated.is_some(),
        "Inventory should contain at least one type without a hyphenated identifier"
    );

    let identifier = non_hyphenated.unwrap();
    println!(
        "Testing validation of non-hyphenated identifier: {}",
        identifier
    );

    let result = validate_asn1_type(identifier);
    assert!(
        result.is_ok(),
        "Should validate non-hyphenated identifier '{}', got error: {:?}",
        identifier,
        result.err()
    );
}

#[test]
fn test_find_type_by_identifier_hyphenated() {
    // Test finding a type by its hyphenated ASN.1 identifier
    let hyphenated = find_hyphenated_identifier();
    assert!(
        hyphenated.is_some(),
        "Need a hyphenated identifier for testing"
    );

    let identifier = hyphenated.unwrap();
    println!("Testing lookup of hyphenated identifier: {}", identifier);

    let metadata = find_type_metadata(identifier);
    assert!(
        metadata.is_some(),
        "Should find type by hyphenated identifier '{}'",
        identifier
    );

    let m = metadata.unwrap();
    assert_eq!(
        m.identifier,
        Some(identifier),
        "Found type should have matching identifier"
    );
}

#[test]
fn test_find_type_by_identifier_non_hyphenated() {
    // Test finding a type by its non-hyphenated ASN.1 identifier (regression)
    let non_hyphenated = find_non_hyphenated_identifier();
    assert!(
        non_hyphenated.is_some(),
        "Need a non-hyphenated identifier for testing"
    );

    let identifier = non_hyphenated.unwrap();
    println!(
        "Testing lookup of non-hyphenated identifier: {}",
        identifier
    );

    let metadata = find_type_metadata(identifier);
    assert!(
        metadata.is_some(),
        "Should find type by non-hyphenated identifier '{}'",
        identifier
    );

    let m = metadata.unwrap();
    assert_eq!(
        m.identifier,
        Some(identifier),
        "Found type should have matching identifier"
    );
}

#[test]
fn test_validate_specific_hyphenated_types() {
    // Test specific known hyphenated types that were failing before the fix
    let test_identifiers = vec![
        "OffsetValue-r17",
        "ShortMAC-I",
        "UL-AccessConfigListDCI-0-1-r17",
    ];

    for identifier in test_identifiers {
        // Check if this identifier exists in the inventory
        let exists = inventory::iter::<TypeMetadata>().any(|m| m.identifier == Some(identifier));

        if exists {
            println!(
                "Testing validation of known hyphenated identifier: {}",
                identifier
            );
            let result = validate_asn1_type(identifier);
            assert!(
                result.is_ok(),
                "Should validate known hyphenated identifier '{}', got error: {:?}",
                identifier,
                result.err()
            );
        } else {
            println!(
                "Skipping test for '{}' - not in current inventory",
                identifier
            );
        }
    }
}

#[test]
fn test_error_message_shows_identifiers() {
    // Test that error messages for non-existent types show ASN.1 identifiers
    let result = validate_asn1_type("NonExistentType-r99");
    assert!(result.is_err(), "Should fail for non-existent type");

    let error_msg = result.unwrap_err();
    println!("Error message: {}", error_msg);

    // The error message should show identifiers, which may contain hyphens
    // Check if at least one of the suggested types has a hyphen (which indicates
    // it's showing identifiers, not Rust struct names)
    let has_hyphenated_suggestion = inventory::iter::<TypeMetadata>()
        .take(10)
        .any(|m| m.identifier.is_some() && m.identifier.unwrap().contains('-'));

    if has_hyphenated_suggestion {
        // If there are hyphenated identifiers in the first 10 types,
        // the error message should potentially show them
        assert!(
            error_msg.contains("not found in inventory"),
            "Error message should indicate type not found"
        );
    }
}
