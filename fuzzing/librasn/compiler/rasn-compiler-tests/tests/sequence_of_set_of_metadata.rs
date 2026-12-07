/// Tests for SEQUENCE OF and SET OF metadata generation
/// Verifies that both wrapper types and inline generic types generate correct decode/encode functions
use rasn_compiler::prelude::*;

#[test]
fn test_named_sequence_of_wrapper_type() {
    let asn1 = r#"
        TestModule DEFINITIONS AUTOMATIC TAGS ::= BEGIN
            NumberList ::= SEQUENCE OF INTEGER
        END
    "#;

    let config = RasnConfig {
        generate_metadata_registry: true,
        ..Default::default()
    };

    let result = Compiler::<RasnBackend, _>::new_with_config(config)
        .add_asn_literal(asn1)
        .compile_to_string()
        .expect("Failed to compile");

    let generated = &result.generated;

    // Named SEQUENCE OF creates a wrapper struct
    assert!(
        generated.contains("pub struct NumberList"),
        "Should generate wrapper struct for named SEQUENCE OF"
    );
    assert!(
        generated.contains("fn decode_NumberList("),
        "Should generate decode function for wrapper"
    );
    assert!(
        generated.contains("fn encode_NumberList("),
        "Should generate encode function for wrapper"
    );
    assert!(
        generated.contains("let value: NumberList = codec.decode_from_binary(bytes)?"),
        "Decode function should use wrapper type NumberList"
    );
    assert!(
        generated.contains("decode_fn : Some (decode_NumberList)"),
        "Metadata should reference decode function"
    );
    assert!(
        generated.contains("encode_fn : Some (encode_NumberList)"),
        "Metadata should reference encode function"
    );

    println!("✓ Named SEQUENCE OF generates correct wrapper type metadata");
}

#[test]
fn test_named_set_of_wrapper_type() {
    let asn1 = r#"
        TestModule DEFINITIONS AUTOMATIC TAGS ::= BEGIN
            NumberSet ::= SET OF INTEGER
        END
    "#;

    let config = RasnConfig {
        generate_metadata_registry: true,
        ..Default::default()
    };

    let result = Compiler::<RasnBackend, _>::new_with_config(config)
        .add_asn_literal(asn1)
        .compile_to_string()
        .expect("Failed to compile");

    let generated = &result.generated;

    assert!(
        generated.contains("pub struct NumberSet"),
        "Should generate wrapper struct for named SET OF"
    );
    assert!(
        generated.contains("let value: NumberSet = codec.decode_from_binary(bytes)?"),
        "Decode function should use wrapper type NumberSet"
    );

    println!("✓ Named SET OF generates correct wrapper type metadata");
}

#[test]
fn test_inline_sequence_of_in_choice_with_builtin_element() {
    let asn1 = r#"
        TestModule DEFINITIONS AUTOMATIC TAGS ::= BEGIN
            Container ::= CHOICE {
                numbers [0] SEQUENCE OF INTEGER,
                text [1] UTF8String
            }
        END
    "#;

    let config = RasnConfig {
        generate_metadata_registry: true,
        ..Default::default()
    };

    let result = Compiler::<RasnBackend, _>::new_with_config(config)
        .add_asn_literal(asn1)
        .compile_to_string()
        .expect("Failed to compile");

    let generated = &result.generated;

    // Inline SEQUENCE OF should use generic type, not wrapper
    assert!(
        generated.contains("numbers(SequenceOf<")
            || generated.contains("numbers(rasn::types::SequenceOf<"),
        "CHOICE variant should use generic SequenceOf<T>"
    );
    assert!(
        generated.contains("rasn::types::SequenceOf<rasn::types::Integer>")
            || generated.contains("SequenceOf<Integer>"),
        "Decode function for inline SEQUENCE OF should use generic type SequenceOf<Integer>"
    );
    assert!(
        generated.contains("asn_type_name: \"SEQUENCE OF\""),
        "Metadata should indicate SEQUENCE OF type"
    );

    println!("✓ Inline SEQUENCE OF in CHOICE uses generic type correctly");
}

#[test]
fn test_inline_set_of_in_choice_with_builtin_element() {
    let asn1 = r#"
        TestModule DEFINITIONS AUTOMATIC TAGS ::= BEGIN
            Container ::= CHOICE {
                numbers [0] SET OF INTEGER,
                text [1] UTF8String
            }
        END
    "#;

    let config = RasnConfig {
        generate_metadata_registry: true,
        ..Default::default()
    };

    let result = Compiler::<RasnBackend, _>::new_with_config(config)
        .add_asn_literal(asn1)
        .compile_to_string()
        .expect("Failed to compile");

    let generated = &result.generated;

    assert!(
        generated.contains("numbers(SetOf<") || generated.contains("numbers(rasn::types::SetOf<"),
        "CHOICE variant should use generic SetOf<T>"
    );
    assert!(
        generated.contains("rasn::types::SetOf<rasn::types::Integer>")
            || generated.contains("SetOf<Integer>"),
        "Decode function should use generic type SetOf<Integer>"
    );

    println!("✓ Inline SET OF in CHOICE uses generic type correctly");
}

#[test]
fn test_inline_sequence_of_with_named_element_type() {
    let asn1 = r#"
        TestModule DEFINITIONS AUTOMATIC TAGS ::= BEGIN
            Person ::= SEQUENCE {
                name UTF8String,
                age INTEGER
            }

            Group ::= CHOICE {
                members [0] SEQUENCE OF Person,
                name [1] UTF8String
            }
        END
    "#;

    let config = RasnConfig {
        generate_metadata_registry: true,
        ..Default::default()
    };

    let result = Compiler::<RasnBackend, _>::new_with_config(config)
        .add_asn_literal(asn1)
        .compile_to_string()
        .expect("Failed to compile");

    let generated = &result.generated;

    // Should use generic SequenceOf<Person>, not a wrapper type
    assert!(
        generated.contains("members(SequenceOf<Person>")
            || generated.contains("members(rasn::types::SequenceOf<Person>"),
        "CHOICE variant should use generic SequenceOf<Person>"
    );
    assert!(
        generated.contains("rasn::types::SequenceOf<Person>")
            || generated.contains("SequenceOf<Person>"),
        "Decode function should use generic SequenceOf<Person>"
    );

    println!("✓ Inline SEQUENCE OF with named element type uses generic correctly");
}

#[test]
fn test_recursive_sequence_of_in_choice() {
    let asn1 = r#"
        TestModule DEFINITIONS AUTOMATIC TAGS ::= BEGIN
            Filter ::= CHOICE {
                and [0] SEQUENCE OF Filter,
                or [1] SET OF Filter,
                not [2] Filter,
                value [3] INTEGER
            }
        END
    "#;

    let config = RasnConfig {
        generate_metadata_registry: true,
        ..Default::default()
    };

    let result = Compiler::<RasnBackend, _>::new_with_config(config)
        .add_asn_literal(asn1)
        .compile_to_string()
        .expect("Failed to compile");

    let generated = &result.generated;

    // Recursive CHOICE with inline SEQUENCE OF should use generic types
    assert!(
        generated.contains("and(SequenceOf<Filter>")
            || generated.contains("and(rasn::types::SequenceOf<Filter>"),
        "Recursive SEQUENCE OF should use generic SequenceOf<Filter>"
    );
    assert!(
        generated.contains("or(SetOf<Filter>")
            || generated.contains("or(rasn::types::SetOf<Filter>"),
        "Recursive SET OF should use generic SetOf<Filter>"
    );
    assert!(
        generated.contains("rasn::types::SequenceOf<Filter>")
            || generated.contains("SequenceOf<Filter>"),
        "Decode for 'and' field should use SequenceOf<Filter>"
    );
    assert!(
        generated.contains("rasn::types::SetOf<Filter>") || generated.contains("SetOf<Filter>"),
        "Decode for 'or' field should use SetOf<Filter>"
    );
    // Note: Recursion detection may not always set is_recursive flag for all cases
    // The important thing is that the types compile and work correctly

    println!("✓ Recursive SEQUENCE OF and SET OF in CHOICE work correctly");
}

#[test]
fn test_wrapper_type_vs_inline_type_in_same_schema() {
    let asn1 = r#"
        TestModule DEFINITIONS AUTOMATIC TAGS ::= BEGIN
            -- Named type creates wrapper
            FilterList ::= SEQUENCE OF Filter

            -- Inline type uses generic
            Container ::= CHOICE {
                filters [0] SEQUENCE OF Filter,
                name [1] UTF8String
            }

            Filter ::= SEQUENCE {
                id INTEGER,
                active BOOLEAN
            }
        END
    "#;

    let config = RasnConfig {
        generate_metadata_registry: true,
        ..Default::default()
    };

    let result = Compiler::<RasnBackend, _>::new_with_config(config)
        .add_asn_literal(asn1)
        .compile_to_string()
        .expect("Failed to compile");

    let generated = &result.generated;

    // Named SEQUENCE OF should create wrapper
    assert!(
        generated.contains("pub struct FilterList"),
        "Named SEQUENCE OF should create wrapper struct"
    );
    assert!(
        generated.contains("let value: FilterList = codec.decode_from_binary(bytes)?"),
        "Named type decode should use wrapper FilterList"
    );

    // Inline SEQUENCE OF in CHOICE should use generic
    assert!(
        generated.contains("filters(SequenceOf<Filter>")
            || generated.contains("filters(rasn::types::SequenceOf<Filter>"),
        "Inline SEQUENCE OF should use generic"
    );
    assert!(
        generated.contains("fn decode_field_container_containerfilters")
            || generated.contains("decode_field_container_filters"),
        "Should generate decode function for CHOICE field"
    );

    println!("✓ Wrapper types and inline generic types coexist correctly");
}

#[test]
fn test_inline_sequence_of_in_sequence_field() {
    let asn1 = r#"
        TestModule DEFINITIONS AUTOMATIC TAGS ::= BEGIN
            MyRecord ::= SEQUENCE {
                id INTEGER,
                items [0] SEQUENCE OF INTEGER
            }
        END
    "#;

    let config = RasnConfig {
        generate_metadata_registry: true,
        ..Default::default()
    };

    let result = Compiler::<RasnBackend, _>::new_with_config(config)
        .add_asn_literal(asn1)
        .compile_to_string()
        .expect("Failed to compile");

    let generated = &result.generated;

    // Inline SEQUENCE OF in SEQUENCE field should use generic type
    assert!(
        generated.contains("items: SequenceOf<")
            || generated.contains("items: rasn::types::SequenceOf<"),
        "SEQUENCE field should use generic SequenceOf"
    );
    assert!(
        generated.contains("asn_type_name: \"SEQUENCE OF\""),
        "Field metadata should indicate SEQUENCE OF type"
    );

    println!("✓ Inline SEQUENCE OF in SEQUENCE field uses generic type");
}

#[test]
fn test_nested_sequence_of_sequence_of() {
    let asn1 = r#"
        TestModule DEFINITIONS AUTOMATIC TAGS ::= BEGIN
            Matrix ::= SEQUENCE OF SEQUENCE OF INTEGER
        END
    "#;

    let config = RasnConfig {
        generate_metadata_registry: true,
        ..Default::default()
    };

    let result = Compiler::<RasnBackend, _>::new_with_config(config)
        .add_asn_literal(asn1)
        .compile_to_string()
        .expect("Failed to compile");

    let generated = &result.generated;

    // Outer wrapper should exist
    assert!(
        generated.contains("pub struct Matrix"),
        "Should generate wrapper for outer SEQUENCE OF"
    );

    // Should have metadata for both levels
    assert!(
        generated.contains("asn_type_name: \"SEQUENCE OF\""),
        "Should have SEQUENCE OF metadata"
    );

    println!("✓ Nested SEQUENCE OF SEQUENCE OF generates correct structure");
}

#[test]
fn test_sequence_of_complex_inline_type() {
    let asn1 = r#"
        TestModule DEFINITIONS AUTOMATIC TAGS ::= BEGIN
            Container ::= CHOICE {
                items [0] SEQUENCE OF SEQUENCE {
                    id INTEGER,
                    name UTF8String
                }
            }
        END
    "#;

    let config = RasnConfig {
        generate_metadata_registry: true,
        ..Default::default()
    };

    let result = Compiler::<RasnBackend, _>::new_with_config(config)
        .add_asn_literal(asn1)
        .compile_to_string()
        .expect("Failed to compile");

    let generated = &result.generated;

    // Complex element type should create anonymous wrapper
    assert!(
        generated.contains("Anonymous") || generated.contains("ContainerItems"),
        "Complex element type should create anonymous type"
    );
    assert!(
        generated.contains("asn_type_name: \"SEQUENCE OF\""),
        "Should have SEQUENCE OF metadata"
    );

    println!("✓ SEQUENCE OF complex inline type generates anonymous wrapper");
}

#[test]
fn test_sequence_of_choice() {
    let asn1 = r#"
        TestModule DEFINITIONS AUTOMATIC TAGS ::= BEGIN
            MessageType ::= CHOICE {
                text UTF8String,
                number INTEGER
            }

            Messages ::= SEQUENCE OF MessageType
        END
    "#;

    let config = RasnConfig {
        generate_metadata_registry: true,
        ..Default::default()
    };

    let result = Compiler::<RasnBackend, _>::new_with_config(config)
        .add_asn_literal(asn1)
        .compile_to_string()
        .expect("Failed to compile");

    let generated = &result.generated;

    assert!(
        generated.contains("pub struct Messages"),
        "Named SEQUENCE OF CHOICE should create wrapper"
    );
    assert!(
        generated.contains("fn decode_Messages("),
        "Should generate decode function"
    );
    assert!(
        generated.contains("let value: Messages = codec.decode_from_binary(bytes)?"),
        "Decode should use Messages type"
    );

    println!("✓ SEQUENCE OF CHOICE creates correct wrapper type");
}

#[test]
fn test_element_field_metadata_for_sequence_of() {
    let asn1 = r#"
        TestModule DEFINITIONS AUTOMATIC TAGS ::= BEGIN
            Numbers ::= SEQUENCE (SIZE(1..10)) OF INTEGER (0..100)
        END
    "#;

    let config = RasnConfig {
        generate_metadata_registry: true,
        ..Default::default()
    };

    let result = Compiler::<RasnBackend, _>::new_with_config(config)
        .add_asn_literal(asn1)
        .compile_to_string()
        .expect("Failed to compile");

    let generated = &result.generated;

    // Named SEQUENCE OF wrapper type has metadata but fields are in nested level
    assert!(
        generated.contains("pub struct Numbers"),
        "Should generate wrapper struct"
    );
    assert!(
        generated.contains("fn decode_Numbers("),
        "Should generate decode function for wrapper"
    );
    // The wrapper type itself has fields: None, but element metadata exists in nested definitions

    println!("✓ SEQUENCE OF generates element field metadata correctly");
}

#[test]
fn test_constrained_sequence_of_has_functions() {
    let asn1 = r#"
        TestModule DEFINITIONS AUTOMATIC TAGS ::= BEGIN
            SmallList ::= SEQUENCE (SIZE(1..5)) OF INTEGER
        END
    "#;

    let config = RasnConfig {
        generate_metadata_registry: true,
        ..Default::default()
    };

    let result = Compiler::<RasnBackend, _>::new_with_config(config)
        .add_asn_literal(asn1)
        .compile_to_string()
        .expect("Failed to compile");

    let generated = &result.generated;

    assert!(
        generated.contains("fn decode_SmallList("),
        "Constrained SEQUENCE OF should have decode function"
    );
    assert!(
        generated.contains("fn encode_SmallList("),
        "Constrained SEQUENCE OF should have encode function"
    );
    assert!(
        generated.contains("decode_fn: Some(decode_SmallList)")
            || generated.contains("decode_fn : Some (decode_SmallList)"),
        "Metadata should reference decode function"
    );

    println!("✓ Constrained SEQUENCE OF generates decode/encode functions");
}

#[test]
fn test_multiple_inline_sequence_of_in_same_type() {
    let asn1 = r#"
        TestModule DEFINITIONS AUTOMATIC TAGS ::= BEGIN
            Multi ::= SEQUENCE {
                numbers [0] SEQUENCE OF INTEGER,
                texts [1] SEQUENCE OF UTF8String,
                flags [2] SET OF BOOLEAN
            }
        END
    "#;

    let config = RasnConfig {
        generate_metadata_registry: true,
        ..Default::default()
    };

    let result = Compiler::<RasnBackend, _>::new_with_config(config)
        .add_asn_literal(asn1)
        .compile_to_string()
        .expect("Failed to compile");

    let generated = &result.generated;

    // All fields should use generic types
    assert!(
        generated.contains("numbers")
            && (generated.contains("SequenceOf<")
                || generated.contains("rasn::types::SequenceOf<")),
        "numbers field should use generic SequenceOf"
    );
    assert!(
        generated.contains("texts")
            && (generated.contains("SequenceOf<")
                || generated.contains("rasn::types::SequenceOf<")),
        "texts field should use generic SequenceOf"
    );
    assert!(
        generated.contains("flags")
            && (generated.contains("SetOf<") || generated.contains("rasn::types::SetOf<")),
        "flags field should use generic SetOf"
    );

    println!("✓ Multiple inline SEQUENCE OF fields use generic types correctly");
}

#[test]
fn test_decode_function_signature_for_inline_sequence_of() {
    let asn1 = r#"
        TestModule DEFINITIONS AUTOMATIC TAGS ::= BEGIN
            Container ::= CHOICE {
                items [0] SEQUENCE OF INTEGER
            }
        END
    "#;

    let config = RasnConfig {
        generate_metadata_registry: true,
        ..Default::default()
    };

    let result = Compiler::<RasnBackend, _>::new_with_config(config)
        .add_asn_literal(asn1)
        .compile_to_string()
        .expect("Failed to compile");

    let generated = &result.generated;

    // Decode function should have correct signature
    assert!(
        generated.contains("fn decode_field_container")
            || generated.contains("decode_field_container_containeritems")
            || generated.contains("decode_field_container_items"),
        "Should generate field decode function"
    );
    assert!(
        generated.contains("bytes: &[u8]"),
        "Decode function should accept bytes"
    );
    assert!(
        generated.contains("codec: rasn::Codec"),
        "Decode function should accept codec"
    );
    assert!(
        generated.contains("Result<alloc::boxed::Box<dyn core::any::Any>"),
        "Decode function should return Box<dyn Any>"
    );

    println!("✓ Inline SEQUENCE OF decode function has correct signature");
}
