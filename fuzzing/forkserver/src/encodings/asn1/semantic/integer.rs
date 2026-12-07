//! Semantic mutations for INTEGER types
//!
//! This module implements logical value mutations for ASN.1 INTEGER types.
//! All mutations operate on decoded values and produce validly encoded results.

use libafl_bolts::rands::Rand;
use num_bigint::BigInt;
use rasn::types::{Integer, TypeMetadata};
use rasn::Codec;
use std::num::NonZeroUsize;

use crate::encodings::asn1::strategies::IntegerSemanticStrategy;
use crate::encodings::asn1::{
    decode_with_codec, encode_with_codec, get_integer_range, MutationError,
};

/// Apply semantic mutation to an INTEGER type
///
/// This function either generates a new value or decodes the input and applies
/// a transformation, depending on the strategy. The result is then re-encoded.
pub fn mutate<R: Rand>(
    input_bytes: &[u8],
    metadata: &TypeMetadata,
    codec: Codec,
    rand: &mut R,
    strategy: IntegerSemanticStrategy,
) -> Result<Vec<u8>, MutationError> {
    // Extract constraints from metadata
    let (min, max) = get_integer_range(metadata).unwrap_or((Some(i128::MIN), Some(i128::MAX)));

    // Apply mutation strategy
    let mutated_value = match strategy {
        // =====================================================================
        // Boundary-seeking strategies (move toward boundaries)
        // =====================================================================
        IntegerSemanticStrategy::Min => {
            // Move toward minimum boundary by random amount
            let current: Integer = decode_with_codec(input_bytes, codec)?;
            let bigint: BigInt = current.into();
            let target = BigInt::from(min.unwrap_or(i128::MIN));

            // If already at or below minimum, subtract random amount
            if bigint <= target {
                let delta = rand.next() as i64;
                Integer::from(bigint - BigInt::from(delta.abs()))
            } else {
                // Move toward minimum by random amount
                let distance = &bigint - &target;
                let rand_u128 = ((rand.next() as u128) << 64) | (rand.next() as u128);
                let step = BigInt::from(rand_u128) % (&distance + 1);
                Integer::from(&bigint - step)
            }
        }
        IntegerSemanticStrategy::Max => {
            // Move toward maximum boundary by random amount
            let current: Integer = decode_with_codec(input_bytes, codec)?;
            let bigint: BigInt = current.into();
            let target = BigInt::from(max.unwrap_or(i128::MAX));

            // If already at or above maximum, add random amount
            if bigint >= target {
                let delta = rand.next() as i64;
                Integer::from(bigint + BigInt::from(delta.abs()))
            } else {
                // Move toward maximum by random amount
                let distance = &target - &bigint;
                let rand_u128 = ((rand.next() as u128) << 64) | (rand.next() as u128);
                let step = BigInt::from(rand_u128) % (&distance + 1);
                Integer::from(&bigint + step)
            }
        }
        IntegerSemanticStrategy::Max64 => {
            // Move toward i64::MAX by random amount
            let current: Integer = decode_with_codec(input_bytes, codec)?;
            let bigint: BigInt = current.into();
            let target = BigInt::from(i64::MAX);

            // If already at or above i64::MAX, add random amount
            if bigint >= target {
                let delta = rand.next() as i64;
                Integer::from(bigint + BigInt::from(delta.abs()))
            } else {
                // Move toward i64::MAX by random amount
                let distance = &target - &bigint;
                let rand_u128 = ((rand.next() as u128) << 64) | (rand.next() as u128);
                let step = BigInt::from(rand_u128) % (&distance + 1);
                Integer::from(&bigint + step)
            }
        }
        IntegerSemanticStrategy::Min64 => {
            // Move toward i64::MIN by random amount
            let current: Integer = decode_with_codec(input_bytes, codec)?;
            let bigint: BigInt = current.into();
            let target = BigInt::from(i64::MIN);

            // If already at or below i64::MIN, subtract random amount
            if bigint <= target {
                let delta = rand.next() as i64;
                Integer::from(bigint - BigInt::from(delta.abs()))
            } else {
                // Move toward i64::MIN by random amount
                let distance = &bigint - &target;
                let rand_u128 = ((rand.next() as u128) << 64) | (rand.next() as u128);
                let step = BigInt::from(rand_u128) % (&distance + 1);
                Integer::from(&bigint - step)
            }
        }
        IntegerSemanticStrategy::RandomSigned => {
            // Random signed value within constraints
            if let (Some(min_val), Some(max_val)) = (min, max) {
                if min_val >= max_val {
                    return Err(MutationError::InvalidValue);
                }

                let range = max_val.saturating_sub(min_val) as u128;
                let rand_u128 = ((rand.next() as u128) << 64) | (rand.next() as u128);
                let offset = rand_u128 % (range + 1);
                Integer::from(min_val.saturating_add(offset as i128))
            } else {
                // Unconstrained or partially constrained
                Integer::from(rand.next() as i64)
            }
        }
        IntegerSemanticStrategy::RandomUnsigned => {
            // Random unsigned value within constraints
            let effective_min = min.unwrap_or(0).max(0);
            let effective_max = max.unwrap_or(i128::MAX).max(0);

            if effective_min >= effective_max {
                return Err(MutationError::InvalidValue);
            }

            let range = (effective_max - effective_min) as u128;
            let rand_u128 = ((rand.next() as u128) << 64) | (rand.next() as u128);
            let offset = rand_u128 % (range + 1);
            Integer::from(effective_min + offset as i128)
        }
        IntegerSemanticStrategy::RandomArbitraryLength => {
            // Generate arbitrary-precision integers (both positive and negative)
            let is_negative = (rand.next() & 1) == 0;
            let num_chunks = 1 + (rand.below(NonZeroUsize::new(5).unwrap()));

            let mut result = BigInt::from(0);
            for _ in 0..num_chunks {
                let chunk = ((rand.next() as u128) << 64) | (rand.next() as u128);
                result = (result << 128) + BigInt::from(chunk);
            }

            if is_negative {
                Integer::from(-result)
            } else {
                Integer::from(result)
            }
        }

        IntegerSemanticStrategy::AddSmallDelta => {
            let current: Integer = decode_with_codec(input_bytes, codec)?;
            let bigint: BigInt = current.into();
            // Generate delta in range [-256, 255]
            let delta = rand.below(NonZeroUsize::new(512).unwrap()) as i64 - 256;
            Integer::from(bigint + BigInt::from(delta))
        }

        IntegerSemanticStrategy::AddLargeDelta => {
            // Add large random delta (full u64 range, random sign)
            let current: Integer = decode_with_codec(input_bytes, codec)?;
            let bigint: BigInt = current.into();
            let magnitude = rand.next();
            let delta = if rand.next() & 1 == 0 {
                BigInt::from(magnitude)
            } else {
                -BigInt::from(magnitude)
            };
            Integer::from(bigint + delta)
        }

        IntegerSemanticStrategy::Negate => {
            // Flip the sign and randomly scale the resulting magnitude.
            let current: Integer = decode_with_codec(input_bytes, codec)?;
            let bigint: BigInt = current.into();
            if bigint == BigInt::from(0) {
                return Err(MutationError::InvalidValue);
            }
            let factor = 2 + rand.below(NonZeroUsize::new(7).unwrap());
            Integer::from(-bigint * BigInt::from(factor))
        }

        IntegerSemanticStrategy::BitwiseFlip => {
            // Flip a random bit in the integer representation
            let current: Integer = decode_with_codec(input_bytes, codec)?;
            let bigint: BigInt = current.into();
            let bytes = bigint.to_signed_bytes_be();

            if bytes.is_empty() {
                // Value is 0, just flip a bit in a single byte
                Integer::from(1i64 << (rand.next() % 8))
            } else {
                let mut mutated = bytes;
                let byte_idx = rand.below(NonZeroUsize::new(mutated.len()).unwrap());
                let bit_idx = rand.next() % 8;
                mutated[byte_idx] ^= 1 << bit_idx;
                Integer::from(BigInt::from_signed_bytes_be(&mutated))
            }
        }

        IntegerSemanticStrategy::Double => {
            // Apply doubling repeatedly so the strategy keeps its direction
            // while producing a family of magnitudes.
            let current: Integer = decode_with_codec(input_bytes, codec)?;
            let bigint: BigInt = current.into();
            if bigint == BigInt::from(0) {
                return Err(MutationError::InvalidValue);
            }
            let repetitions = 1 + rand.below(NonZeroUsize::new(8).unwrap());
            Integer::from(bigint << repetitions)
        }

        IntegerSemanticStrategy::Halve => {
            // Repeated halving creates distinct results for non-trivial inputs.
            let current: Integer = decode_with_codec(input_bytes, codec)?;
            let bigint: BigInt = current.into();
            if matches!(
                bigint,
                ref value
                    if *value == BigInt::from(-1)
                        || *value == BigInt::from(0)
                        || *value == BigInt::from(1)
            ) {
                return Err(MutationError::InvalidValue);
            }
            let repetitions = 1 + rand.below(NonZeroUsize::new(8).unwrap());
            Integer::from(bigint >> repetitions)
        }

        IntegerSemanticStrategy::Increment => {
            let current: Integer = decode_with_codec(input_bytes, codec)?;
            let bigint: BigInt = current.into();
            let delta = 1 + rand.below(NonZeroUsize::new(256).unwrap());
            Integer::from(bigint + BigInt::from(delta))
        }

        IntegerSemanticStrategy::Decrement => {
            let current: Integer = decode_with_codec(input_bytes, codec)?;
            let bigint: BigInt = current.into();
            let delta = 1 + rand.below(NonZeroUsize::new(256).unwrap());
            Integer::from(bigint - BigInt::from(delta))
        }

        IntegerSemanticStrategy::SwapAdjacentBytes => {
            // Swap two adjacent bytes in the representation
            let current: Integer = decode_with_codec(input_bytes, codec)?;
            let bigint: BigInt = current.into();
            let bytes = bigint.to_signed_bytes_be();

            if bytes.len() < 2 {
                // Not enough bytes to swap, return unchanged
                Integer::from(bigint)
            } else {
                let mut mutated = bytes;
                let idx = rand.below(NonZeroUsize::new(mutated.len() - 1).unwrap());
                mutated.swap(idx, idx + 1);
                Integer::from(BigInt::from_signed_bytes_be(&mutated))
            }
        }

        IntegerSemanticStrategy::BitwiseXor => {
            // XOR with a random value
            let current: Integer = decode_with_codec(input_bytes, codec)?;
            let bigint: BigInt = current.into();
            let bytes = bigint.to_signed_bytes_be();

            if bytes.is_empty() {
                // Value is 0, XOR with random byte
                Integer::from(rand.next() as u8)
            } else {
                let mut mutated = bytes;
                // XOR each byte with probability 50%
                for byte in mutated.iter_mut() {
                    if rand.next() & 1 == 0 {
                        *byte ^= rand.next() as u8;
                    }
                }
                Integer::from(BigInt::from_signed_bytes_be(&mutated))
            }
        }
    };

    // Encode the mutated value
    encode_with_codec(&mutated_value, codec)
}
