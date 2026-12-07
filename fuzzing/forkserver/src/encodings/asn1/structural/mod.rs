//! Structural Layer - TLV-level byte mutations
//!
//! This layer performs type-agnostic mutations on BER/DER encoded structures
//! by manipulating tag, length, and value bytes directly.
//!
//! # Key Concepts
//!
//! - **Type-Agnostic**: Doesn't care about INTEGER vs SEQUENCE - only TLV structure
//! - **Byte-Level**: Works with raw bytes, not decoded values
//! - **Structure Testing**: Tests parser robustness to malformed encodings
//!
//! # Examples
//!
//! ## Tag Mutation
//! ```text
//! Original: 02 01 7F (INTEGER, primitive)
//! Mutated:  22 01 7F (INTEGER, constructed - invalid)
//! ```
//!
//! ## Length Mutation
//! ```text
//! Original: 02 03 01 02 03
//! Mutated:  02 05 01 02 03 (length mismatch)
//! ```
//!
//! ## Value Mutation
//! ```text
//! Original: 02 03 01 02 03
//! Mutated:  02 03 FF FF FF (all bits set)
//! ```

use libafl_bolts::rands::Rand;
use rasn::Codec;

use crate::encodings::asn1::{strategies::StructuralStrategy, MutationError};

pub mod length;
pub mod tag;
pub mod tlv;
pub mod value;

/// Apply structural-layer mutation
///
/// This function routes to category-specific structural mutators based on the strategy.
/// All mutations work at the TLV byte level and only apply to BER/DER encodings.
pub fn mutate_structural<R: Rand>(
    input: &[u8],
    codec: Codec,
    rand: &mut R,
    strategy: StructuralStrategy,
) -> Result<Vec<u8>, MutationError> {
    // Only applicable to BER/DER (PER doesn't use TLV encoding)
    if !matches!(codec, Codec::Ber | Codec::Der) {
        return Err(MutationError::UnsupportedCodec);
    }

    match strategy {
        // Tag mutations
        StructuralStrategy::TagFlipConstructed => tag::flip_constructed_bit(input, codec, rand),
        StructuralStrategy::TagChangeClass => tag::change_tag_class(input, codec, rand),
        StructuralStrategy::TagCorruptNumber => tag::corrupt_tag_number(input, codec, rand),
        StructuralStrategy::TagInvalidEncoding => tag::use_invalid_tag_encoding(input, codec, rand),
        StructuralStrategy::TagAddExtra => tag::add_extra_tag_bytes(input, codec, rand),

        // Length mutations
        StructuralStrategy::LengthIncorrect => length::use_incorrect_length(input, codec, rand),
        StructuralStrategy::LengthNonMinimal => length::use_non_minimal_length(input, codec, rand),
        StructuralStrategy::LengthIndefinite => length::use_indefinite_length(input, codec, rand),
        StructuralStrategy::LengthOverlyLong => {
            length::use_overly_long_length_encoding(input, codec, rand)
        }
        StructuralStrategy::LengthTruncateValue => length::truncate_value(input, codec, rand),
        StructuralStrategy::LengthExtendValue => {
            length::extend_value_beyond_length(input, codec, rand)
        }

        // Value mutations
        StructuralStrategy::ValueFlipBits => value::flip_random_bits(input, codec, rand),
        StructuralStrategy::ValueRandom => value::replace_with_random_bytes(input, codec, rand),
        StructuralStrategy::ValueInsert => value::insert_random_bytes(input, codec, rand),
        StructuralStrategy::ValueDelete => value::delete_random_bytes(input, codec, rand),
        StructuralStrategy::ValueAllZeros => value::set_value_to_zeros(input, codec, rand),
        StructuralStrategy::ValueAllOnes => value::set_value_to_ones(input, codec, rand),
        StructuralStrategy::ValueDuplicate => value::duplicate_value_bytes(input, codec, rand),
    }
}
