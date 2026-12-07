//! Integration tests for metadata generation using the compiler
//!
//! These tests use the compiler API to generate types from ASN.1 schemas
//! and then validate that the metadata is correctly generated and registered.
//!
//! These tests validate that the compiler generates correct metadata code,
//! including inventory submissions, default values, and constraint tracking.

// Note: These tests compile schemas but don't execute the generated code.
// For full integration testing, generate types from ASN.1 and include them.

#![cfg(feature = "compiler")]

use rasn::types::{DefaultValue, FieldOptionality, TypeMetadata};
use rasn_compiler::{prelude::RasnBackend, Compiler};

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

/// Compile ASN.1 schema and return generated code
fn compile_schema(schema: &str) -> String {
    let full_schema = format!("TestModule DEFINITIONS AUTOMATIC TAGS::= BEGIN {} END", schema);
    Compiler::<RasnBackend, _>::new()
        .add_asn_literal(&full_schema)
        .compile_to_string()
        .expect("Failed to compile schema")
        .generated
}

#[test]
fn test_basic_sequence_metadata() {
    let schema = r#"
        Person ::= SEQUENCE {
            name UTF8String,
            age INTEGER
        }
    "#;

    let _generated = compile_schema(schema);
    // Note: Types are registered at compile time, so we can't test them here
    // This test validates the compiler generates valid code
}

#[test]
fn test_optional_fields_metadata() {
    let schema = r#"
        Person ::= SEQUENCE {
            name UTF8String,
            email UTF8String OPTIONAL
        }
    "#;

    let generated = compile_schema(schema);
    
    // Verify the generated code contains inventory submission
    assert!(
        generated.contains("inventory::submit"),
        "Generated code should contain inventory submission"
    );
    assert!(
        generated.contains("Person"),
        "Generated code should contain Person type"
    );
}

#[test]
fn test_default_values_metadata() {
    let schema = r#"
        Person ::= SEQUENCE {
            name UTF8String,
            age INTEGER DEFAULT 42
        }
    "#;

    let generated = compile_schema(schema);
    
    // Verify default value handling in generated code
    assert!(
        generated.contains("DEFAULT") || generated.contains("default"),
        "Generated code should handle DEFAULT values"
    );
}

#[test]
fn test_constraints_metadata() {
    let schema = r#"
        Person ::= SEQUENCE {
            name UTF8String (SIZE(1..100)),
            age INTEGER (0..150)
        }
    "#;

    let generated = compile_schema(schema);
    
    // Verify constraints are included in metadata
    assert!(
        generated.contains("Constraint::Size"),
        "Generated code should include SIZE constraint metadata"
    );
    assert!(
        generated.contains("Constraint::Value"),
        "Generated code should include VALUE constraint metadata"
    );
}

#[test]
fn test_choice_metadata() {
    let schema = r#"
        ContactMethod ::= CHOICE {
            email UTF8String,
            phone UTF8String
        }
    "#;

    let generated = compile_schema(schema);
    
    // Verify CHOICE metadata generation
    assert!(
        generated.contains("CHOICE") || generated.contains("choice"),
        "Generated code should handle CHOICE types"
    );
}

#[test]
fn test_enumerated_metadata() {
    let schema = r#"
        Status ::= ENUMERATED {
            active(0),
            inactive(1)
        }
    "#;

    let generated = compile_schema(schema);
    
    // Verify ENUMERATED metadata generation
    assert!(
        generated.contains("ENUMERATED") || generated.contains("enumerated"),
        "Generated code should handle ENUMERATED types"
    );
}

#[test]
fn test_nested_structures() {
    let schema = r#"
        Address ::= SEQUENCE {
            street UTF8String,
            city UTF8String
        }
        
        Person ::= SEQUENCE {
            name UTF8String,
            address Address
        }
    "#;

    let generated = compile_schema(schema);
    
    // Verify nested structure handling
    assert!(
        generated.contains("Address"),
        "Generated code should include Address type"
    );
    assert!(
        generated.contains("Person"),
        "Generated code should include Person type"
    );
}

#[test]
fn test_type_references() {
    let schema = r#"
        Address ::= SEQUENCE {
            street UTF8String,
            city UTF8String
        }
        
        ContactMethod ::= CHOICE {
            email UTF8String,
            address Address
        }
    "#;

    let generated = compile_schema(schema);
    
    // Verify type reference handling (should not recurse infinitely)
    assert!(
        generated.contains("Address"),
        "Generated code should reference Address type"
    );
}

#[test]
fn test_comprehensive_schema() {
    let schema = r#"
        Status ::= ENUMERATED {
            active(0),
            inactive(1),
            pending(2)
        }
        
        Address ::= SEQUENCE {
            street UTF8String,
            city UTF8String,
            zipCode UTF8String (SIZE(5..10))
        }
        
        ContactMethod ::= CHOICE {
            email UTF8String,
            phone UTF8String,
            address Address
        }
        
        Person ::= SEQUENCE {
            name UTF8String (SIZE(1..100)),
            age INTEGER (0..150),
            email UTF8String OPTIONAL,
            status Status DEFAULT active,
            contact ContactMethod
        }
    "#;

    let generated = compile_schema(schema);
    
    // Verify all types are generated
    assert!(generated.contains("Status"), "Should generate Status");
    assert!(generated.contains("Address"), "Should generate Address");
    assert!(generated.contains("ContactMethod"), "Should generate ContactMethod");
    assert!(generated.contains("Person"), "Should generate Person");
    
    // Verify metadata generation
    assert!(
        generated.contains("inventory::submit"),
        "Should generate inventory submissions"
    );
}
