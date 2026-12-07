// Build script for rasn crate - compiles comprehensive_metadata_test.asn1 to generated_metadata.rs
use std::env;
use std::path::PathBuf;
use std::process::Command;

fn main() {
    // Only compile if we're running tests
    if env::var("CARGO_PKG_NAME").unwrap() != "rasn" {
        return;
    }

    let test_dir = PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap()).join("tests");
    let asn1_file = test_dir.join("comprehensive_metadata_test.asn1");
    let generated_file = test_dir.join("generated_metadata.rs");
    
    // Check if ASN.1 file exists
    if !asn1_file.exists() {
        println!("cargo:warning=ASN.1 file not found: {:?}", asn1_file);
        return;
    }
    
    // Find compiler CLI (try release first, then debug)
    let repo_root = PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap()).parent().unwrap().to_path_buf();
    let compiler_paths = [
        repo_root.join("compiler/target/release/rasn_compiler_cli"),
        repo_root.join("compiler/target/debug/rasn_compiler_cli"),
    ];

    let compiler_path = match compiler_paths.iter().find(|path| path.exists()) {
        Some(path) => path,
        None => {
            println!("cargo:warning=Compiler CLI not found. Skipping ASN.1 compilation.");
            println!("cargo:warning=Build it with: cd compiler && cargo build --release --bin rasn_compiler_cli --features cli");
            return;
        }
    };
    
    // Run compiler CLI
    let output = match Command::new(compiler_path)
        .arg("--module")
        .arg(&asn1_file)
        .arg("-o")
        .arg(&generated_file)
        .output()
    {
        Ok(output) => output,
        Err(e) => {
            println!("cargo:warning=Failed to execute compiler: {}", e);
            return;
        }
    };
    
    if !output.status.success() {
        println!("cargo:warning=Compiler failed");
        println!("cargo:warning=stderr: {}", String::from_utf8_lossy(&output.stderr));
        println!("cargo:warning=stdout: {}", String::from_utf8_lossy(&output.stdout));
        return;
    }
    
    // Tell cargo to rerun if ASN.1 file changes
    println!("cargo:rerun-if-changed={}", asn1_file.display());
    println!("cargo:rerun-if-changed={}", compiler_path.display());
}
