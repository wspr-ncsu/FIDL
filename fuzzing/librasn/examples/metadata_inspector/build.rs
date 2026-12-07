use std::env;
use std::fs;
use std::path::PathBuf;

fn main() {
    let out_dir = PathBuf::from(env::var("OUT_DIR").unwrap());
    let schema_path = PathBuf::from("schema/example.asn1");

    // Read the ASN.1 schema file
    let asn1_content = fs::read_to_string(&schema_path)
        .expect("Failed to read ASN.1 schema file");

    // Compile the ASN.1 schema to Rust code
    let compiled = rasn_compiler::Compiler::<rasn_compiler::prelude::RasnBackend, _>::new()
        .add_asn_literal(&asn1_content)
        .compile_to_string()
        .expect("Failed to compile ASN.1 schema");

    // Write the generated code to the output directory
    let output_path = out_dir.join("example_schema.rs");
    fs::write(&output_path, compiled.generated)
        .expect("Failed to write generated code");

    // Tell Cargo to rerun if the schema file changes
    println!("cargo:rerun-if-changed=schema/example.asn1");
    println!("cargo:rerun-if-changed=build.rs");
}
