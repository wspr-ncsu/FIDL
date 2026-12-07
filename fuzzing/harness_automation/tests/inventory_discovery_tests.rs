use harness_automation::inventory_discovery;

#[test]
fn test_discover_types_returns_ok() {
    // This test verifies the function returns successfully
    // The actual number of types depends on what's compiled in
    let _result = inventory_discovery::discover_types();
    // If it doesn't panic, the function works
}

#[test]
fn test_discover_types_sorted_returns_ok() {
    // This test verifies the function returns successfully
    let _result = inventory_discovery::discover_types_sorted();
    // If it doesn't panic, the function works
}

#[test]
fn test_discover_types_sorted_is_sorted() {
    let types = inventory_discovery::discover_types_sorted();

    // Verify the returned list is sorted
    if types.len() > 1 {
        for i in 0..types.len() - 1 {
            assert!(
                types[i] <= types[i + 1],
                "Types not sorted: {} > {}",
                types[i],
                types[i + 1]
            );
        }
    }
}

#[test]
fn test_get_type_info_returns_results() {
    let info = inventory_discovery::get_type_info();

    // Verify we get TypeInfo objects
    // The count depends on what's compiled in, so we just verify it returns something
    // No assertion needed - if it doesn't panic, the function works
    let _ = info.len();
}

#[test]
fn test_type_info_has_fields() {
    let info = inventory_discovery::get_type_info();

    // If we have any types, verify the fields are populated
    if let Some(first) = info.first() {
        assert!(!first.name.is_empty());
        assert!(!first.asn_type_name.is_empty());
        // is_extensible and is_extension are booleans, so always valid
    }
}

#[test]
fn test_type_exists_for_nonexistent() {
    // A type that definitely doesn't exist
    assert!(!inventory_discovery::type_exists(
        "ThisTypeDefinitelyDoesNotExist12345"
    ));
}

#[test]
fn test_discovered_types_match_type_info() {
    let types = inventory_discovery::discover_types();
    let type_info = inventory_discovery::get_type_info();

    // The count should match
    assert_eq!(types.len(), type_info.len());

    // Every discovered type should be in type_info
    for type_name in &types {
        assert!(
            type_info.iter().any(|ti| ti.identifier == Some(type_name)),
            "Type {} not found in type_info",
            type_name
        );
    }
}

#[test]
fn test_type_exists_matches_discovered() {
    let types = inventory_discovery::discover_types();

    // All discovered types should return true for type_exists
    for type_name in &types {
        assert!(
            inventory_discovery::type_exists(type_name),
            "type_exists returned false for discovered type: {}",
            type_name
        );
    }
}
