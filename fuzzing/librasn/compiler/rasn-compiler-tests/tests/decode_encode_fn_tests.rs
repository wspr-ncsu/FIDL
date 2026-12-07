/// Tests for TypeMetadata decode_fn and encode_fn code generation
/// These tests verify that the compiler generates working decode/encode functions
/// for all ASN.1 type categories

use rasn_compiler::prelude::*;

#[test]
fn test_enumerated_has_decode_encode_functions() {
    let asn1 = r#"
        TestModule DEFINITIONS AUTOMATIC TAGS ::= BEGIN
            Color ::= ENUMERATED { red(0), green(1), blue(2) }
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

    // Verify decode function is generated
    assert!(
        generated.contains("fn decode_Color("),
        "Generated code should contain decode_Color function"
    );
    assert!(
        generated.contains("bytes: &[u8]"),
        "decode function should accept bytes parameter"
    );
    assert!(
        generated.contains("codec: rasn::Codec"),
        "decode function should accept codec parameter"
    );
    assert!(
        generated.contains("Result<alloc::boxed::Box<dyn core::any::Any>"),
        "decode function should return Box<dyn Any>"
    );

    // Verify encode function is generated
    assert!(
        generated.contains("fn encode_Color("),
        "Generated code should contain encode_Color function"
    );
    assert!(
        generated.contains("any: &dyn core::any::Any"),
        "encode function should accept dyn Any parameter"
    );

    // Verify TypeMetadata includes the function pointers
    assert!(
        generated.contains("decode_fn : Some (decode_Color)"),
        "TypeMetadata should reference decode_Color"
    );
    assert!(
        generated.contains("encode_fn : Some (encode_Color)"),
        "TypeMetadata should reference encode_Color"
    );

    println!("✓ ENUMERATED type generates decode/encode functions");
}

#[test]
fn test_sequence_has_decode_encode_functions() {
    let asn1 = r#"
        TestModule DEFINITIONS AUTOMATIC TAGS ::= BEGIN
            Person ::= SEQUENCE {
                name UTF8String,
                age INTEGER (0..150)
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

    // Verify functions are generated
    assert!(generated.contains("fn decode_Person("));
    assert!(generated.contains("fn encode_Person("));

    // Verify TypeMetadata includes the function pointers
    assert!(generated.contains("decode_fn : Some (decode_Person)"));
    assert!(generated.contains("encode_fn : Some (encode_Person)"));

    println!("✓ SEQUENCE type generates decode/encode functions");
}

#[test]
fn test_choice_has_decode_encode_functions() {
    let asn1 = r#"
        TestModule DEFINITIONS AUTOMATIC TAGS ::= BEGIN
            MessageType ::= CHOICE {
                text UTF8String,
                number INTEGER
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

    assert!(generated.contains("fn decode_MessageType("));
    assert!(generated.contains("fn encode_MessageType("));
    assert!(generated.contains("decode_fn : Some (decode_MessageType)"));
    assert!(generated.contains("encode_fn : Some (encode_MessageType)"));

    println!("✓ CHOICE type generates decode/encode functions");
}

#[test]
fn test_integer_constrained_has_decode_encode_functions() {
    let asn1 = r#"
        TestModule DEFINITIONS AUTOMATIC TAGS ::= BEGIN
            Port ::= INTEGER (1..65535)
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

    assert!(generated.contains("fn decode_Port("));
    assert!(generated.contains("fn encode_Port("));
    assert!(generated.contains("decode_fn : Some (decode_Port)"));
    assert!(generated.contains("encode_fn : Some (encode_Port)"));

    println!("✓ Constrained INTEGER type generates decode/encode functions");
}

#[test]
fn test_string_constrained_has_decode_encode_functions() {
    let asn1 = r#"
        TestModule DEFINITIONS AUTOMATIC TAGS ::= BEGIN
            Username ::= UTF8String (SIZE(3..32))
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

    assert!(generated.contains("fn decode_Username("));
    assert!(generated.contains("fn encode_Username("));
    assert!(generated.contains("decode_fn : Some (decode_Username)"));
    assert!(generated.contains("encode_fn : Some (encode_Username)"));

    println!("✓ Constrained string type generates decode/encode functions");
}

#[test]
fn test_sequence_of_has_decode_encode_functions() {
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

    assert!(generated.contains("fn decode_NumberList("));
    assert!(generated.contains("fn encode_NumberList("));
    assert!(generated.contains("decode_fn : Some (decode_NumberList)"));
    assert!(generated.contains("encode_fn : Some (encode_NumberList)"));

    println!("✓ SEQUENCE OF type generates decode/encode functions");
}

#[test]
fn test_nested_sequence_field_metadata() {
    let asn1 = r#"
        TestModule DEFINITIONS AUTOMATIC TAGS ::= BEGIN
            Person ::= SEQUENCE {
                name UTF8String,
                address Address
            }
            Address ::= SEQUENCE {
                street UTF8String,
                city UTF8String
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

    // Both types should have decode/encode functions
    assert!(generated.contains("fn decode_Person("));
    assert!(generated.contains("fn encode_Person("));
    assert!(generated.contains("fn decode_Address("));
    assert!(generated.contains("fn encode_Address("));

    // Both should be in TypeMetadata
    assert!(generated.contains("decode_fn : Some (decode_Person)"));
    assert!(generated.contains("encode_fn : Some (encode_Person)"));
    assert!(generated.contains("decode_fn : Some (decode_Address)"));
    assert!(generated.contains("encode_fn : Some (encode_Address)"));

    println!("✓ Nested SEQUENCE types all generate decode/encode functions");
}

#[test]
fn test_decode_function_implementation() {
    let asn1 = r#"
        TestModule DEFINITIONS AUTOMATIC TAGS ::= BEGIN
            Status ::= ENUMERATED { active(0), inactive(1) }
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

    // Verify the decode function calls codec.decode_from_binary
    assert!(
        generated.contains("codec.decode_from_binary(bytes)"),
        "decode function should use codec.decode_from_binary"
    );

    // Verify it boxes the result
    assert!(
        generated.contains("Box::new(value)") || generated.contains("alloc::boxed::Box::new(value)"),
        "decode function should box the decoded value"
    );

    println!("✓ Decode function implementation is correct");
}

#[test]
fn test_encode_function_implementation() {
    let asn1 = r#"
        TestModule DEFINITIONS AUTOMATIC TAGS ::= BEGIN
            Status ::= ENUMERATED { active(0), inactive(1) }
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

    // Verify the encode function downcasts
    assert!(
        generated.contains("downcast_ref::<Status>"),
        "encode function should downcast to concrete type"
    );

    // Verify error handling for type mismatch
    assert!(
        generated.contains("Type mismatch") || generated.contains("type mismatch"),
        "encode function should handle type mismatch"
    );

    // Verify it calls codec.encode_to_binary
    assert!(
        generated.contains("codec.encode_to_binary"),
        "encode function should use codec.encode_to_binary"
    );

    println!("✓ Encode function implementation is correct");
}

#[test]
fn test_extensible_enumerated_has_functions() {
    let asn1 = r#"
        TestModule DEFINITIONS AUTOMATIC TAGS ::= BEGIN
            Priority ::= ENUMERATED { low(0), medium(1), high(2), ... }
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

    assert!(generated.contains("fn decode_Priority("));
    assert!(generated.contains("fn encode_Priority("));
    assert!(generated.contains("decode_fn : Some (decode_Priority)"));
    assert!(generated.contains("encode_fn : Some (encode_Priority)"));

    println!("✓ Extensible ENUMERATED type generates decode/encode functions");
}

#[test]
fn test_multiple_types_all_have_functions() {
    let asn1 = r#"
        TestModule DEFINITIONS AUTOMATIC TAGS ::= BEGIN
            TypeA ::= INTEGER
            TypeB ::= UTF8String
            TypeC ::= ENUMERATED { x(0), y(1) }
            TypeD ::= SEQUENCE { field1 INTEGER, field2 UTF8String }
            TypeE ::= CHOICE { opt1 INTEGER, opt2 UTF8String }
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

    // Verify all types have decode functions
    for type_name in &["TypeA", "TypeB", "TypeC", "TypeD", "TypeE"] {
        let decode_fn = format!("fn decode_{}(", type_name);
        let encode_fn = format!("fn encode_{}(", type_name);
        let decode_ref = format!("decode_fn : Some (decode_{})", type_name);
        let encode_ref = format!("encode_fn : Some (encode_{})", type_name);

        assert!(
            generated.contains(&decode_fn),
            "Missing decode function for {}",
            type_name
        );
        assert!(
            generated.contains(&encode_fn),
            "Missing encode function for {}",
            type_name
        );
        assert!(
            generated.contains(&decode_ref),
            "Missing decode_fn reference in metadata for {}",
            type_name
        );
        assert!(
            generated.contains(&encode_ref),
            "Missing encode_fn reference in metadata for {}",
            type_name
        );
    }

    println!("✓ All {} types generate decode/encode functions", 5);
}
