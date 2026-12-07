use std::env;
use std::path::PathBuf;

fn main() {
    let spec_path = env::var("SPEC_PATH")
        .expect("SPEC_PATH environment variable must be set to the .proto file path");

    let spec_path = PathBuf::from(&spec_path);
    let proto_dir = spec_path
        .parent()
        .expect("SPEC_PATH must have a parent directory");

    println!("cargo:rerun-if-changed={}", spec_path.display());
    println!("cargo:rerun-if-env-changed=SPEC_PATH");

    prost_build::Config::new()
        .compile_protos(&[&spec_path], &[proto_dir])
        .expect("Failed to compile protobuf file with prost-build");
}
