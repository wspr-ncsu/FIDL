//! Representation Layer - Type-aware encoding mutations
//!
//! This layer performs mutations that preserve semantic values but use different
//! encoding representations. These mutations test decoder robustness to non-canonical
//! encodings and help identify implementations that are overly strict or overly lenient.
//!
//! # Key Concepts
//!
//! - **Semantic Preservation**: Decoded value remains the same
//! - **Encoding Variation**: Different byte representation of the same value
//! - **Codec Awareness**: Some mutations only apply to BER/DER (TLV-based)
//!
//! # Examples
//!
//! ## INTEGER Padding
//! ```text
//! Value: 127
//! Minimal:  02 01 7F
//! Padded:   02 02 00 7F  (same value, different encoding)
//! ```
//!
//! ## BOOLEAN Non-Canonical
//! ```text
//! Value: TRUE
//! Canonical: 01 01 FF
//! Arbitrary: 01 01 42  (any non-zero = true)
//! ```

use libafl_bolts::rands::Rand;
use rasn::Codec;

use crate::encodings::asn1::{strategies::RepresentationStrategy, MutationError};

pub mod boolean;
pub mod integer_padding;

/// Apply representation-layer mutation
///
/// This function routes to type-specific representation mutators based on the strategy.
pub fn mutate_representation<R: Rand>(
    input: &[u8],
    codec: Codec,
    rand: &mut R,
    strategy: RepresentationStrategy,
) -> Result<Vec<u8>, MutationError> {
    match strategy {
        // Integer padding strategies
        RepresentationStrategy::IntegerPaddingLeadingZeros => {
            integer_padding::add_leading_zeros(input, codec, rand)
        }
        RepresentationStrategy::IntegerPaddingLeadingOnes => {
            integer_padding::add_leading_ones(input, codec, rand)
        }
        RepresentationStrategy::IntegerLongestEncoding => {
            integer_padding::use_longest_encoding(input, codec, rand)
        }

        // Boolean strategies
        RepresentationStrategy::BooleanNonCanonical => {
            boolean::use_non_canonical_true(input, codec, rand)
        }
        RepresentationStrategy::BooleanArbitrary => {
            boolean::use_arbitrary_value(input, codec, rand)
        }
    }
}
