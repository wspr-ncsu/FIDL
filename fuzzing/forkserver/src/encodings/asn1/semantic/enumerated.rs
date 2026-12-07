//! Semantic mutations for ENUMERATED types
//!
//! This module implements logical value mutations for ASN.1 ENUMERATED types.
//! All mutations operate on decoded values and produce validly encoded results.

use libafl_bolts::rands::Rand;
use rasn::types::{Enumerated, TypeMetadata};
use rasn::Codec;
use std::num::NonZeroUsize;

use crate::encodings::asn1::strategies::EnumeratedSemanticStrategy;
use crate::encodings::asn1::MutationError;

/// Helper struct to encode arbitrary discriminant values as ENUMERATED
///
/// This is necessary because Rust enums are nominal types - we cannot generically
/// construct `TestEnumPositive::blue` from just the discriminant value `2`.
/// This helper allows us to encode any discriminant value with the correct
/// ENUMERATED tag (10), bypassing the need for a concrete enum instance.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct EnumeratedValue(pub isize);

impl rasn::AsnType for EnumeratedValue {
    const TAG: rasn::types::Tag = rasn::types::Tag::ENUMERATED;
}

impl Enumerated for EnumeratedValue {
    const VARIANTS: &'static [Self] = &[];
    const EXTENDED_VARIANTS: Option<&'static [Self]> = None;
    const DISCRIMINANTS: &'static [(Self, isize)] = &[];
    const EXTENDED_DISCRIMINANTS: Option<&'static [(Self, isize)]> = None;
    const IDENTIFIERS: &'static [&'static str] = &[];

    fn from_discriminant(value: isize) -> Option<Self> {
        Some(Self(value))
    }

    fn discriminant(&self) -> isize {
        self.0
    }
}

impl rasn::Encode for EnumeratedValue {
    fn encode_with_tag_and_constraints<'b, E: rasn::Encoder<'b>>(
        &self,
        encoder: &mut E,
        tag: rasn::types::Tag,
        _constraints: rasn::types::Constraints,
        identifier: rasn::types::Identifier,
    ) -> Result<(), E::Error> {
        encoder.encode_enumerated(tag, self, identifier).map(drop)
    }
}

impl rasn::Decode for EnumeratedValue {
    fn decode_with_tag_and_constraints<D: rasn::Decoder>(
        decoder: &mut D,
        tag: rasn::types::Tag,
        _constraints: rasn::types::Constraints,
    ) -> Result<Self, D::Error> {
        decoder.decode_enumerated(tag)
    }
}

/// Apply semantic mutation to an ENUMERATED type
///
/// ENUMERATED types in ASN.1 are represented as integers at the encoding level,
/// but have a constrained set of valid discriminant values defined in metadata.
///
/// This function uses a decode-mutate-encode approach:
/// 1. Decode the input to verify it's valid
/// 2. Pick a new discriminant value based on the strategy
/// 3. Encode as an Integer (ENUMERATED uses INTEGER encoding)
pub fn mutate<R: Rand>(
    input_bytes: &[u8],
    metadata: &TypeMetadata,
    codec: Codec,
    rand: &mut R,
    strategy: EnumeratedSemanticStrategy,
) -> Result<Vec<u8>, MutationError> {
    // Decode using metadata.decode_fn to verify input is valid
    let decode_fn = metadata.decode_fn.ok_or(MutationError::InvalidValue)?;
    let _current = decode_fn(input_bytes, codec).map_err(|_| MutationError::DecodeError)?;

    // Get valid discriminants from metadata
    let discriminants = metadata
        .enumerated_discriminants
        .ok_or(MutationError::InvalidValue)?;

    if discriminants.is_empty() {
        return Err(MutationError::InvalidValue);
    }

    // Apply explicit mutation strategy
    let mutated_value: isize = match strategy {
        EnumeratedSemanticStrategy::Valid => {
            // Pick random valid discriminant
            let idx = rand.below(NonZeroUsize::new(discriminants.len()).unwrap());
            discriminants[idx]
        }
        EnumeratedSemanticStrategy::Invalid => {
            rand.below(NonZeroUsize::new(std::isize::MAX as usize).unwrap()) as isize
        }
        EnumeratedSemanticStrategy::Negative => {
            -(rand.below(NonZeroUsize::new(std::isize::MAX as usize).unwrap()) as isize)
        }
    };

    let enumerated_value = EnumeratedValue(mutated_value);
    codec
        .encode_to_binary(&enumerated_value)
        .map_err(|_| MutationError::EncodeError)
}
