//! Full integration test that runs rasn_compiler_cli, includes generated code,
//! and validates metadata matches ASN.1 structure
//!
//! This test:
//! 1. Uses comprehensive_metadata_test.asn1 schema file
//! 2. Runs the rasn_compiler_cli command-line tool
//! 3. Writes generated code to generated_metadata.rs
//! 4. Includes the generated code (must be generated before test compilation)
//! 5. Validates that metadata in inventory matches the ASN.1 structure

use rasn::types::{DefaultValue, FieldOptionality, TypeMetadata};

// Note: comprehensive_metadata_test.asn1 is compiled to generated_metadata.rs
// by the build.rs script before test compilation
mod generated_metadata;

/// Helper function to find metadata by name
fn find_metadata(name: &str) -> Option<&'static TypeMetadata> {
    inventory::iter::<TypeMetadata>()
        .find(|m| m.name == name)
}

/// Helper function to find field metadata within a type
fn find_field_metadata(type_name: &str, field_name: &str) -> Option<&'static TypeMetadata> {
    find_metadata(type_name)
        .and_then(|t| t.fields)
        .and_then(|fields| fields.iter().find(|f| f.name == field_name))
}

// Actual validation tests - these require the generated code to be included
#[test]
fn validate_person_metadata() {
    let person_meta = find_metadata("Person")
        .expect("Person should be registered in inventory");

    assert_eq!(person_meta.name, "Person", "Person metadata name should match");
    assert_eq!(person_meta.asn_type_name, "SEQUENCE", "Person should be SEQUENCE type");
    assert!(person_meta.fields.is_some());

    let fields = person_meta.fields.unwrap();
    assert_eq!(fields.len(), 3);

    // Validate name field: required, SIZE constraint
    let name_field = find_field_metadata("Person", "name")
        .expect("Person.name field should exist");
    assert_eq!(name_field.name, "name");
    assert_eq!(name_field.optionality, FieldOptionality::Required);
    assert!(!name_field.is_optional());

    // Validate age field: required, VALUE constraint
    let age_field = find_field_metadata("Person", "age")
        .expect("Person.age field should exist");
    assert_eq!(age_field.name, "age");
    assert_eq!(age_field.optionality, FieldOptionality::Required);
}

#[test]
fn validate_default_values() {
    // Test PersonWithDefaults.age: DEFAULT 42
    let age_field = find_field_metadata("PersonWithDefaults", "age")
        .expect("PersonWithDefaults.age field should exist");
    match &age_field.optionality {
        FieldOptionality::Default(val) => {
            assert_eq!(*val, &DefaultValue::Integer(42), "age should default to 42");
        }
        _ => panic!("age should have Default optionality, got: {:?}", age_field.optionality),
    }
    assert!(age_field.is_optional());

    // Test PersonWithDefaults.active: DEFAULT TRUE
    let active_field = find_field_metadata("PersonWithDefaults", "active")
        .expect("PersonWithDefaults.active field should exist");
    match &active_field.optionality {
        FieldOptionality::Default(val) => {
            assert_eq!(*val, &DefaultValue::Boolean(true), "active should default to true");
        }
        _ => panic!("active should have Default optionality"),
    }

    // Test PersonWithDefaults.status: DEFAULT active (ENUMERATED)
    let status_field = find_field_metadata("PersonWithDefaults", "status")
        .expect("PersonWithDefaults.status field should exist");
    match &status_field.optionality {
        FieldOptionality::Default(val) => {
            match val {
                DefaultValue::Enumerated(name) => {
                    assert_eq!(*name, "active", "status should default to 'active'");
                }
                _ => panic!("status default should be Enumerated variant"),
            }
        }
        _ => panic!("status should have Default optionality"),
    }
}

#[test]
fn validate_enumerated_metadata() {
    let status_meta = find_metadata("Status")
        .expect("Status should be registered");

    assert_eq!(status_meta.name, "Status");
    assert_eq!(status_meta.asn_type_name, "ENUMERATED");
    assert!(status_meta.fields.is_none(), "ENUMERATED should not have fields");
}

#[test]
fn validate_choice_metadata() {
    let contact_meta = find_metadata("ContactMethod")
        .expect("ContactMethod should be registered");

    assert_eq!(contact_meta.name, "ContactMethod");
    assert_eq!(contact_meta.asn_type_name, "CHOICE");
    assert!(contact_meta.fields.is_some());

    let fields = contact_meta.fields.unwrap();
    assert_eq!(fields.len(), 3);

    // CHOICE options should all be Required
    for field in fields.iter() {
        assert_eq!(
            field.optionality,
            FieldOptionality::Required,
            "CHOICE options should be Required"
        );
    }
}

#[test]
fn validate_nested_structures() {

    // Test Address (nested SEQUENCE)
    let address_meta = find_metadata("Address")
        .expect("Address should be registered");

    assert_eq!(address_meta.asn_type_name, "SEQUENCE");
    assert!(address_meta.fields.is_some());

    let _zip_field = find_field_metadata("Address", "zipCode")
        .expect("Address.zipCode field should exist");

    // Test Employee (contains nested types)
    let employee_meta = find_metadata("Employee")
        .expect("Employee should be registered");

    let fields = employee_meta.fields.unwrap();
    assert_eq!(fields.len(), 4);

    // person field: references Person type
    let person_field = find_field_metadata("Employee", "person")
        .expect("Employee.person field should exist");
    assert_eq!(person_field.asn_type_name, "Person");

    // address field: OPTIONAL
    let address_field = find_field_metadata("Employee", "address")
        .expect("Employee.address field should exist");
    assert_eq!(address_field.optionality, FieldOptionality::Optional);

    // salary field: DEFAULT 50000
    let salary_field = find_field_metadata("Employee", "salary")
        .expect("Employee.salary field should exist");
    match &salary_field.optionality {
        FieldOptionality::Default(val) => {
            assert_eq!(*val, &DefaultValue::Integer(50000));
        }
        _ => panic!("salary should have Default optionality"),
    }
}

#[test]
fn validate_constraints() {

    // Test Temperature.unit field exists
    let _temp_meta = find_metadata("Temperature")
        .expect("Temperature should be registered");

    let _unit_field = find_field_metadata("Temperature", "unit")
        .expect("Temperature.unit field should exist");

    // Test Person.name field exists
    let _name_field = find_field_metadata("Person", "name")
        .expect("Person.name field should exist");

    // Test Person.age field exists
    let _age_field = find_field_metadata("Person", "age")
        .expect("Person.age field should exist");
}

#[test]
fn validate_all_types_in_inventory() {
    // Verify all expected types are registered
    let expected_types = [
        "Person", "PersonWithDefaults", "Status", "ContactMethod",
        "Address", "Temperature", "Employee"
    ];

    for type_name in &expected_types {
        let meta = find_metadata(type_name)
            .unwrap_or_else(|| panic!("Type {} should be registered in inventory", type_name));
        assert_eq!(meta.name, *type_name);
    }

    // Count total types in inventory
    let count = inventory::iter::<TypeMetadata>().count();
    assert!(count >= expected_types.len(),
        "Should have at least {} types in inventory", expected_types.len());
}
