//! Shared Protobuf type definitions and discovery for differential fuzzing
//!
//! This crate mirrors the `asn1_types` architecture for Protobuf:
//! - Compiles `.proto` specs into `.desc` descriptor files (one per spec)
//! - Discovers message types from descriptors
//! - Provides a shared API consumed by both `forkserver` and `harness_automation`

pub mod compiler;
pub mod inventory;

pub use compiler::CompiledDescriptor;
pub use inventory::ProtobufType;
pub use prost_reflect;
