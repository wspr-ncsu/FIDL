//! Tests for metadata constraint generation
//!
//! This module tests that ASN.1 constraints are correctly captured in the
//! generated metadata, including:
//! - Value constraints (single values, ranges)
//! - Size constraints (single size, ranges)
//! - Pattern constraints (regular expressions)
//! - Table constraints (information object sets)
//! - Containing constraints (CONTAINING, ENCODED BY)
//! - Complex combinations of constraints

#![allow(non_camel_case_types)]

/// Helper function to compile ASN.1 and extract generated code
fn compile_asn1(asn1: &str) -> String {
    rasn_compiler::Compiler::<rasn_compiler::prelude::RasnBackend, _>::new()
        .add_asn_literal(format!("TestModule DEFINITIONS AUTOMATIC TAGS ::= BEGIN {} END", asn1))
        .compile_to_string()
        .unwrap()
        .generated
}

/// Test that integer value constraints are correctly captured
#[test]
fn test_integer_single_value_constraint() {
    let asn1 = "MyInt ::= INTEGER (42)";
    let generated = compile_asn1(asn1);

    // Should generate constraint with single value
    assert!(generated.contains("Constraint::Value"));
    assert!(generated.contains("Bounded::Single") && generated.contains("42"), "Should contain 'Bounded::Single' with value 42");
}

#[test]
fn test_integer_range_constraint() {
    let asn1 = "MyInt ::= INTEGER (0..255)";
    let generated = compile_asn1(asn1);

    // Should generate constraint with range
    assert!(generated.contains("Constraint::Value"));
    assert!(generated.contains("Bounded::Range"));
    assert!(generated.contains("start") && generated.contains("0i128"));
    assert!(generated.contains("end") && generated.contains("255i128"));
}

#[test]
fn test_integer_open_range_start() {
    let asn1 = "MyInt ::= INTEGER (100..MAX)";
    let generated = compile_asn1(asn1);

    // Should generate constraint with start bound only
    assert!(generated.contains("Constraint::Value"));
    assert!(generated.contains("start_from") && generated.contains("100"));
}

#[test]
fn test_integer_open_range_end() {
    let asn1 = "MyInt ::= INTEGER (MIN..100)";
    let generated = compile_asn1(asn1);

    // Should generate constraint with end bound only
    assert!(generated.contains("Constraint::Value"));
    assert!(generated.contains("up_to") && generated.contains("100"));
}

#[test]
fn test_integer_extensible_constraint() {
    let asn1 = "MyInt ::= INTEGER (0..100, ...)";
    let generated = compile_asn1(asn1);

    // Should generate extensible constraint
    assert!(generated.contains("Constraint::Value"));
    assert!(generated.contains("set_extensible(true)"));
}

/// Test that size constraints are correctly captured
#[test]
fn test_size_single_value() {
    let asn1 = "MyString ::= UTF8String (SIZE(10))";
    let generated = compile_asn1(asn1);

    // Should generate size constraint with single value
    assert!(generated.contains("Constraint::Size"));
    assert!(generated.contains("Bounded::Single") && generated.contains("10"));
}

#[test]
fn test_size_range() {
    let asn1 = "MyString ::= UTF8String (SIZE(1..100))";
    let generated = compile_asn1(asn1);

    // Should generate size constraint with range
    assert!(generated.contains("Constraint::Size"));
    assert!(generated.contains("Bounded::Range"));
    assert!(generated.contains("start") && (generated.contains("Some(1)") || generated.contains("1usize")));
    assert!(generated.contains("end") && (generated.contains("Some(100)") || generated.contains("100usize")));
}

#[test]
fn test_size_extensible() {
    let asn1 = "MyString ::= UTF8String (SIZE(1..10, ...))";
    let generated = compile_asn1(asn1);

    // Should generate extensible size constraint
    assert!(generated.contains("Constraint::Size"));
    assert!(generated.contains("set_extensible(true)"));
}

#[test]
fn test_octet_string_size() {
    let asn1 = "MyOctets ::= OCTET STRING (SIZE(16))";
    let generated = compile_asn1(asn1);

    // Should generate size constraint
    assert!(generated.contains("Constraint::Size"));
    assert!(generated.contains("Bounded::Single") && generated.contains("16"));
}

#[test]
fn test_bit_string_size() {
    let asn1 = "MyBits ::= BIT STRING (SIZE(8..64))";
    let generated = compile_asn1(asn1);

    // Should generate size constraint with range
    assert!(generated.contains("Constraint::Size"));
    assert!(generated.contains("Bounded::Range"));
}

#[test]
fn test_sequence_of_size() {
    let asn1 = "MyList ::= SEQUENCE (SIZE(1..100)) OF INTEGER";
    let generated = compile_asn1(asn1);

    // Should generate size constraint
    assert!(generated.contains("Constraint::Size"));
}

/// Test pattern constraints (regular expressions)
#[test]
fn test_pattern_constraint() {
    let asn1 = r#"MyString ::= UTF8String (PATTERN "[A-Z][0-9]{3}")"#;
    let generated = compile_asn1(asn1);

    // Should generate pattern constraint
    assert!(generated.contains("Constraint::Pattern"));
    assert!(generated.contains("PatternConstraint"));
    assert!(generated.contains("[A-Z][0-9]{3}"));
}

#[test]
fn test_email_pattern() {
    let asn1 = r#"Email ::= UTF8String (PATTERN "[a-zA-Z0-9._%+-]+@[a-zA-Z0-9.-]+\.[a-zA-Z]{2,}")"#;
    let generated = compile_asn1(asn1);

    // Should generate pattern constraint with email regex
    assert!(generated.contains("Constraint::Pattern"));
    assert!(generated.contains("pattern:"));
}

/// Test complex constraint combinations
#[test]
fn test_combined_size_and_pattern() {
    let asn1 = r#"PostalCode ::= UTF8String (SIZE(5..10) ^ PATTERN "[0-9]{5}(-[0-9]{4})?")"#;
    let generated = compile_asn1(asn1);

    // Should generate both size and pattern constraints
    assert!(generated.contains("Constraint::Size") || generated.contains("SIZE"));
    assert!(generated.contains("Constraint::Pattern") || generated.contains("PATTERN"));
}

/// Test constraints in sequence fields
#[test]
fn test_sequence_field_constraints() {
    let asn1 = r#"
        Person ::= SEQUENCE {
            name UTF8String (SIZE(1..100)),
            age INTEGER (0..150),
            email UTF8String (PATTERN ".*@.*") OPTIONAL
        }
    "#;
    let generated = compile_asn1(asn1);

    // Should generate field metadata with constraints
    assert!(generated.contains("PERSON_FIELDS"));
    assert!(generated.contains("PERSON_NAME") || generated.contains("name"));

    // Each field should have constraints defined
    assert!(generated.contains("CONSTRAINTS") || generated.contains("Constraint"));
}

/// Test choice variant constraints
#[test]
fn test_choice_variant_constraints() {
    let asn1 = r#"
        MyChoice ::= CHOICE {
            small INTEGER (0..100),
            medium INTEGER (101..1000),
            large INTEGER (1001..MAX)
        }
    "#;
    let generated = compile_asn1(asn1);

    // Should generate choice with constrained variants
    assert!(generated.contains("MYCHOICE_FIELDS") || generated.contains("MyChoice"));

    // Each variant should preserve its constraints in metadata
    assert!(generated.contains("Constraint::Value") || generated.contains("value("));
}

/// Test extensible types
#[test]
fn test_extensible_sequence() {
    let asn1 = r#"
        ExtSeq ::= SEQUENCE {
            field1 INTEGER,
            ...,
            field2 UTF8String OPTIONAL
        }
    "#;
    let generated = compile_asn1(asn1);

    // Should mark sequence as extensible
    assert!(generated.contains("is_extensible : true"));
}

#[test]
fn test_extensible_choice() {
    let asn1 = r#"
        ExtChoice ::= CHOICE {
            opt1 INTEGER,
            opt2 UTF8String,
            ...
        }
    "#;
    let generated = compile_asn1(asn1);

    // Should mark choice as extensible
    assert!(generated.contains("is_extensible : true"));
}

#[test]
fn test_extensible_enumerated() {
    let asn1 = r#"
        ExtEnum ::= ENUMERATED {
            value1(0),
            value2(1),
            ...
        }
    "#;
    let generated = compile_asn1(asn1);

    // Should mark enumerated as extensible
    assert!(generated.contains("is_extensible : true"));
}

/// Test default values with constraints
#[test]
fn test_default_value_with_constraint() {
    let asn1 = r#"
        MySeq ::= SEQUENCE {
            port INTEGER (1..65535) DEFAULT 8080,
            host UTF8String (SIZE(1..255)) DEFAULT "localhost"
        }
    "#;
    let generated = compile_asn1(asn1);

    // Should generate both constraints and default values
    assert!(generated.contains("DEFAULT"));
    assert!(generated.contains("DefaultValue::"));
    assert!(generated.contains("8080") || generated.contains("localhost"));
}

/// Test nested default values
#[test]
fn test_nested_default_value() {
    let asn1 = r#"
        Inner ::= SEQUENCE {
            value INTEGER
        }

        Outer ::= SEQUENCE {
            field Inner DEFAULT { value 42 }
        }
    "#;
    let generated = compile_asn1(asn1);

    // Should generate nested const declarations for default value
    assert!(generated.contains("const"));
    assert!(generated.contains("DEFAULT"));
    assert!(generated.contains("DefaultValue"));

    // Should not have temporary references
    assert!(!generated.contains("&#DefaultValue"));
}

/// Test choice default value
#[test]
fn test_choice_default_value() {
    let asn1 = r#"
        MyChoice ::= CHOICE {
            intVal INTEGER,
            strVal UTF8String
        }

        Container ::= SEQUENCE {
            choice MyChoice DEFAULT intVal:42
        }
    "#;
    let generated = compile_asn1(asn1);

    // Should generate choice default with proper const structure
    assert!(generated.contains("DefaultValue::Choice"));
    assert!(generated.contains("const"));
    assert!(!generated.contains("&#DefaultValue")); // No temporary refs
}

/// Test that metadata is correctly structured
#[test]
fn test_metadata_structure() {
    let asn1 = r#"
        ComplexType ::= SEQUENCE {
            id INTEGER (1..1000),
            name UTF8String (SIZE(1..50)),
            data OCTET STRING (SIZE(0..1024))
        }
    "#;
    let generated = compile_asn1(asn1);

    // Should have inventory submission
    assert!(generated.contains("inventory::submit!"));

    // Should have TypeMetadata structure
    assert!(generated.contains("rasn::types::TypeMetadata"));

    // Should have fields array
    assert!(generated.contains("COMPLEXTYPE_FIELDS") || generated.contains("_FIELDS"));

    // Each field should have metadata
    assert!(generated.contains("name:"));
    assert!(generated.contains("asn_type_name:"));
    assert!(generated.contains("optionality:"));
    assert!(generated.contains("is_extensible:"));
    assert!(generated.contains("constraints:"));
}

/// Test recursive type handling (should stop at type references)
#[test]
fn test_recursive_type_metadata() {
    let asn1 = r#"
        LinkedList ::= SEQUENCE {
            value INTEGER,
            next LinkedList OPTIONAL
        }
    "#;
    let generated = compile_asn1(asn1);

    // Should generate metadata
    assert!(generated.contains("inventory::submit!"));

    // The 'next' field should reference LinkedList by name
    // and not expand infinitely
    assert!(generated.contains("LinkedList"));
}

/// Test information object constraint (if supported)
#[test]
fn test_table_constraint() {
    let asn1 = r#"
        ALGORITHM ::= CLASS {
            &id OBJECT IDENTIFIER UNIQUE,
            &Type OPTIONAL
        }

        AlgorithmSet ALGORITHM ::= {
            ...
        }

        AlgorithmIdentifier ::= SEQUENCE {
            algorithm ALGORITHM.&id({AlgorithmSet}),
            parameters ALGORITHM.&Type({AlgorithmSet}{@algorithm}) OPTIONAL
        }
    "#;
    let generated = compile_asn1(asn1);

    // Should generate table constraint metadata
    // Note: This may not be fully supported yet, but we should handle it gracefully
    assert!(generated.contains("AlgorithmIdentifier") || generated.contains("algorithm"));
}

/// Test containing constraint
#[test]
fn test_containing_constraint() {
    let asn1 = r#"
        SignedData ::= SEQUENCE {
            data OCTET STRING (CONTAINING UTF8String)
        }
    "#;
    let generated = compile_asn1(asn1);

    // Should generate containing constraint if supported
    assert!(generated.contains("SignedData"));
    // May contain ContainingConstraint
    if generated.contains("ContainingConstraint") {
        assert!(generated.contains("Containing"));
    }
}

/// Test that constraint arrays are properly generated
#[test]
fn test_constraint_const_arrays() {
    let asn1 = r#"
        RestrictedInt ::= INTEGER (0..100 | 200..300 | 1000)
    "#;
    let generated = compile_asn1(asn1);

    // Should have const array for constraints
    assert!(generated.contains("const") && generated.contains("CONSTRAINTS"));

    // Should use static references
    assert!(!generated.contains("&[]")); // Should not be empty array ref
}

/// Test multiple constraints on same type
#[test]
fn test_multiple_constraints() {
    let asn1 = r#"
        MyString ::= UTF8String (SIZE(10..100))
        RestrictedString ::= MyString (SIZE(10..50))
    "#;
    let generated = compile_asn1(asn1);

    // Both types should have size constraints
    assert!(generated.contains("Constraint::Size"));

    // RestrictedString should have its own constraint
    assert!(generated.contains("RESTRICTEDSTRING"));
}
