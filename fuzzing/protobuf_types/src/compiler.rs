//! Protobuf spec compilation
//!
//! Compiles `.proto` files into `.desc` (FileDescriptorSet) files using `protoc`.
//! Each `.proto` file produces its own `.desc` file.
//! This must happen before fuzzing begins so that descriptor files are ready.

use std::path::{Path, PathBuf};
use std::process::Command;

/// Result of compiling a single `.proto` file.
#[derive(Debug, Clone)]
pub struct CompiledDescriptor {
    /// Path to the compiled `.desc` file
    pub desc_path: PathBuf,
    /// Original `.proto` file name (without extension)
    pub spec_name: String,
    /// The `.proto` filename (e.g., "foo.proto") used to filter owned types
    pub proto_filename: String,
}

/// Compile each `.proto` file in `specs_dir` into its own `.desc` descriptor file.
///
/// Each `.proto` file `foo.proto` produces `foo.desc` in the same directory.
///
/// # Errors
/// Returns an error string if:
/// - `specs_dir` contains no `.proto` files
/// - `protoc` is not installed or fails for any file
pub fn compile_proto_descriptors(specs_dir: &Path) -> Result<Vec<CompiledDescriptor>, String> {
    log::info!(
        "Compiling .proto files from {} to descriptors...",
        specs_dir.display()
    );

    let mut proto_files: Vec<PathBuf> = collect_proto_files(specs_dir)
        .map_err(|e| format!("Failed to read Protobuf specs directory: {}", e))?;
    proto_files.sort();

    if proto_files.is_empty() {
        return Err(format!(
            "No .proto files found in {}",
            specs_dir.display()
        ));
    }

    log::info!("Found {} .proto files to compile", proto_files.len());

    let mut results = Vec::new();

    for proto_file in &proto_files {
        let stem = proto_file
            .file_stem()
            .and_then(|s| s.to_str())
            .ok_or_else(|| format!("Invalid proto filename: {}", proto_file.display()))?;

        // Relative path from specs_dir — this matches what protoc stores in the descriptor
        // and what `msg.parent_file().name()` returns when filtering by source file.
        let proto_filename = proto_file
            .strip_prefix(specs_dir)
            .map_err(|_| format!("Proto file {} is not under specs_dir {}", proto_file.display(), specs_dir.display()))?
            .to_str()
            .ok_or_else(|| format!("Invalid proto path: {}", proto_file.display()))?
            .to_string();

        let desc_path = proto_file.with_extension("desc");

        let mut cmd = Command::new("protoc");
        cmd.arg(format!("--descriptor_set_out={}", desc_path.display()));
        cmd.arg("--include_imports");
        cmd.arg(format!("--proto_path={}", specs_dir.display()));
        cmd.arg(&proto_filename);

        let output = cmd.output().map_err(|e| {
            format!("Failed to run protoc (is it installed?): {}", e)
        })?;

        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr);
            return Err(format!(
                "protoc failed for {}: {}",
                proto_file.display(),
                stderr
            ));
        }

        log::info!("Compiled {} -> {}", proto_file.display(), desc_path.display());

        results.push(CompiledDescriptor {
            desc_path,
            spec_name: stem.to_string(),
            proto_filename,
        });
    }

    log::info!("Compiled {} descriptor files", results.len());
    Ok(results)
}

fn collect_proto_files(dir: &Path) -> std::io::Result<Vec<PathBuf>> {
    let mut files = Vec::new();
    for entry in std::fs::read_dir(dir)? {
        let path = entry?.path();
        if path.is_dir() {
            files.extend(collect_proto_files(&path)?);
        } else if path.extension().and_then(|s| s.to_str()) == Some("proto") {
            files.push(path);
        }
    }
    Ok(files)
}
