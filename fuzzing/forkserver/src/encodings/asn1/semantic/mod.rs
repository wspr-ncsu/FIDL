//! Semantic layer: Logical value mutations
//!
//! This layer operates at the highest level of abstraction, mutating decoded
//! values before re-encoding. All mutations preserve encoding validity while
//! testing logic constraints and boundary conditions.
//!
//! ## Purpose
//! - Test constraint violations (min/max values, size limits)
//! - Test boundary conditions (min, max, min+1, max-1)
//! - Test interesting values (zero, negative, large numbers)
//! - Test randomized inputs within/outside constraints
//!
//! ## Mutation Cycle
//! ```text
//! Input Bytes → Decode → Mutate Value → Encode → Output Bytes
//! ```
//!
//! ## Type Support
//! - INTEGER: Boundary values, constraint violations, arbitrary precision
//! - OCTET STRING: Size boundaries, random content, byte mutations
//! - ENUMERATED: Valid/invalid discriminants, negative values
//! - NULL: Non-empty NULL encodings (malformed)
//! - BOOLEAN: Non-canonical TRUE values
//! - String types: Control characters, size violations, alphabet violations
//! - UTF8String: Complex Unicode (emojis, combining chars, RTL)
//! - IA5String: Non-ASCII bytes
//! - PrintableString: Invalid characters (@, &, *)
//! - NumericString: Alphabetic characters
//! - UniversalString: Invalid code points
//! - REAL: Infinity, NaN, denormalized

pub mod bits;
pub mod boolean;
pub mod composite;
pub mod enumerated;
pub mod ia5_string;
pub mod integer;
pub mod null;
pub mod numeric_string;
pub mod printable_string;
pub mod real;
pub mod string;
pub mod string_bits;
pub mod time;
pub mod universal_string;
pub mod utf8_string;

use libafl_bolts::rands::Rand;
use rasn::types::TypeMetadata;
use rasn::Codec;

use crate::encodings::asn1::strategies::SemanticStrategy;
use crate::encodings::asn1::{get_mutation_category, MutationCategory, MutationError};

/// Entry point for semantic layer mutations
///
/// Routes the mutation request to the appropriate type-specific handler
/// based on the ASN.1 type category detected from metadata.
///
/// # Arguments
/// * `input` - Encoded bytes to mutate
/// * `metadata` - Type metadata containing constraints and type information
/// * `codec` - Encoding codec (DER, BER, UPER, APER)
/// * `rand` - Random number generator
/// * `strategy` - Semantic mutation strategy to apply
///
/// # Returns
/// * `Ok(Vec<u8>)` - Successfully mutated and re-encoded bytes
/// * `Err(MutationError)` - Decode failed, invalid strategy, or unsupported type
pub fn mutate_semantic<R: Rand>(
    input: &[u8],
    metadata: &TypeMetadata,
    codec: Codec,
    rand: &mut R,
    strategy: SemanticStrategy,
) -> Result<Vec<u8>, MutationError> {
    //println!("Before mutation - Input bytes ({} bytes): {:02x?}", input.len(), input);

    // Route to appropriate handler based on strategy type
    // Note: Some strategies work on multiple types (e.g., String strategies),
    // so we match primarily on strategy rather than type category.
    let result = match strategy {
        // Type-specific semantic strategies
        SemanticStrategy::Integer(s) => integer::mutate(input, metadata, codec, rand, s),
        SemanticStrategy::StringBits(s) => match get_mutation_category(metadata) {
            MutationCategory::OctetString => {
                string_bits::mutate_octet_string(input, metadata, codec, rand, s)
            }
            MutationCategory::BitString => {
                string_bits::mutate_bit_string(input, metadata, codec, rand, s)
            }
            _ => Err(MutationError::InvalidValue),
        },
        SemanticStrategy::Enumerated(s) => enumerated::mutate(input, metadata, codec, rand, s),
        SemanticStrategy::Time(s) => time::mutate(input, metadata, codec, rand, s),
        SemanticStrategy::Null(s) => null::mutate(input, metadata, codec, rand, s),
        SemanticStrategy::Boolean(s) => boolean::mutate(input, metadata, codec, rand, s),
        SemanticStrategy::String(s) => string::mutate(input, metadata, codec, rand, s),
        SemanticStrategy::Utf8String(s) => utf8_string::mutate(input, metadata, codec, rand, s),
        SemanticStrategy::Ia5String(s) => ia5_string::mutate(input, metadata, codec, rand, s),
        SemanticStrategy::PrintableString(s) => {
            printable_string::mutate(input, metadata, codec, rand, s)
        }
        SemanticStrategy::NumericString(s) => {
            numeric_string::mutate(input, metadata, codec, rand, s)
        }
        SemanticStrategy::UniversalString(s) => {
            universal_string::mutate(input, metadata, codec, rand, s)
        }
        SemanticStrategy::Real(s) => real::mutate(input, metadata, codec, rand, s),
        SemanticStrategy::Composite(s) => composite::mutate(input, metadata, codec, rand, s),
    };

    // match &result {
    //     Ok(output) => {
    //         println!("After mutation - Output bytes ({} bytes): {:02x?}", output.len(), output);
    //         if input != output.as_slice() {
    //             println!("MUTATION CHANGED: {} bytes -> {} bytes", input.len(), output.len());
    //         } else {
    //             println!("MUTATION UNCHANGED: bytes are identical");
    //         }
    //     }
    //     Err(e) => {
    //         println!("Mutation failed: {:?}", e);
    //     }
    // }

    result
}
