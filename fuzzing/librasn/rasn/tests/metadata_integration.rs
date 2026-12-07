//! Full integration test for metadata generation
//!
//! This test:
//! 1. Creates a comprehensive ASN.1 schema file
//! 2. Runs the rasn_compiler_cli to generate Rust code
//! 3. Validates that the generated code contains expected patterns

use std::fs;
use std::path::PathBuf;
use std::process::Command;

#[test]
fn test_metadata_from_compiler_cli() {
    // Check if compiler CLI is available, skip test if not
    let compiler_paths = vec![
        "../compiler/target/release/rasn_compiler_cli",
        "../compiler/target/debug/rasn_compiler_cli",
        "/data/git/librasn/compiler/target/release/rasn_compiler_cli",
        "/data/git/librasn/compiler/target/debug/rasn_compiler_cli",
    ];

    let compiler_path = compiler_paths.iter()
        .find(|p| PathBuf::from(p).exists())
        .map(|p| p.to_string());

    if compiler_path.is_none() {
        eprintln!("Skipping test: rasn_compiler_cli not found. Build it with: cd ../compiler && cargo build --bin rasn_compiler_cli --features cli");
        return;
    }

    let compiler_path = compiler_path.unwrap();

    // Create a temporary directory for test files
    let test_dir = std::env::temp_dir().join("rasn_metadata_test");
    fs::create_dir_all(&test_dir).expect("Failed to create test directory");
    
    // Create comprehensive ASN.1 schema
    let asn1_content = r#"TestModule DEFINITIONS AUTOMATIC TAGS::= BEGIN

-- Simple SEQUENCE with required fields
Person ::= SEQUENCE {
    name UTF8String (SIZE(1..100)),
    age INTEGER (0..150),
    email UTF8String OPTIONAL
}

-- SEQUENCE with DEFAULT values
PersonWithDefaults ::= SEQUENCE {
    name UTF8String,
    age INTEGER DEFAULT 42,
    active BOOLEAN DEFAULT TRUE,
    status Status DEFAULT active
}

-- ENUMERATED type
Status ::= ENUMERATED {
    active(0),
    inactive(1),
    pending(2)
}

-- CHOICE type
ContactMethod ::= CHOICE {
    email UTF8String,
    phone UTF8String,
    address Address
}

-- Nested SEQUENCE
Address ::= SEQUENCE {
    street UTF8String,
    city UTF8String,
    zipCode UTF8String (SIZE(5..10))
}

-- SEQUENCE with constraints
Temperature ::= SEQUENCE {
    celsius INTEGER (-273..1000),
    unit UTF8String (FROM("C" | "F" | "K"))
}

-- Complex nested structure
Employee ::= SEQUENCE {
    person Person,
    contact ContactMethod,
    address Address OPTIONAL,
    salary INTEGER DEFAULT 50000
}

END
"#;

    let asn1_file = test_dir.join("test_metadata.asn1");
    let generated_file = test_dir.join("generated.rs");
    
    // Write ASN.1 file
    fs::write(&asn1_file, asn1_content).expect("Failed to write ASN.1 file");

    // Run compiler CLI (path was validated at the start of the test)
    let output = Command::new(&compiler_path)
        .arg("--module")
        .arg(&asn1_file)
        .arg("-o")
        .arg(&generated_file)
        .output()
        .expect("Failed to execute compiler");
    
    if !output.status.success() {
        eprintln!("Compiler stderr: {}", String::from_utf8_lossy(&output.stderr));
        eprintln!("Compiler stdout: {}", String::from_utf8_lossy(&output.stdout));
        panic!("Compiler failed");
    }
    
    // Verify generated file exists
    assert!(
        generated_file.exists(),
        "Generated file should exist at {:?}",
        generated_file
    );
    
    // Include the generated code
    // We'll use a module to include it
    let generated_code = fs::read_to_string(&generated_file)
        .expect("Failed to read generated file");
    
    // Write to a location we can include
    let include_file = test_dir.join("test_generated.rs");
    fs::write(&include_file, generated_code).expect("Failed to write include file");
    
    // Note: We can't dynamically include at runtime, so we'll verify the file was generated
    // and contains expected patterns. For full integration, the generated file would need
    // to be included at compile time, which requires a build script or manual inclusion.
    
    // Verify generated code contains inventory submissions
    let generated_content = fs::read_to_string(&generated_file)
        .expect("Failed to read generated file");
    
    assert!(
        generated_content.contains("inventory::submit"),
        "Generated code should contain inventory submissions"
    );
    
    // Verify all expected types are mentioned in generated code
    let expected_types = [
        "Person", "PersonWithDefaults", "Status", "ContactMethod",
        "Address", "Temperature", "Employee"
    ];
    
    for type_name in &expected_types {
        assert!(
            generated_content.contains(type_name),
            "Generated code should contain type: {}",
            type_name
        );
    }
    
    // Clean up (optional - comment out for debugging)
    // fs::remove_dir_all(&test_dir).ok();
}

// Note: A full integration test that validates metadata at runtime would require:
// 1. A build script to generate the code before compilation
// 2. Including it with: include!("generated.rs")
// 3. Running inventory validation tests on the included types
//
// The test above validates that the compiler generates code with the expected
// structure and patterns. For runtime validation, see the tests in
// compiler/rasn-compiler-tests/tests/metadata_api_validation.rs
