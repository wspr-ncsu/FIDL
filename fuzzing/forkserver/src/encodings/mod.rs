//! Encoding-specific mutation support for differential fuzzing
//!
//! This module provides an abstraction for structure-aware mutations across different
//! encoding formats (ASN.1, Protobuf, etc.). Each encoding implements its own mutator
//! that understands the semantics of that format.

use libafl_bolts::rands::Rand;

pub mod asn1;
pub mod protobuf;

/// Enum containing all supported encoding mutators
///
/// This enum uses dispatch instead of trait objects for simplicity and performance:
/// - No vtable overhead (direct enum dispatch)
/// - Simpler mental model (concrete types)
/// - Easier to debug (concrete types in stack traces)
/// - Better compiler optimization opportunities
/// - Stack-allocated (no heap allocation)
#[derive(Debug, Clone)]
pub enum EncodingMutator {
    Asn1(asn1::Asn1Mutator),
    Protobuf(protobuf::ProtobufMutator),
}

impl EncodingMutator {
    /// Get the name of this encoding (e.g., "ASN.1", "Protobuf")
    pub fn name(&self) -> &str {
        match self {
            Self::Asn1(_) => "ASN.1",
            Self::Protobuf(_) => "Protobuf",
        }
    }

    /// Attempt to decode and mutate the input bytes using a specific strategy
    ///
    /// # Arguments
    ///
    /// * `input` - The input bytes to mutate
    /// * `rand` - Random number generator
    /// * `arm` - The bandit arm index (0 to num_strategies-1) which maps to a strategy
    ///
    /// Returns `Some(mutated_bytes)` if successful, `None` if decode failed, skipped, or invalid strategy
    pub fn mutate_bytes_with_strategy<R: Rand>(
        &mut self,
        input: &[u8],
        rand: &mut R,
        arm: usize,
    ) -> Option<Vec<u8>> {
        match self {
            Self::Asn1(m) => {
                // Copy the strategy to avoid borrow checker issues
                let strategy = *m.get_strategy(arm)?;
                m.mutate_bytes(input, rand, &strategy)
            }
            Self::Protobuf(m) => {
                // Copy the strategy to avoid borrow checker issues
                let strategy = *m.get_strategy(arm)?;
                m.mutate_bytes(input, rand, &strategy)
            }
        }
    }

    /// Get the number of strategies supported by this encoder
    pub fn num_strategies(&self) -> usize {
        match self {
            Self::Asn1(m) => m.num_strategies(),
            Self::Protobuf(m) => m.num_strategies(),
        }
    }

    /// Get the name of a strategy by its arm index
    pub fn get_strategy_name(&self, arm: usize) -> Option<String> {
        match self {
            Self::Asn1(m) => m.get_strategy(arm).map(|s| format!("{:?}", s)),
            Self::Protobuf(m) => m.get_strategy(arm).map(|s| format!("{:?}", s)),
        }
    }
}
