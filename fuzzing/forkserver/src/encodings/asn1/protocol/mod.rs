//! Protocol Layer - Codec-specific rule violations
//!
//! This layer implements mutations that violate specific encoding rules for
//! BER, DER, and PER codecs, testing standards compliance.

use libafl_bolts::rands::Rand;
use rasn::Codec;
use std::num::NonZeroUsize;

use super::structural::tlv::Tlv;
use crate::encodings::asn1::{strategies::ProtocolStrategy, MutationError};

/// Apply protocol-layer mutation
pub fn mutate_protocol<R: Rand>(
    input: &[u8],
    codec: Codec,
    rand: &mut R,
    strategy: ProtocolStrategy,
) -> Result<Vec<u8>, MutationError> {
    if !matches!(codec, Codec::Ber | Codec::Der) {
        return Err(MutationError::UnsupportedCodec);
    }

    match strategy {
        ProtocolStrategy::DerRequireMinimalLength => violate_minimal_length(input, rand),
        ProtocolStrategy::DerRequireDefiniteLength => use_indefinite_in_der(input, rand),
        ProtocolStrategy::DerRequireMinimalInteger => non_minimal_integer(input, rand),
        ProtocolStrategy::DerRequireCanonicalBoolean => non_canonical_boolean(input, rand),
        ProtocolStrategy::DerRequireShortestOid => non_minimal_oid(input, rand),
    }
}

/// Violate DER minimal length requirement
fn violate_minimal_length<R: Rand>(input: &[u8], rand: &mut R) -> Result<Vec<u8>, MutationError> {
    let mut tlv = Tlv::parse(input)?;
    tlv.length = Tlv::encode_randomized_length(tlv.value.len(), rand)?;
    Ok(tlv.to_bytes())
}

/// Use indefinite length in DER (forbidden)
fn use_indefinite_in_der<R: Rand>(input: &[u8], rand: &mut R) -> Result<Vec<u8>, MutationError> {
    let tlv = Tlv::parse(input)?;
    let eoc_pairs = 1 + rand.below(NonZeroUsize::new(4).unwrap());
    let mut result = Vec::with_capacity(tlv.tag.len() + 1 + tlv.value.len() + eoc_pairs * 2);
    result.extend_from_slice(&tlv.tag);
    result.push(0x80);
    result.extend_from_slice(&tlv.value);
    for _ in 0..eoc_pairs {
        result.extend_from_slice(&[0x00, 0x00]);
    }
    Ok(result)
}

/// Non-minimal INTEGER encoding
fn non_minimal_integer<R: Rand>(input: &[u8], rand: &mut R) -> Result<Vec<u8>, MutationError> {
    let mut tlv = Tlv::parse(input)?;

    if tlv.tag[0] != 0x02 {
        // Not an INTEGER
        return Err(MutationError::InvalidValue);
    }

    if tlv.value.is_empty() {
        return Err(MutationError::InvalidValue);
    }

    // Add leading padding bytes
    let padding = if tlv.value[0] & 0x80 != 0 { 0xFF } else { 0x00 };
    let count = 1 + (rand.next() as usize % 3);

    let mut new_value = vec![padding; count];
    new_value.extend_from_slice(&tlv.value);

    tlv.value = new_value;
    tlv.length = Tlv::encode_length(tlv.value.len());

    Ok(tlv.to_bytes())
}

/// Non-canonical BOOLEAN
fn non_canonical_boolean<R: Rand>(input: &[u8], rand: &mut R) -> Result<Vec<u8>, MutationError> {
    let mut tlv = Tlv::parse(input)?;

    if tlv.tag[0] != 0x01 || tlv.value.len() != 1 {
        return Err(MutationError::InvalidValue);
    }

    if tlv.value[0] != 0 {
        // TRUE but not 0xFF
        tlv.value[0] = (rand.next() as u8) | 0x01; // Ensure non-zero
        if tlv.value[0] == 0xFF {
            tlv.value[0] = 0x01;
        }
    }

    Ok(tlv.to_bytes())
}

fn non_minimal_oid<R: Rand>(input: &[u8], rand: &mut R) -> Result<Vec<u8>, MutationError> {
    let mut tlv = Tlv::parse(input)?;
    if tlv.tag[0] != 0x06 || tlv.value.is_empty() {
        return Err(MutationError::InvalidValue);
    }

    let mut subidentifier_starts = vec![0usize];
    for idx in 0..tlv.value.len() - 1 {
        if tlv.value[idx] & 0x80 == 0 {
            subidentifier_starts.push(idx + 1);
        }
    }
    let selected =
        subidentifier_starts[rand.below(NonZeroUsize::new(subidentifier_starts.len()).unwrap())];
    let padding = 1 + rand.below(NonZeroUsize::new(3).unwrap());
    tlv.value
        .splice(selected..selected, std::iter::repeat_n(0x80, padding));
    tlv.length = Tlv::encode_length(tlv.value.len());
    Ok(tlv.to_bytes())
}
