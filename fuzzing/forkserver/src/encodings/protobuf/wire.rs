//! Low-level Protobuf wire-format utilities.
//!
//! This module is a thin layer over `prost::encoding` — it delegates
//! varint decoding/encoding and tag handling to the official `prost`
//! library rather than rolling its own parser. Byte offsets are tracked
//! explicitly because mutators need to splice into the exact bytes of a
//! particular record.
//!
//! Protobuf wire format is a sequence of records:
//!
//! ```text
//! Message := Record*
//! Record  := Tag Payload
//! Tag     := varint((field_number << 3) | wire_type)
//! Payload := VARINT | I64 (8 bytes) | LEN (varint length + bytes) | I32 (4 bytes)
//!          | SGROUP ... EGROUP (deprecated)
//! ```
//!
//! References:
//! - Wire format spec: <https://protobuf.dev/programming-guides/encoding/>
//! - `prost::encoding::varint` / `prost::encoding::wire_type` / `encode_key`

use prost::bytes::Buf;

/// Re-export of `prost::encoding::WireType` so callers don't need a
/// direct dependency on `prost`. Using prost's enum means the set of
/// legal wire types is always in sync with the upstream spec.
pub use prost::encoding::WireType;

/// Maximum width of a protobuf varint: 10 bytes (carrying at most 64
/// significant bits). See <https://protobuf.dev/programming-guides/encoding/#varints>.
pub const MAX_VARINT_BYTES: usize = 10;

/// A parsed record (field occurrence) within a Protobuf message.
///
/// Offsets reference the original buffer:
///
/// ```text
/// [ tag varint ][ len varint? ][ payload bytes ]
/// ^start        ^tag_end        ^payload_start  ^payload_end == end
/// ```
///
/// For non-LEN records `tag_end == payload_start` (no length prefix).
/// For LEN records `length_prefix_start == tag_end` and
/// `length_prefix_end == payload_start`.
#[derive(Debug, Clone)]
pub struct Record {
    pub field_number: u32,
    pub wire_type: WireType,
    /// Byte offset where this record starts in the original input.
    pub start: usize,
    /// Byte offset where this record ends (exclusive).
    pub end: usize,
    /// Byte offset of the first byte after the tag varint.
    pub tag_end: usize,
    /// Byte offset where the *payload* (value bytes) begin. For LEN this
    /// comes *after* the length-prefix varint.
    pub payload_start: usize,
    /// Byte offset where the payload ends (exclusive). Equal to `end`.
    pub payload_end: usize,
    /// For LEN: start of the length-prefix varint (== `tag_end`).
    pub length_prefix_start: Option<usize>,
    /// For LEN: end of the length-prefix varint (== `payload_start`).
    pub length_prefix_end: Option<usize>,
}

impl Record {
    /// Full byte range span of this record.
    pub fn span(&self) -> std::ops::Range<usize> {
        self.start..self.end
    }
    /// Byte range of the payload (for LEN records this excludes the declared length prefix).
    pub fn payload_range(&self) -> std::ops::Range<usize> {
        self.payload_start..self.payload_end
    }
    /// Byte range covering just the tag varint.
    pub fn tag_range(&self) -> std::ops::Range<usize> {
        self.start..self.tag_end
    }
}

/// Decode a base-128 varint starting at `offset` using
/// `prost::encoding::decode_varint`.
///
/// Returns `(value, bytes_consumed)` on success or `None` when the buffer
/// is truncated, the encoding is malformed, or the value would need more
/// than 64 significant bits (prost rejects both conditions).
pub fn read_varint(buf: &[u8], offset: usize) -> Option<(u64, usize)> {
    if offset > buf.len() {
        return None;
    }
    let mut slice: &[u8] = &buf[offset..];
    let before = slice.remaining();
    match prost::encoding::decode_varint(&mut slice) {
        Ok(v) => Some((v, before - slice.remaining())),
        Err(_) => None,
    }
}

/// Encode a u64 as a minimal varint (1..=10 bytes) via
/// `prost::encoding::encode_varint`.
pub fn encode_varint(v: u64) -> Vec<u8> {
    let mut out: Vec<u8> = Vec::with_capacity(MAX_VARINT_BYTES);
    prost::encoding::encode_varint(v, &mut out);
    out
}

/// Encode a varint using exactly `width` bytes (1..=`MAX_VARINT_BYTES`).
///
/// Bytes beyond the minimal encoding are filled with redundant
/// continuation bytes so the produced varint still decodes to `v`. This
/// is the wire-format "overlong / non-minimal" encoding used by the
/// representation and protocol layers to exercise non-canonical
/// decoders. If `width` ≤ minimal length the minimal encoding is
/// returned.
///
/// The minimal encoding itself is produced by prost; only the padding
/// layout is hand-crafted because `prost::encoding` does not expose a
/// helper for overlong encodings (they are, by design, what a standard
/// decoder must *reject*).
pub fn encode_varint_padded(v: u64, width: usize) -> Vec<u8> {
    let minimal = encode_varint(v);
    if width <= minimal.len() || width > MAX_VARINT_BYTES {
        return minimal;
    }
    let mut out = minimal;
    // Set continuation bit on the last byte and append zero-valued
    // continuation bytes, then a zero terminator.
    let last = out.len() - 1;
    out[last] |= 0x80;
    for _ in out.len()..(width - 1) {
        out.push(0x80);
    }
    out.push(0x00);
    out
}

/// Encode a tag for the given field number and wire type.
///
/// The canonical path is `prost::encoding::encode_key`, but prost
/// asserts that the field number is in the legal range [1, 2^29-1]. For
/// mutation purposes we also need to *emit* invalid tags (e.g. field
/// number 0), so when the field number is out of range we fall back to
/// manual varint encoding.
pub fn encode_tag(field_number: u32, wire_type: WireType) -> Vec<u8> {
    let mut out: Vec<u8> = Vec::with_capacity(MAX_VARINT_BYTES);
    // Min/max tag as defined by prost::encoding (and the spec).
    const MIN_TAG: u32 = 1;
    const MAX_TAG: u32 = (1 << 29) - 1;
    if (MIN_TAG..=MAX_TAG).contains(&field_number) {
        prost::encoding::encode_key(field_number, wire_type, &mut out);
    } else {
        // Build the tag varint manually so we can represent field-number 0
        // or out-of-range values that the spec forbids.
        let tag_val = ((field_number as u64) << 3) | (wire_type as u64 & 0x7);
        prost::encoding::encode_varint(tag_val, &mut out);
    }
    out
}

/// Decode a tag at `offset` via `prost::encoding::decode_key`.
///
/// Returns `(field_number, wire_type, bytes_consumed)` or `None` on any
/// decode error (including field numbers above `u32::MAX`, which prost
/// rejects).
pub fn read_tag(buf: &[u8], offset: usize) -> Option<(u32, WireType, usize)> {
    if offset > buf.len() {
        return None;
    }
    let mut slice: &[u8] = &buf[offset..];
    let before = slice.remaining();
    match prost::encoding::decode_key(&mut slice) {
        Ok((tag, wire_type)) => Some((tag, wire_type, before - slice.remaining())),
        Err(_) => None,
    }
}

/// Parse all top-level records in `buf`. Returns `None` if the buffer
/// contains malformed records. Uses `prost::encoding::decode_key` and
/// `prost::encoding::decode_varint` for all parsing; byte offsets are
/// computed from how many bytes those calls consumed.
pub fn parse_records(buf: &[u8]) -> Option<Vec<Record>> {
    let mut out = Vec::new();
    let mut pos = 0;
    while pos < buf.len() {
        let start = pos;
        let (field_number, wire_type, tag_len) = read_tag(buf, pos)?;
        let tag_end = pos + tag_len;
        pos = tag_end;

        let (payload_start, payload_end, lp_start, lp_end) = match wire_type {
            WireType::Varint => {
                let (_, len) = read_varint(buf, pos)?;
                (pos, pos + len, None, None)
            }
            WireType::SixtyFourBit => {
                if pos + 8 > buf.len() {
                    return None;
                }
                (pos, pos + 8, None, None)
            }
            WireType::ThirtyTwoBit => {
                if pos + 4 > buf.len() {
                    return None;
                }
                (pos, pos + 4, None, None)
            }
            WireType::LengthDelimited => {
                let lp_start = pos;
                let (length, len_sz) = read_varint(buf, pos)?;
                let data_start = pos + len_sz;
                let data_end = data_start.checked_add(length as usize)?;
                if data_end > buf.len() {
                    return None;
                }
                (data_start, data_end, Some(lp_start), Some(data_start))
            }
            WireType::StartGroup | WireType::EndGroup => {
                // Groups are deprecated. For mutation purposes we treat a
                // group marker as a zero-payload record.
                (pos, pos, None, None)
            }
        };

        pos = payload_end;

        out.push(Record {
            field_number,
            wire_type,
            start,
            end: pos,
            tag_end,
            payload_start,
            payload_end,
            length_prefix_start: lp_start,
            length_prefix_end: lp_end,
        });
    }
    Some(out)
}

/// Draw one of the four non-group wire types at random.
pub fn random_wire_type<R: libafl_bolts::rands::Rand>(rand: &mut R) -> WireType {
    match rand.next() % 4 {
        0 => WireType::Varint,
        1 => WireType::SixtyFourBit,
        2 => WireType::LengthDelimited,
        _ => WireType::ThirtyTwoBit,
    }
}

/// Build a complete, well-formed record with a random payload of the given
/// wire type. Payload contents — and, for LEN, the payload length — are drawn
/// per call.
pub fn random_record<R: libafl_bolts::rands::Rand>(
    field_number: u32,
    wire_type: WireType,
    rand: &mut R,
) -> Vec<u8> {
    let mut out = encode_tag(field_number, wire_type);
    match wire_type {
        WireType::Varint => out.extend_from_slice(&encode_varint(rand.next())),
        WireType::SixtyFourBit => {
            for _ in 0..8 {
                out.push(rand.next() as u8);
            }
        }
        WireType::ThirtyTwoBit => {
            for _ in 0..4 {
                out.push(rand.next() as u8);
            }
        }
        WireType::LengthDelimited => {
            let len = rand.next() as usize % 16;
            out.extend_from_slice(&encode_varint(len as u64));
            for _ in 0..len {
                out.push(rand.next() as u8);
            }
        }
        WireType::StartGroup | WireType::EndGroup => {}
    }
    out
}

/// Splice `replacement` into `original` at the byte range `range`,
/// producing a new vector.
pub fn splice(original: &[u8], range: std::ops::Range<usize>, replacement: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(original.len() + replacement.len());
    out.extend_from_slice(&original[..range.start]);
    out.extend_from_slice(replacement);
    out.extend_from_slice(&original[range.end..]);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrip_varint_via_prost() {
        for &v in &[0u64, 1, 127, 128, 300, 16384, u32::MAX as u64, u64::MAX] {
            let enc = encode_varint(v);
            let (decoded, n) = read_varint(&enc, 0).unwrap();
            assert_eq!(decoded, v);
            assert_eq!(n, enc.len());
        }
    }

    #[test]
    fn padded_varint_roundtrip() {
        for v in [0u64, 1, 127, 300, 1_000_000] {
            let padded = encode_varint_padded(v, 10);
            let (decoded, n) = read_varint(&padded, 0).unwrap();
            assert_eq!(decoded, v);
            assert_eq!(n, padded.len());
            assert_eq!(padded.len(), 10);
        }
    }

    #[test]
    fn prost_rejects_overlong_64bit_varint() {
        // 10 bytes with bits beyond bit 0 of the final byte encodes more
        // than 64 significant bits. prost must reject this.
        let bad = [0x80u8, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x02];
        assert!(read_varint(&bad, 0).is_none());
    }

    #[test]
    fn parses_simple_message_via_prost() {
        // Field 1 (VARINT) = 42:   08 2a
        // Field 2 (LEN)    = "hi": 12 02 68 69
        let buf = vec![0x08, 0x2a, 0x12, 0x02, 0x68, 0x69];
        let recs = parse_records(&buf).unwrap();
        assert_eq!(recs.len(), 2);
        assert_eq!(recs[0].field_number, 1);
        assert_eq!(recs[0].wire_type, WireType::Varint);
        assert_eq!(recs[1].field_number, 2);
        assert_eq!(recs[1].wire_type, WireType::LengthDelimited);
        assert_eq!(recs[1].payload_range(), 4..6);
    }

    #[test]
    fn tag_roundtrips_via_prost() {
        let tag = encode_tag(7, WireType::Varint);
        let (fn_, wt, n) = read_tag(&tag, 0).unwrap();
        assert_eq!(fn_, 7);
        assert_eq!(wt, WireType::Varint);
        assert_eq!(n, tag.len());
    }
}
