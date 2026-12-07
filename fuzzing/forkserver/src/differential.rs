use crate::secondary_process::SecondaryStatus;
use rasn::types::TypeMetadata;
use rasn::Codec;

/// Configuration for semantic comparison
/// When enabled, byte-level differences are checked for semantic equivalence
/// by decoding through rasn and comparing the resulting data structures
#[derive(Debug, Clone)]
pub struct TypeCodec {
    pub metadata: &'static TypeMetadata,
    pub codec: Codec,
}

impl TypeCodec {
    pub fn new(metadata: &'static TypeMetadata, codec: Codec) -> Self {
        Self { metadata, codec }
    }
}

/// Result of a secondary process test
#[derive(Debug, Clone)]
pub struct SecondaryResult {
    pub index: usize,
    pub status: SecondaryStatus,
    pub buffer: Option<Vec<u8>>,
}

impl SecondaryResult {
    pub fn new(index: usize, status: SecondaryStatus, buffer: Option<Vec<u8>>) -> Self {
        Self {
            index,
            status,
            buffer,
        }
    }

    pub fn succeeded(&self) -> bool {
        self.status == SecondaryStatus::DecodeReencodeSuccess
    }

    pub fn failed(&self) -> bool {
        !self.succeeded()
    }
}

/// Type of mismatch detected
#[derive(Debug, Clone, PartialEq)]
pub enum MismatchType {
    DecodeDisagreement,
    LengthMismatch,
    ContentMismatch,
    RoundTripMismatch, // Re-encoded output differs from original input
    AllMatch,
}

/// Detailed comparison information
#[derive(Debug, Clone)]
pub struct ComparisonDetails {
    pub original_input: Vec<u8>,
    pub mismatch_type: MismatchType,
    pub failed_indices: Vec<usize>,
    pub succeeded_indices: Vec<usize>,
    pub impl_sizes: Vec<(usize, usize)>, // (index, size) for length mismatches
    pub first_diff_byte: Option<usize>,
    pub round_trip_diff_indices: Vec<usize>, // Which implementations differ from original
}

/// Result of comparing secondary implementations
#[derive(Debug)]
pub struct ComparisonResult {
    pub mismatch_found: bool,
    pub details: String,
    pub structured_details: Option<ComparisonDetails>,
}

/// Check if all buffers decode to semantically equivalent values via rasn
///
/// This function decodes each buffer using the TypeMetadata's decode_fn,
/// then re-encodes using encode_fn to get a normalized representation.
/// If all normalized representations are identical, the buffers are semantically equivalent.
fn are_all_semantically_equivalent(buffers: &[&Vec<u8>], config: &TypeCodec) -> bool {
    if buffers.len() < 2 {
        return true;
    }

    let decode_fn = match config.metadata.decode_fn {
        Some(f) => f,
        None => return false, // Can't compare without decode function
    };

    let encode_fn = match config.metadata.encode_fn {
        Some(f) => f,
        None => return false, // Can't compare without encode function
    };

    // Decode all buffers and re-encode to normalize
    let mut normalized: Vec<Vec<u8>> = Vec::with_capacity(buffers.len());

    for buf in buffers {
        // Decode buffer to typed value
        let decoded = match decode_fn(buf, config.codec) {
            Ok(value) => value,
            Err(_) => return false, // If we can't decode, we can't compare semantically
        };

        // Re-encode to get normalized representation
        let reencoded = match encode_fn(decoded.as_ref(), config.codec) {
            Ok(bytes) => bytes,
            Err(_) => return false, // If we can't re-encode, we can't compare
        };

        normalized.push(reencoded);
    }

    // Check if all normalized representations are identical
    let first = &normalized[0];
    normalized.iter().skip(1).all(|n| n == first)
}

/// Compare results from multiple secondary implementations

pub fn compare_implementations(
    results: &[SecondaryResult],
    original_data: &[u8],
    debug: bool,
    check_round_trip: bool,
    semantic_config: Option<&TypeCodec>,
) -> ComparisonResult {
    // Fast path: Only check for mismatches, no string allocation
    let successful: Vec<_> = results.iter().filter(|r| r.succeeded()).collect();
    let failed: Vec<_> = results.iter().filter(|r| r.failed()).collect();

    let mut mismatch_type = MismatchType::AllMatch;
    let mut first_diff_byte: Option<usize> = None;
    let mut mismatch_found = false;
    let mut round_trip_diff_indices: Vec<usize> = Vec::new();

    // Check for decode mismatches (some succeeded, some failed)
    if !successful.is_empty() && !failed.is_empty() {
        mismatch_found = true;
        mismatch_type = MismatchType::DecodeDisagreement;
    }

    // Check content mismatches only if no decode mismatch yet
    if !mismatch_found {
        'outer: for i in 0..successful.len() {
            for j in (i + 1)..successful.len() {
                let buf1 = successful[i].buffer.as_ref().unwrap();
                let buf2 = successful[j].buffer.as_ref().unwrap();

                // Check length mismatch first
                if buf1.len() != buf2.len() {
                    mismatch_found = true;
                    mismatch_type = MismatchType::LengthMismatch;
                    break 'outer;
                }

                // Check content mismatch
                if buf1 != buf2 {
                    mismatch_found = true;
                    mismatch_type = MismatchType::ContentMismatch;
                    // Find first difference
                    for (k, (b1, b2)) in buf1.iter().zip(buf2.iter()).enumerate() {
                        if b1 != b2 {
                            first_diff_byte = Some(k);
                            break;
                        }
                    }
                    break 'outer;
                }
            }
        }
    }

    // If we found a content or length mismatch, check for semantic equivalence
    // If all outputs decode to the same value via rasn, skip reporting this mismatch
    if mismatch_found
        && (mismatch_type == MismatchType::ContentMismatch
            || mismatch_type == MismatchType::LengthMismatch)
    {
        if let Some(config) = semantic_config {
            let buffers: Vec<&Vec<u8>> = successful
                .iter()
                .filter_map(|r| r.buffer.as_ref())
                .collect();

            if are_all_semantically_equivalent(&buffers, config) {
                // All outputs are semantically equivalent - don't report as mismatch
                mismatch_found = false;
                mismatch_type = MismatchType::AllMatch;
                first_diff_byte = None;
            }
        }
    }

    // Check round-trip consistency (re-encoded output vs original input)
    if !mismatch_found && check_round_trip {
        // If all successful secondaries produced identical output, skip the round-trip
        // check. When every implementation agrees on the re-encoding (even if it differs
        // from the original input), this is normalization behavior and not an interesting
        // differential. We only flag round-trip mismatches when secondaries disagree or
        // when there is only a single successful secondary (no one to agree with).
        let all_secondaries_agree = if successful.len() >= 2 {
            let first_buf = successful[0].buffer.as_ref().unwrap();
            successful[1..]
                .iter()
                .all(|r| r.buffer.as_ref().unwrap() == first_buf)
        } else {
            false // 0 or 1 successful — cannot confirm agreement, keep checking
        };

        if all_secondaries_agree {
            // All secondaries agree on the output — not an interesting differential
        } else {
            for result in &successful {
                let buf = result.buffer.as_ref().unwrap();
                if buf.as_slice() != original_data {
                    round_trip_diff_indices.push(result.index);
                }
            }

            if !round_trip_diff_indices.is_empty() {
                mismatch_found = true;
                mismatch_type = MismatchType::RoundTripMismatch;

                // Find first difference byte with original
                if let Some(first_diff_result) = successful
                    .iter()
                    .find(|r| round_trip_diff_indices.contains(&r.index))
                {
                    let buf = first_diff_result.buffer.as_ref().unwrap();
                    for (k, (b1, b2)) in buf.iter().zip(original_data.iter()).enumerate() {
                        if b1 != b2 {
                            first_diff_byte = Some(k);
                            break;
                        }
                    }
                    // Handle length difference (buf longer or shorter than original)
                    if first_diff_byte.is_none() && buf.len() != original_data.len() {
                        first_diff_byte = Some(buf.len().min(original_data.len()));
                    }
                }
            }
        }
    }

    // Build structured details
    let structured_details = if mismatch_found {
        let failed_indices: Vec<usize> = failed.iter().map(|r| r.index).collect();
        let succeeded_indices: Vec<usize> = successful.iter().map(|r| r.index).collect();
        let impl_sizes: Vec<(usize, usize)> = successful
            .iter()
            .map(|r| (r.index, r.buffer.as_ref().unwrap().len()))
            .collect();

        Some(ComparisonDetails {
            original_input: original_data.to_vec(),
            mismatch_type: mismatch_type.clone(),
            failed_indices,
            succeeded_indices,
            impl_sizes,
            first_diff_byte,
            round_trip_diff_indices,
        })
    } else {
        None
    };

    // Only generate expensive details string if mismatch was found AND debug is enabled
    let details = if mismatch_found && debug {
        let round_trip_indices = structured_details
            .as_ref()
            .map(|d| d.round_trip_diff_indices.clone())
            .unwrap_or_default();
        generate_mismatch_details(
            results,
            original_data,
            &successful,
            &failed,
            &round_trip_indices,
        )
    } else {
        String::new()
    };

    ComparisonResult {
        mismatch_found,
        details,
        structured_details,
    }
}

/// Generate detailed mismatch report (only called when mismatch is detected)
fn generate_mismatch_details(
    results: &[SecondaryResult],
    original_data: &[u8],
    successful: &[&SecondaryResult],
    failed: &[&SecondaryResult],
    round_trip_diff_indices: &[usize],
) -> String {
    // Pre-allocate string with reasonable capacity
    let mut details = String::with_capacity(1024);

    // Check for decode mismatches (some succeeded, some failed)
    if !successful.is_empty() && !failed.is_empty() {
        details.push_str(&format!(
            "Decode mismatch: {}/{} succeeded, {}/{} failed\n",
            successful.len(),
            results.len(),
            failed.len(),
            results.len()
        ));

        details.push_str("Failed implementations: ");
        for r in failed {
            details.push_str(&format!("secondary_{} ", r.index));
        }
        details.push('\n');

        details.push_str("Successful implementations: ");
        for r in successful {
            details.push_str(&format!("secondary_{} ", r.index));
        }
        details.push('\n');
    }

    // Compare all pairs of successful implementations for content mismatches
    let mut content_mismatch_logged = false;
    for i in 0..successful.len() {
        for j in (i + 1)..successful.len() {
            let r1 = successful[i];
            let r2 = successful[j];

            let buf1 = r1.buffer.as_ref().unwrap();
            let buf2 = r2.buffer.as_ref().unwrap();

            // Compare buffer lengths
            if buf1.len() != buf2.len() {
                if !content_mismatch_logged {
                    content_mismatch_logged = true;
                    details.push_str(&format!(
                        "\n=== COMPARISON SUMMARY ===\nOriginal input: {} bytes\n",
                        original_data.len()
                    ));
                }

                details.push_str(&format!(
                    "Length mismatch: secondary_{} ({} bytes) vs secondary_{} ({} bytes)\n",
                    r1.index,
                    buf1.len(),
                    r2.index,
                    buf2.len()
                ));
                continue;
            }

            // Compare buffer contents
            if buf1 != buf2 {
                if !content_mismatch_logged {
                    content_mismatch_logged = true;
                    details.push_str(&format!(
                        "\n=== COMPARISON SUMMARY ===\nOriginal input: {} bytes\n",
                        original_data.len()
                    ));
                }

                // Find first difference
                for (k, (b1, b2)) in buf1.iter().zip(buf2.iter()).enumerate() {
                    if b1 != b2 {
                        details.push_str(&format!(
                            "Content mismatch: secondary_{} vs secondary_{} (same length: {} bytes)\n",
                            r1.index, r2.index, buf1.len()
                        ));
                        details.push_str(&format!(
                            "  First difference at byte {}: 0x{:02x} vs 0x{:02x}\n",
                            k, b1, b2
                        ));
                        break;
                    }
                }
            }
        }
    }

    // Check for round-trip mismatches (re-encoded output differs from original)
    if !round_trip_diff_indices.is_empty() {
        details.push_str(&format!(
            "\n=== ROUND-TRIP MISMATCH ===\nOriginal input: {} bytes\n",
            original_data.len()
        ));
        details.push_str(&format!(
            "{}/{} implementations produced output different from original input\n",
            round_trip_diff_indices.len(),
            successful.len()
        ));
        details.push_str("Differing implementations: ");
        for idx in round_trip_diff_indices {
            details.push_str(&format!("secondary_{} ", idx));
        }
        details.push('\n');

        // Show first difference for each differing implementation
        for result in successful {
            if round_trip_diff_indices.contains(&result.index) {
                let buf = result.buffer.as_ref().unwrap();
                details.push_str(&format!(
                    "\nSecondary {} re-encoded: {} bytes (original: {} bytes)\n",
                    result.index,
                    buf.len(),
                    original_data.len()
                ));

                // Find first difference
                let min_len = buf.len().min(original_data.len());
                for k in 0..min_len {
                    if buf[k] != original_data[k] {
                        details.push_str(&format!(
                            "  First difference at byte {}: re-encoded 0x{:02x} vs original 0x{:02x}\n",
                            k, buf[k], original_data[k]
                        ));
                        break;
                    }
                }
                if buf.len() != original_data.len() {
                    details.push_str(&format!(
                        "  Length difference: re-encoded {} bytes vs original {} bytes\n",
                        buf.len(),
                        original_data.len()
                    ));
                }
            }
        }
    }

    // Add detailed output
    details.push_str("\n=== DETAILED RESULTS ===\n");

    // Print original data
    details.push_str(&format!(
        "Original input ({} bytes):\n",
        original_data.len()
    ));
    details.push_str(&format_hex(original_data));
    details.push('\n');

    // Print each result
    for result in results {
        details.push_str(&format!("\nSecondary {} ", result.index));
        match result.status {
            SecondaryStatus::DecodeReencodeSuccess => {
                let buf = result.buffer.as_ref().unwrap();
                details.push_str(&format!("SUCCEEDED ({} bytes):\n", buf.len()));
                details.push_str(&format_hex(buf));
            }
            SecondaryStatus::DecodeFail => {
                details.push_str("FAILED: Decode failed\n");
            }
            SecondaryStatus::ReencodeFail => {
                details.push_str("FAILED: Re-encode failed\n");
            }
            SecondaryStatus::Timeout => {
                details.push_str("FAILED: Timed out (>5 minutes)\n");
            }
            _ => {
                details.push_str(&format!("UNKNOWN status: {:?}\n", result.status));
            }
        }
        details.push('\n');
    }

    details.push_str("\n=== FINAL RESULT ===\n");
    details.push_str("INCONSISTENCY DETECTED between implementations\n");
    details.push_str("========================\n");

    details
}

/// Format bytes as hex string for display
fn format_hex(data: &[u8]) -> String {
    use std::fmt::Write;

    // Pre-calculate capacity: 3 chars per byte ("XX ") + newlines
    let capacity = data.len() * 3 + (data.len() / 16) + 3;
    let mut result = String::with_capacity(capacity);

    for (i, byte) in data.iter().enumerate() {
        write!(result, "{:02x} ", byte).unwrap();
        if (i + 1) % 16 == 0 {
            result.push('\n');
        }
    }
    if !data.is_empty() && data.len() % 16 == 0 {
        result.push('\n');
    }
    result
}
