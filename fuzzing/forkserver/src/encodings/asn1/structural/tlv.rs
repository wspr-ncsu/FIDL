//! TLV (Tag-Length-Value) parser for BER/DER structures
//!
//! This module provides parsing and reconstruction capabilities for ASN.1
//! BER/DER encoded data at the byte level.

use libafl_bolts::rands::Rand;
use std::num::NonZeroUsize;

use crate::encodings::asn1::MutationError;

/// Parsed TLV structure
#[derive(Debug, Clone, PartialEq)]
pub struct Tlv {
    /// Tag bytes (1 or more bytes)
    pub tag: Vec<u8>,
    /// Length bytes (1 or more bytes)
    pub length: Vec<u8>,
    /// Value bytes
    pub value: Vec<u8>,
}

impl Tlv {
    /// Parse a BER/DER encoded input into TLV components
    ///
    /// # Format
    ///
    /// ## Tag (1+ bytes)
    /// - Byte 1: `[Class:2][Constructed:1][Tag:5]`
    ///   - Class: 00=Universal, 01=Application, 10=Context, 11=Private
    ///   - Constructed: 0=Primitive, 1=Constructed
    ///   - Tag: 0-30 (if 31, high-tag-number form follows)
    /// - Bytes 2+: High-tag-number form (if tag=31)
    ///   - Each byte: `[More:1][TagNumber:7]`
    ///   - Continue while More=1, last byte has More=0
    ///
    /// ## Length (1+ bytes)
    /// - Short form (length < 128): Single byte with value
    /// - Long form (length >= 128): First byte = 0x80 | num_octets, then length bytes
    /// - Indefinite form: 0x80 (not supported in DER)
    ///
    /// ## Value (N bytes)
    /// - Raw content bytes
    ///
    /// # Examples
    ///
    /// ```
    /// // INTEGER 127: 02 01 7F
    /// // Tag: 02 (Universal, Primitive, INTEGER)
    /// // Length: 01 (short form, 1 byte)
    /// // Value: 7F
    ///
    /// // SEQUENCE with 200 bytes: 30 81 C8 [200 bytes]
    /// // Tag: 30 (Universal, Constructed, SEQUENCE)
    /// // Length: 81 C8 (long form, 1 octet for length, value=200)
    /// // Value: [200 bytes]
    /// ```
    pub fn parse(input: &[u8]) -> Result<Self, MutationError> {
        if input.is_empty() {
            return Err(MutationError::DecodeError);
        }

        let mut pos = 0;

        // Parse tag
        let tag_start = pos;
        let first_byte = input[pos];
        pos += 1;

        // Check for high-tag-number form (tag number = 31)
        if (first_byte & 0x1F) == 0x1F {
            // High-tag-number form: read until we find a byte with high bit = 0
            while pos < input.len() && (input[pos] & 0x80) != 0 {
                pos += 1;
            }
            if pos < input.len() {
                pos += 1; // Include the last byte
            } else {
                return Err(MutationError::DecodeError);
            }
        }
        let tag = input[tag_start..pos].to_vec();

        // Parse length
        if pos >= input.len() {
            return Err(MutationError::DecodeError);
        }

        let length_start = pos;
        let length_byte = input[pos];
        pos += 1;

        let content_length: usize;
        if length_byte & 0x80 == 0 {
            // Short form
            content_length = length_byte as usize;
        } else if length_byte == 0x80 {
            // Indefinite form (not valid in DER, but valid in BER)
            return Err(MutationError::UnsupportedCodec);
        } else {
            // Long form
            let num_length_bytes = (length_byte & 0x7F) as usize;
            if num_length_bytes == 0 || num_length_bytes > 8 {
                return Err(MutationError::DecodeError);
            }

            if pos + num_length_bytes > input.len() {
                return Err(MutationError::DecodeError);
            }

            content_length = input[pos..pos + num_length_bytes]
                .iter()
                .fold(0usize, |acc, &b| (acc << 8) | b as usize);

            pos += num_length_bytes;
        }
        let length = input[length_start..pos].to_vec();

        // Parse value
        if pos + content_length > input.len() {
            return Err(MutationError::DecodeError);
        }
        let value = input[pos..pos + content_length].to_vec();

        Ok(Tlv { tag, length, value })
    }

    /// Reconstruct the TLV into bytes
    pub fn to_bytes(&self) -> Vec<u8> {
        let mut result = Vec::new();
        result.extend_from_slice(&self.tag);
        result.extend_from_slice(&self.length);
        result.extend_from_slice(&self.value);
        result
    }

    /// Get the tag class (00=Universal, 01=Application, 10=Context, 11=Private)
    #[allow(dead_code)]
    pub fn tag_class(&self) -> u8 {
        (self.tag[0] >> 6) & 0x03
    }

    /// Check if constructed (true) or primitive (false)
    #[allow(dead_code)]
    pub fn is_constructed(&self) -> bool {
        (self.tag[0] & 0x20) != 0
    }

    /// Get the tag number
    #[allow(dead_code)]
    pub fn tag_number(&self) -> u32 {
        let first_byte = self.tag[0];
        let tag_bits = first_byte & 0x1F;

        if tag_bits < 31 {
            // Low-tag-number form
            tag_bits as u32
        } else {
            // High-tag-number form
            self.tag[1..]
                .iter()
                .fold(0u32, |acc, &b| (acc << 7) | (b & 0x7F) as u32)
        }
    }

    /// Get the content length
    #[allow(dead_code)]
    pub fn content_length(&self) -> usize {
        self.value.len()
    }

    /// Check if the encoding is valid
    #[allow(dead_code)]
    pub fn is_valid(&self) -> bool {
        // Basic validation checks
        if self.tag.is_empty() || self.length.is_empty() {
            return false;
        }

        // Validate length encoding matches value length
        let encoded_length = self.decode_length();
        encoded_length == Some(self.value.len())
    }

    /// Decode the length field to get the value length
    #[allow(dead_code)]
    pub fn decode_length(&self) -> Option<usize> {
        if self.length.is_empty() {
            return None;
        }

        let first_byte = self.length[0];
        if first_byte & 0x80 == 0 {
            // Short form
            Some(first_byte as usize)
        } else if first_byte == 0x80 {
            // Indefinite form
            None
        } else {
            // Long form
            let num_bytes = (first_byte & 0x7F) as usize;
            if num_bytes != self.length.len() - 1 {
                return None;
            }

            Some(
                self.length[1..]
                    .iter()
                    .fold(0usize, |acc, &b| (acc << 8) | b as usize),
            )
        }
    }

    /// Encode a new length value (recreates length bytes)
    pub fn encode_length(length: usize) -> Vec<u8> {
        if length < 128 {
            // Short form
            vec![length as u8]
        } else {
            // Long form
            let length_bytes = length.to_be_bytes();
            let first_nonzero = length_bytes
                .iter()
                .position(|&b| b != 0)
                .unwrap_or(length_bytes.len() - 1);
            let length_bytes = &length_bytes[first_nonzero..];

            let mut result = vec![0x80 | length_bytes.len() as u8];
            result.extend_from_slice(length_bytes);
            result
        }
    }

    /// Encode a definite length using exactly `width` value octets.
    ///
    /// Widths larger than the minimal encoding intentionally produce a
    /// non-minimal BER length representation. This is useful for mutations
    /// that need multiple encodings of the same TLV value.
    pub(crate) fn encode_length_with_width(
        length: usize,
        width: usize,
    ) -> Result<Vec<u8>, MutationError> {
        if width == 0 || width > std::mem::size_of::<usize>() || width > 0x7f {
            return Err(MutationError::InvalidValue);
        }

        let length_bytes = length.to_be_bytes();
        let first_nonzero = length_bytes
            .iter()
            .position(|&b| b != 0)
            .unwrap_or(length_bytes.len() - 1);
        let minimal_width = length_bytes.len() - first_nonzero;
        if width < minimal_width {
            return Err(MutationError::InvalidValue);
        }

        let mut result = Vec::with_capacity(width + 1);
        result.push(0x80 | width as u8);
        result.extend_from_slice(&length_bytes[length_bytes.len() - width..]);
        Ok(result)
    }

    /// Encode a length with a randomly selected long-form width.
    pub(crate) fn encode_randomized_length<R: Rand>(
        length: usize,
        rand: &mut R,
    ) -> Result<Vec<u8>, MutationError> {
        let minimal_width = if length == 0 {
            1
        } else {
            (usize::BITS as usize - length.leading_zeros() as usize).div_ceil(8)
        };
        let max_width = (minimal_width + 3).min(std::mem::size_of::<usize>());
        let choices = max_width - minimal_width + 1;
        let width = minimal_width + rand.below(NonZeroUsize::new(choices).unwrap());
        Self::encode_length_with_width(length, width)
    }
}
