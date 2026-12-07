//! Protobuf type discovery from compiled descriptors
//!
//! Analogous to `asn1_types::inventory`, this module discovers Protobuf message
//! types from compiled `.desc` files and provides lookup utilities.

use prost::Message;
use prost_reflect::DescriptorPool;
use std::collections::HashSet;
use std::path::{Path, PathBuf};

/// A discovered Protobuf message type with its associated descriptor.
#[derive(Debug, Clone)]
pub struct ProtobufType {
    /// Fully-qualified message name (e.g., "mypackage.MyMessage")
    pub full_name: String,
    /// Path to the `.desc` file containing this type
    pub descriptor_path: PathBuf,
}

/// Load a `DescriptorPool` from a compiled `.desc` file.
///
/// Useful when callers need direct access to the pool for reflection.
pub fn load_descriptor_pool(desc_path: &Path) -> Result<DescriptorPool, String> {
    let bytes = std::fs::read(desc_path)
        .map_err(|e| format!("Failed to read descriptor file {}: {}", desc_path.display(), e))?;

    let fds = prost_types::FileDescriptorSet::decode(&bytes[..])
        .map_err(|e| format!("Failed to decode descriptor: {}", e))?;

    DescriptorPool::from_file_descriptor_set(fds)
        .map_err(|e| format!("Failed to build descriptor pool: {}", e))
}

/// Discover Protobuf message types owned by a specific `.proto` file within a descriptor.
///
/// Filters out messages from imported dependencies (e.g., google/protobuf/*),
/// returning only messages defined in `proto_filename`.
///
/// Returns a sorted, deduplicated list of fully-qualified message names.
pub fn discover_types(desc_path: &Path, proto_filename: &str) -> Result<Vec<String>, String> {
    log::info!(
        "Discovering Protobuf message types from descriptor: {} (source: {})",
        desc_path.display(),
        proto_filename
    );

    let pool = load_descriptor_pool(desc_path)?;

    let mut message_names: Vec<String> = pool
        .all_messages()
        .filter(|msg| msg.parent_file().name() == proto_filename && !msg.is_map_entry())
        .map(|msg| msg.full_name().to_string())
        .collect();

    message_names.sort();
    message_names.dedup();

    log::info!(
        "Discovered {} Protobuf message types from {}",
        message_names.len(),
        proto_filename
    );
    log::debug!("Protobuf types: {:?}", message_names);

    Ok(message_names)
}

/// Compile `.proto` specs and discover message types in one step.
///
/// Each `.proto` file is compiled to its own `.desc` file. Returns a deduplicated
/// list of `ProtobufType` entries, each mapping a fully-qualified message name to
/// its descriptor file. Only messages defined in each `.proto` file are included
/// (imported dependencies like google/protobuf are excluded).
pub fn discover_types_from_specs(specs_dir: &Path) -> Result<Vec<ProtobufType>, String> {
    let compiled = crate::compiler::compile_proto_descriptors(specs_dir)?;

    let mut types = Vec::new();
    let mut seen = HashSet::new();

    for desc in &compiled {
        let names = discover_types(&desc.desc_path, &desc.proto_filename)?;
        for name in names {
            if seen.insert(name.clone()) {
                types.push(ProtobufType {
                    full_name: name,
                    descriptor_path: desc.desc_path.clone(),
                });
            }
        }
    }

    Ok(types)
}
