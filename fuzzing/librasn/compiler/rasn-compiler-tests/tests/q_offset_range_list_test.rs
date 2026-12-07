#![allow(non_camel_case_types)]

use rasn_compiler::prelude::*;

/// Test that Q-OffsetRangeList generates correct default function names
/// This test verifies the fix for the bug where function calls and definitions
/// used different parent names (original ASN.1 name vs Rust title case name),
/// causing a mismatch in generated function names.
///
/// The key requirement is that function definitions and calls use the SAME name.
/// The compiler converts "Q-OffsetRangeList" to "q_offset_range_list" in snake_case.
#[test]
fn test_q_offset_range_list_default_functions() {
    let asn1_schema = r#"
        Q-OffsetRange ::= ENUMERATED {
            dB-24, dB-22, dB-20, dB-18, dB-16, dB-14,
            dB-12, dB-10, dB-8, dB-6, dB-5, dB-4, dB-3,
            dB-2, dB-1, dB0, dB1, dB2, dB3, dB4, dB5,
            dB6, dB8, dB10, dB12, dB14, dB16, dB18,
            dB20, dB22, dB24
        }

        Q-OffsetRangeList ::= SEQUENCE {
            rsrpOffsetSSB                       Q-OffsetRange               DEFAULT dB0,
            rsrqOffsetSSB                       Q-OffsetRange               DEFAULT dB0,
            sinrOffsetSSB                       Q-OffsetRange               DEFAULT dB0,
            rsrpOffsetCSI-RS                    Q-OffsetRange               DEFAULT dB0,
            rsrqOffsetCSI-RS                    Q-OffsetRange               DEFAULT dB0,
            sinrOffsetCSI-RS                    Q-OffsetRange               DEFAULT dB0
        }
    "#;

    // Compile the schema
    let result = Compiler::<RasnBackend, _>::new()
        .add_asn_literal(&format!(
            "TestModule DEFINITIONS AUTOMATIC TAGS::= BEGIN {} END",
            asn1_schema
        ))
        .compile_to_string();

    assert!(result.is_ok(), "Compilation should succeed");

    let generated = result.unwrap().generated;

    // Verify that the generated code contains the correct function names
    // The function names use "q_offset_range_list" - the snake_case conversion of "Q-OffsetRangeList"

    // Check that function definitions use the correct name
    assert!(
        generated.contains("fn q_offset_range_list_rsrp_offset_ssb_default"),
        "Function definition should use q_offset_range_list"
    );
    assert!(
        generated.contains("fn q_offset_range_list_sinr_offset_ssb_default"),
        "Function definition should use q_offset_range_list"
    );
    assert!(
        generated.contains("fn q_offset_range_list_rsrp_offset_csi_rs_default"),
        "Function definition should use q_offset_range_list"
    );

    // Check that function calls in default annotations use the same name
    // Note: The annotations use quoted strings: default = "function_name"
    assert!(
        generated.contains(r#"default = "q_offset_range_list_rsrp_offset_ssb_default""#),
        "Function call should match function definition name"
    );
    assert!(
        generated.contains(r#"default = "q_offset_range_list_sinr_offset_ssb_default""#),
        "Function call should match function definition name"
    );
    assert!(
        generated.contains(r#"default = "q_offset_range_list_rsrp_offset_csi_rs_default""#),
        "Function call should match function definition name"
    );
}

/// Test that function names are consistent between call sites and definitions
/// This is the core issue: when parent_name is "Q-OffsetRangeList", it should
/// convert to "q_offset_range_list" consistently in both function definitions and calls.
#[test]
fn test_q_offset_range_list_function_name_consistency() {
    let asn1_schema = r#"
        Q-OffsetRange ::= ENUMERATED {
            dB-24, dB-22, dB-20, dB-18, dB-16, dB-14,
            dB-12, dB-10, dB-8, dB-6, dB-5, dB-4, dB-3,
            dB-2, dB-1, dB0, dB1, dB2, dB3, dB4, dB5,
            dB6, dB8, dB10, dB12, dB14, dB16, dB18,
            dB20, dB22, dB24
        }

        Q-OffsetRangeList ::= SEQUENCE {
            rsrpOffsetSSB                       Q-OffsetRange               DEFAULT dB0,
            rsrqOffsetSSB                       Q-OffsetRange               DEFAULT dB0,
            sinrOffsetSSB                       Q-OffsetRange               DEFAULT dB0,
            rsrpOffsetCSI-RS                    Q-OffsetRange               DEFAULT dB0,
            rsrqOffsetCSI-RS                    Q-OffsetRange               DEFAULT dB0,
            sinrOffsetCSI-RS                    Q-OffsetRange               DEFAULT dB0
        }
    "#;

    // Compile the schema
    let result = Compiler::<RasnBackend, _>::new()
        .add_asn_literal(&format!(
            "TestModule DEFINITIONS AUTOMATIC TAGS::= BEGIN {} END",
            asn1_schema
        ))
        .compile_to_string();

    assert!(result.is_ok(), "Compilation should succeed");

    let generated = result.unwrap().generated;

    // Extract all function definitions and calls
    // Function definitions: fn q_offset_range_list_*_default()
    // Function calls in annotations: default = "q_offset_range_list_*_default"

    // Verify all 6 fields have matching function names
    let fields = [
        "rsrp_offset_ssb",
        "rsrq_offset_ssb",
        "sinr_offset_ssb",
        "rsrp_offset_csi_rs",
        "rsrq_offset_csi_rs",
        "sinr_offset_csi_rs",
    ];

    for field in &fields {
        let fn_name = format!("q_offset_range_list_{}_default", field);

        // Check function definition exists
        let def_pattern = format!("fn {}", fn_name);
        assert!(
            generated.contains(&def_pattern),
            "Function definition '{}' should exist",
            def_pattern
        );

        // Check function call in annotation exists (annotations use quoted strings)
        let call_pattern = format!(r#"default = "{}""#, fn_name);
        assert!(
            generated.contains(&call_pattern),
            "Function call '{}' should exist in annotation",
            call_pattern
        );
    }
}
