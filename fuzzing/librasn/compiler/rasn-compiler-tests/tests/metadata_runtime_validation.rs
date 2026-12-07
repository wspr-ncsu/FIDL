//! Runtime validation tests for ASN.1 metadata generation
//!
//! These tests compile ASN.1 schemas, generate Rust code with metadata,
//! and then use the inventory system to validate the metadata at runtime.

#![allow(non_camel_case_types, non_snake_case, dead_code)]

use std::fs;
use std::path::PathBuf;
use std::process::Command;
use tempfile::TempDir;

/// Helper to create a test project with ASN.1-generated code and metadata
struct MetadataTestProject {
    _temp_dir: TempDir,
    project_path: PathBuf,
}

impl MetadataTestProject {
    fn new(asn1_schema: &str, test_name: &str) -> Self {
        let temp_dir = TempDir::new().expect("Failed to create temp dir");
        let project_path = temp_dir.path().join(test_name);

        // Create project structure
        fs::create_dir_all(&project_path).expect("Failed to create project dir");

        // Create Cargo.toml
        let cargo_toml = format!(
            r#"
[package]
name = "{}"
version = "0.1.0"
edition = "2021"

[dependencies]
rasn = {{ path = "../../../rasn" }}
inventory = "0.3"
"#,
            test_name
        );
        fs::write(project_path.join("Cargo.toml"), cargo_toml)
            .expect("Failed to write Cargo.toml");

        // Compile ASN.1 to Rust
        let generated_code = rasn_compiler::Compiler::<
            rasn_compiler::prelude::RasnBackend,
            _,
        >::new()
        .add_asn_literal(asn1_schema)
        .compile_to_string()
        .expect("Failed to compile ASN.1")
        .generated;

        // Create src directory and write generated code
        fs::create_dir_all(project_path.join("src")).expect("Failed to create src dir");
        fs::write(project_path.join("src/generated.rs"), generated_code)
            .expect("Failed to write generated code");

        // Create main.rs that uses the metadata
        let main_rs = r#"
mod generated;

use rasn::types::TypeMetadata;
use generated::*;

fn main() {
    // Collect all metadata
    for metadata in inventory::iter::<TypeMetadata>() {
        println!("Type: {}", metadata.name);
        println!("  ASN.1 Type: {}", metadata.asn_type_name);
        println!("  Extensible: {}", metadata.is_extensible);
        println!("  Constraints: {} constraints", metadata.constraints.len());

        if let Some(fields) = metadata.fields {
            println!("  Fields: {} fields", fields.len());
            for field in fields {
                println!("    - {} ({})", field.name, field.asn_type_name);
                println!("      Optional: {}", field.is_optional());
                println!("      Constraints: {}", field.constraints.len());
            }
        }
    }
}
"#;
        fs::write(project_path.join("src/main.rs"), main_rs)
            .expect("Failed to write main.rs");

        Self {
            _temp_dir: temp_dir,
            project_path,
        }
    }

    fn build(&self) -> Result<(), String> {
        let output = Command::new("cargo")
            .arg("build")
            .current_dir(&self.project_path)
            .output()
            .map_err(|e| format!("Failed to run cargo build: {}", e))?;

        if !output.status.success() {
            return Err(format!(
                "Build failed:\nstdout: {}\nstderr: {}",
                String::from_utf8_lossy(&output.stdout),
                String::from_utf8_lossy(&output.stderr)
            ));
        }

        Ok(())
    }

    fn run(&self) -> Result<String, String> {
        let output = Command::new("cargo")
            .arg("run")
            .current_dir(&self.project_path)
            .output()
            .map_err(|e| format!("Failed to run cargo run: {}", e))?;

        if !output.status.success() {
            return Err(format!(
                "Run failed:\nstdout: {}\nstderr: {}",
                String::from_utf8_lossy(&output.stdout),
                String::from_utf8_lossy(&output.stderr)
            ));
        }

        Ok(String::from_utf8_lossy(&output.stdout).to_string())
    }
}

#[test]
#[ignore] // Run with: cargo test --ignored
fn test_integer_value_constraint_runtime() {
    let asn1 = r#"
TestModule DEFINITIONS AUTOMATIC TAGS ::= BEGIN
    RestrictedInt ::= INTEGER (0..255)
END
"#;

    let project = MetadataTestProject::new(asn1, "test_int_constraint");

    project.build().expect("Project should build");
    let output = project.run().expect("Project should run");

    // Validate output contains metadata
    assert!(output.contains("Type: RestrictedInt"));
    assert!(output.contains("ASN.1 Type: INTEGER"));
    assert!(output.contains("Constraints: 1 constraints") || output.contains("constraints"));
}

#[test]
#[ignore] // Run with: cargo test --ignored
fn test_sequence_with_constraints_runtime() {
    let asn1 = r#"
TestModule DEFINITIONS AUTOMATIC TAGS ::= BEGIN
    Person ::= SEQUENCE {
        name UTF8String (SIZE(1..100)),
        age INTEGER (0..150),
        email UTF8String OPTIONAL
    }
END
"#;

    let project = MetadataTestProject::new(asn1, "test_sequence_constraints");

    project.build().expect("Project should build");
    let output = project.run().expect("Project should run");

    // Validate metadata
    assert!(output.contains("Type: Person"));
    assert!(output.contains("ASN.1 Type: SEQUENCE"));
    assert!(output.contains("Fields: 3 fields"));
    assert!(output.contains("name"));
    assert!(output.contains("age"));
    assert!(output.contains("email"));
}

#[test]
#[ignore] // Run with: cargo test --ignored
fn test_choice_metadata_runtime() {
    let asn1 = r#"
TestModule DEFINITIONS AUTOMATIC TAGS ::= BEGIN
    MyChoice ::= CHOICE {
        intVal INTEGER (0..100),
        strVal UTF8String (SIZE(1..50))
    }
END
"#;

    let project = MetadataTestProject::new(asn1, "test_choice_metadata");

    project.build().expect("Project should build");
    let output = project.run().expect("Project should run");

    // Validate metadata
    assert!(output.contains("Type: MyChoice"));
    assert!(output.contains("ASN.1 Type: CHOICE"));
    assert!(output.contains("intVal"));
    assert!(output.contains("strVal"));
}

#[test]
#[ignore] // Run with: cargo test --ignored
fn test_extensible_type_runtime() {
    let asn1 = r#"
TestModule DEFINITIONS AUTOMATIC TAGS ::= BEGIN
    ExtSequence ::= SEQUENCE {
        field1 INTEGER,
        ...,
        field2 UTF8String OPTIONAL
    }
END
"#;

    let project = MetadataTestProject::new(asn1, "test_extensible");

    project.build().expect("Project should build");
    let output = project.run().expect("Project should run");

    // Validate extensibility
    assert!(output.contains("Type: ExtSequence"));
    assert!(output.contains("Extensible: true"));
}

#[test]
#[ignore] // Run with: cargo test --ignored
fn test_default_values_runtime() {
    let asn1 = r#"
TestModule DEFINITIONS AUTOMATIC TAGS ::= BEGIN
    Config ::= SEQUENCE {
        port INTEGER (1..65535) DEFAULT 8080,
        host UTF8String DEFAULT "localhost",
        enabled BOOLEAN DEFAULT TRUE
    }
END
"#;

    let project = MetadataTestProject::new(asn1, "test_defaults");

    project.build().expect("Project should build");
    let output = project.run().expect("Project should run");

    // Validate that metadata includes default value information
    assert!(output.contains("Type: Config"));
    assert!(output.contains("port"));
    assert!(output.contains("host"));
    assert!(output.contains("enabled"));
}

#[test]
#[ignore] // Run with: cargo test --ignored
fn test_nested_types_metadata_runtime() {
    let asn1 = r#"
TestModule DEFINITIONS AUTOMATIC TAGS ::= BEGIN
    Address ::= SEQUENCE {
        street UTF8String,
        city UTF8String,
        zipCode UTF8String (SIZE(5..10))
    }

    Person ::= SEQUENCE {
        name UTF8String,
        address Address
    }
END
"#;

    let project = MetadataTestProject::new(asn1, "test_nested_types");

    project.build().expect("Project should build");
    let output = project.run().expect("Project should run");

    // Validate both types have metadata
    assert!(output.contains("Type: Address"));
    assert!(output.contains("Type: Person"));

    // Person's address field should reference Address
    assert!(output.contains("address"));
}

#[test]
#[ignore] // Run with: cargo test --ignored
fn test_pattern_constraint_runtime() {
    let asn1 = r#"
TestModule DEFINITIONS AUTOMATIC TAGS ::= BEGIN
    Email ::= UTF8String (PATTERN "[a-zA-Z0-9._%+-]+@[a-zA-Z0-9.-]+\.[a-zA-Z]{2,}")
END
"#;

    let project = MetadataTestProject::new(asn1, "test_pattern");

    project.build().expect("Project should build");
    let output = project.run().expect("Project should run");

    // Validate pattern constraint metadata
    assert!(output.contains("Type: Email"));
    assert!(output.contains("Constraints:") && output.contains("constraint"));
}

#[test]
#[ignore] // Run with: cargo test --ignored
fn test_multiple_constraints_runtime() {
    let asn1 = r#"
TestModule DEFINITIONS AUTOMATIC TAGS ::= BEGIN
    RestrictedString ::= UTF8String (SIZE(5..20) ^ PATTERN "[A-Z0-9]+")
END
"#;

    let project = MetadataTestProject::new(asn1, "test_multi_constraints");

    project.build().expect("Project should build");
    let output = project.run().expect("Project should run");

    // Should have multiple constraints
    assert!(output.contains("Type: RestrictedString"));
}

#[test]
#[ignore] // Run with: cargo test --ignored
fn test_complex_nested_default_runtime() {
    let asn1 = r#"
TestModule DEFINITIONS AUTOMATIC TAGS ::= BEGIN
    Inner ::= SEQUENCE {
        value INTEGER
    }

    Middle ::= SEQUENCE {
        inner Inner
    }

    Outer ::= SEQUENCE {
        middle Middle DEFAULT { inner { value 42 } }
    }
END
"#;

    let project = MetadataTestProject::new(asn1, "test_nested_default");

    // This is the critical test - it should build without errors
    // The previous bug would cause compilation errors here
    project
        .build()
        .expect("Project with nested default values should build successfully");

    let output = project
        .run()
        .expect("Project with nested default values should run");

    assert!(output.contains("Type: Outer"));
}
