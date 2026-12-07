//! ASN.1-specific mutation support
//!
//! This module provides structure-aware mutations for ASN.1 types using metadata from the modified rasn library.
//!
//! ## Architecture
//!
//! The mutation system is organized into multiple layers:
//! - **Semantic Layer**: Logical value mutations (implemented in `semantic/`)
//! - **Representation Layer**: Type-aware encoding manipulations (implemented in `representation/`)
//! - **Structural Layer**: TLV-level byte corruptions (implemented in `structural/`)
//! - **Protocol Layer**: Codec-specific rule violations (implemented in `protocol/`)

use libafl_bolts::rands::Rand;
use rasn::types::TypeMetadata;
use rasn::Codec;

// Mutation layers
pub mod protocol;
pub mod representation;
pub mod semantic;
pub mod structural;

// Supporting modules
mod metadata;
mod strategies;
mod utils;

// Re-export generated ASN.1 types from shared crate (registers TypeMetadata via inventory)
// By using the shared asn1_types crate, both forkserver and harness_automation binaries
// will see the same inventory registrations
pub use asn1_types::generated;

// Re-export utilities
pub use utils::{
    decode_with_codec, encode_with_codec, parse_codec, validate_asn1_type, Asn1Config,
    MutationError,
};

// Re-export metadata helpers
pub use metadata::{
    find_type_metadata, get_integer_range, get_mutation_category, get_size_range, MutationCategory,
};

// Re-export strategy enums
pub use strategies::{
    BooleanSemanticStrategy, CompositeSemanticStrategy, EnumeratedSemanticStrategy,
    Ia5StringSemanticStrategy, IntegerSemanticStrategy, MutationStrategy, NullSemanticStrategy,
    NumericStringSemanticStrategy, PrintableStringSemanticStrategy, ProtocolStrategy,
    RealSemanticStrategy, RepresentationStrategy, SemanticStrategy, StringBitsSemanticStrategy,
    StringSemanticStrategy, StructuralStrategy, TimeSemanticStrategy,
    UniversalStringSemanticStrategy, Utf8StringSemanticStrategy,
};

/// ASN.1-specific mutator
///
/// Implements structure-aware mutations based on rasn's TypeMetadata system.
/// Supports INTEGER, OCTET STRING, ENUMERATED, and BIT STRING types.
#[derive(Debug, Clone)]
pub struct Asn1Mutator {
    /// Cached metadata for the configured ASN.1 type
    cached_metadata: &'static TypeMetadata,
    /// Codec to use for encoding/decoding
    codec: Codec,
    /// Pre-built vector of all available mutation strategies
    all_strategies: Vec<MutationStrategy>,
}

impl Asn1Mutator {
    /// Create a new ASN.1 mutator from configuration
    pub fn new(config: Asn1Config) -> Self {
        let cached_metadata = find_type_metadata(&config.type_name)
            .expect("Type metadata should be validated during CLI parsing");

        // Pre-build the strategy vector once at construction, filtering out
        // strategies that don't apply to the configured codec or ASN.1 type.
        // This avoids registering bandit arms that would always return
        // UnsupportedCodec / UnsupportedType.
        let mut all_strategies: Vec<MutationStrategy> = MutationStrategy::all()
            .filter(|s| s.applies_to_type(config.codec, cached_metadata))
            .collect();
        if all_strategies.is_empty() {
            all_strategies = MutationStrategy::all()
                .filter(|s| s.applies_to(config.codec))
                .collect();
        }

        Self {
            cached_metadata,
            codec: config.codec,
            all_strategies,
        }
    }

    /// Get the number of available mutation strategies
    pub fn num_strategies(&self) -> usize {
        self.all_strategies.len()
    }

    /// Get a strategy by index for bandit arm selection
    pub fn get_strategy(&self, arm: usize) -> Option<&MutationStrategy> {
        self.all_strategies.get(arm)
    }

    /// Get the cached metadata for this mutator
    pub fn metadata(&self) -> &'static TypeMetadata {
        self.cached_metadata
    }

    /// Get the mutation strategy for the configured type
    pub fn mutation_strategy(&self) -> MutationCategory {
        get_mutation_category(self.cached_metadata)
    }

    /// Attempt to decode and mutate the input bytes using a specific strategy
    ///
    /// # Multi-Layer Mutation Architecture
    ///
    /// The mutation system uses 4 layers with 52 total strategies:
    ///
    /// ## Semantic Layer (24 strategies)
    /// Value-level mutations that test logical constraints:
    /// - INTEGER: Boundary values, constraint violations, arbitrary precision
    /// - OCTET STRING: Size boundaries, content mutations
    /// - ENUMERATED: Valid/invalid discriminants
    ///
    /// ## Representation Layer (5 strategies)
    /// Type-aware encoding variations that preserve semantic values:
    /// - INTEGER: Padding with leading zeros/ones, longest encoding
    /// - BOOLEAN: Non-canonical TRUE values
    ///
    /// ## Structural Layer (18 strategies)
    /// TLV-level byte corruptions (type-agnostic):
    /// - TAG: Flip constructed bit, change class, corrupt number
    /// - LENGTH: Incorrect, non-minimal, indefinite
    /// - VALUE: Bit flips, insertions, deletions, patterns
    ///
    /// ## Protocol Layer (5 strategies)
    /// Codec-specific rule violations:
    /// - DER: Minimal length, definite length, canonical boolean, shortest OID
    ///
    /// # Arguments
    /// * `input` - The bytes to mutate
    /// * `rand` - Random number generator
    /// * `strategy` - The specific mutation strategy to apply
    ///
    /// # Returns
    /// `Some(mutated_bytes)` if successful, `None` if decode failed or mutation was skipped
    pub fn mutate_bytes<R: Rand>(
        &mut self,
        input: &[u8],
        rand: &mut R,
        strategy: &MutationStrategy,
    ) -> Option<Vec<u8>> {
        let metadata = self.cached_metadata;
        let codec = self.codec;

        // Dispatch to appropriate layer based on strategy variant
        let result = match strategy {
            MutationStrategy::Semantic(s) => {
                semantic::mutate_semantic(input, metadata, codec, rand, *s)
            }
            MutationStrategy::Representation(s) => {
                representation::mutate_representation(input, codec, rand, *s)
            }
            MutationStrategy::Structural(s) => {
                structural::mutate_structural(input, codec, rand, *s)
            }
            MutationStrategy::Protocol(s) => protocol::mutate_protocol(input, codec, rand, *s),
        };

        result.ok()
    }

    /// Validate that input can be decoded
    pub fn can_decode(&self, input: &[u8]) -> bool {
        // Try to decode based on mutation strategy
        match get_mutation_category(self.cached_metadata) {
            MutationCategory::Integer => {
                use rasn::types::Integer;
                decode_with_codec::<Integer>(input, self.codec).is_ok()
            }
            MutationCategory::OctetString => {
                use rasn::types::OctetString;
                decode_with_codec::<OctetString>(input, self.codec).is_ok()
            }
            MutationCategory::Enumerated => {
                use rasn::types::Integer;
                decode_with_codec::<Integer>(input, self.codec).is_ok()
            }
            MutationCategory::BitString => {
                use rasn::types::BitString;
                decode_with_codec::<BitString>(input, self.codec).is_ok()
            }
            MutationCategory::Time => {
                // Try all three time types
                use chrono::{DateTime, FixedOffset, NaiveDate, Utc};
                decode_with_codec::<DateTime<Utc>>(input, self.codec).is_ok()
                    || decode_with_codec::<DateTime<FixedOffset>>(input, self.codec).is_ok()
                    || decode_with_codec::<NaiveDate>(input, self.codec).is_ok()
            }
            _ => false,
        }
    }
}
