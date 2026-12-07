//! Protobuf descriptor loading and parsing
//!
//! Delegates to the `protobuf_types` crate for actual descriptor parsing,
//! wrapping results into the forkserver-specific error type.

use prost_reflect::DescriptorPool;
use std::path::Path;

use super::ProtobufMutationError;

/// Load a descriptor pool from a file
///
/// Currently supports:
/// - Pre-compiled `.desc` descriptor files (FileDescriptorSet)
pub fn load_descriptor_pool(path: &Path) -> Result<DescriptorPool, ProtobufMutationError> {
    let extension = path.extension().and_then(|s| s.to_str()).unwrap_or("");

    match extension {
        "desc" => protobuf_types::inventory::load_descriptor_pool(path)
            .map_err(ProtobufMutationError::DescriptorLoadFailed),
        "proto" => Err(ProtobufMutationError::DescriptorLoadFailed(
            "Loading .proto files directly is not yet supported. \
             Please compile to .desc format using protoc:\n\
             protoc --descriptor_set_out=file.desc --include_imports your_file.proto"
                .to_string(),
        )),
        _ => Err(ProtobufMutationError::DescriptorLoadFailed(format!(
            "Unknown file extension: {}. Expected .desc or .proto",
            extension
        ))),
    }
}
