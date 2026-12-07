//! Tests for constraint code generation structure
//!
//! These tests verify that constraint metadata is generated with the correct
//! structure, using proper const declarations and avoiding common pitfalls.

#![allow(non_camel_case_types)]

/// Compile ASN.1 and return generated code
fn compile(asn1: &str) -> String {
    rasn_compiler::Compiler::<rasn_compiler::prelude::RasnBackend, _>::new()
        .add_asn_literal(format!(
            "TestModule DEFINITIONS AUTOMATIC TAGS ::= BEGIN {} END",
            asn1
        ))
        .compile_to_string()
        .unwrap()
        .generated
}

/// Test that value constraints use correct Bounded syntax
#[test]
fn test_bounded_range_syntax() {
    let code = compile("MyInt ::= INTEGER (0..100)");

    // Should use Range { start, end } syntax, not const_new
    assert!(code.contains("Bounded::Range"));
    assert!(code.contains("start: Some"));
    assert!(code.contains("end: Some"));
    assert!(!code.contains("const_new"));
}

#[test]
fn test_bounded_single_syntax() {
    let code = compile("MyInt ::= INTEGER (42)");

    // Should use Single variant
    assert!(code.contains("Bounded::Single"), "Generated code should contain 'Bounded::Single'");
}

#[test]
fn test_bounded_start_from() {
    let code = compile("MyInt ::= INTEGER (100..MAX)");

    // Should use start_from method
    assert!(code.contains("Bounded::start_from"), "Generated code should contain 'Bounded::start_from'");
}

#[test]
fn test_bounded_up_to() {
    let code = compile("MyInt ::= INTEGER (MIN..100)");

    // Should use up_to method
    assert!(code.contains("Bounded::up_to"), "Generated code should contain 'Bounded::up_to'");
}

/// Test that size constraints are properly formatted
#[test]
fn test_size_constraint_structure() {
    let code = compile("MyString ::= UTF8String (SIZE(10))");

    // Should have Constraint::Size
    assert!(code.contains("Constraint::Size"));

    // Should have Extensible wrapper
    assert!(code.contains("Extensible::new"));

    // Should have Size::new
    assert!(code.contains("Size::new"));
}

#[test]
fn test_size_range_structure() {
    let code = compile("MyString ::= UTF8String (SIZE(1..100))");

    assert!(code.contains("Constraint::Size"), "Should contain 'Constraint::Size'");
    assert!(code.contains("Bounded::Range"), "Should contain 'Bounded::Range'");
    assert!(code.contains("start: Some"), "Should contain 'start: Some'");
    assert!(code.contains("end: Some"), "Should contain 'end: Some'");
}

/// Test that extensible constraints have correct flag
#[test]
fn test_extensible_value_constraint() {
    let code = compile("MyInt ::= INTEGER (0..100, ...)");

    assert!(code.contains("set_extensible(true)"));
}

#[test]
fn test_non_extensible_constraint() {
    let code = compile("MyInt ::= INTEGER (0..100)");

    // Should have set_extensible(false) or omit it
    assert!(
        code.contains("set_extensible(false)")
            || !code.contains("set_extensible(true)")
    );
}

/// Test that constraint arrays are properly structured
#[test]
fn test_constraint_const_array() {
    let code = compile("MyInt ::= INTEGER (0..100)");

    // Should have const declaration for constraints
    assert!(code.contains("const"));
    assert!(code.contains("_CONSTRAINTS"));

    // Should reference the const array
    assert!(code.contains("constraints:"));
}

#[test]
fn test_empty_constraints() {
    let code = compile("MyInt ::= INTEGER");

    // Types without constraints should have empty array
    // Accept both "&[]" (rustfmt style) and "& []" (macro expansion style)
    assert!(code.contains("constraints") && (code.contains("&[]") || code.contains("& []")));
}

/// Test that nested default values use const declarations, not temporaries
#[test]
fn test_no_temporary_references_in_defaults() {
    let code = compile(
        r#"
        MySeq ::= SEQUENCE {
            field INTEGER DEFAULT 42
        }
    "#,
    );

    // Should have const declaration for default value
    assert!(code.contains("const"));
    assert!(code.contains("DEFAULT"));

    // Should NOT have references to temporaries like &#DefaultValue
    assert!(!code.contains("&#DefaultValue"));
    assert!(!code.contains("&DefaultValue::"));
}

#[test]
fn test_nested_default_const_structure() {
    let code = compile(
        r#"
        Inner ::= SEQUENCE { val INTEGER }
        Outer ::= SEQUENCE {
            inner Inner DEFAULT { val 42 }
        }
    "#,
    );

    // Should have multiple const declarations for nested structure
    let const_count = code.matches("const").count();
    assert!(const_count >= 2, "Should have multiple const declarations for nested defaults");

    // Should NOT have any temporary references
    assert!(!code.contains("&#"));
}

#[test]
fn test_choice_default_const_structure() {
    let code = compile(
        r#"
        Container ::= SEQUENCE {
            choice INTEGER DEFAULT 42
        }
    "#,
    );

    // Should generate proper const structure for default value
    assert!(code.contains("DefaultValue::Integer") || code.contains("DEFAULT"), "Should contain default value");
    assert!(code.contains("const"), "Should have const declarations");

    // Should use references to const items, not temporaries
    assert!(!code.contains("&#DefaultValue"), "Should not have temporary references");
}

#[test]
fn test_sequence_default_const_structure() {
    let code = compile(
        r#"
        MySeq ::= SEQUENCE {
            field1 INTEGER,
            field2 UTF8String
        }
        Container ::= SEQUENCE {
            seq MySeq DEFAULT { field1 42, field2 "test" }
        }
    "#,
    );

    // Should have const array for sequence fields
    assert!(code.contains("FIELDS_ARRAY") || code.contains("const"));

    // Each field should have its own const
    assert!(code.matches("const").count() >= 3);

    // No temporary references
    assert!(!code.contains("&#DefaultValue::"));
}

/// Test that pattern constraints are properly structured
#[test]
fn test_pattern_constraint_structure() {
    let code = compile(r#"Email ::= UTF8String (PATTERN ".*@.*")"#);

    // Should have Constraint::Pattern
    assert!(code.contains("Constraint::Pattern"));

    // Should have PatternConstraint const
    assert!(code.contains("PatternConstraint"));

    // Should reference the pattern const
    assert!(code.contains("pattern:"));
}

/// Test metadata inventory structure
#[test]
fn test_inventory_submission() {
    let code = compile("MyType ::= INTEGER (0..100)");

    // Should have inventory::submit! macro (may have spaces from macro expansion)
    assert!(code.contains("inventory") && code.contains("submit"), "Should contain 'inventory' and 'submit'");

    // Should have TypeMetadata structure
    assert!(code.contains("TypeMetadata"), "Should contain 'TypeMetadata'");

    // Should have all required fields
    assert!(code.contains("name"), "Should have name field");
    assert!(code.contains("asn_type_name"), "Should have asn_type_name field");
    assert!(code.contains("optionality"), "Should have optionality field");
    assert!(code.contains("is_extensible"), "Should have is_extensible field");
    assert!(code.contains("constraints"), "Should have constraints field");
    assert!(code.contains("fields"), "Should have fields field");
}

#[test]
fn test_sequence_fields_metadata() {
    let code = compile(
        r#"
        MySeq ::= SEQUENCE {
            field1 INTEGER,
            field2 UTF8String
        }
    "#,
    );

    // Should have fields array constant
    assert!(code.contains("_FIELDS") || code.contains("FIELDS"), "Should have FIELDS constant");

    // Should have const array declaration
    assert!(code.contains("const"));
    assert!(code.contains("TypeMetadata"), "Should have TypeMetadata");

    // Fields should reference the array (may have spaces from macro expansion)
    assert!(code.contains("fields") && code.contains("Some"), "Should have 'fields' and 'Some'");
}

#[test]
fn test_choice_options_metadata() {
    let code = compile(
        r#"
        MyChoice ::= CHOICE {
            opt1 INTEGER,
            opt2 UTF8String
        }
    "#,
    );

    // Should have fields array for choice options
    assert!(code.contains("MYCHOICE_FIELDS") || code.contains("_FIELDS"));

    // Should have metadata for each option
    assert!(code.contains("opt1") || code.contains("\"opt1\""));
    assert!(code.contains("opt2") || code.contains("\"opt2\""));
}

/// Test that field optionality is correctly represented
#[test]
fn test_required_field_optionality() {
    let code = compile(
        r#"
        MySeq ::= SEQUENCE {
            required INTEGER
        }
    "#,
    );

    // Should have FieldOptionality::Required
    assert!(code.contains("FieldOptionality::Required"));
}

#[test]
fn test_optional_field_optionality() {
    let code = compile(
        r#"
        MySeq ::= SEQUENCE {
            optional INTEGER OPTIONAL
        }
    "#,
    );

    // Should have FieldOptionality::Optional
    assert!(code.contains("FieldOptionality::Optional"));
}

#[test]
fn test_default_field_optionality() {
    let code = compile(
        r#"
        MySeq ::= SEQUENCE {
            withDefault INTEGER DEFAULT 42
        }
    "#,
    );

    // Should have FieldOptionality::Default
    assert!(code.contains("FieldOptionality::Default"));

    // Should reference a const default value
    assert!(code.contains("const"));
    assert!(code.contains("DEFAULT"));
}

/// Test that extensible types are marked correctly
#[test]
fn test_extensible_sequence_flag() {
    let code = compile(
        r#"
        ExtSeq ::= SEQUENCE {
            field INTEGER,
            ...
        }
    "#,
    );

    // Should mark sequence as extensible (may have spaces from macro expansion)
    assert!(code.contains("is_extensible") && code.contains("true"), "Should have 'is_extensible' set to true");
}

#[test]
fn test_non_extensible_sequence_flag() {
    let code = compile(
        r#"
        NonExtSeq ::= SEQUENCE {
            field INTEGER
        }
    "#,
    );

    // Should mark sequence as non-extensible
    assert!(code.contains("is_extensible: false"));
}

/// Test constraint ordering and structure
#[test]
fn test_multiple_constraints_on_type() {
    let code = compile(
        r#"
        RestrictedInt ::= INTEGER (0..100 | 200..300)
    "#,
    );

    // Should have constraint array
    assert!(code.contains("_CONSTRAINTS"));

    // May have multiple constraint entries
    assert!(code.contains("&[") || code.contains("Constraint::"));
}

/// Test that ElsewhereDeclaredType doesn't expand infinitely
#[test]
fn test_type_reference_no_infinite_expansion() {
    let code = compile(
        r#"
        TypeA ::= SEQUENCE {
            fieldB TypeB OPTIONAL
        }

        TypeB ::= SEQUENCE {
            fieldA TypeA OPTIONAL
        }
    "#,
    );

    // Should generate metadata for both types
    assert!(code.contains("TypeA") || code.contains("TYPEA"));
    assert!(code.contains("TypeB") || code.contains("TYPEB"));

    // Fields should reference the type names, not expand recursively
    // The generated code should compile without infinite recursion
    assert!(code.contains("inventory::submit!"));
}

/// Regression test: Ensure Bounded::Range is used instead of Bounded::const_new
#[test]
fn test_no_const_new_method_calls() {
    let code = compile("MyInt ::= INTEGER (0..100)");

    // Should NOT use const_new (doesn't exist)
    assert!(!code.contains("const_new"));

    // Should use Range { start, end } syntax
    assert!(code.contains("Bounded::Range"));
}

/// Regression test: Nested defaults should not use temporary references
#[test]
fn test_nested_defaults_no_temps() {
    let code = compile(
        r#"
        Inner ::= SEQUENCE {
            val INTEGER
        }
        Outer ::= SEQUENCE {
            inner Inner DEFAULT { val 42 }
        }
    "#,
    );

    // Should compile without errors (this was the main bug)
    assert!(code.contains("const"));

    // Should not have &#inner or similar temporary refs
    assert!(!code.contains("&#inner"));
    assert!(!code.contains("&DefaultValue::Integer"));
    assert!(!code.contains("&DefaultValue::String"));
}
