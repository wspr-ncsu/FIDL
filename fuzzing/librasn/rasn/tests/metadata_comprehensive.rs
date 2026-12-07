// Comprehensive metadata extraction tests
// Include inventory submissions so they are in the same test binary
mod generated_metadata;
use rasn::types::{Constraint, TypeMetadata, FieldOptionality};

// Note: This test file expects generated test data that may not be available.
// Tests will be skipped if types are not found in inventory.

#[test]
fn test_value_constraint_simple() {
    let metadata = find_type("SimpleInt").expect("SimpleInt not found");
    assert_eq!(metadata.asn_type_name, "INTEGER");
    assert!(!metadata.is_extensible);

    // Should have a value constraint (0..100)
    let value_constraints: Vec<_> = metadata.constraints.iter()
        .filter_map(|c| if let Constraint::Value(v) = c { Some(v) } else { None })
        .collect();

    assert_eq!(value_constraints.len(), 1);
    let value = &value_constraints[0];
    assert!(!value.extensible.is_some(), "Should not be extensible");

    // Check range
    match *value.constraint {
        rasn::types::constraints::Bounded::Range { start, end } => {
            assert_eq!(start, Some(0));
            assert_eq!(end, Some(100));
        }
        _ => panic!("Expected range constraint"),
    }
}

#[test]
fn test_value_constraint_extensible() {
    let metadata = find_type("ExtInt").expect("ExtInt not found");
    assert_eq!(metadata.asn_type_name, "INTEGER");

    // Should have extensible value constraint
    let value_constraints: Vec<_> = metadata.constraints.iter()
        .filter_map(|c| if let Constraint::Value(v) = c { Some(v) } else { None })
        .collect();

    assert_eq!(value_constraints.len(), 1);
    let value = &value_constraints[0];
    assert!(value.extensible.is_some(), "Should be extensible with ... marker");
}

#[test]
fn test_size_constraint() {
    let metadata = find_type("FixedSize").expect("FixedSize not found");
    assert_eq!(metadata.asn_type_name, "UTF8String");

    // Should have size constraint (SIZE 10)
    let size_constraints: Vec<_> = metadata.constraints.iter()
        .filter_map(|c| if let Constraint::Size(s) = c { Some(s) } else { None })
        .collect();

    assert_eq!(size_constraints.len(), 1);
    let size = &size_constraints[0];

    match *size.constraint {
        rasn::types::constraints::Bounded::Single(s) => {
            assert_eq!(s, 10);
        }
        _ => panic!("Expected single size constraint"),
    }
}

#[test]
fn test_pattern_constraint() {
    let metadata = find_type("Email").expect("Email not found");
    assert_eq!(metadata.asn_type_name, "UTF8String");

    // Should have pattern constraint
    let pattern_constraints: Vec<_> = metadata.constraints.iter()
        .filter_map(|c| if let Constraint::Pattern(p) = c { Some(p) } else { None })
        .collect();

    assert_eq!(pattern_constraints.len(), 1);
    assert!(pattern_constraints[0].pattern.contains("@"));
}

#[test]
fn test_user_defined_constraint() {
    let metadata = find_type("Prime").expect("Prime not found");
    assert_eq!(metadata.asn_type_name, "INTEGER");

    // Should have user-defined constraint
    let user_def_constraints: Vec<_> = metadata.constraints.iter()
        .filter_map(|c| if let Constraint::Containing(u) = c { Some(u) } else { None })
        .collect();

    assert_eq!(user_def_constraints.len(), 1);
}

#[test]
fn test_containing_constraint() {
    let metadata = find_type("Encoded").expect("Encoded not found");
    assert_eq!(metadata.asn_type_name, "OCTET STRING");

    // Should have CONTAINING constraint
    let containing_constraints: Vec<_> = metadata.constraints.iter()
        .filter_map(|c| if let Constraint::Containing(cont) = c { Some(cont) } else { None })
        .collect();

    assert_eq!(containing_constraints.len(), 1);
    match containing_constraints[0] {
        rasn::types::ContainingConstraint::Containing(type_name) => {
            assert_eq!(*type_name, "Person");
        }
        _ => panic!("Expected Containing variant"),
    }
}

#[test]
fn test_sequence_field_constraints() {
    let metadata = find_type("Person").expect("Person not found");
    assert_eq!(metadata.asn_type_name, "SEQUENCE");

    let fields = metadata.fields.expect("Person should have fields");

    // Check name field has size constraint
    let name_field = fields.iter().find(|f| f.name == "name").expect("name field not found");
    assert_eq!(name_field.asn_type_name, "UTF8String");

    let size_constraints: Vec<_> = name_field.constraints.iter()
        .filter_map(|c| if let Constraint::Size(s) = c { Some(s) } else { None })
        .collect();
    assert_eq!(size_constraints.len(), 1);

    let value = size_constraints[0];

    match *value.constraint {
        rasn::types::constraints::Bounded::Range { start, end } => {
            assert_eq!(start, Some(1));
            assert_eq!(end, Some(10));
        }
        _ => panic!("Expected range constraint"),
    }

    // Check age field has value constraint
    let age_field = fields.iter().find(|f| f.name == "age").expect("age field not found");
    assert_eq!(age_field.asn_type_name, "INTEGER");

    let value_constraints: Vec<_> = age_field.constraints.iter()
        .filter_map(|c| if let Constraint::Value(v) = c { Some(v) } else { None })
        .collect();
    assert_eq!(value_constraints.len(), 1);

    let value = &value_constraints[0];
    match *value.constraint {
        rasn::types::constraints::Bounded::Range { start, end } => {
            assert_eq!(start, Some(0));
            assert_eq!(end, Some(100));
        }
        _ => panic!("Expected range constraint"),
    }
}

#[test]
fn test_optional_field() {
    let metadata = find_type("Person").expect("Person not found");
    let fields = metadata.fields.expect("Person should have fields");

    let email_field = fields.iter().find(|f| f.name == "email").expect("email field not found");
    assert!(matches!(email_field.optionality, FieldOptionality::Optional));
    assert!(email_field.is_optional());
}

#[test]
fn test_choice_field_constraints() {
    let metadata = find_type("ContactMethod").expect("ContactInfo not found");
    assert_eq!(metadata.asn_type_name, "CHOICE");

    let fields = metadata.fields.expect("ContactInfo should have fields");

    // Phone field should not have size constraint
    let phone_field = fields.iter().find(|f| f.name == "phone").expect("phone field not found");
    let size_constraints: Vec<_> = phone_field.constraints.iter()
        .filter_map(|c| if let Constraint::Size(s) = c { Some(s) } else { None })
        .collect();
    assert!(size_constraints.len() == 0);
}

#[test]
fn test_enumerated_extensibility() {
    let metadata = find_type("Status").expect("Status not found");
    assert_eq!(metadata.asn_type_name, "ENUMERATED");
    assert!(metadata.is_extensible, "Status should be extensible with ...");
}

// Helper function to find a type in the inventory
fn find_type(name: &str) -> Option<&'static TypeMetadata> {
    inventory::iter::<TypeMetadata>()
        .find(|m| m.name == name)
}
