//! Mutation API for differential fuzzing
//!
//! This module provides configuration and context types for mutations.

use prost_reflect::MessageDescriptor;
use rasn::types::TypeMetadata;

// ============================================================================
// Mutation Contexts
// ============================================================================

/// Cached metadata for ASN.1 mutations
#[derive(Debug, Clone)]
pub struct Asn1MutationContext {
    pub type_name: String,
    pub codec: rasn::Codec,
    pub metadata: &'static TypeMetadata,
}

/// Cached metadata for Protobuf mutations
#[derive(Debug, Clone)]
pub struct ProtobufMutationContext {
    pub message_name: String,
    pub descriptor: MessageDescriptor,
}

// ============================================================================
// Multi-Arm Bandit Configuration
// ============================================================================

/// Configuration for multi-arm selection
#[derive(Debug, Clone)]
pub struct MultiArmConfig {
    /// Maximum number of arms to select per mutation (must be > 0)
    pub max_arms: usize,
}

impl MultiArmConfig {
    /// Create a new MultiArmConfig with validation
    ///
    /// # Arguments
    /// * `max_arms` - Maximum number of arms to select per mutation
    ///
    /// # Panics
    /// Panics if max_arms is 0
    pub fn new(max_arms: usize) -> Self {
        assert!(max_arms > 0, "max_arms must be greater than 0");
        Self { max_arms }
    }
}
