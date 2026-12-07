// Build script for metadata tests - generates test ASN.1 code at compile time
use std::env;
use std::fs;
use std::path::PathBuf;
use std::process::Command;

fn main() {
    let out_dir = PathBuf::from(env::var("OUT_DIR").unwrap());

    // Create comprehensive test ASN.1 schema
    let asn1_content = r#"
MetadataTestModule DEFINITIONS AUTOMATIC TAGS ::= BEGIN

-- Value constraints
SimpleInt ::= INTEGER (0..100)
ExtInt ::= INTEGER (0..100, ...)
SingleVal ::= INTEGER (42)

-- Size constraints
FixedSize ::= UTF8String (SIZE(10))
RangeSize ::= UTF8String (SIZE(5..50))
ExtSize ::= OCTET STRING (SIZE(1..100, ...))

-- Pattern constraints
Email ::= UTF8String (PATTERN "[a-z]+@[a-z]+\.[a-z]+")

-- User-defined constraints
Prime ::= INTEGER (CONSTRAINED BY { -- must be prime })

-- CONTAINING constraints
Encoded ::= OCTET STRING (CONTAINING Person)

-- Complex types
Person ::= SEQUENCE {
    name UTF8String (SIZE(1..50)),
    age INTEGER (0..120),
    email UTF8String (PATTERN ".*@.*") OPTIONAL
}

Status ::= ENUMERATED { active(0), inactive(1), ... }

ContactInfo ::= CHOICE {
    email UTF8String,
    phone UTF8String (SIZE(10..15))
}

END
"#;

    let asn1_file = out_dir.join("metadata_test.asn1");
    fs::write(&asn1_file, asn1_content).expect("Failed to write ASN.1 file");

    // Find rasn_compiler_cli
    let compiler_path = env::var("CARGO_BIN_EXE_rasn_compiler_cli")
        .or_else(|_| env::var("CARGO_HOME").map(|home| format!("{}/bin/rasn_compiler_cli", home)))
        .unwrap_or_else(|_| String::from("rasn_compiler_cli"));

    let output_file = out_dir.join("generated_metadata_other.rs");

    // Run compiler
    let status = Command::new(&compiler_path)
        .args(&["--module", asn1_file.to_str().unwrap(), "-o", output_file.to_str().unwrap()])
        .status();

    match status {
        Ok(s) if s.success() => {
            println!("cargo:rerun-if-changed=tests/build_metadata_test.rs");
        }
        _ => {
            println!("cargo:warning=Failed to run rasn_compiler_cli for metadata tests");
            println!("cargo:warning=Skipping metadata generation tests");
            // Create empty file so tests can still compile
            fs::write(&output_file, "// Compiler not available\n").ok();
        }
    }
}
