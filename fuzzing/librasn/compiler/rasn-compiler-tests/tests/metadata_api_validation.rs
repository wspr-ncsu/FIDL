//! Comprehensive API-based metadata validation tests
//!
//! This test suite validates the metadata generation by using the actual inventory API
//! that consumers would use. The ASN.1 code is generated at compile-time via build.rs
//! and included here. Tests loop through the inventory structure and validate actual
//! field values rather than doing string comparisons.
//!
//! Tests cover:
//! - Nested CHOICEs
//! - SEQUENCES with various constraints
//! - Optional and extensible fields
//! - Enumerated types
//! - Integer, string, and other constraints
//! - Default values

#![allow(non_camel_case_types, non_snake_case, dead_code, unused_imports)]

use rasn::types::{Constraint, TypeMetadata, FieldOptionality, DefaultValue, Integer};
use rasn::types::constraints::{Bounded, Value, Size};

// Include generated ASN.1 modules from build.rs
mod test_enumerated_inner {
    use rasn::prelude::*;
    include!(concat!(env!("OUT_DIR"), "/test_enumerated.rs"));
}
use test_enumerated_inner::test_enumerated;

mod test_integer_constraints_inner {
    use rasn::prelude::*;
    include!(concat!(env!("OUT_DIR"), "/test_integer_constraints.rs"));
}
use test_integer_constraints_inner::test_integer_constraints;

mod test_string_constraints_inner {
    use rasn::prelude::*;
    include!(concat!(env!("OUT_DIR"), "/test_string_constraints.rs"));
}
use test_string_constraints_inner::test_string_constraints;

#[allow(clippy::enum_variant_names)]
mod test_choice_inner {
    use rasn::prelude::*;
    include!(concat!(env!("OUT_DIR"), "/test_choice.rs"));
}
use test_choice_inner::test_choice;

mod test_sequence_inner {
    use rasn::prelude::*;
    include!(concat!(env!("OUT_DIR"), "/test_sequence.rs"));
}
use test_sequence_inner::test_sequence;

mod test_optionality_inner {
    use rasn::prelude::*;
    include!(concat!(env!("OUT_DIR"), "/test_optionality.rs"));
}
use test_optionality_inner::test_optionality;

mod test_defaults_inner {
    use rasn::prelude::*;
    include!(concat!(env!("OUT_DIR"), "/test_defaults.rs"));
}
use test_defaults_inner::test_defaults;

mod test_extensibility_inner {
    use rasn::prelude::*;
    include!(concat!(env!("OUT_DIR"), "/test_extensibility.rs"));
}
use test_extensibility_inner::test_extensibility;

mod test_nested_inner {
    use rasn::prelude::*;
    include!(concat!(env!("OUT_DIR"), "/test_nested.rs"));
}
use test_nested_inner::test_nested;

mod test_sequence_of_inner {
    use rasn::prelude::*;
    include!(concat!(env!("OUT_DIR"), "/test_sequence_of.rs"));
}
use test_sequence_of_inner::test_sequence_of;

mod test_comprehensive_inner {
    use rasn::prelude::*;
    include!(concat!(env!("OUT_DIR"), "/test_comprehensive.rs"));
}
use test_comprehensive_inner::test_comprehensive;

// ====================================================================================
// Helper Functions
// ====================================================================================

/// Find metadata by type name from inventory
fn find_metadata(name: &str) -> Option<&'static TypeMetadata> {
    inventory::iter::<TypeMetadata>()
        .find(|m| m.name == name)
}

/// Find field by name within a metadata's fields
fn find_field<'a>(metadata: &'a TypeMetadata, field_name: &str) -> Option<&'a TypeMetadata> {
    metadata.fields.and_then(|fields| fields.iter().find(|f| f.name == field_name))
}

/// Check if constraints contain a Value constraint
fn has_value_bounded(metadata: &TypeMetadata) -> bool {
    metadata.constraints.iter().any(|c| matches!(c, Constraint::Value(_)))
}

/// Check if constraints contain a Size constraint
fn has_size_bounded(metadata: &TypeMetadata) -> bool {
    metadata.constraints.iter().any(|c| matches!(c, Constraint::Size(_)))
}

/// Extract Value constraint's Bounded details if present
fn get_value_bounded(metadata: &TypeMetadata) -> Option<&Bounded<i128>> {
    metadata.constraints.iter().find_map(|c| {
        if let Constraint::Value(v) = c {
            // Value derefs to Bounded<i128>
            Some(&*v.constraint)
        } else {
            None
        }
    })
}

/// Extract Size constraint's Bounded details if present
fn get_size_bounded(metadata: &TypeMetadata) -> Option<&Bounded<usize>> {
    metadata.constraints.iter().find_map(|c| {
        if let Constraint::Size(s) = c {
            // Size derefs to Bounded<usize>
            Some(&*s.constraint)
        } else {
            None
        }
    })
}

// ====================================================================================
// ENUMERATED TYPES TESTS
// ====================================================================================

#[test]
fn test_enumerated_extensible() {
    // Use the generated module to ensure inventory is populated
    let _ = test_enumerated::Status::active;

    let metadata = find_metadata("Status")
        .expect("Status type should be registered in inventory");

    assert_eq!(metadata.asn_type_name, "ENUMERATED",
        "Status should be ENUMERATED type");
    assert!(metadata.is_extensible,
        "Status should be marked as extensible");
    assert!(matches!(metadata.optionality, FieldOptionality::Required),
        "Status should be Required");
}

#[test]
fn test_enumerated_non_extensible() {
    let _ = test_enumerated::Priority::low;

    let metadata = find_metadata("Priority")
        .expect("Priority type should be registered in inventory");

    assert_eq!(metadata.asn_type_name, "ENUMERATED");
    assert!(!metadata.is_extensible,
        "Priority should NOT be extensible");
}

#[test]
fn test_enumerated_simple() {
    let _ = test_enumerated::Color::red;

    let metadata = find_metadata("Color")
        .expect("Color type should be registered in inventory");

    assert_eq!(metadata.asn_type_name, "ENUMERATED");
    assert!(!metadata.is_extensible);
}

// ====================================================================================
// INTEGER CONSTRAINTS TESTS
// ====================================================================================

#[test]
fn test_integer_range_constraint() {
    let _ = test_integer_constraints::Age(0);

    let metadata = find_metadata("Age")
        .expect("Age type should be registered");

    assert_eq!(metadata.asn_type_name, "INTEGER");
    assert!(has_value_bounded(metadata), "Age should have Value constraint");

    let value_bounded = get_value_bounded(metadata)
        .expect("Age should have Value constraint");

    // Check that it's a range constraint
    if let Bounded::Range { start, end } = value_bounded {
        assert_eq!(start.unwrap(), 0, "Age range should start at 0");
        assert_eq!(end.unwrap(), 150, "Age range should end at 150");
    } else {
        panic!("Age constraint should be a Range, got {:?}", value_bounded);
    }
}

#[test]
fn test_integer_port_constraint() {
    let _ = test_integer_constraints::Port(8080);

    let metadata = find_metadata("Port")
        .expect("Port type should be registered");

    let value_bounded = get_value_bounded(metadata)
        .expect("Port should have Value constraint");

    if let Bounded::Range { start, end } = value_bounded {
        assert_eq!(start.unwrap(), 1, "Port range should start at 1");
        assert_eq!(end.unwrap(), 65535, "Port range should end at 65535");
    } else {
        panic!("Port constraint should be a Range");
    }
}

#[test]
fn test_integer_single_value_bounded() {
    let _ = test_integer_constraints::MagicNumber(42);

    let metadata = find_metadata("MagicNumber")
        .expect("MagicNumber type should be registered");

    let value_bounded = get_value_bounded(metadata)
        .expect("MagicNumber should have Value constraint");

    if let Bounded::Single(val) = value_bounded {
        assert_eq!(*val, 42, "MagicNumber should be constrained to 42");
    } else {
        panic!("MagicNumber constraint should be Single value");
    }
}

#[test]
fn test_integer_open_range_start() {
    let _ = test_integer_constraints::PositiveInt(Integer::from(100));

    let metadata = find_metadata("PositiveInt")
        .expect("PositiveInt type should be registered");

    let value_bounded = get_value_bounded(metadata)
        .expect("PositiveInt should have Value constraint");

    if let Bounded::Range { start: Some(start), end: None } = value_bounded {
        assert_eq!(*start, 1, "PositiveInt should start from 1");
    } else {
        panic!("PositiveInt constraint should be StartFrom (Range with no end)");
    }
}

// ====================================================================================
// STRING CONSTRAINTS TESTS
// ====================================================================================

#[test]
fn test_string_size_range_constraint() {
    let _ = test_string_constraints::Username(String::from("test"));

    let metadata = find_metadata("Username")
        .expect("Username type should be registered");

    assert_eq!(metadata.asn_type_name, "UTF8String");
    assert!(has_size_bounded(metadata), "Username should have Size constraint");

    let size_bounded = get_size_bounded(metadata)
        .expect("Username should have Size constraint");

    if let Bounded::Range { start, end } = size_bounded {
        assert_eq!(start.unwrap(), 3, "Username size should start at 3");
        assert_eq!(end.unwrap(), 32, "Username size should end at 32");
    } else {
        panic!("Username size constraint should be a Range");
    }
}

#[test]
fn test_string_size_single_constraint() {
    let _ = test_string_constraints::FixedCode(String::from("12345678"));

    let metadata = find_metadata("FixedCode")
        .expect("FixedCode type should be registered");

    let size_bounded = get_size_bounded(metadata)
        .expect("FixedCode should have Size constraint");

    if let Bounded::Single(size) = size_bounded {
        assert_eq!(*size, 8, "FixedCode should have size 8");
    } else {
        panic!("FixedCode size constraint should be Single value");
    }
}

// ====================================================================================
// CHOICE TYPES TESTS
// ====================================================================================

#[test]
fn test_simple_choice_structure() {
    let _ = test_choice::SimpleChoice::intValue(Integer::from(42));

    let metadata = find_metadata("SimpleChoice")
        .expect("SimpleChoice type should be registered");

    assert_eq!(metadata.asn_type_name, "CHOICE");

    let fields = metadata.fields.expect("SimpleChoice should have fields");
    assert_eq!(fields.len(), 3, "SimpleChoice should have 3 variants");

    // Check intValue variant
    let int_val = fields.iter().find(|f| f.name == "intValue" || f.name == "int_value")
        .expect("intValue variant should exist");
    assert_eq!(int_val.asn_type_name, "INTEGER");

    // Check stringValue variant
    let str_val = fields.iter().find(|f| f.name == "stringValue" || f.name == "string_value")
        .expect("stringValue variant should exist");
    assert_eq!(str_val.asn_type_name, "UTF8String");

    // Check boolValue variant
    let bool_val = fields.iter().find(|f| f.name == "boolValue" || f.name == "bool_value")
        .expect("boolValue variant should exist");
    assert_eq!(bool_val.asn_type_name, "BOOLEAN");
}

#[test]
fn test_nested_choice_structure() {
    let _ = test_choice::InnerChoice::num(Integer::from(42));

    // Check InnerChoice
    let inner = find_metadata("InnerChoice")
        .expect("InnerChoice should be registered");
    assert_eq!(inner.asn_type_name, "CHOICE");
    assert_eq!(inner.fields.unwrap().len(), 2);

    // Check MiddleChoice
    let middle = find_metadata("MiddleChoice")
        .expect("MiddleChoice should be registered");
    assert_eq!(middle.asn_type_name, "CHOICE");

    let fields = middle.fields.unwrap();

    // Check that MiddleChoice has a field referencing InnerChoice
    let inner_field = fields.iter().find(|f| f.name == "inner")
        .expect("MiddleChoice should have 'inner' field");
    assert_eq!(inner_field.asn_type_name, "InnerChoice",
        "Should reference InnerChoice by name, not expand it");
    assert!(inner_field.fields.is_none(),
        "Type reference should not have fields expanded");
}

#[test]
fn test_deeply_nested_choice() {
    let _ = test_choice::OuterChoice::direct(Integer::from(42));

    let outer = find_metadata("OuterChoice")
        .expect("OuterChoice should be registered");
    assert_eq!(outer.asn_type_name, "CHOICE");

    let fields = outer.fields.unwrap();

    // Check reference to MiddleChoice
    let middle_field = fields.iter().find(|f| f.name == "middle")
        .expect("OuterChoice should have 'middle' field");
    assert_eq!(middle_field.asn_type_name, "MiddleChoice");
    assert!(middle_field.fields.is_none(), "Should be a reference, not expanded");
}

#[test]
fn test_choice_with_constraints() {
    let _ = test_choice::ConstrainedChoice::smallInt(50);

    let metadata = find_metadata("ConstrainedChoice")
        .expect("ConstrainedChoice should be registered");

    let fields = metadata.fields.unwrap();

    // Check smallInt variant has constraints
    let small_int = fields.iter().find(|f| f.name == "smallInt" || f.name == "small_int")
        .expect("smallInt variant should exist");

    assert!(has_value_bounded(small_int), "smallInt should have Value constraint");

    let value_bounded = get_value_bounded(small_int).unwrap();
    if let Bounded::Range { start, end } = value_bounded {
        assert_eq!(start.unwrap(), 0);
        assert_eq!(end.unwrap(), 100);
    }

    // Check shortString variant has size constraints
    let short_str = fields.iter().find(|f| f.name == "shortString" || f.name == "short_string")
        .expect("shortString variant should exist");

    assert!(has_size_bounded(short_str), "shortString should have Size constraint");
}

// ====================================================================================
// SEQUENCE TYPES TESTS
// ====================================================================================

#[test]
fn test_sequence_with_constrained_fields() {
    let _ = test_sequence::Address {
        street: String::from("123 Main St"),
        city: String::from("Anytown"),
        zip_code: String::from("12345"),
        floor: 1,
    };

    let metadata = find_metadata("Address")
        .expect("Address should be registered");

    assert_eq!(metadata.asn_type_name, "SEQUENCE");

    let fields = metadata.fields.unwrap();
    assert_eq!(fields.len(), 4, "Address should have 4 fields");

    // Check street field
    let street = find_field(metadata, "street").expect("street field should exist");
    assert_eq!(street.asn_type_name, "UTF8String");
    assert!(has_size_bounded(street), "street should have Size constraint");
    assert!(matches!(street.optionality, FieldOptionality::Required));

    let size = get_size_bounded(street).unwrap();
    if let Bounded::Range { start, end } = size {
        assert_eq!(start.unwrap(), 1);
        assert_eq!(end.unwrap(), 100);
    }

    // Check floor field
    let floor = find_field(metadata, "floor").expect("floor field should exist");
    assert_eq!(floor.asn_type_name, "INTEGER");
    assert!(has_value_bounded(floor), "floor should have Value constraint");
}

#[test]
fn test_simple_sequence() {
    let _ = test_sequence::SimpleRecord {
        id: Integer::from(1),
        name: String::from("test"),
        active: true,
    };

    let metadata = find_metadata("SimpleRecord")
        .expect("SimpleRecord should be registered");

    let fields = metadata.fields.unwrap();
    assert_eq!(fields.len(), 3);

    // All fields should be required
    for field in fields {
        assert!(matches!(field.optionality, FieldOptionality::Required),
            "Field {} should be Required", field.name);
    }
}

// ====================================================================================
// OPTIONALITY TESTS
// ====================================================================================

#[test]
fn test_all_optional_fields() {
    let _ = test_optionality::Contact {
        email: None,
        phone: None,
        fax: None,
    };

    let metadata = find_metadata("Contact")
        .expect("Contact should be registered");

    let fields = metadata.fields.unwrap();
    assert_eq!(fields.len(), 3);

    // All fields should be optional
    for field in fields {
        assert!(matches!(field.optionality, FieldOptionality::Optional),
            "Field {} should be Optional", field.name);
    }
}

#[test]
fn test_mixed_optionality() {
    let _ = test_optionality::PersonInfo {
        name: String::from("John"),
        age: Integer::from(30),
        email: None,
        phone: None,
    };

    let metadata = find_metadata("PersonInfo")
        .expect("PersonInfo should be registered");

    let fields = metadata.fields.unwrap();
    assert_eq!(fields.len(), 4);

    // Check required fields
    let name = find_field(metadata, "name").unwrap();
    assert!(matches!(name.optionality, FieldOptionality::Required));

    let age = find_field(metadata, "age").unwrap();
    assert!(matches!(age.optionality, FieldOptionality::Required));

    // Check optional fields
    let email = find_field(metadata, "email").unwrap();
    assert!(matches!(email.optionality, FieldOptionality::Optional));

    let phone = find_field(metadata, "phone").unwrap();
    assert!(matches!(phone.optionality, FieldOptionality::Optional));
}

#[test]
fn test_optionality_counts() {
    let _ = test_optionality::MixedRecord {
        required1: String::from("test"),
        optional1: None,
        required2: Integer::from(42),
        optional2: None,
        required3: true,
    };

    let metadata = find_metadata("MixedRecord")
        .expect("MixedRecord should be registered");

    let fields = metadata.fields.unwrap();

    let required_count = fields.iter()
        .filter(|f| matches!(f.optionality, FieldOptionality::Required))
        .count();
    let optional_count = fields.iter()
        .filter(|f| matches!(f.optionality, FieldOptionality::Optional))
        .count();

    assert_eq!(required_count, 3, "Should have 3 required fields");
    assert_eq!(optional_count, 2, "Should have 2 optional fields");
}

// ====================================================================================
// DEFAULT VALUES TESTS
// ====================================================================================

#[test]
fn test_integer_defaults() {
    let _ = test_defaults::IntDefaults {
        port: Integer::from(8080),
        timeout: Integer::from(30),
        retries: Integer::from(3),
    };

    let metadata = find_metadata("IntDefaults")
        .expect("IntDefaults should be registered");

    // Check port default
    let port = find_field(metadata, "port").unwrap();
    if let FieldOptionality::Default(default_val) = &port.optionality {
        if let DefaultValue::Integer(val) = default_val {
            assert_eq!(*val, 8080, "port default should be 8080");
        } else {
            panic!("port default should be Integer");
        }
    } else {
        panic!("port should have Default optionality");
    }

    // Check timeout default
    let timeout = find_field(metadata, "timeout").unwrap();
    if let FieldOptionality::Default(DefaultValue::Integer(val)) = &timeout.optionality {
        assert_eq!(*val, 30, "timeout default should be 30");
    }

    // Check retries default
    let retries = find_field(metadata, "retries").unwrap();
    if let FieldOptionality::Default(DefaultValue::Integer(val)) = &retries.optionality {
        assert_eq!(*val, 3, "retries default should be 3");
    }
}

#[test]
fn test_string_defaults() {
    let _ = test_defaults::StringDefaults {
        hostname: String::from("localhost"),
        protocol: String::from("https"),
    };

    let metadata = find_metadata("StringDefaults")
        .expect("StringDefaults should be registered");

    // Check hostname default
    let hostname = find_field(metadata, "hostname").unwrap();
    if let FieldOptionality::Default(DefaultValue::String(val)) = &hostname.optionality {
        assert_eq!(*val, "localhost", "hostname default should be 'localhost'");
    } else {
        panic!("hostname should have String default");
    }

    // Check protocol default
    let protocol = find_field(metadata, "protocol").unwrap();
    if let FieldOptionality::Default(DefaultValue::String(val)) = &protocol.optionality {
        assert_eq!(*val, "https", "protocol default should be 'https'");
    }
}

#[test]
fn test_boolean_defaults() {
    let _ = test_defaults::BoolDefaults {
        enabled: true,
        verbose: false,
    };

    let metadata = find_metadata("BoolDefaults")
        .expect("BoolDefaults should be registered");

    // Check enabled default
    let enabled = find_field(metadata, "enabled").unwrap();
    if let FieldOptionality::Default(DefaultValue::Boolean(val)) = &enabled.optionality {
        assert!(*val, "enabled default should be true");
    }

    // Check verbose default
    let verbose = find_field(metadata, "verbose").unwrap();
    if let FieldOptionality::Default(DefaultValue::Boolean(val)) = &verbose.optionality {
        assert!(!*val, "verbose default should be false");
    }
}

#[test]
fn test_defaults_with_constraints() {
    let _ = test_defaults::MixedDefaults {
        max_connections: 100,
        buffer_size: 4096,
        name: String::from("default"),
    };

    let metadata = find_metadata("MixedDefaults")
        .expect("MixedDefaults should be registered");

    // Check maxConnections has both constraint and default
    let max_conn = find_field(metadata, "maxConnections")
        .or_else(|| find_field(metadata, "max_connections"))
        .unwrap();

    assert!(has_value_bounded(max_conn), "maxConnections should have constraint");

    if let FieldOptionality::Default(DefaultValue::Integer(val)) = &max_conn.optionality {
        assert_eq!(*val, 100);
    }

    let value_bounded = get_value_bounded(max_conn).unwrap();
    if let Bounded::Range { start, end } = value_bounded {
        assert_eq!(start.unwrap(), 1);
        assert_eq!(end.unwrap(), 1000);
    }
}

#[test]
fn test_all_three_optionalities() {
    let _ = test_defaults::AllOptionalities {
        required: String::from("test"),
        optional: None,
        with_default: Integer::from(42),
    };

    let metadata = find_metadata("AllOptionalities")
        .expect("AllOptionalities should be registered");

    let required = find_field(metadata, "required").unwrap();
    assert!(matches!(required.optionality, FieldOptionality::Required));

    let optional = find_field(metadata, "optional").unwrap();
    assert!(matches!(optional.optionality, FieldOptionality::Optional));

    let with_default = find_field(metadata, "withDefault")
        .or_else(|| find_field(metadata, "with_default"))
        .unwrap();

    if let FieldOptionality::Default(DefaultValue::Integer(val)) = &with_default.optionality {
        assert_eq!(*val, 42);
    } else {
        panic!("withDefault should have Integer default");
    }
}

// ====================================================================================
// EXTENSIBILITY TESTS
// ====================================================================================

#[test]
fn test_extensible_sequence() {
    let _ = test_extensibility::ExtensibleRecord {
        id: Integer::from(1),
        name: String::from("test"),
        version: None,
        timestamp: None,
    };

    let metadata = find_metadata("ExtensibleRecord")
        .expect("ExtensibleRecord should be registered");

    assert!(metadata.is_extensible,
        "ExtensibleRecord should be marked as extensible");
}

#[test]
fn test_non_extensible_sequence() {
    let _ = test_extensibility::NonExtensibleRecord {
        field1: Integer::from(1),
        field2: String::from("test"),
    };

    let metadata = find_metadata("NonExtensibleRecord")
        .expect("NonExtensibleRecord should be registered");

    assert!(!metadata.is_extensible,
        "NonExtensibleRecord should NOT be extensible");
}

#[test]
fn test_extensible_choice() {
    let _ = test_extensibility::ExtensibleChoice::opt1(Integer::from(42));

    let metadata = find_metadata("ExtensibleChoice")
        .expect("ExtensibleChoice should be registered");

    assert_eq!(metadata.asn_type_name, "CHOICE");
    assert!(metadata.is_extensible,
        "ExtensibleChoice should be marked as extensible");
}

// ====================================================================================
// NESTED STRUCTURES TESTS
// ====================================================================================

#[test]
fn test_deeply_nested_sequence() {
    let _ = test_nested::Level3 { value: Integer::from(42) };

    // Check all levels are registered
    let level3 = find_metadata("Level3")
        .expect("Level3 should be registered");
    assert_eq!(level3.asn_type_name, "SEQUENCE");

    let level2 = find_metadata("Level2")
        .expect("Level2 should be registered");
    assert_eq!(level2.asn_type_name, "SEQUENCE");

    let level1 = find_metadata("Level1")
        .expect("Level1 should be registered");

    let top = find_metadata("TopLevel")
        .expect("TopLevel should be registered");

    // Check that references are used, not inline expansion
    let level1_field = find_field(top, "level1").unwrap();
    assert_eq!(level1_field.asn_type_name, "Level1");
    assert!(level1_field.fields.is_none(), "Should be a reference");

    let level2_field = find_field(level1, "level2").unwrap();
    assert_eq!(level2_field.asn_type_name, "Level2");
    assert!(level2_field.fields.is_none(), "Should be a reference");
}

#[test]
fn test_sequence_with_choice() {
    let _ = test_nested::DataChoice::intData(Integer::from(42));
    let _ = test_nested::Container {
        id: Integer::from(1),
        data: test_nested::DataChoice::intData(Integer::from(42)),
        description: None,
    };

    let choice_meta = find_metadata("DataChoice")
        .expect("DataChoice should be registered");
    assert_eq!(choice_meta.asn_type_name, "CHOICE");

    let container_meta = find_metadata("Container")
        .expect("Container should be registered");
    assert_eq!(container_meta.asn_type_name, "SEQUENCE");

    // Check that Container references DataChoice
    let data_field = find_field(container_meta, "data").unwrap();
    assert_eq!(data_field.asn_type_name, "DataChoice");
    assert!(data_field.fields.is_none(), "Should be a type reference");
}

// ====================================================================================
// SEQUENCE OF TESTS
// ====================================================================================

#[test]
fn test_sequence_of_with_size() {
    // We can't easily instantiate these without valid data, but we can check metadata
    let metadata = find_metadata("IntegerList")
        .expect("IntegerList should be registered");

    assert_eq!(metadata.asn_type_name, "SEQUENCE OF");
    assert!(has_size_bounded(metadata), "IntegerList should have Size constraint");

    let size = get_size_bounded(metadata).unwrap();
    if let Bounded::Range { start, end } = size {
        assert_eq!(start.unwrap(), 1);
        assert_eq!(end.unwrap(), 100);
    }
}

#[test]
fn test_sequence_of_constrained_elements() {
    let metadata = find_metadata("Ages")
        .expect("Ages should be registered");

    assert_eq!(metadata.asn_type_name, "SEQUENCE OF");

    // The element type constraints should be in the metadata
    // (This depends on how SEQUENCE OF metadata is structured)
}

// ====================================================================================
// COMPREHENSIVE INTEGRATION TEST
// ====================================================================================

#[test]
fn test_comprehensive_integration() {
    // Trigger inventory registration
    let _ = test_comprehensive::Status::active;
    let _ = test_comprehensive::ContactInfo {
        email: None,
        phone: None,
    };

    // Check that all types are registered
    let types_to_check = vec![
        "Status",
        "ContactInfo",
        "FullAddress",
        "PersonRecord",
        "DataChoice",
        "MainContainer",
    ];

    for type_name in types_to_check {
        let metadata = find_metadata(type_name)
            .unwrap_or_else(|| panic!("{} should be registered", type_name));

        // Just verify they exist and have basic metadata
        assert!(!metadata.asn_type_name.is_empty());
    }

    // Test specific attributes
    let status = find_metadata("Status").unwrap();
    assert_eq!(status.asn_type_name, "ENUMERATED");
    assert!(status.is_extensible);

    let address = find_metadata("FullAddress").unwrap();
    let country_field = find_field(address, "country").unwrap();
    if let FieldOptionality::Default(DefaultValue::String(val)) = &country_field.optionality {
        assert_eq!(*val, "USA");
    }

    let person = find_metadata("PersonRecord").unwrap();
    assert!(person.is_extensible);

    let container = find_metadata("MainContainer").unwrap();
    let enabled_field = find_field(container, "enabled").unwrap();
    if let FieldOptionality::Default(DefaultValue::Boolean(val)) = &enabled_field.optionality {
        assert!(*val);
    }
}
